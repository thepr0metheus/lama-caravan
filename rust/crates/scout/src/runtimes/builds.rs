//! The `llama.cpp` build of before on this machine (`llamaServerBin`, the checkout `~/llama.cpp`): its binary, the job that builds or restores
//! another, and the archive of earlier builds. Running cells keep the OLD binary (they hold its inode) until restarted: deliberately never
//! automatic. The slim status rides every heartbeat. One job per scout. A machine that holds a version of `llama.cpp`'s package whole is in
//! the package's hands (#229, `LlamaServers::refusal`): the job refuses there in words — it would build or put back a binary no start of
//! its runs —, and versions are installed, chosen and deleted on /engines.

use crate::commands::Commands;
use crate::config::ScoutConfig;
use crate::errors::AppError;
use crate::paths::ScoutPaths;
use crate::process::FileTimes;
use crate::runtimes::job::{BackgroundJob, BuildPath};
use crate::runtimes::llama_servers::LlamaServers;
use os::LocalTime;
use os::clock::Clock;
use rules::Coerce;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The builds.
pub struct LlamaBuilds {
    config: Arc<ScoutConfig>,
    commands: Arc<dyn Commands>,
    paths: Arc<ScoutPaths>,
    /// The servers of this machine: the build of before, and whether the package holds the machine.
    llama: Arc<LlamaServers>,
    job: BackgroundJob,
}

impl LlamaBuilds {
    /// The builds of this machine.
    pub fn new(
        config: Arc<ScoutConfig>,
        commands: Arc<dyn Commands>,
        paths: Arc<ScoutPaths>,
        llama: Arc<LlamaServers>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let job = BackgroundJob::new("llama-update", "a llama.cpp update is already running", clock);
        Self { config, commands, paths, llama, job }
    }

    fn binary(&self) -> Option<String> {
        self.llama.before().map(|binary| binary.display().to_string())
    }

    /// Whether the package holds this machine: a fresh build of before is then no suspect of a cell's crash (suspect.rs).
    pub fn packaged(&self) -> bool {
        self.llama.packaged().is_some()
    }

    /// The `llama-server` version line, e.g. 'version: 362 (3ac3c20)'.
    pub fn binary_version(&self) -> String {
        let Some(binary) = self.binary() else {
            return String::new();
        };
        let Some(ran) = self.commands.run(&[&binary, "--version"], Duration::from_secs(5)).ok().filter(crate::commands::Ran::ok)
        else {
            return String::new();
        };
        let said = if ran.stdout.is_empty() { &ran.stderr } else { &ran.stdout };
        Coerce::strip(said).lines().next().map_or_else(String::new, str::to_string)
    }

    /// When the binary was built or replaced (epoch s), 0 when there is none.
    pub fn binary_built_at(&self) -> i64 {
        // absent-ok: 0 says "no binary", as the callers read it.
        self.binary().and_then(|binary| fs::metadata(binary).ok()).map_or(0, |meta| FileTimes::modified(&meta))
    }

    /// When the binary was built, in ISO-8601.
    pub fn binary_mtime(&self) -> String {
        let built = self.binary_built_at();
        if built == 0 {
            return String::new();
        }
        // absent-ok: a system that cannot place the moment has no date to say.
        LocalTime::of(built).map_or_else(String::new, |moment| moment.iso())
    }

    /// The job's whole status.
    pub fn status(&self) -> Value {
        self.job.status()
    }

    /// The job's status for a heartbeat.
    pub fn status_slim(&self) -> Value {
        self.job.status_slim()
    }

    fn archive_root(&self) -> PathBuf {
        std::env::var_os("LLAMA_BUILDS_DIR").filter(|said| !said.is_empty()).map_or_else(
            || self.paths.engine_home("llama.cpp/builds", &self.paths.home.join(".local/share/lama-caravan/llama-builds")),
            PathBuf::from,
        )
    }

    /// Archived build snapshots on THIS host, newest first: the update script writes one per successful build and prunes.
    pub fn archive(&self) -> Value {
        let mut entries: Vec<PathBuf> = fs::read_dir(self.archive_root())
            .map_or_else(|_| Vec::new(), |entries| entries.flatten().map(|entry| entry.path()).collect());
        entries.sort_unstable_by(|left, right| right.cmp(left));
        let rows: Vec<Value> = entries
            .iter()
            .filter_map(|entry| {
                let raw = fs::read(entry.join("meta.json")).ok()?;
                let mut row = serde_json::from_slice::<Value>(&raw).ok()?;
                let name = entry.file_name()?.to_string_lossy().into_owned();
                row.as_object_mut()?.insert("id".to_string(), json!(name));
                Some(row)
            })
            .collect();
        json!({"ok": true, "builds": rows})
    }

