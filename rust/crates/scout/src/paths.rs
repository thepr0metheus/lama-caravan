//! Where the scout's things lie on this machine.

use rules::{EngineHome, EngineHomeFacts};
use std::path::{Path, PathBuf};

/// The places a run of the scout reads and writes outside its state.
#[derive(Debug, Clone)]
pub struct ScoutPaths {
    /// The scout's own folder: `scripts/` lies in it. `CARAVAN_SCOUT_ROOT`, else where it runs: the unit's working directory.
    pub root: PathBuf,
    /// What a cell leaves next to itself: `LAMA_CARAVAN_SERVER_CELLS_DIR`, else `var/server-cells` of the root.
    pub server_cells: PathBuf,
    /// The kernel's process table.
    pub proc_root: PathBuf,
    /// The kernel's word on the memory: `CARAVAN_SCOUT_MEMINFO`, else `/proc/meminfo`. The one place the two readers of it go: the
    /// ledger and the bound of a start (`cells::MemoryLedger`, `process::bound`) and the RAM the machine's table reports
    /// (`machine::resources`), so the figure a start is refused by and the figure the board shows of the same machine are one reading,
    /// never two. The environment names the file because a machine does not always keep the kernel's words at the usual place — a
    /// container of its own, a stand for another machine — and the fleet's own comparison of the scout is one of those: the memory
    /// behaviour of issues #189 and #203 could not be promised there while the figures it would be promised by were whatever machine
    /// the runner happened to be (issue #212).
    pub meminfo: PathBuf,
    /// The kernel's thermometers, one folder a chip: `CARAVAN_SCOUT_HWMON`, else `/sys/class/hwmon` (`machine::Thermometers`, issue #340).
    /// The environment names it for the reason it names `meminfo`: the fleet's comparison of the scout runs on a machine whose sensors are
    /// whatever the runner's are, and the temperatures a report carries are promised there only of a stand's own.
    pub hwmon: PathBuf,
    /// The home of the scout's user.
    pub home: PathBuf,
}

