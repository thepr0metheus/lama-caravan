//! Every setting the GUI can change, in one file, and back again. One difference, named: the accounts live in a JSON document here (`AuthStore`), so an export carries that document, and an import still takes the old database file.

use crate::app::App;
use files::{AtomicFile, CredentialVault, Look, Unread};
use net::{Base64Std, Randomness, Scrypt, SealedBytes};
use os::LocalTime;
use rules::{AppError, Coerce, PythonJson};
use serde_json::{Map, Value, json};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

mod import;

/// The copy an import takes of the settings it is about to replace.
struct CopyBeforeImport {
    directory: PathBuf,
}

impl CopyBeforeImport {
    const SUFFIX: &'static str = "-before-import.json";
    const ATTEMPTS: u32 = 1000;

    /// Writes the copy and says where it is. A second import in the same microsecond takes the next one.
    fn write(&self, text: &str, epoch: f64) -> Result<PathBuf, AppError> {
        let failed = |error: std::io::Error| AppError::with_status(format!("the settings copy did not write: {error}"), 500);
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&self.directory).map_err(failed)?;
        let second = epoch.trunc() as i64;
        let start = ((epoch - epoch.trunc()) * 1_000_000.0) as u32;
        let stamp = LocalTime::of(second).map_or_else(|| second.to_string(), |local| local.compact());
        for attempt in 0..Self::ATTEMPTS {
            let path = self.directory.join(format!("{stamp}-{:06}{}", start + attempt, Self::SUFFIX));
            let file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path);
            match file {
                Ok(mut file) => {
                    file.write_all(text.as_bytes()).map_err(failed)?;
                    return Ok(path);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(failed(error)),
            }
        }
        Err(AppError::with_status(format!("no free name for the settings copy in {}", self.directory.display()), 500))
    }
}

/// One settings file: what a bundle calls it, and where it is.
struct SettingsFile {
    name: &'static str,
    path: PathBuf,
}

/// The whole of it.
pub struct SettingsBundle<'app> {
    app: &'app App,
}

