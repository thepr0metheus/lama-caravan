//! A settings file taken back: what it would change, and the change.

use super::*;
use crate::fleet::engine_moves::EngineMoves;
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::server_cells::RunEngine;
use crate::proxies::routing_retired::RoutingRetired;
use crate::store::auth::AuthStore;
use net::Base64Std;
use plumbing::Log;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The cloud keys and the accounts of a settings file, opened. They are written last, and what is wrong with them is known before the first write.
#[derive(Default)]
struct Credentials {
    keys: Option<Map<String, Value>>,
    accounts: Option<Map<String, Value>>,
    /// Those that stay as they are: locked with no passphrase given, or no document.
    left: Vec<String>,
}

impl Credentials {
    /// Those `files` carry. A passphrase that does not open them, and accounts that are no database, are a refusal.
    fn opened(files: &Map<String, Value>, passphrase: &str) -> Result<Self, AppError> {
        let mut found = Self::default();
        for name in [SettingsBundle::SECRETS, SettingsBundle::ACCOUNTS] {
            let Some(entry) = SettingsBundle::entry_of(files, name) else {
                continue;
            };
            let is_accounts = name == SettingsBundle::ACCOUNTS;
            let document = match SettingsBundle::opened(entry, passphrase)? {
                Some(content) if is_accounts && Coerce::text(entry.get("kind")) == "base64" => Some(Self::of_database(&content)?),
                Some(Value::Object(document)) => Some(document),
                _ => None,
            };
            match document {
                Some(document) if is_accounts => found.accounts = Some(document),
                Some(document) => found.keys = Some(document),
                None => found.left.push(name.to_string()),
            }
        }
        Ok(found)
    }

    /// The accounts of an older export: its database file as base64.
    fn of_database(content: &Value) -> Result<Map<String, Value>, AppError> {
        let raw = content
            .as_str()
            .and_then(Base64Std::decode)
            .ok_or_else(|| SettingsBundle::broken("the accounts database in this settings file is not base64"))?;
        AuthStore::of_database(raw).map_err(|refused| SettingsBundle::broken(refused.message))
    }

    /// Put in the place of those of `app`; the names of those written.
    fn write(self, app: &App, stamp: &str) -> Result<Vec<String>, AppError> {
        let mut written = Vec::new();
        if let Some(keys) = self.keys {
            app.vault.replace(keys, stamp).map_err(SettingsBundle::not_written)?;
            written.push(SettingsBundle::SECRETS.to_string());
        }
        if let Some(accounts) = self.accounts {
            app.auth.replace_document(accounts)?;
            written.push(SettingsBundle::ACCOUNTS.to_string());
        }
        Ok(written)
    }
}