impl ScoutPaths {
    /// The places this environment says.
    pub fn from_environment() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let root = std::env::var_os("CARAVAN_SCOUT_ROOT").map_or(cwd, PathBuf::from);
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        let server_cells = std::env::var("LAMA_CARAVAN_SERVER_CELLS_DIR").map_or_else(
            |_| root.join("var/server-cells"),
            |said| match said.strip_prefix("~/") {
                Some(rest) => home.join(rest),
                None => PathBuf::from(said),
            },
        );
        Self {
            root,
            server_cells,
            proc_root: PathBuf::from("/proc"),
            meminfo: Self::meminfo_said(),
            hwmon: Self::hwmon_said(),
            home,
        }
    }

    /// Where this machine's kernel keeps its word on the memory; the field says why the environment may name it.
    fn meminfo_said() -> PathBuf {
        std::env::var_os("CARAVAN_SCOUT_MEMINFO").map_or_else(|| PathBuf::from("/proc/meminfo"), PathBuf::from)
    }

    /// Where this machine's kernel keeps its thermometers; the field says why the environment may name it.
    fn hwmon_said() -> PathBuf {
        std::env::var_os("CARAVAN_SCOUT_HWMON").map_or_else(|| PathBuf::from("/sys/class/hwmon"), PathBuf::from)
    }

    /// One engines root (issue #7), the home of before of an engine that has no package yet, as the controller's start lines of vLLM and
    /// llama.cpp resolve it (`vllm.rs`, `launch.rs`): an engine already installed in its old home stays there; a new one goes to
    /// `~/engines/<name>`. It is `package_home` with nothing said and no version named, for an engine whose folder holds none of a
    /// package's: the day vLLM or llama.cpp gets its package (#229), its readers move to `package_home`. The two are run against the same
    /// cases (contract/engine_home.json) by this file's tests, the shell's by scripts/check_engine_home.py.
    pub fn engine_home(&self, name: &str, legacy: &Path) -> PathBuf {
        if legacy.is_dir() { legacy.to_path_buf() } else { self.home.join("engines").join(name) }
    }

    /// Where a start of the engine `name` finds it, by the one rule (`rules::EngineHome`, the same as cells/engine_home.sh): the place
    /// the owner `said`, else the version folder of the package the start names, else the home of before `legacy` while it is a folder,
    /// else `~/engines/<name>`. None when that folder holds a package's versions and none of them is named: no home of before is read
    /// or made among them.
    pub fn package_home(&self, name: &str, legacy: &Path, said: Option<&Path>, package: Option<&Path>) -> Option<PathBuf> {
        let root = self.home.join("engines");
        let facts = EngineHomeFacts {
            said: said.is_some(),
            package: package.is_some(),
            legacy: legacy.is_dir(),
            versions: Self::holds_versions(&root.join(EngineHome::engine(name))),
        };
        match EngineHome::of(facts) {
            EngineHome::Said => said.map(Path::to_path_buf),
            EngineHome::Package => package.map(Path::to_path_buf),
            EngineHome::Legacy => Some(legacy.to_path_buf()),
            EngineHome::Root => Some(root.join(name)),
            EngineHome::Taken => None,
        }
    }

    /// Whether `folder` holds a version of a package: a folder in it, its name no hidden one's, with the installer's mark — what the
    /// shell's glob `<folder>/*/.caravan-engine.json` finds.
    fn holds_versions(folder: &Path) -> bool {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return false;
        };
        entries
            .flatten()
            .any(|entry| !entry.file_name().to_string_lossy().starts_with('.') && entry.path().join(EngineHome::MARK).exists())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn paths_at(home: &Path) -> ScoutPaths {
        ScoutPaths {
            root: home.to_path_buf(),
            server_cells: home.join("cells"),
            proc_root: PathBuf::from("/proc"),
            meminfo: PathBuf::from("/proc/meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: home.to_path_buf(),
        }
    }

    fn fresh(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("caravan-engine-home-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&home));
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    #[test]
    fn engine_home_keeps_an_installed_engine_and_places_a_new_one() {
        let home = fresh("before");
        let legacy = home.join("vllm-venv");
        std::fs::create_dir_all(&legacy).unwrap();
        let paths = paths_at(&home);
        assert_eq!(paths.engine_home("vllm", &legacy), legacy, "an engine already in its old home stays there");
        let gone = home.join("moonshine-venv");
        assert_eq!(paths.engine_home("moonshine", &gone), home.join("engines/moonshine"), "a new install joins the common root");
        assert_eq!(
            paths.engine_home("personaplex/venv", &gone),
            home.join("engines/personaplex/venv"),
            "subfolders of one engine keep the rule"
        );
        std::fs::remove_dir_all(&home).ok();
    }

    /// The table every copy of the rule is held to: each case's facts laid out on a fresh home as a machine would hold them, and the
    /// place read back as the scout reads it.
    #[test]
    fn package_home_answers_the_rule_s_table_on_real_folders() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../contract/engine_home.json");
        let table: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let cases = table["cases"].as_array().unwrap();
        assert!(!cases.is_empty(), "a table of nothing holds nothing to anything");
        for (at, case) in cases.iter().enumerate() {
            let home = fresh(&format!("case{at}"));
            let paths = paths_at(&home);
            let (name, engine) = (case["name"].as_str().unwrap(), case["engine"].as_str().unwrap());
            let fact = |field: &str| case[field].as_bool().unwrap();
            let legacy = home.join("old-home");
            if fact("legacy") {
                std::fs::create_dir_all(&legacy).unwrap();
            }
            let version = home.join("engines").join(engine).join("v1");
            if fact("versions") {
                std::fs::create_dir_all(&version).unwrap();
                std::fs::write(version.join(EngineHome::MARK), "{}").unwrap();
            }
            let said = fact("said").then(|| home.join("said"));
            let package = fact("package").then(|| version.clone());
            let got = paths.package_home(name, &legacy, said.as_deref(), package.as_deref());
            let want = match case["home"].as_str().unwrap() {
                "said" => said.clone(),
                "package" => package.clone(),
                "legacy" => Some(legacy.clone()),
                "root" => Some(home.join("engines").join(name)),
                "taken" => None,
                other => panic!("{other}: no place of the rule"),
            };
            assert_eq!(got, want, "{}", case["say"]);
            if !fact("said") && !fact("package") && !fact("versions") {
                assert_eq!(Some(paths.engine_home(name, &legacy)), want, "{}: the home of before reads the same", case["say"]);
            }
            std::fs::remove_dir_all(&home).ok();
        }
    }

    #[test]
    fn a_mark_counts_only_in_a_version_s_own_folder() {
        let home = fresh("reading");
        let paths = paths_at(&home);
        let root = home.join("engines/basalt");
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::write(root.join(".hidden").join(EngineHome::MARK), "{}").unwrap();
        std::fs::write(root.join(EngineHome::MARK), "{}").unwrap();
        std::fs::create_dir_all(root.join("releases")).unwrap();
        assert_eq!(
            paths.package_home("basalt", &home.join("basalt"), None, None),
            Some(root.clone()),
            "negative: a mark in a hidden folder or in the engine's own folder is no version: the home of before is read"
        );
        std::fs::create_dir_all(root.join("0.3.2")).unwrap();
        std::fs::write(root.join("0.3.2").join(EngineHome::MARK), "{}").unwrap();
        assert_eq!(
            paths.package_home("basalt", &home.join("basalt"), None, None),
            None,
            "a version stands there: no home of before"
        );
        std::fs::remove_dir_all(&home).ok();
    }
}
