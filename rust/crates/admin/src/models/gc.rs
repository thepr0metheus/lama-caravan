//! Which models a cell names, and what may go.

use super::checkpoints::ModelCheckpoints;
use super::locator::SplitParts;
use super::model_tables::ModelTables;
use super::walk::Walker;
use crate::app::App;
use crate::common::artifacts::ModelArtifacts;
use crate::domain::build_fields::BuildFields;
use crate::domain::host::HostRecord;
use crate::fleet::server_cells::{AssemblyRuns, KeptCells};
use crate::store::base::Document;
use rules::whole_folder::WholeRule;
use rules::{AppError, CellId, Coerce, WeightFormats};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What follows a rename inside a store: the saved cells' words for their files, who reads at a place, and whom it would leave without a file.
mod rename;

pub(crate) use rename::left::Left;

/// Who names a listed model, for this disk's listing and a library's alike.
mod owners;
mod reported;

use reported::Reported;

pub use owners::Owners;

/// What a page calls the assemblies that need a file (issue #772).
mod called;

pub(crate) use called::Called;

/// One deletion of files with the assemblies that name them (issues #271 and #762).
mod deletion;

use deletion::Deletion;

/// One place a saved slot names a model's path at, and its words around the path.
mod named_path;

use named_path::NamedPath;

/// The files a saved slot names in a text, and not in a field that holds a path of the library (#758).
mod texts;

pub(crate) use texts::{BuildTexts, TextPlace};

/// What a build needs whose start nobody here reads: all of its model's folder (#768).
mod own_start;

/// What lies in the models folder, for what the words of a build alone do not say (#768).
mod shelf;

use shelf::Shelf;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
pub(super) mod tests;

/// The view.
pub struct ModelGc<'app> {
    app: &'app App,
    /// Whether it is asked of a library's files, and not of the models folder's (`of_store`).
    of_library: bool,
}

/// What cells name, and who names it.
#[derive(Debug, Default)]
pub struct References {
    /// The paths named.
    pub refs: BTreeSet<String>,
    /// Who names each, as "host:cell" — the cell's machine and its own id (`rules::CellId`) — or `OWN_CONFIG`.
    pub owners: BTreeMap<String, Vec<String>>,
    /// Paths held by running processes, independent of their next start. A stop releases these without losing the saved slot.
    reported: BTreeMap<String, Vec<String>>,
    /// Those on their way up whose files nobody says (`Reported`, #793): each may read any.
    untold: BTreeSet<String>,
    /// Who else may name a file: the cells with a text that can, and those texts (#758). What they name is asked by the file (`Owners`).
    said: Vec<(String, BuildTexts)>,
    /// How many saved cells were read for it.
    pub cells: usize,
    /// The cells whose start nobody here reads (`OwnStart`, #768): what lies beside a file their texts name is theirs too.
    unread: BTreeSet<String>,
    /// The files they may mean by a name alone, and the folders of those.
    meant: Vec<own_start::Meant>,
    /// Those of them whose model lies at the top of the library, in no folder: every file there is beside it.
    loose: BTreeSet<String>,
    /// The files and the links of the library: the names that tell one file alone, and the other paths a file goes by (#768).
    shelf: Rc<Shelf>,
    /// The settings all this was read from: one snapshot for all slots, for looking up their runners takes the registry's own locks.
    doc: Document,
}

impl References {
    /// Who names what the controller's own launch config does: no cell, and no assembly to delete.
    pub(crate) const OWN_CONFIG: &'static str = "legacy";

    /// A deletion asks about every reader before stopping them. Afterwards only a saved reference can cost a build its record.
    fn paths(&self, for_good: bool) -> impl Iterator<Item = (&String, &Vec<String>)> {
        self.owners.iter().chain(self.reported.iter().filter(move |_| !for_good))
    }

