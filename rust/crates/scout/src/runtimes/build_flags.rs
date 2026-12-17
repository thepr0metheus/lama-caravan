//! Help flags of the installed engines, read off the heartbeat path and cached by build identity.

use crate::commands::Commands;
use crate::paths::ScoutPaths;
use crate::process::FileTimes;
use crate::runtimes::installs::EngineShelf;
use crate::runtimes::llama_servers::LlamaServers;
use crate::runtimes::prism::PrismRuntime;
use crate::runtimes::prism_versions::PrismVersions;
use crate::runtimes::versions::{PackageVersions, WholeVersion};
use crate::runtimes::vllm::VllmVenv;
use rules::{Coerce, EngineHome};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The last observation per runner: a failed observation is distinct from an empty help page.
pub struct BuildFlags {
    paths: Arc<ScoutPaths>,
    commands: Arc<dyn Commands>,
    /// The `llama.cpp` servers: the version of its package installed last, else the build of before (#229).
    llama: Arc<LlamaServers>,
    cache: Mutex<BTreeMap<String, (String, Value)>>,
}

impl BuildFlags {
    /// No process is started at construction; the scout's worker supplies its clock and build versions.
    pub fn new(paths: Arc<ScoutPaths>, commands: Arc<dyn Commands>, llama: Arc<LlamaServers>) -> Self {
        Self { paths, commands, llama, cache: Mutex::new(BTreeMap::new()) }
    }

