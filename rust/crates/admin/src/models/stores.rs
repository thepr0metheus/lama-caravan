//! Model stores: the controller's own models folder and the libraries beside it. A store's look is a child process: a share that hangs must not hang a page.

use super::library_headers::LibraryHeaders;
use super::locator::Locations;
use super::model_tables::ModelTables;
use super::store_probe::{FileTrace, StoreListing, StoreProbe};
use crate::app::App;
use net::Randomness;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

mod mount;
pub use mount::MountFacts;
pub use mount::StoreStatus;

mod edit;
mod links;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// A store that cannot be added or removed, with a reason the page can act on.
pub struct StoreRefused {
    /// What is said.
    pub error: AppError,
    /// The word the page acts on.
    pub code: String,
    /// The cells it is refused for, as "host:cell"; none for a refusal no cell is the reason of.
    pub cells: Vec<String>,
}

impl StoreRefused {
    /// A refusal.
    pub fn refused(message: impl Into<String>, code: &str, status: u16) -> Self {
        Self { error: AppError::with_status(message, status), code: code.to_string(), cells: Vec::new() }
    }

    /// A refusal for `cells`: `why`, and which they are.
    pub fn for_cells(why: &str, code: &str, cells: Vec<String>) -> Self {
        Self { cells: cells.clone(), ..Self::refused(format!("{why}: {}", cells.join(", ")), code, 409) }
    }
}

/// One place models live.
#[derive(Debug, Clone)]
pub struct ModelStore {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its folder.
    pub path: String,
    /// "local" or "library".
    pub role: &'static str,
    /// Whether it is the controller's own.
    pub builtin: bool,
}

impl ModelStore {
    fn to_json(&self) -> Map<String, Value> {
        let row = json!({"id": self.id, "name": self.name, "path": self.path, "role": self.role, "builtin": self.builtin});
        Coerce::fields(&row)
    }
}

/// A short memory of how each store looked.
#[derive(Default)]
pub struct StoreMemory {
    cache: Mutex<BTreeMap<String, (String, StoreStatus, f64)>>,
    refreshing: Mutex<bool>,
    probe: StoreProbe,
}

impl StoreMemory {
    /// The probe the looks are made with: the header pass (`models/library_headers.rs`) asks the same child that listed the files, so a store
    /// is read by one program with one deadline, not by two that can disagree about where the folder is.
    pub(crate) fn probe(&self) -> &StoreProbe {
        &self.probe
    }
}

/// The stores this controller knows.
pub struct StoreRegistry<'app> {
    app: &'app App,
}

impl<'app> StoreRegistry<'app> {
    /// The id of this host's own folder of models.
    pub const LOCAL_ID: &'static str = "local";
    const TTL: f64 = 15.0;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn memory(&self) -> &StoreMemory {
        &self.app.store_memory
    }

    fn local(&self) -> String {
        self.app.models_dir().to_string_lossy().into_owned()
    }

