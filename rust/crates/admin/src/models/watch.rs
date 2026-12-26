//! The model watcher: which files on the disk have diverged from Hugging Face. Three tiers, and each one turns on the one before it: check, download, keep the previous build. The day's pass starts at the first opening of the board.

use super::hf::{CopyTraits, HubBrowser, Namesakes};
use super::staging::ModelStaging;
use super::verify::CopyProofs;
use crate::app::App;
use crate::common::freshness::ModelFreshness;
use crate::store::base::Document;
use os::LocalTime;
use plumbing::Log;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::sync::{Mutex, PoisonError};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// A report worked out against the disk a moment ago, and whether a pass is under way.
#[derive(Default)]
pub struct WatchMemory {
    live: Mutex<Option<(f64, Value, Value)>>,
    running: Mutex<bool>,
}

/// The watcher.
pub struct ModelWatch<'app> {
    app: &'app App,
}

impl<'app> ModelWatch<'app> {
    const SECTION: &'static str = "modelWatch";
    /// How a report is made: a row for each copy, by its path, held against its own file of the repository (`Namesakes::origin`). One that says another word is of a
    /// release before, and is not believed: it held a whole copy against another file of its name, and by it that file would be fetched over the copy (issue #772).
    pub(crate) const REPORT_KEYS: &'static str = "path, own file";
    const LIVE_TTL: f64 = 1.0;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The watcher's section of the document.
    fn section(doc: &Document) -> Map<String, Value> {
        // absent-ok: a document that has no watcher's section has said nothing yet: every tier is off.
        doc.get(Self::SECTION).and_then(Value::as_object).cloned().unwrap_or_default()
    }

    fn saved(&self) -> Map<String, Value> {
        self.app.admin.read(Self::section)
    }

    /// Changes the section in one write of the document: what another write says meanwhile is not lost.
    fn keep<R>(&self, edit: impl FnOnce(&mut Map<String, Value>) -> R) -> R {
        self.app.admin.saving(|doc| {
            let mut saved = Self::section(doc);
            let said = edit(&mut saved);
            doc.insert(Self::SECTION.to_string(), Value::Object(saved));
            said
        })
    }

    /// The watcher's settings and what its last pass said.
    pub fn settings(&self) -> Value {
        let saved = self.saved();
        let or_empty = |key: &str| saved.get(key).filter(|said| Coerce::truthy(Some(*said))).cloned();
        json!({
            "check": Coerce::truthy(saved.get("check")),
            "download": Coerce::truthy(saved.get("download")),
            "lastCheckDay": Coerce::text(saved.get("lastCheckDay")),
            "keepPrev": Coerce::truthy(saved.get("keepPrev")),
            // absent-ok: `int(saved.get(...) or 0)`: 0 says no pass yet.
            "lastCheckAt": Coerce::whole(saved.get("lastCheckAt")),
            "lastError": or_empty("lastError").unwrap_or_else(|| json!("")),
            "lastFetched": or_empty("lastFetched").unwrap_or_else(|| json!([])),
        })
    }

    /// Saves the three tiers.
    pub fn set_settings(&self, body: &Value) -> Value {
        self.keep(|saved| {
            saved.insert("check".to_string(), json!(Coerce::truthy(body.get("check"))));
            saved.insert("download".to_string(), json!(Coerce::truthy(body.get("download"))));
            saved.insert("keepPrev".to_string(), json!(Coerce::truthy(body.get("keepPrev"))));
            saved.shift_remove("at");
            saved.shift_remove("replace");
            if Coerce::truthy(body.get("download")) {
                saved.insert("check".to_string(), json!(true));
            }
        });
        self.settings()
    }