    /// Flag words, excluding prose and placeholders attached to a flag.
    pub fn parse(page: &str) -> BTreeSet<String> {
        page.split(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '(' | ')'))
            .filter(|word| word.starts_with("--") && word.len() > 2)
            .map(|word| word.split(['=', '<']).next().unwrap_or(word).trim_end_matches(':').to_string())
            .filter(|word| word.chars().skip(2).all(|c| c.is_ascii_alphanumeric() || c == '-'))
            .collect()
    }

    fn identity(path: &Path) -> Option<String> {
        let meta = path.metadata().ok().filter(|m| m.is_file())?;
        Some(format!("{}:{}:{}", path.display(), FileTimes::modified(&meta), meta.len()))
    }

    fn observe(&self, runner: &str, identity: Option<String>, origin: Option<(&str, &Value)>, argv: &[String], now: i64) {
        let identity = identity.unwrap_or_else(|| "absent".into());
        if self.cache.lock().unwrap_or_else(PoisonError::into_inner).get(runner).is_some_and(|(held, row)| {
            *held == identity && (row["state"] != "failed" || row["at"].as_i64().is_some_and(|at| now - at < 300))
        }) {
            return;
        }
        let mut row = if identity == "absent" {
            json!({"state": "absent", "at": now})
        } else {
            let words: Vec<&str> = argv.iter().map(String::as_str).collect();
            match self.commands.run(&words, Duration::from_secs(45)) {
                Ok(ran) if ran.ok() => {
                    let flags = Self::parse(&format!("{}\n{}", ran.stdout, ran.stderr));
                    if flags.is_empty() {
                        json!({"state": "failed", "error": "help contained no flags", "at": now})
                    } else {
                        json!({"state": "read", "build": identity, "flags": flags, "at": now})
                    }
                }
                Ok(ran) => json!({"state": "failed", "error": ran.stderr.chars().take(300).collect::<String>(), "at": now}),
                Err(error) => json!({"state": "failed", "error": error.words(runner), "at": now}),
            }
        };
        if let Some((key, source)) = origin
            && row.get("state").and_then(Value::as_str) == Some("read")
            && let Some(fields) = row.as_object_mut()
        {
            fields.insert(key.into(), source.clone());
        }
        self.cache.lock().unwrap_or_else(PoisonError::into_inner).insert(runner.into(), (identity, row));
    }

    /// The folder of `engine`'s version installed last from its package, as the installer's listing says it (`installedEngines`): the help
    /// of the version a machine installed last. Two installed versions of one engine read as one, the newer install's; none when no version
    /// of it is installed whole.
    fn installed_last(installed: &Value, engine: &str) -> Option<PathBuf> {
        let rows = installed.as_array()?.iter().filter(|row| {
            row.get("engine").and_then(Value::as_str) == Some(engine)
                && row.get("state").and_then(Value::as_str) == Some("installed")
        });
        let row = rows.max_by_key(|row| row.get("finishedAt").and_then(Value::as_i64))?;
        row.get("path").and_then(Value::as_str).filter(|path| !path.is_empty()).map(PathBuf::from)
    }

    /// The selected package's mark identifies the build independently of its checkout layout. For an unmarked checkout, file changes
    /// still invalidate help, including when the owner points STRATA_HOME at a checkout of either layout.
    fn strata_identity(home: &Path) -> Value {
        let path = home.display().to_string();
        if let Some(mark) = EngineShelf::mark(home).flatten() {
            return json!({"path": path, "version": mark.get("version"), "commit": mark.get("commit"), "finishedAt": mark.get("finishedAt")});
        }
        let server = Path::new("serve/server.py");
        json!({"path": path, "server": Self::identity(&home.join(server)), "terminalServer": Self::identity(&home.join("terminal").join(server))})
    }

    /// Runs in the worker only. The installed vLLM package version invalidates its otherwise unchanged entry script. `installed`: what the
    /// engine installer lists, the versions the help of an engine with a package is read from.
    pub fn refresh(&self, prism: &Value, vllm_version: &str, installed: &Value, now: i64) {
        self.refresh_llama(now);
        self.refresh_prism(prism, now);
        self.refresh_vllm(vllm_version, now);
        let said = std::env::var_os("STRATA_HOME").filter(|said| !said.is_empty()).map(PathBuf::from);
        let named = std::env::var_os(EngineHome::ENV).filter(|named| !named.is_empty()).map(PathBuf::from);
        self.refresh_strata(installed, said.as_deref(), named.as_deref(), now);
    }

    /// The help of `llama.cpp`'s server: of the version of its package installed last whole, with that version's identity (`package`: its
    /// folder, version, commit and the end of its install, which /params holds to the version in use), else of the build of before, which
    /// names no package.
    fn refresh_llama(&self, now: i64) {
        let (server, package) = match self.llama.packaged() {
            Some(version) => (LlamaServers::server_of(&version), Some(Self::package_of(&version))),
            // absent-ok: no build of before is a help that is absent, said as such by its identity of nothing.
            None => (self.llama.before().unwrap_or_default(), None),
        };
        // The server's own file names the build: a version's lies in its folder, and a version installed again is a new file.
        let origin = package.as_ref().map(|package| ("package", package));
        self.observe(
            LlamaServers::ENGINE,
            Self::identity(&server),
            origin,
            &[server.display().to_string(), "--help".into()],
            now,
        );
    }

    /// A version's identity as the help of its server carries it (`package`): its folder, version, commit and the end of its install,
    /// which /params compares with the version in use (`ParamEngine::matching_package`).
    fn package_of(version: &WholeVersion) -> Value {
        json!({
            "path": version.folder.display().to_string(), "version": version.version,
            "commit": version.mark.get("commit"), "finishedAt": version.mark.get("finishedAt"),
        })
    }

    /// The help of PrismML's server: of the version of its package installed last whole, with its identity (`package`), else of the
    /// runtime of before the report names (`prismRuntime.binary`), which names no package. Its own libraries beside it, as a start has them.
    fn refresh_prism(&self, prism: &Value, now: i64) {
        let packaged = PrismVersions::of(&self.paths.home).packaged();
        let installed =
            packaged.as_ref().and_then(|version| PrismVersions::server_in(&version.folder).map(|server| (server, version)));
        let (binary, package): (String, Option<Value>) = match installed {
            Some((server, version)) => (server.display().to_string(), Some(Self::package_of(version))),
            None => (Coerce::text(prism.get("binary")), None),
        };
        let mut argv = vec!["env".to_string()];
        argv.extend(
            PrismRuntime::environment(&binary)
                .iter()
                .filter_map(|(key, value)| value.as_str().map(|word| format!("{key}={word}"))),
        );
        argv.extend([binary.clone(), "--help".into()]);
        let origin = package.as_ref().map(|package| ("package", package));
        self.observe(PrismVersions::ENGINE, Self::identity(Path::new(&binary)), origin, &argv, now);
    }

    /// The help of vLLM's `serve`: of the venv of the version of its package installed last whole, with its identity (`package`, #229),
    /// else of the venv of before, with the version its dist-info says (`vllm_version`), which invalidates its otherwise unchanged script.
    fn refresh_vllm(&self, vllm_version: &str, now: i64) {
        let packaged = PackageVersions::of(&self.paths.home, VllmVenv::ENGINE).last();
        let (vllm, word, package) = match &packaged {
            Some(version) => (version.folder.join("venv/bin/vllm"), version.version.clone(), Some(Self::package_of(version))),
            None => {
                let before = self.paths.engine_home("vllm", &self.paths.home.join("vllm-venv")).join("bin/vllm");
                (before, vllm_version.to_string(), None)
            }
        };
        let said = json!(word);
        let origin = match &package {
            Some(package) => Some(("package", package)),
            None => (!word.is_empty()).then_some(("version", &said)),
        };
        let identity = Self::identity(&vllm).map(|id| format!("{id}:{word}"));
        self.observe(VllmVenv::ENGINE, identity, origin, &[vllm.display().to_string(), "serve".into(), "--help".into()], now);
    }

    fn refresh_strata(&self, installed: &Value, said: Option<&Path>, named: Option<&Path>, now: i64) {
        let launcher = self.paths.home.join("run_strata.sh");
        let python = self.paths.home.join("strata_launch.py");
        let launchers = Self::identity(&launcher).zip(Self::identity(&python));
        let legacy = self.paths.home.join("Strata");
        // Both families share a launcher. Identify the home that its shell rule will use, including the owner's override.
        for runner in ["strata", "strata-ds"] {
            let package = Self::installed_last(installed, runner);
            let home = self.paths.package_home("strata", &legacy, said, package.as_deref().or(named));
            let source = home.as_deref().map(Self::strata_identity);
            let identity = launchers.as_ref().map(|(a, b)| format!("{a}:{b}:{}", json!(source)));
            let mut argv: Vec<String> = Vec::new();
            if let Some(package) = &package {
                argv.extend(["env".to_string(), format!("{}={}", EngineHome::ENV, package.display())]);
            }
            argv.extend(["bash".to_string(), launcher.display().to_string(), "--engine-help".to_string()]);
            let mark = source.as_ref().filter(|mark| mark["version"].is_string());
            self.observe(runner, identity, mark.map(|mark| ("package", mark)), &argv, now);
        }
    }

    /// No runner row before its first observation; callers name that as not reported.
    pub fn facts(&self) -> Value {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let rows: Map<String, Value> = cache.iter().map(|(runner, (_, row))| (runner.clone(), row.clone())).collect();
        json!(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{NoAnswer, Ran};
    use crate::config::ScoutConfig;
    use crate::tests::TestFolder;

    /// Answers every help with one flag, and keeps what it was asked.
    struct HelpTools {
        asked: Mutex<Vec<Vec<String>>>,
    }

    impl Commands for HelpTools {
        fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
            self.asked.lock().unwrap().push(argv.iter().map(|word| (*word).to_string()).collect());
            Ok(Ran { code: Some(0), stdout: "--model FILE".to_string(), stderr: String::new() })
        }
    }

    /// Issue #229: once Strata is installed from its package and its home of before is gone, the help was read off nothing — the launcher's
    /// rule names no home where a package's versions stand and the start names none. Each family's help runs on its own installed version.
    #[test]
    fn strata_s_help_runs_on_the_version_its_package_installed() {
        let test = TestFolder::new("flags-package");
        let home = test.path.clone();
        for file in ["run_strata.sh", "strata_launch.py"] {
            std::fs::write(home.join(file), "#").unwrap();
        }
        let version = home.join("engines/strata/v0.2.11");
        std::fs::create_dir_all(version.join("serve")).unwrap();
        std::fs::write(version.join("serve/server.py"), "#").unwrap();
        std::fs::write(version.join(EngineHome::MARK), r#"{"version":"v0.2.11"}"#).unwrap();
        let config_file = home.join("config.json");
        std::fs::write(&config_file, r#"{"listenHost": "127.0.0.1"}"#).unwrap();
        let paths = ScoutPaths {
            root: home.clone(),
            server_cells: home.join("cells"),
            proc_root: PathBuf::from("/proc"),
            meminfo: PathBuf::from("/proc/meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: home.clone(),
        };
        let tools = Arc::new(HelpTools { asked: Mutex::new(Vec::new()) });
        let llama = Arc::new(LlamaServers::new(Arc::new(ScoutConfig::load(&config_file).unwrap()), &home));
        let flags = BuildFlags::new(Arc::new(paths), tools.clone(), llama);
        let installed = json!([
            {"engine": "strata", "version": "v0.2.9", "state": "installed", "path": home.join("engines/strata/v0.2.9").display().to_string(), "finishedAt": 5},
            {"engine": "strata", "version": "v0.2.11", "state": "installed", "path": version.display().to_string(), "finishedAt": 9},
            {"engine": "strata", "version": "v0.2.18", "state": "failed", "path": home.join("engines/strata/v0.2.18").display().to_string(), "finishedAt": 12},
        ]);
        flags.refresh_strata(&installed, None, None, 100);
        let asked = tools.asked.lock().unwrap().clone();
        let launcher = home.join("run_strata.sh").display().to_string();
        let package = format!("{}={}", EngineHome::ENV, version.display());
        assert!(
            asked.contains(&vec!["env".to_string(), package, "bash".to_string(), launcher.clone(), "--engine-help".to_string()]),
            "Strata's help on the version installed last and whole: {asked:?}"
        );
        assert!(
            asked.contains(&vec!["bash".to_string(), launcher, "--engine-help".to_string()]),
            "negative: DeepSeek's family has no version installed, and its help names none: {asked:?}"
        );
        assert_eq!(flags.facts()["strata"]["state"], "read");
        assert_eq!(flags.facts()["strata"]["package"]["version"], "v0.2.11");
        assert_eq!(flags.facts()["strata"]["package"]["path"], json!(version));

        let mut installed = installed.as_array().unwrap().clone();
        for (at, version, commit) in [(110, "v0.2.19", "commit-19"), (120, "v0.2.20", "commit-20")] {
            let package = home.join("engines/strata").join(version);
            std::fs::create_dir_all(package.join("terminal/serve")).unwrap();
            std::fs::write(package.join("terminal/serve/server.py"), "#").unwrap();
            std::fs::write(package.join(EngineHome::MARK), json!({"version": version, "commit": commit}).to_string()).unwrap();
            installed
                .push(json!({"engine": "strata", "version": version, "state": "installed", "path": package, "finishedAt": at}));

            let before = tools.asked.lock().unwrap().len();
            let listing = json!(installed);
            flags.refresh_strata(&listing, None, None, at);
            assert_eq!(flags.facts()["strata"]["at"], at, "refresh help after installing {version}");
            assert!(flags.facts()["strata"]["build"].as_str().unwrap().contains(commit));
            assert_eq!(flags.facts()["strata"]["package"]["commit"], commit);
            assert_eq!(tools.asked.lock().unwrap().len(), before + 1);
            flags.refresh_strata(&listing, None, None, at + 1);
            assert_eq!(flags.facts()["strata"]["at"], at, "keep help for the same build");
            assert_eq!(tools.asked.lock().unwrap().len(), before + 1);
        }

        let latest = home.join("engines/strata/v0.2.20");
        std::fs::write(latest.join(EngineHome::MARK), r#"{"version":"v0.2.20","commit":"other-com"}"#).unwrap();
        flags.refresh_strata(&json!(installed), None, None, 130);
        assert_eq!(flags.facts()["strata"]["at"], 130, "refresh help when the commit changes in the same version folder");
        assert!(flags.facts()["strata"]["build"].as_str().unwrap().contains("other-com"));

        let legacy = home.join("Strata");
        std::fs::create_dir_all(legacy.join("serve")).unwrap();
        let server = legacy.join("serve/server.py");
        std::fs::write(&server, "#").unwrap();
        flags.refresh_strata(&json!(installed), Some(&legacy), None, 140);
        flags.refresh_strata(&json!([]), Some(&legacy), None, 141);
        assert_eq!(
            flags.facts()["strata"]["at"],
            140,
            "the override is still the same checkout after the package selection changes"
        );
        std::fs::write(&server, "# changed").unwrap();
        flags.refresh_strata(&json!([]), None, None, 142);
        assert_eq!(flags.facts()["strata"]["at"], 142, "an edit to the legacy server still invalidates its help");

        flags.refresh_strata(&json!([]), None, Some(&latest), 143);
        assert!(
            flags.facts()["strata"]["build"].as_str().unwrap().contains("other-com"),
            "identify the inherited version folder"
        );
    }

    /// Issue #229: llama.cpp's help is read off the version of its package installed last whole, with its identity, which /params holds
    /// to the version in use; before any version stands, off the build of before, which names no package.
    #[test]
    fn llama_cpp_s_help_runs_on_the_version_its_package_installed_else_on_the_build_of_before() {
        let test = TestFolder::new("flags-llama");
        let home = test.path.clone();
        let before = home.join("llama.cpp/build/bin/llama-server");
        std::fs::create_dir_all(before.parent().unwrap()).unwrap();
        std::fs::write(&before, "#").unwrap();
        let config_file = home.join("config.json");
        std::fs::write(&config_file, json!({"llamaServerBin": before.display().to_string()}).to_string()).unwrap();
        let paths = ScoutPaths {
            root: home.clone(),
            server_cells: home.join("cells"),
            proc_root: PathBuf::from("/proc"),
            meminfo: PathBuf::from("/proc/meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: home.clone(),
        };
        let tools = Arc::new(HelpTools { asked: Mutex::new(Vec::new()) });
        let llama = Arc::new(LlamaServers::new(Arc::new(ScoutConfig::load(&config_file).unwrap()), &home));
        let flags = BuildFlags::new(Arc::new(paths), tools.clone(), llama);
        flags.refresh_llama(100);
        assert_eq!(tools.asked.lock().unwrap().last().unwrap(), &vec![before.display().to_string(), "--help".to_string()]);
        assert_eq!(flags.facts()["llama-server"]["package"], Value::Null, "the build of before names no package");
        let version = home.join("engines/llama-server/v1.1.0");
        let server = version.join("build/bin/llama-server");
        std::fs::create_dir_all(server.parent().unwrap()).unwrap();
        std::fs::write(&server, "#").unwrap();
        let mark =
            json!({"engine": "llama-server", "version": "v1.1.0", "state": "installed", "commit": "1715275", "finishedAt": 90});
        EngineShelf::write_mark(&version, &mark).unwrap();
        flags.refresh_llama(110);
        assert_eq!(tools.asked.lock().unwrap().last().unwrap(), &vec![server.display().to_string(), "--help".to_string()]);
        let package = &flags.facts()["llama-server"]["package"];
        assert_eq!(
            package,
            &json!({"path": version.display().to_string(), "version": "v1.1.0", "commit": "1715275", "finishedAt": 90}),
            "the version's identity, as /params compares it with the version in use"
        );
        let asked = tools.asked.lock().unwrap().len();
        flags.refresh_llama(111);
        assert_eq!(tools.asked.lock().unwrap().len(), asked, "the same build is not asked again");
    }

    /// Issue #229: PrismML's help is read off the version of its package installed last, its own libraries beside it, with its identity;
    /// before any version stands, off the runtime of before its report names.
    #[test]
    fn prism_s_help_runs_on_the_version_its_package_installed_else_on_the_runtime_of_before() {
        let test = TestFolder::new("flags-prism");
        let home = test.path.clone();
        let config_file = home.join("config.json");
        std::fs::write(&config_file, "{}").unwrap();
        let paths = ScoutPaths {
            root: home.clone(),
            server_cells: home.join("cells"),
            proc_root: PathBuf::from("/proc"),
            meminfo: PathBuf::from("/proc/meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: home.clone(),
        };
        let tools = Arc::new(HelpTools { asked: Mutex::new(Vec::new()) });
        let llama = Arc::new(LlamaServers::new(Arc::new(ScoutConfig::load(&config_file).unwrap()), &home));
        let flags = BuildFlags::new(Arc::new(paths), tools.clone(), llama);
        let before = home.join("prismml/llama-prism-b1/llama-server");
        std::fs::create_dir_all(before.parent().unwrap()).unwrap();
        std::fs::write(&before, "#").unwrap();
        flags.refresh_prism(&json!({"binary": before.display().to_string()}), 100);
        let last = tools.asked.lock().unwrap().last().unwrap().clone();
        assert!(last.ends_with(&[before.display().to_string(), "--help".to_string()]), "the runtime of before: {last:?}");
        assert_eq!(flags.facts()["prism"]["package"], Value::Null);
        let version = home.join("engines/prism/prism-b2");
        let server = version.join("llama-prism-b2/llama-server");
        std::fs::create_dir_all(server.parent().unwrap()).unwrap();
        std::fs::write(&server, "#").unwrap();
        EngineShelf::write_mark(&version, &json!({"state": "installed", "commit": null, "finishedAt": 7})).unwrap();
        flags.refresh_prism(&json!({"binary": before.display().to_string()}), 110);
        let last = tools.asked.lock().unwrap().last().unwrap().clone();
        assert!(last.ends_with(&[server.display().to_string(), "--help".to_string()]), "the version's server: {last:?}");
        let libraries = format!("LD_LIBRARY_PATH={}", server.parent().unwrap().display());
        assert!(last.iter().any(|word| word == &libraries), "its own libraries beside it: {last:?}");
        assert_eq!(flags.facts()["prism"]["package"]["version"], "prism-b2");
    }

    /// Issue #229: vLLM's help is read off the venv of the version of its package installed last, with its identity; before any version
    /// stands, off the venv of before, with the version its dist-info says.
    #[test]
    fn vllm_s_help_runs_on_the_version_its_package_installed_else_on_the_venv_of_before() {
        let test = TestFolder::new("flags-vllm");
        let home = test.path.clone();
        let config_file = home.join("config.json");
        std::fs::write(&config_file, "{}").unwrap();
        let paths = ScoutPaths {
            root: home.clone(),
            server_cells: home.join("cells"),
            proc_root: PathBuf::from("/proc"),
            meminfo: PathBuf::from("/proc/meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: home.clone(),
        };
        let tools = Arc::new(HelpTools { asked: Mutex::new(Vec::new()) });
        let llama = Arc::new(LlamaServers::new(Arc::new(ScoutConfig::load(&config_file).unwrap()), &home));
        let flags = BuildFlags::new(Arc::new(paths), tools.clone(), llama);
        let before = home.join("vllm-venv/bin/vllm");
        std::fs::create_dir_all(before.parent().unwrap()).unwrap();
        std::fs::write(&before, "#").unwrap();
        flags.refresh_vllm("0.30.0", 100);
        assert_eq!(tools.asked.lock().unwrap().last().unwrap()[0], before.display().to_string(), "the venv of before");
        assert_eq!(
            (flags.facts()["vllm"]["version"].clone(), flags.facts()["vllm"]["package"].clone()),
            (json!("0.30.0"), Value::Null)
        );
        let version = home.join("engines/vllm/0.30.0");
        let server = version.join("venv/bin/vllm");
        std::fs::create_dir_all(server.parent().unwrap()).unwrap();
        std::fs::write(&server, "#").unwrap();
        EngineShelf::write_mark(&version, &json!({"state": "installed", "finishedAt": 9})).unwrap();
        flags.refresh_vllm("0.30.0", 110);
        assert_eq!(tools.asked.lock().unwrap().last().unwrap()[0], server.display().to_string(), "the version's venv");
        assert_eq!(flags.facts()["vllm"]["package"]["version"], "0.30.0");
    }

    #[test]
    fn help_flags_do_not_include_prose_or_values() {
        assert_eq!(
            BuildFlags::parse("-m, --model FILE\n[--ctx-size N] --cache-type-k=TYPE\nword--not --bad!"),
            BTreeSet::from(["--model".into(), "--ctx-size".into(), "--cache-type-k".into()])
        );
    }
}