    fn saved(&self) -> Vec<Value> {
        self.app.admin.read(|doc| {
            doc.get("modelStores")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|row| {
                    row.is_object()
                        && !Coerce::stripped(row.get("id")).is_empty()
                        && !Coerce::stripped(row.get("path")).is_empty()
                })
                .cloned()
                .collect()
        })
    }

    fn put_saved(&self, rows: Vec<Value>) {
        self.app.admin.saving(|doc| doc.insert("modelStores".to_string(), Value::Array(rows)));
    }

    /// All of them, the controller's own first.
    pub fn stores(&self) -> Vec<ModelStore> {
        let mut out = vec![ModelStore {
            id: Self::LOCAL_ID.to_string(),
            name: String::new(),
            path: self.local(),
            role: "local",
            builtin: true,
        }];
        out.extend(self.saved().iter().map(|row| ModelStore {
            id: Coerce::text(row.get("id")),
            name: Coerce::text(row.get("name")),
            path: Coerce::text(row.get("path")),
            role: "library",
            builtin: false,
        }));
        out
    }

    fn stale(cache: &BTreeMap<String, (String, StoreStatus, f64)>, store: &ModelStore, now: f64) -> bool {
        cache.get(&store.id).is_none_or(|(path, _, at)| *path != store.path || now - at >= Self::TTL)
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, (String, StoreStatus, f64)>> {
        self.memory().cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The memory of `store_id` is let go: the next look at the list is a look at the folder, not at what was measured up to `TTL` ago. A path
    /// that changed inside a store is such a moment (issue #240, found on #238): the list names folders by what they are called now, and a page
    /// that came back within the memory's time was shown the old name and said so, while the disk had the new one for a quarter of a minute.
    pub fn forget(&self, store_id: &str) {
        drop(self.cache().remove(store_id));
    }

    /// Every store's memory is let go at once. A rule that decides which files are weights is seen by all of them together, so the moment
    /// that rule changes is the moment each library must be looked at again, not the moment its last measurement falls due (#722: the
    /// page of models showed the old set of files for a quarter of a minute after a save, on the way back from it as well).
    pub fn forget_every(&self) {
        self.cache().clear();
    }

    /// Every store with its latest measurement.
    pub fn statuses(&self, force: bool) -> Vec<Value> {
        let stores = self.stores();
        let now = self.app.now();
        let stale: Vec<ModelStore> = {
            let cache = self.cache();
            stores.iter().filter(|store| force || Self::stale(&cache, store, now)).cloned().collect()
        };
        self.measure(&stale, now);
        let cache = self.cache();
        stores
            .iter()
            .map(|store| {
                let mut row = store.to_json();
                let status = cache.get(&store.id).map_or_else(
                    || StoreStatus::new("unknown", "not measured yet", 0).to_json(),
                    |(_, status, _)| status.to_json(),
                );
                row.extend(status);
                Value::Object(row)
            })
            .collect()
    }

    fn measure(&self, stale: &[ModelStore], now: f64) {
        const AT_ONCE: usize = 4;
        // A library is listed by the formats of one weight file the packages declare (#435) and the folders their tables of models name
        // (#437); the models folder is only weighed here.
        let (formats, tables) = (&self.app.runners.weight_formats(), &ModelTables::new(&self.app.runners).folders());
        for group in stale.chunks(AT_ONCE) {
            let probe = &self.memory().probe;
            let looks: Vec<Value> = std::thread::scope(|scope| {
                let listed = |store: &ModelStore| (store.role == "library").then_some(StoreListing { formats, tables });
                let handles: Vec<_> =
                    group.iter().map(|store| scope.spawn(move || probe.look(&store.path, listed(store)))).collect();
                handles
                    .into_iter()
                    .map(|handle| handle.join().unwrap_or_else(|_| json!({"ok": false, "error": "the probe failed"})))
                    .collect()
            });
            for (store, look) in group.iter().zip(&looks) {
                let mut status = StoreStatus::judge(store, look, now.trunc() as i64);
                if status.state != "ok" {
                    status.measured.insert("mount".to_string(), MountFacts::at(&store.path));
                }
                let mut cache = self.cache();
                let before = cache.get(&store.id).filter(|(path, _, _)| *path == store.path).map(|(_, status, _)| status);
                let status = status.keeping_links(before);
                cache.insert(store.id.clone(), (store.path.clone(), status, now));
            }
        }
    }

    /// What each library holds, its GGUF files and its model folders, for the tree on /models, the picker and the start path. `wait`: measure now; otherwise a stale look is refreshed behind this answer.
    pub fn library_files(&self, force: bool, wait: bool) -> Vec<Value> {
        if wait {
            self.statuses(force);
        } else {
            self.refresh_behind();
        }
        let now = self.app.now();
        let mut rows = Vec::new();
        let tables = ModelTables::new(&self.app.runners);
        for store in self.stores().iter().filter(|store| store.role == "library") {
            let hit = self.cache().get(&store.id).filter(|(path, _, _)| *path == store.path).map(|(_, status, _)| status.clone());
            let status = hit.unwrap_or_else(|| StoreStatus::new("unknown", "not measured yet", 0));
            let age = |mtime: f64| ((now - mtime).max(0.0) / 86400.0).floor() as i64;
            let mut found: Vec<Value> = Vec::new();
            for row in status.measured.get("entries").and_then(Value::as_array).into_iter().flatten() {
                // absent-ok: a listing row with no time reads as old.
                let mtime = row.get(2).and_then(Value::as_f64).unwrap_or_default();
                let mut file = Coerce::fields(
                    &json!({"path": row.get(0), "size": row.get(1), "ageDays": age(mtime), "mtime": mtime.trunc() as i64}),
                );
                if let Some(why) = self.unchecked(&store.id, &Coerce::text(row.get(0)), Coerce::whole(row.get(1))) {
                    // absent-ok: a file whose tensors were checked stays quiet about it: the row's silence is the answer.
                    file.insert("unchecked".to_string(), json!(why));
                }
                found.push(Value::Object(file));
            }
            for row in status.measured.get("dirs").and_then(Value::as_array).into_iter().flatten() {
                // absent-ok: a listing row with no time reads as old.
                let mtime = row.get(3).and_then(Value::as_f64).unwrap_or_default();
                let mut folder = json!({"path": row.get(0), "kind": row.get(1), "size": row.get(2), "ageDays": age(mtime), "mtime": mtime.trunc() as i64});
                if row.get(1).and_then(Value::as_str) == Some(ModelTables::KIND)
                    && let Some(table) = tables.at(&Coerce::text(row.get(0)))
                {
                    Coerce::put(&mut folder, "runner", json!(table.row.id));
                }
                found.push(folder);
            }
            found.sort_by_key(|row| Coerce::text(row.get("path")));
            let count = |key: &str| Coerce::i64_or_zero(status.measured.get(key));
            rows.push(json!({"id": store.id, "name": if store.name.is_empty() { &store.id } else { &store.name }, "state": status.state, "path": store.path, "files": found, "more": count("entriesMore") + count("dirsMore")}));
        }
        // Of what the rows above say about each file — that nobody has read its header — the page is told, and the reading is started behind
        // this answer: the child that listed the files reads their headers, a chunk at a time (`models/library_headers.rs`, issue #173).
        LibraryHeaders::of(self.app).read_behind(&rows);
        rows
    }

    /// What the last look at each library listed: every path of theirs, and whether a model's folder stands there. A path that is a file in any of them is said as a
    /// file's, for a build may read that one (`Shelf::is_a_file`). Nothing is looked at for it: what no look has told yet is not in it.
    pub fn listed(&self) -> BTreeMap<String, bool> {
        let stores = self.stores();
        let cache = self.cache();
        let mut out = BTreeMap::new();
        for store in stores.iter().filter(|store| store.role == "library") {
            let Some((_, status, _)) = cache.get(&store.id).filter(|(path, _, _)| *path == store.path) else { continue };
            for (key, is_folder) in [("entries", false), ("dirs", true)] {
                for row in status.measured.get(key).and_then(Value::as_array).into_iter().flatten() {
                    *out.entry(Coerce::text(row.get(0))).or_insert(is_folder) &= is_folder;
                }
            }
        }
        out
    }

    /// Why nobody has checked what a library's file holds: `unread` — its header has not been read yet, and the pass behind this answer is
    /// reading it; `noheader` — the header was read and says nothing about its tensors, whether because the file is no GGUF the reader knows
    /// or because a tensor is of a kind whose size the reader does not have (`GgufHeader::fits`). Nothing when the header said whether the
    /// tensors lie inside the file. And nothing for what this check is not about: a model folder is not a file, and a `.basalt` is not a GGUF
    /// — its reader says what it holds its own way (`models/basalt_header.rs`). The one place this is worked out: the row says it, and the
    /// pass takes its work from the row, so the two cannot disagree about which files are left (issue #173).
    fn unchecked(&self, store_id: &str, rel: &str, size: i64) -> Option<&'static str> {
        if !rel.to_lowercase().ends_with(".gguf") {
            // absent-ok: no reason: this check does not reach this file, and does not need to.
            return None;
        }
        match self.app.library_meta.lookup(store_id, rel, size) {
            None => Some("unread"),
            Some(said) if said.get("fits").is_some_and(|fits| !fits.is_null()) => None,
            Some(_) => Some("noheader"),
        }
    }

    /// What became of the file `rel` of `bytes` in `store`, looked at now. A folder that does not answer, or is not the library it was, says
    /// nothing of it.
    pub fn trace(&self, store: &ModelStore, rel: &str, bytes: u64) -> FileTrace {
        let look = self.memory().probe.trace(&store.path, rel, bytes);
        if Locations::usable(StoreStatus::judge(store, &look, 0).state) { FileTrace::of(&look) } else { FileTrace::Unknown }
    }

    /// Whether the file `name`, which a machine put into its folder of copies for a moment, lies anywhere in `store`. `None`: the store does not say. A library that did not answer when it was last looked
    /// at is not waited for.
    pub fn sees(&self, store: &ModelStore, name: &str) -> Option<bool> {
        let is_silent = |(path, status, _): &(String, StoreStatus, f64)| *path == store.path && !Locations::usable(status.state);
        if !store.builtin && self.cache().get(&store.id).is_some_and(is_silent) {
            return None;
        }
        let look = self.memory().probe.sees(&store.path, name);
        look.get("sees").and_then(Value::as_bool).filter(|_| Locations::usable(StoreStatus::judge(store, &look, 0).state))
    }

    /// Whether every one of them answered when it was last looked at, and was listed to its end: a file that is found in none of them then is in none.
    pub fn all_were_read(&self) -> bool {
        let stores = self.stores();
        let cache = self.cache();
        let is_whole = |status: &StoreStatus| {
            Locations::usable(status.state)
                && ["entriesMore", "dirsMore"].iter().all(|more| Coerce::i64_or_zero(status.measured.get(*more)) == 0)
        };
        stores.iter().all(|store| cache.get(&store.id).is_some_and(|(path, status, _)| *path == store.path && is_whole(status)))
    }

    /// Measures what is stale on a thread of its own: one at a time.
    fn refresh_behind(&self) {
        let now = self.app.now();
        let stores = self.stores();
        {
            let mut refreshing = self.memory().refreshing.lock().unwrap_or_else(PoisonError::into_inner);
            let cache = self.cache();
            if *refreshing || !stores.iter().any(|store| Self::stale(&cache, store, now)) {
                return;
            }
            *refreshing = true;
        }
        let Some(app) = self.app.shared() else {
            *self.memory().refreshing.lock().unwrap_or_else(PoisonError::into_inner) = false;
            return;
        };
        let started = std::thread::Builder::new().name("store-refresh".to_string()).spawn(move || {
            let registry = StoreRegistry::of(&app);
            registry.statuses(false);
            *registry.memory().refreshing.lock().unwrap_or_else(PoisonError::into_inner) = false;
        });
        if started.is_err() {
            *self.memory().refreshing.lock().unwrap_or_else(PoisonError::into_inner) = false;
        }
    }
}

/// `os.path.normpath` of an absolute path.
pub struct PathWord;

impl PathWord {
    /// The path with `.`, `..` and doubled slashes gone.
    pub fn normal(path: &str) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                other => parts.push(other),
            }
        }
        format!("/{}", parts.join("/"))
    }
}
