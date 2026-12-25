//! The composite state of `/api/state` and the Controller card.

use crate::app::App;
use crate::common::checkout::CheckoutCommit;
use crate::config::extra::ExtraFlags;
use crate::config::fields::ConfigFields;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::runner::PackageFacts;
use crate::fleet::cell_talk::TalkMode;
use crate::models::checkpoints::ModelCheckpoints;
use crate::models::model_list::ModelList;
use crate::models::model_tables::ModelTables;
use crate::monitoring::MachineState;
use crate::proxies::service::Services;
use crate::settings::SettingsBundle;
use os::Disk;
use plumbing::commands::Ran;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// The state desk of this controller.
pub struct StatusDesk<'app> {
    app: &'app App,
}

impl<'app> StatusDesk<'app> {
    const GIB: f64 = 1_073_741_824.0;

    /// The desk of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn run_in(&self, argv: &[&str], folder: &Path, timeout: u64) -> Value {
        let cwd = folder.to_string_lossy();
        let mut asked = vec!["git", "-C", cwd.as_ref()];
        asked.extend(argv.iter().skip(1).copied());
        let ran = self.app.commands.run(&asked, Duration::from_secs(timeout));
        Self::shown(ran.ok())
    }

    fn shown(ran: Option<Ran>) -> Value {
        match ran {
            Some(ran) => json!({"ok": ran.ok(), "stdout": ran.stdout, "stderr": ran.stderr}),
            None => json!({"ok": false, "stdout": "", "stderr": "the command did not answer"}),
        }
    }

    /// The checkout this controller runs from.
    pub fn project_git_info(&self) -> Value {
        let root = &self.app.paths.project_root;
        let source = CheckoutCommit::of(root, true, self.app.env.get(CheckoutCommit::BAKED_ENV), self.app.commands.as_ref());
        if source.baked {
            return json!({"branch": "", "baked": true, "head": source.commit, "dirtyCount": 0, "ok": true, "error": ""});
        }
        let branch = self.run_in(&["git", "branch", "--show-current"], root, 3);
        let dirty = self.run_in(&["git", "status", "--porcelain"], root, 3);
        let name = {
            let said = Coerce::stripped(branch.get("stdout"));
            if said.is_empty() { "detached".to_string() } else { said }
        };
        let branch_ok = Coerce::truthy(branch.get("ok"));
        let dirty_count = if Coerce::truthy(dirty.get("ok")) {
            Coerce::text(dirty.get("stdout")).lines().filter(|line| !line.trim().is_empty()).count()
        } else {
            0
        };
        let ok = source.from_git && branch_ok;
        let error = if ok {
            String::new()
        } else if source.error.is_empty() {
            Coerce::text(branch.get("stderr"))
        } else {
            source.error.clone()
        };
        json!({"branch": if branch_ok { name } else { String::new() }, "head": source.commit, "dirtyCount": dirty_count, "ok": ok, "error": error})
    }

    /// Disk headroom for the models folder: cheap, for the page's badge and the check before a download.
    pub fn models_disk(&self) -> Result<Value, AppError> {
        let folder = self.app.models_dir_of(&self.app.parse_config()?);
        Ok(match Disk::usage(&folder) {
            Some((total, free)) => json!({
                "ok": true, "path": folder.to_string_lossy(),
                "totalGb": Coerce::rounded(total as f64 / Self::GIB, 1), "freeGb": Coerce::rounded(free as f64 / Self::GIB, 1),
            }),
            None => json!({"ok": false, "path": folder.to_string_lossy(), "error": "the disk of this folder cannot be read"}),
        })
    }

    fn gguf_sizes(folder: &Path) -> Option<Vec<u64>> {
        let (mut sizes, mut folders) = (Vec::new(), vec![folder.to_path_buf()]);
        while let Some(at) = folders.pop() {
            for entry in std::fs::read_dir(&at).ok()?.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "gguf") {
                    // absent-ok: a file that cannot be read adds nothing to the sum.
                    sizes.push(entry.metadata().map_or(0, |found| found.len()));
                }
            }
        }
        Some(sizes)
    }

    /// The Controller card in the System modal.
    pub fn controller_info(&self) -> Result<Value, AppError> {
        let folder = self.app.models_dir_of(&self.app.parse_config()?);
        let services = Services::of(self.app);
        let briefs = if self.app.paths.is_container {
            services.container_briefs()
        } else {
            vec![services.unit_brief(&self.app.paths.admin_service_name), services.proxy_brief()]
        };
        let disk = match Disk::usage(&folder) {
            Some((total, free)) => json!({
                "path": folder.to_string_lossy(), "totalGb": Coerce::rounded(total as f64 / Self::GIB, 1),
                "freeGb": Coerce::rounded(free as f64 / Self::GIB, 1), "usedGb": Coerce::rounded(total.saturating_sub(free) as f64 / Self::GIB, 1),
            }),
            None => json!({"path": folder.to_string_lossy(), "error": "the disk of this folder cannot be read"}),
        };
        let models = Self::gguf_sizes(&folder).map_or_else(
            || json!({}),
            |sizes| json!({"count": sizes.len(), "totalGb": Coerce::rounded(sizes.iter().sum::<u64>() as f64 / Self::GIB, 1)}),
        );
        Ok(json!({
            // The release's own version, the same /health names (issue #64): the compiled base lagged a release behind on the board's chip.
            "ok": true, "appVersion": self.app.running_version(), "container": self.app.paths.is_container,
            "projectGit": self.project_git_info(), "services": briefs, "disk": disk, "models": models, "time": self.app.now_whole(),
        }))
    }

    /// Each config field with its flags, sorted.
    fn field_flags() -> Value {
        let mut order: Vec<&str> = Vec::new();
        let mut out: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (flag, field) in ExtraFlags::flags_in_order() {
            if field.is_empty() {
                continue;
            }
            let flags = out.entry(field).or_insert_with(|| {
                order.push(field);
                Vec::new()
            });
            flags.push(flag);
        }
        let mut shown = Map::new();
        for field in order {
            if let Some(flags) = out.get_mut(field) {
                flags.sort_unstable();
                shown.insert(field.to_string(), json!(flags));
            }
        }
        Value::Object(shown)
    }

    /// The legacy single server's `/props`, on its configured port. A config that names no port is answered so, not asked on 8080:
    /// a port nobody gave is unknown (issue #126), and the server on 8080 may be anybody's.
    fn legacy_port_props(&self, config: &BuildFields) -> Value {
        let port = Coerce::stripped(config.get(Field::PORT));
        if port.is_empty() {
            return json!({"ok": false, "error": "the config names no PORT: the legacy server's port is unknown"});
        }
        let url = format!("http://127.0.0.1:{port}/props");
        self.app
            .http
            .json("GET", &url, &[], &[], Duration::from_secs(2))
            .unwrap_or_else(|error| json!({"ok": false, "error": error.to_string()}))
    }

    /// English help for the shared field vocabulary. A linked engine's help stays on its own row.
    fn field_help<'a>(shared: &str, packages: impl Iterator<Item = &'a PackageFacts>) -> Map<String, Value> {
        let mut help = match serde_json::from_str::<Map<String, Value>>(shared) {
            Ok(help) => help,
            Err(error) => Map::from_iter([("_error".into(), json!(format!("Shared field help could not be read: {error}")))]),
        };
        for (field, words) in packages.flat_map(|facts| &facts.fields) {
            if let Some(text) = words.in_language("en") {
                help.insert(field.clone(), json!(text));
            }
        }
        if help.is_empty() {
            help.insert(
                "_error".into(),
                json!("No field help is available: neither the shared file nor the catalog packages supply it"),
            );
        }
        help
    }

    /// `/api/state`.
    pub fn state(&self) -> Value {
        // absent-ok: an unreadable config reads as the defaults here: what it breaks is said where it is used.
        let config = self.app.parse_config().unwrap_or_default();
        let services = Services::of(self.app);
        let service = services.service_status();
        let (models, stamp) = ModelList::of(self.app).current();
        let (favorites, runners) = self.app.admin.read(|doc| {
            (
                crate::domain::param_favorites::ParamFavorites::fields(doc, &self.app.runners),
                EngineCatalog::runner_rows(doc, &self.app.runners),
            )
        });
        let help = Self::field_help(ConfigFields::HELP, self.app.runners.catalog_packages());
        let checkpoints = ModelCheckpoints::of(self.app);
        let machine = MachineState::of(self.app);
        let props = || self.legacy_port_props(&config);
        json!({
            "appVersion": self.app.running_version(),
            "container": self.app.paths.is_container,
            "runners": runners,
            "talkModes": TalkMode::all_json(),
            "config": config,
            "fields": ConfigFields::ALL.as_slice(),
            "help": help,
            "fieldFlags": Self::field_flags(),
            "favFields": favorites,
            "paths": {
                "llamaHome": self.app.paths.llama_home.to_string_lossy(),
                "startScript": self.app.paths.start_script.to_string_lossy(),
                "modelsDir": self.app.models_dir_of(&config).to_string_lossy(),
                "service": self.app.paths.service_name,
            },
            "models": *models,
            "modelsStamp": stamp,
            "artifacts": checkpoints.st_artifacts(&config),
            "onDisk": ModelTables::new(&self.app.runners).on_disk(&self.app.models_dir_of(&config)),
            "settingsPassphrase": SettingsBundle::passphrase_available(),
            "chatTemplates": checkpoints.chat_templates(&config),
            "service": service,
            "diagnostics": services.diagnostics(&service, &props),
            "cpu": machine.cpu_state(),
            "gpu": machine.gpu_state(),
            "memory": machine.memory_state(),
            "projectGit": self.project_git_info(),
            "time": self.app.now_whole(),
        })
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_help_combines_shared_and_catalog_words_and_reports_absence() {
        use crate::domain::runner::PackageShelf;
        let text = r#"
format = 1
[engine]
id = "sample"
[models]
model_field = "MODEL_FILE"
[words.fields.MODEL_FILE]
en = "The file to open"
ru = "Файл модели"
"#;
        let packages = PackageShelf::of(&[("sample", text)]).unwrap().facts();
        let help = StatusDesk::field_help(r#"{"RUNNER":"Select an engine"}"#, packages.values());
        assert_eq!(Value::Object(help), json!({"RUNNER": "Select an engine", "MODEL_FILE": "The file to open"}));
        assert!(StatusDesk::field_help("{}", std::iter::empty())["_error"].as_str().unwrap().contains("No field help"));
        assert!(StatusDesk::field_help("null", std::iter::empty())["_error"].as_str().unwrap().contains("could not be read"));
    }

    #[test]
    fn the_state_names_the_release_version_the_health_names() {
        use crate::tests::{TestApp, TestFolder};
        // issue #64: the board's chip read the compiled base while /health read the release's SEMVER, so the pages told two versions.
        let folder = TestFolder::new("status-release-version");
        std::fs::write(folder.path.join("SEMVER"), "9.8.7\n").unwrap();
        let app = TestApp::over(&folder.path, &[]);
        assert_eq!(app.running_version(), "9.8.7");
        let desk = StatusDesk::of(&app);
        assert_eq!(
            desk.state()["appVersion"],
            json!("9.8.7"),
            "the state names the release SEMVER, the same /health names — not the compiled base"
        );
        assert_eq!(desk.controller_info().unwrap()["appVersion"], json!("9.8.7"), "the Controller card names the same release");
    }

    /// Issue #438: the words of a runner's table whose folders are whole in the library stand once, under `onDisk` by the runner's id.
    /// Until then whisper's and NLLB's stood again under a key of each table (`whisperOnDisk`, `translateOnDisk`).
    #[test]
    fn the_state_says_the_words_whole_on_the_disk_once() {
        use crate::tests::{TestApp, TestFolder};
        let folder = TestFolder::new("status-on-disk-once");
        let app = TestApp::over(&folder.path, &[]);
        let checkpoint = app.models_dir().join("nllb-200-3.3B/facebook/default");
        std::fs::create_dir_all(&checkpoint).unwrap();
        for name in ["config.json", "tokenizer_config.json", "tokenizer.json", "pytorch_model.bin"] {
            std::fs::write(checkpoint.join(name), b"fixture").unwrap();
        }
        let state = StatusDesk::of(&app).state();
        assert_eq!(state["onDisk"]["translate"], json!(["facebook/nllb-200-3.3B"]), "{}", state["onDisk"]);
        // The runners' tables list every word, and `artifacts` the folder with its word: no other key of the state lists it again.
        let again: Vec<&String> = state
            .as_object()
            .unwrap()
            .iter()
            .filter(|(key, value)| {
                !["onDisk", "runners", "artifacts"].contains(&key.as_str())
                    && value.to_string().contains("facebook/nllb-200-3.3B")
            })
            .map(|(key, _)| key)
            .collect();
        assert!(again.is_empty(), "{again:?} list the words on the disk again");
    }

    #[test]
    fn the_legacy_server_is_asked_on_the_port_its_config_names_and_on_no_other() {
        use crate::tests::{StandIn, TestApp, TestFolder};
        let folder = TestFolder::new("status-legacy-port");
        let app = TestApp::over(&folder.path, &[]);
        let desk = StatusDesk::of(&app);
        assert_eq!(
            desk.legacy_port_props(&BuildFields::new()),
            json!({"ok": false, "error": "the config names no PORT: the legacy server's port is unknown"}),
            "issue #126: a config with no port is answered so, not asked on 8080"
        );
        let server =
            StandIn::table(vec![("/props".to_string(), "200 OK".to_string(), String::new(), b"{\"n_ctx\": 4}".to_vec())]);
        let port = server.address().rsplit(':').next().unwrap().to_string();
        let config: Map<String, Value> = [("PORT".to_string(), json!(port))].into_iter().collect();
        assert_eq!(
            desk.legacy_port_props(&BuildFields::of_map(config.clone())),
            json!({"n_ctx": 4}),
            "negative: the port the config names is asked"
        );
        assert_eq!(server.targets(), ["/props"]);
    }
}