    fn add(&mut self, value: Option<&Value>, owner: &str) {
        let Some(NamedPath { rel, .. }) = NamedPath::read(None, value) else { return };
        self.refs.insert(rel.clone());
        let owners = self.owners.entry(rel).or_default();
        if !owners.iter().any(|said| said == owner) {
            owners.push(owner.to_string());
        }
    }
}

impl<'app> ModelGc<'app> {
    const BUSY_PHASES: [&'static str; 5] = ["resolving", "downloading", "loading", "starting", "running"];
    /// The machine of a cell whose slot names none.
    const NO_MACHINE: &'static str = "?";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app, of_library: false }
    }

    /// The group a multi-part GGUF belongs to: its own path when it is whole.
    pub fn part_group(rel: &str) -> String {
        let Some(part) = SplitParts::of(rel) else {
            return rel.to_string();
        };
        let (folder, stem, total) = part.group;
        if folder.is_empty() { format!("{stem}-*-of-{total}.gguf") } else { format!("{folder}/{stem}-*-of-{total}.gguf") }
    }

    /// The controller's own launch config, and the models folder it says, without a slash at its end: what a saved slot's model path is
    /// read against.
    fn launch(&self) -> (BuildFields, String) {
        // absent-ok: a launch config that does not read names no model: the listing still shows the folder.
        let config = self.app.parse_config().unwrap_or_default();
        let models_root = self.app.models_dir_of(&config).to_string_lossy().trim_end_matches('/').to_string();
        (config, models_root)
    }

    /// Every model path a cell refers to right now, as relative paths, with who names it, and the texts a cell may name a file in.
    pub fn references(&self) -> References {
        self.references_over(Rc::new(self.shelf()))
    }

    /// The same over a walk of the models folder made before: a deletion of many files asks who names each, and walks the folder once (`Deletion`).
    fn references_over(&self, shelf: Rc<Shelf>) -> References {
        let mut found = References { shelf, ..References::default() };
        let (config, models_root) = self.launch();
        self.add_declared(&config, References::OWN_CONFIG, &mut found);
        let doc = self.app.admin.read(Document::clone);
        let own = self.texts(&doc, &json!({"config": config.to_value()}), &found.shelf);
        found.said.extend(own.map(|texts| (References::OWN_CONFIG.to_string(), texts)));
        for (id, slot) in Self::slots(&doc) {
            found.cells += 1;
            self.add_slot(id, &slot, &models_root, &mut found);
            found.said.extend(self.texts(&doc, &slot, &found.shelf).map(|texts| (Self::owner_of(id, &slot), texts)));
        }
        self.add_own_starts(self.own_starts(&doc, &models_root), &mut found);
        Reported::add_all(self.app, &doc, &models_root, &mut found);
        References { doc, ..found }
    }

    /// The saved slots of `doc`, by their ids. One whose record waits (`KeptCells::waits`) says nothing itself: it stands here as a start of the
    /// request its machine keeps would read it (#768).
    fn slots(doc: &Document) -> impl Iterator<Item = (&String, Cow<'_, Value>)> {
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(Value::as_object);
        slots.into_iter().flatten().map(|(id, slot)| (id, KeptCells::as_saved(slot).map_or(Cow::Borrowed(slot), Cow::Owned)))
    }

    /// The files a cell's runner declares it reads (`RunnerRow::model_files`), added with who names them. The one place the GC reads that
    /// declaration: a list of the GC's own knew three fields for every runner, and the Engram and the meta of a live strata-ds set looked unused —
    /// the operator was offered to delete 103 GiB a running assembly reads (issue #215). A runner that declares none is read through the
    /// conservative stand-in (`RunnerRegistry::for_gc`): we do not know what it reads, so the files the config names are kept — an extra
    /// reference keeps a file, a missing one deletes a live one.
    fn add_declared(&self, config: &BuildFields, owner: &str, found: &mut References) {
        let declared = self.declared(config).into_iter().map(|named| named.rel);
        for path in declared.chain(self.read_by_start(config)) {
            found.add(Some(&json!(path)), owner);
        }
    }