    /// The report: each row's state worked out against the file that is on the disk RIGHT NOW. Kept for a second: a page reads it many times over.
    pub fn report(&self) -> Value {
        let saved = self.app.admin.read(|doc| doc.get("modelFreshness").cloned());
        let Some(saved) =
            saved.filter(|saved| saved.is_object() && saved.get("keys").and_then(Value::as_str) == Some(Self::REPORT_KEYS))
        else {
            return json!({"checkedAt": 0, "repos": {}});
        };
        let now = self.app.now();
        let mut live = self.app.watch_memory.live.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, source, report)) = live.as_ref()
            && *source == saved
            && now - at < Self::LIVE_TTL
        {
            return report.clone();
        }
        let repos: Map<String, Value> = saved
            .get("repos")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(repo, row)| (repo.clone(), Self::relived(row)))
            .collect();
        // absent-ok: `int(saved.get(...) or 0)`: 0 says no pass yet.
        let report = json!({"checkedAt": Coerce::whole(saved.get("checkedAt")), "repos": repos});
        *live = Some((now, saved, report.clone()));
        report
    }

    fn relived(row: &Value) -> Value {
        let mut files = Map::new();
        for (key, file) in row.get("files").and_then(Value::as_object).into_iter().flatten() {
            let local = Coerce::truthy(file.get("localPath"))
                .then(|| std::fs::metadata(Coerce::text(file.get("localPath"))).ok())
                .flatten()
                .map(|meta| json!({"size": meta.size(), "mtime": meta.mtime()}));
            let (state, detail) = ModelFreshness::compare_file(
                local.as_ref(),
                Some(&json!({"size": file.get("remoteSize"), "date": file.get("remoteDate")})),
            );
            if state == "missing" {
                continue;
            }
            let mut out = Coerce::fields(file);
            out.extend(Coerce::fields(&detail));
            out.insert("state".to_string(), json!(state));
            files.insert(key.clone(), Value::Object(out));
        }
        let mut out = Coerce::fields(row);
        out.insert("files".to_string(), Value::Object(files));
        Value::Object(out)
    }

    /// `{path from the models folder: state}` of the report.
    pub fn freshness_by_path(&self) -> BTreeMap<String, String> {
        let report = self.report();
        let repos = report.get("repos").and_then(Value::as_object).into_iter().flatten();
        repos
            .flat_map(|(_, repo)| repo.get("files").and_then(Value::as_object).into_iter().flatten())
            .map(|(key, row)| (key.clone(), Coerce::text(row.get("state"))))
            .collect()
    }

    /// Repositories we have something from: `<model>/<author>/…` on the disk is `<author>/<model>` on the hub.
    fn local_repos(&self) -> BTreeMap<String, Map<String, Value>> {
        let root = self.app.models_dir();
        let mut out: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
        for path in super::walk::Walker::ending_in(&root, ".gguf") {
            let Some(rel) = super::walk::Walker::relative(&path, &root) else {
                continue;
            };
            // The hub word of this folder is `RelPath::repository`'s rule — the same one the board prints under a model's name and the
            // token counters fold quants by. A path it cannot name is not a repository of the hub, and is not asked about.
            let repository = super::walk::RelPath::repository(&rel);
            if repository.is_empty() {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            // absent-ok: an empty path has no last word.
            let name = rel.split('/').next_back().unwrap_or_default();
            out.entry(repository).or_default().insert(
                rel.clone(),
                json!({"size": meta.size(), "mtime": meta.mtime(), "path": path.to_string_lossy(), "name": name}),
            );
        }
        out
    }

    /// One pass: every repository we have something from, against the hub.
    pub fn check_pass(&self, force: bool) -> Value {
        let settings = self.settings();
        if settings.get("check") != Some(&json!(true)) && !force {
            return json!({"checked": false, "reason": "auto-check off"});
        }
        let stamp = self.app.now_whole();
        let mut repos = Map::new();
        let mut errors = 0;
        for (repo, local) in self.local_repos() {
            let listing = HubBrowser::of(self.app).list_files(&repo);
            if !Coerce::truthy(listing.get("ok")) {
                errors += 1;
                let words = if Coerce::truthy(listing.get("error")) {
                    Coerce::text(listing.get("error"))
                } else {
                    "unreachable".to_string()
                };
                repos.insert(repo.clone(), Self::refused_row(&repo, &local, &words));
                continue;
            }
            repos.insert(repo.clone(), self.repo_row(&repo, &local, &listing));
        }
        self.app.admin.saving(|doc| {
            doc.insert("modelFreshness".to_string(), json!({"checkedAt": stamp, "repos": repos, "keys": Self::REPORT_KEYS}))
        });
        *self.app.watch_memory.live.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let download = settings.get("download") == Some(&json!(true));
        let fetched = if download { self.autofetch(&repos) } else { Vec::new() };
        self.keep(|saved| {
            saved.insert("lastCheckAt".to_string(), json!(stamp));
            saved.insert(
                "lastError".to_string(),
                json!(if errors > 0 { format!("{errors} repo(s) unreachable") } else { String::new() }),
            );
            if download {
                saved.insert("lastFetched".to_string(), json!(fetched.iter().take(20).collect::<Vec<_>>()));
            }
        });
        let differs: i64 = repos.values().filter_map(|row| row.get("summary")?.get("differs")?.as_i64()).sum();
        json!({"checked": true, "repos": repos.len(), "unreachable": errors, "differs": differs, "fetched": fetched})
    }

    /// A repository the hub would not answer: a verdict there is none, and every file of it is said as unchecked, with the hub's own
    /// words (issue #278). The rows used to be `{}` — an honesty that the page drew as silence: no chip, no button, no reason, and an
    /// owner left reading a vanished «fetch new» as an assembly blocking the file. `repo_summary`'s rule already counts an unchecked
    /// file under `unknown`; here it had nothing to count, and the count claimed nothing only to the API.
    fn refused_row(repo: &str, local: &Map<String, Value>, words: &str) -> Value {
        let mut files = Map::new();
        for (key, meta) in local {
            let mut out = Map::new();
            out.insert("state".to_string(), json!("unknown"));
            out.insert("error".to_string(), json!(words));
            out.insert("name".to_string(), json!(Coerce::text(meta.get("name"))));
            out.insert("localPath".to_string(), json!(Coerce::text(meta.get("path"))));
            out.insert("repo".to_string(), json!(repo));
            files.insert(key.clone(), Value::Object(out));
        }
        let states: Vec<&str> = vec!["unknown"; files.len()];
        json!({"error": words, "files": files, "summary": ModelFreshness::repo_summary(states)})
    }

    /// Each file we have against the file of the repository it is. Several files of a repository may have one name (issue #772): a copy nobody
    /// can tell from its namesakes is held against none of them, so it reads as unknown and nothing is fetched over it.
    fn repo_row(&self, repo: &str, local: &Map<String, Value>, listing: &Value) -> Value {
        let remote = Namesakes::of(listing.get("files").and_then(Value::as_array).into_iter().flatten());
        let mut files = Map::new();
        let mut states = Vec::new();
        for (key, meta) in local {
            let name = Coerce::text(meta.get("name"));
            let row = match remote.named(&name) {
                [] => None,
                [only] => Some(*only),
                several => {
                    let copy = CopyTraits::at(key, Coerce::whole(meta.get("size")), CopyProofs::of(self.app).read(key));
                    Namesakes::origin(several, &copy).file(&copy.folder)
                }
            };
            let (state, detail) = ModelFreshness::compare_file(Some(meta), row);
            if state == "missing" {
                continue;
            }
            let mut out = Map::new();
            out.insert("state".to_string(), json!(state));
            out.extend(Coerce::fields(&detail));
            out.insert("name".to_string(), json!(name));
            out.insert("localPath".to_string(), json!(Coerce::text(meta.get("path"))));
            out.insert("remotePath".to_string(), json!(Coerce::text(row.and_then(|row| row.get("path")))));
            out.insert("repo".to_string(), json!(repo));
            files.insert(key.clone(), Value::Object(out));
            states.push(state);
        }
        json!({"error": "", "files": files, "summary": ModelFreshness::repo_summary(states)})
    }

    /// Replaces everything that has diverged with the new build.
    fn autofetch(&self, repos: &Map<String, Value>) -> Vec<Value> {
        let mut out = Vec::new();
        for row in repos.values() {
            for (key, file) in row.get("files").and_then(Value::as_object).into_iter().flatten() {
                if !matches!(file.get("state").and_then(Value::as_str), Some("size" | "date")) {
                    continue;
                }
                match ModelStaging::of(self.app).start_update(key) {
                    Ok(_) => out.push(json!({"path": key, "result": "fetching"})),
                    Err(error) => out.push(json!({"path": key, "result": error.message})),
                }
            }
        }
        out
    }

    /// Why the day's pass is not to start, by what the document says; none where it is.
    fn held_back(saved: &Map<String, Value>, today: &str) -> Option<&'static str> {
        if !Coerce::truthy(saved.get("check")) {
            return Some("auto-check off");
        }
        (Coerce::text(saved.get("lastCheckDay")) == today).then_some("already checked today")
    }

    /// Marks whether a pass runs, and says whether one ran. The lock is held for the mark alone, and never while the document is asked for: whoever
    /// holds the document may want the watcher's lock, and each would wait for the other for ever (issue #772).
    fn mark_running(&self, runs: bool) -> bool {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("WatchMemory.running");
        std::mem::replace(&mut *self.app.watch_memory.running.lock().unwrap_or_else(PoisonError::into_inner), runs)
    }

    /// Takes the turn of a pass; false where one runs.
    fn take_turn(&self) -> bool {
        !self.mark_running(true)
    }

    fn give_turn_back(&self) {
        self.mark_running(false);
    }

    /// The board's page was opened. The look at the day reads the document, which a write may hold, so it goes behind the page's back: the page
    /// does not wait for it (issue #772).
    pub fn page_opened(&self) {
        let Some(app) = self.app.shared() else { return };
        let look = move || drop(ModelWatch::of(&app).board_opened());
        if let Err(error) = std::thread::Builder::new().name("model-day".to_string()).spawn(look) {
            Log::line(&format!("[model-watch] no thread for the look at the day: {error}"));
        }
    }

    /// The board was opened: the day's first opening starts the day's pass. A page asks by `page_opened` and does not wait. Of two boards
    /// opened at once one starts it: the other finds the turn taken, or the day marked by the write that looks at it again.
    pub fn board_opened(&self) -> Value {
        let refused = |reason: &str| json!({"started": false, "reason": reason});
        let today = LocalTime::of(self.app.now_whole()).map_or_else(String::new, |local| local.date());
        if let Some(reason) = Self::held_back(&self.saved(), &today) {
            return refused(reason);
        }
        let Some(app) = self.app.shared() else {
            return refused("the program is ending");
        };
        if !self.take_turn() {
            return refused("a pass is running");
        }
        let marked_since = self.keep(|saved| {
            let reason = Self::held_back(saved, &today);
            if reason.is_none() {
                saved.insert("lastCheckDay".to_string(), json!(today));
            }
            reason
        });
        if let Some(reason) = marked_since {
            self.give_turn_back();
            return refused(reason);
        }
        let started = std::thread::Builder::new().name("model-watch".to_string()).spawn(move || {
            let watch = ModelWatch::of(&app);
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| watch.check_pass(true)));
            if result.is_err() {
                watch.keep(|saved| saved.insert("lastError".to_string(), json!("check failed: the pass ended early")));
                Log::line("[model-watch] a pass failed");
            }
            watch.give_turn_back();
        });
        if started.is_err() {
            self.give_turn_back();
            return refused("no thread for the pass");
        }
        json!({"started": true, "reason": ""})
    }
}