impl<'app> SettingsBundle<'app> {
    /// `(what the file takes, the secrets that stay empty)`: a redacted secret is carried forward from what is on disk, and one that is not there either
    /// is named as the export names it (`redacted`).
    fn merge_secrets(name: &str, mut incoming: Value, current: &Value) -> (Value, Vec<String>) {
        let mut emptied = Vec::new();
        let mut kept = |held: Option<&Value>, named: String| {
            let held = held.filter(|held| Coerce::truthy(Some(*held)));
            if held.is_none() {
                emptied.push(named);
            }
            held.cloned().unwrap_or_else(|| json!(""))
        };
        if name == Self::ADMIN {
            if incoming.get("hfToken").and_then(Value::as_str) == Some(Self::REDACTED) {
                Coerce::put(&mut incoming, "hfToken", kept(current.get("hfToken"), "admin-state.hfToken".to_string()));
            }
            if incoming.get("monitor").is_none()
                && let Some(kept) = current.get("monitor")
            {
                Coerce::put(&mut incoming, "monitor", kept.clone());
            }
            // What waits for its machine's answer waits now, an assembly on its way into a group (issue #763) and a start sent (#787): a file brings no wait
            // of its own day, and takes none of today's.
            if let Some(topology) = incoming.get_mut("topology").and_then(Value::as_object_mut) {
                for section in [OnDemandGroups::JOINS, RunEngine::SENT] {
                    topology.shift_remove(section);
                    let waits = current.get("topology").and_then(|topology| topology.get(section));
                    topology.extend(waits.map(|waits| (section.to_string(), waits.clone())));
                }
            }
            if let (Some(brought), Some(now)) = (incoming.as_object_mut(), current.as_object()) {
                EngineMoves::work_stays(brought, now);
                RunEngine::stay(brought, now, &EngineMoves::restarts_of(now));
            }
        }
        if name == Self::PROXIES {
            RoutingRetired::retire(&mut incoming);
            let held = current.get("routes").and_then(Value::as_array);
            for route in incoming.get_mut("routes").and_then(Value::as_array_mut).into_iter().flatten() {
                if route.get("apiKey").and_then(Value::as_str) != Some(Self::REDACTED) {
                    continue;
                }
                let id = Coerce::stripped(route.get("id"));
                let mut rows = held.into_iter().flatten().filter(|row| row.is_object() && !id.is_empty());
                let row = rows.find(|row| Coerce::stripped(row.get("id")) == id);
                let key = kept(row.and_then(|row| row.get("apiKey")), format!("agent-proxies.routes[{id}].apiKey"));
                Coerce::put(route, "apiKey", key);
            }
        }
        (incoming, emptied)
    }

    /// The refusal of a settings file one part of which nobody can take. `words` name the part for who asks the API; a person hears that the file is damaged
    /// and that nothing was loaded (#787).
    fn broken(words: impl Into<String>) -> AppError {
        AppError::new(words).said("settingsBrokenFile", [] as [(&str, &str); 0])
    }