    /// The update job told to put an archived build back. A restore that names no build is refused: the job reads an empty `restoreId` as "no restore" and builds the latest release instead, a pull and a rebuild on a
    /// machine whose operator asked to go back.
    pub fn restore(&self, build_id: Option<&Value>) -> Result<Value, AppError> {
        if let Some(refused) = self.llama.refusal() {
            return Err(refused);
        }
        let id = if build_id.is_some_and(|id| Coerce::truthy(Some(id))) { Coerce::stripped(build_id) } else { String::new() };
        if id.is_empty() {
            return Err(AppError::new("build id is required"));
        }
        self.start_update(&json!({"restoreId": id}))
    }

    /// `{tag?}`: an empty tag is the latest release; a commit works too, which is how the controller converges a client onto its own build. With `{restoreId}` the same job restores an archived build instead of building.
    pub fn start_update(&self, body: &Value) -> Result<Value, AppError> {
        if let Some(refused) = self.llama.refusal() {
            return Err(refused);
        }
        let script = self.paths.root.join("scripts/update-llama.sh");
        if !script.exists() {
            return Err(AppError::with_status(format!("update script not found: {}", script.display()), 500));
        }
        let word = |key: &str| if Coerce::truthy(body.get(key)) { Coerce::stripped(body.get(key)) } else { String::new() };
        let (mut tag, restore) = (word("tag"), word("restoreId"));
        let mut argv = vec!["bash".to_string(), script.display().to_string()];
        if restore.is_empty() {
            argv.extend(["--force".to_string(), "--no-restart".to_string()]);
            if !tag.is_empty() {
                argv.extend(["--llama-tag".to_string(), tag.clone()]);
            }
        } else {
            argv.extend(["--restore".to_string(), restore.clone()]);
            tag = format!("restore:{restore}");
        }
        let mut environment = BuildPath::of(std::env::vars().collect());
        // Clients keep a SHORT archive (default 2: current and one-step undo): client snapshots are big and a client rollback is never urgent.
        let keep = self
            .config
            .get("llamaBuildsKeep")
            .filter(|keep| Coerce::truthy(Some(keep)))
            .and_then(|keep| Coerce::int(&keep))
            .unwrap_or(2);
        environment.entry("LLAMA_BUILDS_KEEP".to_string()).or_insert_with(|| keep.to_string());
        self.job.start(argv, &tag, environment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtimes::installs::EngineShelf;
    use crate::tests::{HandClock, NoTools, TestFolder};

    /// Issue #229: on a machine its package holds, the update job and the archive of the build of before refuse in words — they would
    /// build or put back a binary no start runs —, and act on the build of before where no version of the package stands whole.
    #[test]
    fn the_update_and_the_restore_refuse_where_the_package_holds_the_machine() {
        let test = TestFolder::new("builds-packaged");
        let home = test.path.clone();
        let file = home.join("config.json");
        fs::write(
            &file,
            json!({"llamaServerBin": home.join("llama.cpp/build/bin/llama-server").display().to_string()}).to_string(),
        )
        .unwrap();
        let config = Arc::new(ScoutConfig::load(&file).unwrap());
        let paths = ScoutPaths {
            root: home.clone(),
            server_cells: home.join("cells"),
            proc_root: home.join("proc"),
            meminfo: home.join("meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: home.clone(),
        };
        let llama = Arc::new(LlamaServers::new(Arc::clone(&config), &home));
        let builds = LlamaBuilds::new(config, Arc::new(NoTools), Arc::new(paths), llama, HandClock::at(1000));
        let script = builds.start_update(&json!({})).unwrap_err();
        assert!(
            script.message.contains("update script not found"),
            "no version: the job of before, as before: {}",
            script.message
        );
        assert!(!builds.packaged());
        let version = home.join("engines/llama-server/v1.1.0");
        fs::create_dir_all(&version).unwrap();
        EngineShelf::write_mark(&version, &json!({"state": "installed"})).unwrap();
        for refused in [builds.start_update(&json!({})).unwrap_err(), builds.restore(Some(&json!("20261129-1"))).unwrap_err()] {
            assert_eq!(refused.status, 409, "{}", refused.message);
            assert!(refused.message.contains("installed from its package (v1.1.0)"), "{}", refused.message);
            assert!(
                refused.message.contains("on /engines, under «Engine IDs»"),
                "the place where its versions are: {}",
                refused.message
            );
        }
        assert!(builds.packaged(), "and a fresh build of before is then no suspect of a crash");
    }
}