    /// The files a start of `config` reads, as its runner says them for the scout to bring (`Runner::model_file_values`): the words of its fields,
    /// and what the line of its engine says itself for a field that says nothing. The clean-up asked the fields alone: the backbone of a GR00T
    /// build that leaves it to the line was nobody's, and offered to be deleted (#762).
    fn read_by_start(&self, config: &BuildFields) -> Vec<String> {
        self.app.runners.for_config(config).model_file_values(config).into_iter().map(|(_, path)| path).collect()
    }

    /// The paths the files a config's runner declares are named by.
    fn declared(&self, config: &BuildFields) -> Vec<NamedPath> {
        let runner = self.app.runners.for_gc(config);
        runner.row().model_files.iter().filter_map(|field| NamedPath::read(Some(*field), config.get_named(field))).collect()
    }

    /// Every model path a saved slot names: its model, the files its runner declares and the path its runner's model field names. The one
    /// reading of a slot's words for its files: the GC counts by it, and a rename inside a store rewrites by it (`rename_references`).
    fn named_paths(&self, slot: &Value, models_root: &str) -> Vec<NamedPath> {
        let empty = json!({});
        let config = slot.get("config").filter(|config| Coerce::truthy(Some(*config))).unwrap_or(&empty);
        let mut out: Vec<NamedPath> = NamedPath::read(None, slot.get("model")).into_iter().collect();
        let settings = BuildFields::of_value(config);
        out.extend(self.declared(&settings));
        let row = self.app.runners.for_config(&settings).row();
        if let Some(field) = row.model_field
            && !out.iter().any(|named| named.field == Some(field))
            && ModelTables::field_is_a_path(row, &settings)
        {
            out.extend(NamedPath::model_field(field, config.get(field), models_root));
        }
        out
    }

    /// How the GC names the cell of slot `id`: "host:cell", its machine — a "?" when the slot names none — and the id the slot is kept
    /// under. Not its port: a slot keeps none since 2026-11-07, the scout leases one for each run, so a cell named by its port was
    /// "host:?" for every cell, and `running_owners` found none of them reading on a machine that answers (issue #237).
    fn owner_of(id: &str, slot: &Value) -> String {
        format!("{}:{id}", Self::machine_of(slot))
    }

    /// The machine a slot names, or the "?" of one that names none.
    fn machine_of(slot: &Value) -> String {
        if Coerce::truthy(slot.get("hostId")) { Coerce::text(slot.get("hostId")) } else { Self::NO_MACHINE.to_string() }
    }

    /// What a slot names: its model, the files its runner declares, those its start reads besides (`read_by_start`), and the folders of the
    /// library its runner's table names for the word its field holds — every one a start reads, a companion's among them, whatever else the
    /// runner's field says (#437: a runner of a closed set of words read no table, and the folders of its weights looked unused). A cache of
    /// before is no cell's since #436: the clean-up offers it like any other.
    fn add_slot(&self, id: &str, slot: &Value, models_root: &str, found: &mut References) {
        let empty = json!({});
        let config = slot.get("config").filter(|config| Coerce::truthy(Some(*config))).unwrap_or(&empty);
        let owner = Self::owner_of(id, slot);
        let tables = ModelTables::new(&self.app.runners);
        for named in self.named_paths(slot, models_root) {
            found.add(Some(&json!(named.rel)), &owner);
            // A file of a table's folder names the folder whole: a Qwen4 build's `.strata` file (#546).
            found.add(tables.holding(&named.rel).map(Value::from).as_ref(), &owner);
        }
        let settings = BuildFields::of_value(config);
        for path in self.read_by_start(&settings) {
            found.add(Some(&json!(path)), &owner);
        }
        if let Some(model) = ModelTables::of(self.app.runners.for_config(&settings).row(), &settings) {
            for folder in model.places() {
                found.add(Some(&json!(folder)), &owner);
            }
        }
    }