    /// The sections of a settings file, each of them something its file can take: the look and the load ask it before anything else.
    fn validate<'bundle>(&self, bundle: &'bundle Value) -> Result<&'bundle Map<String, Value>, AppError> {
        let foreign = |words: &str| Err(AppError::new(words).said("settingsForeignFile", [] as [(&str, &str); 0]));
        if !bundle.is_object() {
            return foreign("not a settings file");
        }
        if Coerce::text(bundle.get("kind")) != Self::KIND {
            return foreign("this file is not a Lama Caravan settings export");
        }
        if bundle.get("format").and_then(Value::as_i64) != Some(Self::FORMAT) {
            let format = bundle.get("format").filter(|said| !said.is_null());
            let said = rules::PyRepr::of_value(format.unwrap_or(&Value::Null));
            let words = format!("settings format {said} — this controller reads format {}", Self::FORMAT);
            // A person reads a dash for a format the file does not say: «None» is a word of the program.
            let shown = if format.is_some() { said } else { "—".to_string() };
            return Err(
                AppError::new(words).said("settingsOtherFormat", [("format", shown), ("reads", Self::FORMAT.to_string())])
            );
        }
        let files =
            bundle.get("files").and_then(Value::as_object).ok_or_else(|| Self::broken("settings file has no files section"))?;
        for file in self.files() {
            let Some(content) = Self::entry_of(files, file.name).and_then(|entry| entry.get("content")) else {
                continue;
            };
            let (fits, what) =
                if file.name == Self::CONFIG { (content.is_string(), "a text") } else { (content.is_object(), "a JSON object") };
            if !fits {
                return Err(Self::broken(format!("{} in this settings file is not {what}", file.name)));
            }
            if file.name == Self::ADMIN {
                content.as_object().map_or(Ok(()), EngineMoves::reads)?;
            }
        }
        Ok(files)
    }

    fn entry_of<'bundle>(files: &'bundle Map<String, Value>, name: &str) -> Option<&'bundle Value> {
        files.get(name).filter(|entry| entry.get("content").is_some_and(|content| !content.is_null()))
    }

    /// What applying this bundle would change, before anything is written.
    pub fn preview_import(&self, bundle: &Value) -> Result<Value, AppError> {
        let files = self.validate(bundle)?;
        let (mut rows, mut emptied) = (Vec::new(), Vec::new());
        for file in self.files() {
            let Some(entry) = Self::entry_of(files, file.name) else {
                rows.push(json!({"name": file.name, "action": "skip", "note": "not in the file"}));
                continue;
            };
            let same = if file.name == Self::CONFIG {
                Self::read_text(&file.path).map(Value::String).as_ref() == entry.get("content")
            } else {
                let current = self.current(&file)?;
                let content = entry.get("content").cloned().unwrap_or(Value::Null);
                let (incoming, left) = Self::merge_secrets(file.name, content, current.as_ref().unwrap_or(&json!({})));
                emptied.extend(left);
                // What a file that does not read said last is not what it holds.
                current.as_ref() == Some(&incoming) && self.unread(file.name).is_none()
            };
            rows.push(json!({"name": file.name, "action": if same { "same" } else { "replace" }}));
        }
        for name in [Self::SECRETS, Self::ACCOUNTS] {
            let Some(entry) = Self::entry_of(files, name) else {
                let omitted = files.get(name).map_or_else(String::new, |entry| Coerce::text(entry.get("omitted")));
                let note = if omitted.is_empty() { "not in the file".to_string() } else { omitted };
                rows.push(json!({"name": name, "action": "skip", "note": note}));
                continue;
            };
            let locked = Self::locked(entry.get("content"));
            let plain_note = if name == Self::ACCOUNTS { "credentials" } else { "cloud keys" };
            rows.push(json!({
                "name": name,
                "action": if locked { "locked" } else { "replace" },
                "note": if locked { "needs the passphrase" } else { plain_note },
            }));
        }
        for (name, why) in Self::RETIRED {
            if Coerce::truthy(files.get(name).and_then(|entry| entry.get("content"))) {
                rows.push(json!({"name": name, "action": "skip", "note": why}));
            }
        }
        let answer = json!({"changes": rows, "includesSecrets": Coerce::truthy(bundle.get("includesSecrets")), "exportedAt": bundle.get("exportedAt")});
        // The keys of a file under a passphrase are opened by the load; whether they are is not known yet.
        Ok(self.with_what_stays(answer, |name| Self::entry_of(files, name).is_some(), &emptied))
    }

    /// `answer` with what a load leaves undone: the secrets that stay empty, and the files that stay unread because the load `brings` nothing in their
    /// place. A caller that hears "loaded" alone takes the refusals for ended.
    fn with_what_stays(&self, mut answer: Value, brings: impl Fn(&str) -> bool, emptied: &[String]) -> Value {
        if !emptied.is_empty() {
            Coerce::put(&mut answer, "emptied", json!(emptied));
        }
        let left = Self::GUARDED.iter().filter(|name| !brings(name));
        let still: Vec<Value> = left
            .filter_map(|name| {
                let mut said = self.unread(name)?.refusal().answer();
                Coerce::put(&mut said, "part", json!(name));
                Some(said)
            })
            .collect();
        if !still.is_empty() {
            Coerce::put(&mut answer, "stillUnread", Value::Array(still));
        }
        answer
    }

    fn not_written(error: std::io::Error) -> AppError {
        AppError::with_status(error.to_string(), 500)
    }

    /// Every file that does not read and that a load `brings` another in place of, kept beside itself: before the first write, so that one that cannot be
    /// kept refuses the load with everything as it was.
    fn keep_unread(&self, brings: impl Fn(&str) -> bool, stamp: &str) -> Result<(), AppError> {
        for name in Self::GUARDED.into_iter().filter(|name| brings(name)) {
            let kept = match name {
                Self::ADMIN => self.app.admin.store().unread_kept(stamp).map_err(Self::not_written)?,
                Self::PROXIES => self.app.proxies.file().unread_kept(stamp)?,
                Self::POOLS => self.app.cloud_file.file().unread_kept(stamp)?,
                _ => self.app.vault.unread_kept(stamp).map_err(Self::not_written)?,
            };
            if let Some(kept) = kept {
                let beside = kept.display();
                Log::line(&format!(
                    "settings: the file that did not read is kept as {beside} before a settings file is loaded over it"
                ));
            }
        }
        Ok(())
    }

    fn write_file(path: &Path, body: &[u8]) -> Result<(), AppError> {
        let failed = |error: std::io::Error| AppError::with_status(format!("{}: {error}", path.display()), 500);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        AtomicFile::write(path, body).map_err(failed)
    }

    /// Writes the bundle's settings over the current ones. What can refuse it by its content refuses it before the first write: half a file loaded is
    /// neither the settings of before nor those of the file.
    pub fn apply(&self, bundle: &Value, passphrase: &str) -> Result<Value, AppError> {
        let files = self.validate(bundle)?;
        let credentials = Credentials::opened(files, passphrase)?;
        let copy = CopyBeforeImport { directory: self.app.paths.settings_backup_dir.clone() };
        let before = copy.write(&PythonJson::indented(&self.bundle(true)?), self.app.now())?;
        let stamp = self.app.stamp();
        let brings_keys = credentials.keys.is_some();
        let brings = |name: &str| if name == Self::SECRETS { brings_keys } else { Self::entry_of(files, name).is_some() };
        self.keep_unread(brings, &stamp)?;
        let (mut written, mut emptied) = (Vec::new(), Vec::new());
        for file in self.files() {
            if let Some(entry) = Self::entry_of(files, file.name) {
                emptied.extend(self.write_section(&file, entry, &stamp)?);
                written.push(file.name.to_string());
            }
        }
        let carried = |name: &str| Coerce::truthy(files.get(name).and_then(|entry| entry.get("content")));
        let mut skipped: Vec<String> =
            Self::RETIRED.iter().filter(|(name, _)| carried(name)).map(|(name, _)| (*name).to_string()).collect();
        // No reading of the admin file again after it: an import of its state replaced the document with the file already
        // (`AdminStore::import`), and one without leaves the document as it was. A second reading took every machine's figures away,
        // which the file does not keep (issue #105): the board said each one waited for a report.
        skipped.extend(credentials.left.iter().cloned());
        written.extend(credentials.write(self.app, &stamp)?);
        // The file may have brought another token of the hub.
        self.app.hub_memory.clear();
        self.app.bench_page.cards.forget();
        let answer = json!({"written": written, "skipped": skipped, "backup": before.to_string_lossy()});
        Ok(self.with_what_stays(answer, brings, &emptied))
    }

    /// One section put into its file, in the turn of the file's writers; the secrets that stay empty in it.
    fn write_section(&self, file: &SettingsFile, entry: &Value, stamp: &str) -> Result<Vec<String>, AppError> {
        let content = entry.get("content").cloned().unwrap_or(Value::Null);
        let mut emptied = Vec::new();
        let mut merged = |current: &Value| {
            let (data, left) = Self::merge_secrets(file.name, content.clone(), current);
            emptied = left;
            PythonJson::indented(&data)
        };
        match file.name {
            Self::CONFIG => Self::write_file(&file.path, Coerce::str_of(entry.get("content")).as_bytes())?,
            Self::PROXIES | Self::POOLS => {
                // In the file's writers' turn (issues #107, #762): a change read before the import and written after it would undo it.
                let guarded = if file.name == Self::POOLS { self.app.cloud_file.file() } else { self.app.proxies.file() };
                guarded.replace(stamp, |held| Ok(merged(held.unwrap_or(&json!({})))))?;
            }
            Self::ADMIN => {
                // In the admin writers' turn, from the look at what stands: a pass of its writer between the file's write and its reading would undo the import,
                // and a restart's step written after that look would be forgotten by it (#772).
                let failed = |error: std::io::Error| AppError::with_status(format!("{}: {error}", file.path.display()), 500);
                self.app.admin.import(stamp, |now| merged(&Value::Object(now.clone()))).map_err(failed)?;
            }
            _ => Self::write_file(&file.path, merged(&self.current(file)?.unwrap_or_else(|| json!({}))).as_bytes())?,
        }
        Ok(emptied)
    }
}