impl<'app> SettingsBundle<'app> {
    const FORMAT: i64 = 1;
    const KIND: &'static str = "lama-caravan-settings";
    const REDACTED: &'static str = "__redacted__";
    const LOCK_MARK: &'static str = "aes-256-gcm/scrypt";
    const SCRYPT_COST: usize = 1 << 15;
    const SCRYPT_SIZE: usize = 8;
    const SCRYPT_PARALLEL: usize = 1;
    const KEY_BYTES: usize = 32;
    const SALT_BYTES: usize = 16;
    const NONCE_BYTES: usize = 12;
    const SECRETS: &'static str = "provider-secrets";
    const ACCOUNTS: &'static str = "auth-db";
    const RETIRED: [(&'static str, &'static str); 2] = [
        (
            "server-cells",
            "the controller runs no cells of its own since step 6.9 — its old launch files are not restored; the cells come back with admin-state",
        ),
        (
            "client-labels",
            "the controller no longer watches its own server's clients since step 6.9 — their labels are not restored; nothing reads them",
        ),
    ];
    const CONFIG: &'static str = "controller-config";
    const ADMIN: &'static str = "admin-state";
    const PROXIES: &'static str = "agent-proxies";
    const POOLS: &'static str = "cloud-providers";
    /// The files nothing is written over while they do not read (issue #769), by the names a bundle calls them.
    const GUARDED: [&'static str; 4] = [Self::ADMIN, Self::PROXIES, Self::POOLS, Self::SECRETS];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Whether this host can lock the credentials at all: the lock is compiled in.
    pub fn passphrase_available() -> bool {
        true
    }

    fn files(&self) -> [SettingsFile; 5] {
        let paths = &self.app.paths;
        [
            SettingsFile { name: Self::CONFIG, path: paths.start_script.clone() },
            SettingsFile { name: Self::ADMIN, path: paths.admin_state_file.clone() },
            SettingsFile { name: Self::PROXIES, path: paths.agent_proxy_config_file.clone() },
            SettingsFile { name: Self::POOLS, path: paths.cloud_providers_file.clone() },
            SettingsFile { name: "model-catalog", path: paths.model_catalog_file.clone() },
        ]
    }

    fn excluded() -> Value {
        json!({
            "token-history.json": "measurements of what was served, not a setting",
            "token-counters.json": "sums of what was served, kept past every log — not a setting",
            "monitor-history.json": "sampled load, not a setting",
            "incident-log.jsonl": "what happened here, not a setting",
            "agent-proxy-state.json": "live proxy bindings — rebuilt from the routes",
            "logs/": "logs",
        })
    }

    /// `(what may travel, the names of what did not)`.
    fn redacted(name: &str, data: Value) -> (Value, Vec<String>) {
        let Value::Object(mut out) = data else {
            return (data, Vec::new());
        };
        let mut hit = Vec::new();
        if name == Self::ADMIN {
            out.shift_remove("monitor");
            if Coerce::truthy(out.get("hfToken")) {
                out.insert("hfToken".to_string(), json!(Self::REDACTED));
                hit.push("admin-state.hfToken".to_string());
            }
        } else if name == Self::PROXIES {
            for route in out.get_mut("routes").and_then(Value::as_array_mut).into_iter().flatten() {
                if route.is_object() && Coerce::truthy(route.get("apiKey")) {
                    let id = route.get("id").map_or_else(|| "?".to_string(), |id| Coerce::str_of(Some(id)));
                    Coerce::put(route, "apiKey", json!(Self::REDACTED));
                    hit.push(format!("agent-proxies.routes[{id}].apiKey"));
                }
            }
        }
        (Value::Object(out), hit)
    }

    /// The file of the settings a bundle calls `name`, while it is there and does not read.
    fn unread(&self, name: &str) -> Option<Unread> {
        match name {
            Self::ADMIN => self.app.admin.store().unread(),
            Self::PROXIES => self.app.proxies.look().unread,
            Self::POOLS => self.app.cloud_file.look().unread,
            Self::SECRETS => self.app.secrets_file.look().unread,
            _ => None,
        }
    }

    /// What a file of the settings holds now or, while it does not read, what it said last: a client's key a bundle was made without is carried forward
    /// from it. The admin file that did not read has said nothing, and that is no failure of the import that replaces it.
    fn current(&self, file: &SettingsFile) -> Result<Option<Value>, AppError> {
        let held = |look: Look| look.document.map(|document| (*document).clone());
        match file.name {
            Self::PROXIES => Ok(held(self.app.proxies.look())),
            Self::POOLS => Ok(held(self.app.cloud_file.look())),
            name if self.unread(name).is_some() => Ok(None),
            _ => Self::read_json(&file.path),
        }
    }

    fn read_json(path: &Path) -> Result<Option<Value>, AppError> {
        let raw = match std::fs::read(path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(Self::unreadable(path, &error.to_string())),
        };
        serde_json::from_slice(&raw).map(Some).map_err(|error| Self::unreadable(path, &error.to_string()))
    }

    fn unreadable(path: &Path, words: &str) -> AppError {
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        AppError::new(format!("{name} is not readable as JSON: {words}"))
    }

    fn read_text(path: &Path) -> Option<String> {
        std::fs::read(path).ok().map(|raw| String::from_utf8_lossy(&raw).into_owned())
    }

    fn credentials(&self, include: bool, files: &mut Map<String, Value>) -> Result<Vec<String>, AppError> {
        if !include {
            files.insert(Self::SECRETS.to_string(), json!({"kind": "json", "content": null, "omitted": "secrets not requested"}));
            files
                .insert(Self::ACCOUNTS.to_string(), json!({"kind": "json", "content": null, "omitted": "secrets not requested"}));
            return Ok(Vec::new());
        }
        let mut carried = Vec::new();
        let secrets = match self.app.secrets_file.look() {
            Look { unread: Some(unread), .. } => Self::omitted(&unread),
            Look { document: Some(content), .. } => {
                carried.push(Self::SECRETS.to_string());
                json!({"kind": "json", "content": *content})
            }
            _ => json!({"kind": "json", "content": null, "omitted": "not present on this host"}),
        };
        files.insert(Self::SECRETS.to_string(), secrets);
        files.insert(Self::ACCOUNTS.to_string(), json!({"kind": "json", "content": self.app.auth.document()?}));
        carried.push(Self::ACCOUNTS.to_string());
        Ok(carried)
    }

    /// The current settings as one object. Settings that did not read are not exported: a file with no assembly, no client or no pool in it would be
    /// loaded one day as all there was.
    pub fn export(&self, include_secrets: bool) -> Result<Value, AppError> {
        let mut asked = Self::GUARDED.iter().filter(|name| include_secrets || **name != Self::SECRETS);
        match asked.find_map(|name| self.unread(name)) {
            Some(unread) => Err(unread.refusal()),
            None => self.bundle(include_secrets),
        }
    }

    /// The part of a bundle a file that does not read leaves out, and why.
    fn omitted(unread: &Unread) -> Value {
        json!({"kind": "json", "content": null, "omitted": unread.refusal().message})
    }

    /// The settings as one object, with the absence of a document named while its file does not read: an import keeps this before it writes. The admin
    /// document goes to its file first: a change of the last seconds waits there for its writer's pass (`AdminStore::WRITE_EVERY`), and this
    /// reads the file.
    fn bundle(&self, include_secrets: bool) -> Result<Value, AppError> {
        self.app.admin.save().map_err(|error| AppError::with_status(format!("the admin state did not save: {error}"), 500))?;
        let mut files = Map::new();
        let mut redacted = Vec::new();
        for file in self.files() {
            if file.name == Self::CONFIG {
                files.insert(file.name.to_string(), json!({"kind": "text", "content": Self::read_text(&file.path)}));
                continue;
            }
            if let Some(unread) = self.unread(file.name) {
                files.insert(file.name.to_string(), Self::omitted(&unread));
                continue;
            }
            let mut data = self.current(&file)?;
            if !include_secrets && (file.name == Self::ADMIN || file.name == Self::PROXIES) {
                data = data.map(|data| {
                    let (out, hits) = Self::redacted(file.name, data);
                    redacted.extend(hits);
                    out
                });
            }
            files.insert(file.name.to_string(), json!({"kind": "json", "content": data}));
        }
        let mut carried = self.credentials(include_secrets, &mut files)?;
        carried.sort();
        Ok(json!({
            "format": Self::FORMAT,
            "kind": Self::KIND,
            "exportedAt": self.app.now_whole(),
            "includesSecrets": include_secrets,
            "containsCredentials": carried,
            "redacted": redacted,
            "excluded": Self::excluded(),
            "files": files,
        }))
    }

    fn lock_key(passphrase: &str, salt: &[u8]) -> Vec<u8> {
        Scrypt::derive(passphrase.as_bytes(), salt, Self::SCRYPT_COST, Self::SCRYPT_SIZE, Self::SCRYPT_PARALLEL, Self::KEY_BYTES)
    }

    /// Locks ONLY the accounts and the cloud keys.
    pub fn encrypt_credentials(mut bundle: Value, passphrase: &str) -> Result<Value, AppError> {
        if passphrase.is_empty() {
            return Ok(bundle);
        }
        let no_random = || AppError::with_status("the system gives no random bytes", 500);
        for name in [Self::SECRETS, Self::ACCOUNTS] {
            let Some(entry) = bundle.get_mut("files").and_then(|files| files.get_mut(name)) else {
                continue;
            };
            let Some(content) = entry.get("content").filter(|content| !content.is_null()) else {
                continue;
            };
            let salt = Randomness::bytes(Self::SALT_BYTES).ok_or_else(no_random)?;
            let nonce = Randomness::bytes(Self::NONCE_BYTES).ok_or_else(no_random)?;
            let raw = PythonJson::spaced(content);
            let sealed = SealedBytes::seal(&Self::lock_key(passphrase, &salt), &nonce, raw.as_bytes())
                .ok_or_else(|| AppError::with_status("the credentials did not lock", 500))?;
            let locked = json!({
                "enc": Self::LOCK_MARK,
                "salt": Base64Std::encode(&salt),
                "nonce": Base64Std::encode(&nonce),
                "data": Base64Std::encode(&sealed),
            });
            Coerce::put(entry, "content", locked);
            Coerce::put(entry, "encrypted", json!(true));
        }
        Coerce::put(&mut bundle, "credentialsEncrypted", json!(true));
        Ok(bundle)
    }

    fn locked(content: Option<&Value>) -> bool {
        content.and_then(|content| content.get("enc")).is_some_and(|mark| Coerce::truthy(Some(mark)))
    }

    /// The content; `None` when it stays locked.
    fn opened(entry: &Value, passphrase: &str) -> Result<Option<Value>, AppError> {
        let content = entry.get("content");
        let Some(locked) = content.filter(|content| Coerce::text(content.get("enc")) == Self::LOCK_MARK) else {
            return Ok(content.cloned());
        };
        if passphrase.is_empty() {
            return Ok(None);
        }
        let wrong = || AppError::new("wrong passphrase for the credentials in this settings file");
        let part = |name: &str| Base64Std::decode(&Coerce::text(locked.get(name))).ok_or_else(wrong);
        let key = Self::lock_key(passphrase, &part("salt")?);
        let raw = SealedBytes::open(&key, &part("nonce")?, &part("data")?).ok_or_else(wrong)?;
        serde_json::from_slice(&raw).map(Some).map_err(|_| wrong())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::runner_presets::RunnerPresets;
    use crate::fleet::on_demand::OnDemandGroups;
    use crate::tests::{TestApp, TestFolder};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn presets_and_warnings_survive_export_and_import() {
        let folder = TestFolder::new("settings-runner-presets");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.change(|doc| {
            RunnerPresets::put(doc, &app.runners, "llama-server", "a", &json!({"CACHE_PROMPT": false})).unwrap();
            RunnerPresets::mark(doc, &app.runners, "model", "vllm", true).unwrap();
        });
        app.admin.save().unwrap();
        let bundle = SettingsBundle::of(&app).export(false).unwrap();
        assert_eq!(bundle["files"]["admin-state"]["content"]["runnerPresets"]["llama-server"]["a"]["CACHE_PROMPT"], false);
        assert_eq!(bundle["files"]["admin-state"]["content"]["modelRunnerWarnings"]["model"]["vllm"], true);
        app.admin.change(|doc| {
            RunnerPresets::remove(doc, "llama-server", "a").unwrap();
            RunnerPresets::mark(doc, &app.runners, "model", "vllm", false).unwrap();
        });
        app.admin.save().unwrap();
        SettingsBundle::of(&app).apply(&bundle, "").unwrap();
        let restored = app.admin.read(|doc| RunnerPresets::list(doc, &app.runners));
        assert_eq!(restored["presets"]["llama-server"]["a"]["CACHE_PROMPT"], false);
        assert_eq!(restored["warnings"]["model"]["vllm"], true);
    }

    #[test]
    fn an_import_leaves_the_machines_figures_in_memory_and_an_imported_record_waits_for_its_report() {
        let folder = TestFolder::new("settings-import-figures");
        let app = TestApp::over(&folder.path, &[]);
        let report = json!({"host": {"id": "box", "name": "Box"}, "cpu": {"loadPct": 42.0, "ncpu": 8}});
        crate::fleet::reports::FleetReads::of(&app).record(&report, false).unwrap();
        let host = || app.admin.read(|doc| Value::Object(doc.clone())["topology"]["hosts"]["box"].clone());
        let mut without = SettingsBundle::of(&app).export(false).unwrap();
        without["files"].as_object_mut().unwrap().shift_remove("admin-state");
        SettingsBundle::of(&app).apply(&without, "").unwrap();
        assert_eq!(
            (host()["cpu"]["loadPct"].clone(), host().get("lastSeen").is_some()),
            (json!(42.0), true),
            "an import that does not carry the admin state leaves the machine as its report said it — negative: the file, which keeps no figure, is not read over it"
        );
        let with = SettingsBundle::of(&app).export(false).unwrap();
        SettingsBundle::of(&app).apply(&with, "").unwrap();
        assert_eq!(
            (host()["name"].clone(), host().get("lastSeen"), host()["cpu"].clone()),
            (json!("Box"), None, json!({"ncpu": 8})),
            "one that carries it replaces the record: what the machine is, and no figure until its next report"
        );
    }

    /// An assembly waits for its machine's answer now (issue #763): a file brings no wait of its own day, and takes none of today's.
    #[test]
    fn an_import_brings_no_wait_of_its_day_and_leaves_those_of_now() {
        let folder = TestFolder::new("settings-import-waits");
        let app = TestApp::over(&folder.path, &[]);
        let puts = |rows: Option<Value>| {
            app.admin.saving(|doc| match rows {
                Some(rows) => doc["topology"][OnDemandGroups::JOINS] = rows,
                None => drop(doc["topology"].as_object_mut().unwrap().shift_remove(OnDemandGroups::JOINS)),
            });
        };
        puts(Some(json!({"c22001": {"groupId": "g-old", "switchOn": true}})));
        let bundle = SettingsBundle::of(&app).export(false).unwrap();
        for now in [None, Some(json!({"c22002": {"groupId": "g-new", "switchOn": false}}))] {
            puts(now.clone());
            SettingsBundle::of(&app).apply(&bundle, "").unwrap();
            assert_eq!(app.admin.read(|doc| doc["topology"].get(OnDemandGroups::JOINS).cloned()), now);
        }
    }

    #[test]
    fn an_import_of_the_pools_waits_for_a_change_of_them_and_is_not_undone_by_it() {
        let folder = TestFolder::new("settings-import-pools");
        let app = TestApp::over(&folder.path, &[]);
        let cloud = crate::cloud::data::CloudData::of(&app);
        let named = |name: &str| json!([{"id": "p", "name": name, "steps": []}]);
        let put = |name: &str| {
            cloud
                .change(|data| {
                    Coerce::put(data, "pools", named(name));
                    Ok(())
                })
                .unwrap();
        };
        put("Imported");
        let bundle = SettingsBundle::of(&app).export(false).unwrap();
        put("Before");
        std::thread::scope(|scope| {
            cloud
                .change(|data| {
                    let held = std::fs::read(&app.paths.cloud_providers_file).unwrap();
                    scope.spawn(|| SettingsBundle::of(&app).apply(&bundle, "").unwrap());
                    // An import that does not wait writes the file now, and this change writes its own copy over it.
                    let start = std::time::Instant::now();
                    while start.elapsed().as_millis() < 500 && std::fs::read(&app.paths.cloud_providers_file).unwrap() == held {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                    Coerce::put(data, "pools", named("Edited meanwhile"));
                    Ok(())
                })
                .unwrap();
        });
        assert_eq!(cloud.load()["pools"], named("Imported"), "the import came last, and what it brought stands");
    }

    #[test]
    fn settings_with_the_schedules_of_a_release_of_before_go_in_and_out_and_nobody_reads_them() {
        let folder = TestFolder::new("settings-file-of-before");
        let app = TestApp::over(&folder.path, &[]);
        // What a release before #766 kept: the hours of a model beside the pools, the hours of an assembly in its record.
        let models = json!({"acc:key/two": {"enabled": true, "windows": [{"days": [], "from": "09:00", "to": "18:00"}]}});
        let slot = json!({"hostId": "alpha", "config": {"CTX_SIZE": "8192"}, "schedState": "off", "schedFetch": "2026-12-25 22:00",
            "schedule": {"enabled": true, "start": "22:00", "stop": "08:00", "days": []}});
        let pools =
            json!([{"id": "p", "name": "P", "steps": [{"id": "r", "accountId": "key", "model": "two", "enabled": true}]}]);
        let account =
            json!({"id": "key", "type": "openai", "name": "Key", "baseUrl": "https://key.test/v1", "authMode": "apiKey"});
        let mut bundle = SettingsBundle::of(&app).export(false).unwrap();
        bundle["files"]["cloud-providers"]["content"] =
            json!({"accounts": [account], "pools": pools, "migrations": [], "schedules": models});
        bundle["files"]["admin-state"]["content"]["topology"]["serverSlots"] = json!({"c1": slot});
        let desk = SettingsBundle::of(&app);
        let told = desk.preview_import(&bundle).unwrap();
        let says =
            |name: &str| told["changes"].as_array().unwrap().iter().find(|row| row["name"] == name).unwrap()["action"].clone();
        assert_eq!((says("cloud-providers"), says("admin-state")), (json!("replace"), json!("replace")));
        assert_eq!(desk.apply(&bundle, "").unwrap()["written"], json!(["admin-state", "cloud-providers"]));
        let read = crate::cloud::data::CloudData::of(&app).load();
        assert_eq!((&read["pools"], read.get("schedules")), (&pools, None), "the pools are read, the hours beside them are not");
        let kept = app.admin.change(|doc| crate::store::topology::Topology::of(doc).slot("c1"));
        assert_eq!(
            kept, slot,
            "the assembly's record stands as it was brought: nobody reads its hours, and nobody takes them out"
        );
        let again = desk.export(false).unwrap();
        for name in ["cloud-providers", "admin-state"] {
            assert_eq!(again["files"][name], bundle["files"][name], "{name}: and it goes out again as it came");
        }
    }

    #[test]
    fn the_copy_before_an_import_is_nobody_else_s() {
        let folder = std::env::temp_dir().join(format!("settings-copy-{}", std::process::id()));
        let copy = CopyBeforeImport { directory: folder.join("settings-backups") };
        let path = copy.write("{}", 1_700_000_000.5).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&copy.directory), 0o700);
        assert_eq!(mode(&path), 0o600);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