    /// A folder model's row, weighed as one: a checkpoint, a hub cache, or a folder of a package's table of models — the runner and the
    /// word of its field that read it (`runner`, `word`, #437). A checkpoint says what its config says: a safetensors folder, and a folder
    /// of a table of transformers checkpoints.
    fn folder_row(
        &self,
        models_dir: &Path,
        rel: &str,
        kind: &str,
        tables: &ModelTables,
        readers: (&Owners, &BTreeSet<String>),
    ) -> Value {
        let (owners, running) = readers;
        let (size, mtime) = ModelArtifacts::folder_weight(&models_dir.join(rel));
        let by = owners.of_folder(rel);
        let read_by: Vec<&String> = by.iter().filter(|who| running.contains(*who)).collect();
        let mut row = Map::new();
        row.insert("path".to_string(), json!(rel));
        row.insert("kind".to_string(), json!(kind));
        let table = tables.at(rel);
        if let Some(table) = &table {
            row.insert("runner".to_string(), json!(table.row.id));
            row.insert("word".to_string(), json!(table.word()));
        }
        if kind == WeightFormats::FOLDER || table.is_some_and(|table| table.rule() == WholeRule::Transformers) {
            row.extend(ModelCheckpoints::of(self.app).facts(&models_dir.join(rel)));
        }
        row.insert("sizeBytes".to_string(), json!(size));
        // What the question before its deletion says (#787). No number where the folder does not read to the end: that is not nought.
        row.extend(Walker::count(&models_dir.join(rel)).ok().map(|files| ("files".to_string(), json!(files))));
        row.insert("sizeGb".to_string(), json!(Coerce::rounded(size as f64 / 1_073_741_824.0, 2)));
        let now = self.app.now();
        row.insert("ageDays".to_string(), json!(if mtime != 0 { ((now - mtime as f64) / 86400.0).floor() as i64 } else { 0 }));
        row.insert("referenced".to_string(), json!(!by.is_empty()));
        row.insert("referencedBy".to_string(), json!(by));
        row.insert("readBy".to_string(), json!(read_by));
        row.insert("group".to_string(), json!(rel));
        Value::Object(row)
    }

    /// Every GGUF and model folder under the models folder, flagged referenced or unused; neither while the settings are unread (`unsay`).
    pub fn list_unused(&self) -> Value {
        let models_dir = self.app.models_dir();
        if !models_dir.is_dir() {
            return self.no_folder(&models_dir);
        }
        let found = self.references();
        let owners = Owners::of(&found);
        let running = self.running_owners(owners.all());
        let now = self.app.now();
        let gib = |size: i64| Coerce::rounded(size as f64 / 1_073_741_824.0, 2);
        let mut files = Vec::new();
        let tables = ModelTables::new(&self.app.runners);
        // A file of one weight format: GGUF, or one a package declares (#435). One in a table's folder is its folder's, whose row below
        // weighs it: offered alone, a Qwen4 build's PLE table would be deleted from under its build (#529).
        for path in Walker::ending_in_any(&models_dir, &self.app.runners.weight_formats().endings()) {
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            // absent-ok: what lies outside the folder has no path from it.
            let rel = Walker::relative(&path, &models_dir).unwrap_or_default();
            if tables.hold(&rel) {
                continue;
            }
            let group = Self::part_group(&rel);
            let by = owners.of_file(&rel);
            let read_by: Vec<&String> = by.iter().filter(|who| running.contains(*who)).collect();
            let age = ((now - meta.mtime() as f64) / 86400.0).floor() as i64;
            files.push(json!({"path": rel, "sizeBytes": meta.size(), "sizeGb": gib(meta.size() as i64), "ageDays": age, "referenced": !by.is_empty(), "referencedBy": by, "readBy": read_by, "group": group}));
        }
        for (rel, kind) in tables.dirs(&models_dir) {
            files.push(self.folder_row(&models_dir, &rel, &kind, &tables, (&owners, &running)));
        }
        let unused: Vec<i64> = files
            .iter()
            .filter(|row| row.get("referenced") != Some(&json!(true)))
            // absent-ok: each row was made with its size above.
            .map(|row| Coerce::i64_or_zero(row.get("sizeBytes")))
            .collect();
        let unused_bytes: i64 = unused.iter().sum();
        if let Some(unread) = self.app.admin.store().unread() {
            Self::unsay(files.iter_mut());
            return json!({"ok": true, "path": models_dir.to_string_lossy(), "files": files, "unusedCount": null, "unusedGb": null, "ownersUnknown": unread.refusal().answer()});
        }
        json!({"ok": true, "path": models_dir.to_string_lossy(), "files": files, "unusedCount": unused.len(), "unusedGb": Coerce::rounded(unused_bytes as f64 / 1_073_741_824.0, 1), "assemblies": Called::of(self.app).said()})
    }

    /// Deletes the paths `files` names, inside the models folder, with the assemblies `withCells` agrees to lose (`Deletion`). A refusal is
    /// of the whole list, and nothing went; the answer says what went, and what stayed and why.
    pub fn delete(&self, body: &Value) -> Result<Value, AppError> {
        let done = Deletion::done(self, body)?;
        // The library quant is gone; its Strata work copies on the machines go with it (issue #2). Nothing deleted, nothing to cascade.
        let strata = if done.deleted().is_empty() {
            json!([])
        } else {
            crate::fleet::model_cache::ModelCache::of(self.app).delete_work_copies(done.deleted())
        };
        let mut out = done.answer();
        Coerce::put(&mut out, "strata", strata);
        Ok(out)
    }

    /// Which of these cells are RUNNING: reading their files, or about to, as "host:cell" (`owner_of`).
    pub fn running_owners(&self, owners: BTreeSet<String>) -> BTreeSet<String> {
        let hosts = self
            .app
            .admin
            .read(|doc| doc.get("topology").and_then(|topology| topology.get("hosts")).cloned())
            .unwrap_or_else(|| json!({}));
        let (now, ttl) = (self.app.now_whole(), self.app.paths.host_report_ttl);
        owners.into_iter().filter(|who| Self::may_read(&hosts, who, now, ttl)).collect()
    }

    /// Whether the cell `who` names, "host:cell", may be reading now. A machine that does not answer may well be reading: what is not known
    /// is taken for yes. A machine that answers says it of each of its cells, which its report names by the cell's id
    /// (`ServerCells::node_cell`) — not by the port the scout leased for this run: a slot keeps no port to find a cell by (issue #237). A
    /// cell its report says neither runs nor is about to — failed, stopped, or not there at all — reads nothing.
    fn may_read(hosts: &Value, who: &str, now: i64, ttl: i64) -> bool {
        let (host, cell) = who.rsplit_once(':').unwrap_or(("", who));
        let online = |record: &&Value| record.is_object() && HostRecord::liveness(record, now, ttl).0 == "online";
        let Some(record) = hosts.get(host).filter(online) else {
            return true;
        };
        // A cell said by its port of before is the cell `c<port>`, as the controller keyed its slot and the scout names it. A slot kept
        // under no id at all — none is, since the slots moved to their ids — names a cell no report can name: not known, and taken for yes.
        let Some(cell) = CellId::read(&json!(cell)) else {
            return true;
        };
        AssemblyRuns::nodes(record).into_iter().any(|(id, node)| id == cell && Self::busy(node))
    }

    fn busy(node: &Value) -> bool {
        Coerce::truthy(node.get("running"))
            || node.get("phase").and_then(Value::as_str).is_some_and(|phase| Self::BUSY_PHASES.contains(&phase))
    }

    /// The cells READING these files right now, as "host:cell".
    pub fn holders(&self, rels: &[String]) -> Vec<String> {
        let found = self.references();
        let owners = Owners::of(&found);
        self.running_owners(rels.iter().flat_map(|rel| owners.of_file(rel)).collect()).into_iter().collect()
    }
}
