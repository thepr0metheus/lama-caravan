//! Which models a cell names, and what may go.

use super::checkpoints::ModelCheckpoints;
use super::locator::SplitParts;
use super::model_tables::{ModelTables, TablePick};
use super::walk::{Resolved, Walker};
use crate::app::App;
use crate::common::artifacts::ModelArtifacts;
use crate::common::misc::Folders;
use crate::domain::build_fields::BuildFields;
use crate::domain::host::HostRecord;
use crate::domain::runner::RunnerRow;
use crate::fleet::server_cells::ServerCells;
use crate::store::base::Document;
use rules::whole_folder::WholeRule;
use rules::{AppError, CellId, Coerce, WeightFormats};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// What follows a rename inside a store: the saved cells' words for their files, and who reads at a place.
mod rename;

/// Who names a listed model, for this disk's listing and a library's alike.
mod owners;

pub use owners::Owners;

/// The assemblies a deletion takes with its files (issue #271).
mod with_cells;

use with_cells::WithCells;

/// One place a saved slot names a model's path at, and its words around the path.
mod named_path;

use named_path::NamedPath;

/// The files a saved slot names in a text, and not in a field that holds a path of the library (#758).
mod texts;

pub(crate) use texts::BuildTexts;

#[cfg(test)]
mod tests;

/// The view.
pub struct ModelGc<'app> {
    app: &'app App,
}

/// What cells name, and who names it.
#[derive(Debug, Default)]
pub struct References {
    /// The paths named.
    pub refs: BTreeSet<String>,
    /// Who names each, as "host:cell" — the cell's machine and its own id (`rules::CellId`) — or "legacy" for the controller's own config.
    pub owners: BTreeMap<String, Vec<String>>,
    /// Who else may name a file: the cells with a text that can, and those texts (#758). What they name is asked by the file (`Owners`).
    said: Vec<(String, BuildTexts)>,
}

impl References {
    fn add(&mut self, value: Option<&Value>, owner: &str) {
        let word = Coerce::stripped(value);
        let rel = word.trim_start_matches('/');
        if rel.is_empty() {
            return;
        }
        self.refs.insert(rel.to_string());
        let owners = self.owners.entry(rel.to_string()).or_default();
        if !owners.iter().any(|said| said == owner) {
            owners.push(owner.to_string());
        }
    }
}

impl<'app> ModelGc<'app> {
    const BUSY_PHASES: [&'static str; 5] = ["resolving", "downloading", "loading", "starting", "running"];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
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
        let mut found = References::default();
        let (config, models_root) = self.launch();
        self.add_declared(&config, "legacy", &mut found);
        self.app.admin.read(|doc| {
            found.said.extend(self.texts(doc, &json!({"config": config.to_value()})).map(|texts| ("legacy".to_string(), texts)));
            for (id, slot) in Self::slots(doc) {
                self.add_slot(id, slot, &models_root, &mut found);
                found.said.extend(self.texts(doc, slot).map(|texts| (Self::owner_of(id, slot), texts)));
            }
        });
        found
    }

    /// The saved slots of `doc`, by their ids.
    fn slots(doc: &Document) -> impl Iterator<Item = (&String, &Value)> {
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(Value::as_object);
        slots.into_iter().flatten()
    }

    /// The files a cell's runner declares it reads (`RunnerRow::model_files`), added with who names them. The one place the GC reads that
    /// declaration: a list of the GC's own knew three fields for every runner, and the Engram and the meta of a live strata-ds set looked unused —
    /// the operator was offered to delete 103 GiB a running assembly reads (issue #215). A runner that declares none is read through the
    /// conservative stand-in (`RunnerRegistry::for_gc`): we do not know what it reads, so the files the config names are kept — an extra
    /// reference keeps a file, a missing one deletes a live one.
    fn add_declared(&self, config: &BuildFields, owner: &str, found: &mut References) {
        for named in self.declared(config) {
            found.add(Some(&json!(named.rel)), owner);
        }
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
            && Self::field_is_a_path(row, &settings)
        {
            out.extend(NamedPath::model_field(field, config.get(field), models_root));
        }
        out
    }

    /// Whether the model field of `row` holds a path in `config`: a word of a closed set (`models.choices`) is none, nor a word of its
    /// package's table, whose folders the slot names by the table (`add_slot`); a directory of the operator's own, where the table takes
    /// one, is.
    fn field_is_a_path(row: &RunnerRow, config: &BuildFields) -> bool {
        if !row.model_choices.is_empty() {
            return false;
        }
        row.table.is_none() || matches!(ModelTables::choose(row, config), Ok(Some(TablePick::Directory(_))))
    }

    /// How the GC names the cell of slot `id`: "host:cell", its machine — a "?" when the slot names none — and the id the slot is kept
    /// under. Not its port: a slot keeps none since 2026-11-07, the scout leases one for each run, so a cell named by its port was
    /// "host:?" for every cell, and `running_owners` found none of them reading on a machine that answers (issue #237).
    fn owner_of(id: &str, slot: &Value) -> String {
        let host = if Coerce::truthy(slot.get("hostId")) { Coerce::text(slot.get("hostId")) } else { "?".to_string() };
        format!("{host}:{id}")
    }

    /// What a slot names: its model, the files its runner declares, and the folders of the library its runner's table names for the word
    /// its field holds — every one a start reads, a companion's among them, whatever else the runner's field says (#437: a runner of a
    /// closed set of words read no table, and the folders of its weights looked unused). A cache of before is no cell's since #436: the
    /// clean-up offers it like any other.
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
        if let Some(model) = ModelTables::of(self.app.runners.for_config(&settings).row(), &settings) {
            for folder in model.places() {
                found.add(Some(&json!(folder)), &owner);
            }
        }
    }

    fn group_owners(owners: &BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (rel, who) in owners {
            let group = groups.entry(Self::part_group(rel)).or_default();
            for owner in who {
                if !group.contains(owner) {
                    group.push(owner.clone());
                }
            }
        }
        groups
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
        row.insert("sizeGb".to_string(), json!(Coerce::rounded(size as f64 / 1_073_741_824.0, 2)));
        let now = self.app.now();
        row.insert("ageDays".to_string(), json!(if mtime != 0 { ((now - mtime as f64) / 86400.0).floor() as i64 } else { 0 }));
        row.insert("referenced".to_string(), json!(!by.is_empty()));
        row.insert("referencedBy".to_string(), json!(by));
        row.insert("readBy".to_string(), json!(read_by));
        row.insert("group".to_string(), json!(rel));
        Value::Object(row)
    }

    /// Every GGUF and model folder under the models folder, flagged referenced or unused.
    pub fn list_unused(&self) -> Value {
        let models_dir = self.app.models_dir();
        if !models_dir.is_dir() {
            return json!({"ok": false, "path": models_dir.to_string_lossy(), "error": "models dir not found", "files": []});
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
        json!({"ok": true, "path": models_dir.to_string_lossy(), "files": files, "unusedCount": unused.len(), "unusedGb": Coerce::rounded(unused_bytes as f64 / 1_073_741_824.0, 1)})
    }

    /// Deletes the given relative paths, refusing anything outside the models folder. A file a saved assembly names is refused too, unless
    /// `withCells` is set: then the assemblies naming it go first (`WithCells::take`) and the file after them (issue #271). The answer
    /// names the assemblies it took, as `cells`.
    pub fn delete(&self, body: &Value) -> Result<Value, AppError> {
        let Some(paths) = body.get("files").and_then(Value::as_array).filter(|paths| !paths.is_empty()) else {
            return Err(AppError::new("files must be a non-empty list"));
        };
        let with_cells = Coerce::truthy(body.get("withCells"));
        let models_dir = self.app.models_dir();
        let root = std::fs::canonicalize(&models_dir).unwrap_or(models_dir);
        let found = self.references();
        let mut with = WithCells::of(&found);
        let folders: BTreeSet<String> = ModelTables::new(&self.app.runners).dirs(&root).into_iter().map(|(rel, _)| rel).collect();
        let formats = self.app.runners.weight_formats();
        let (mut deleted, mut freed) = (Vec::new(), 0);
        for said in paths {
            let word = Coerce::stripped(Some(said));
            let rel = word.trim_start_matches('/');
            let is_folder = folders.contains(rel.trim_end_matches('/'));
            // What the list above walks for, as a walk reads a name: its ending as written.
            if !formats.walked(rel) && !is_folder {
                return Err(AppError::new(format!("not a gguf or a known artifact folder: {rel}")));
            }
            let target: PathBuf = Resolved::under(&root, rel);
            if !target.starts_with(&root) {
                return Err(AppError::new(format!("path escapes the models dir: {rel}")));
            }
            // By the path it comes to as well: `a/../x.gguf` and `x/` are spellings of what a cell may name.
            let clean = target.strip_prefix(&root).map_or_else(|_| rel.to_string(), |inner| inner.to_string_lossy().into_owned());
            if with.names(rel) || with.names(&clean) {
                with.take(self.app, rel, &clean, with_cells)?;
            }
            let gone = if is_folder {
                let size = ModelArtifacts::folder_weight(&target).0;
                std::fs::remove_dir_all(&target).map(|()| size)
            } else {
                std::fs::metadata(&target).and_then(|meta| std::fs::remove_file(&target).map(|()| meta.size() as i64))
            };
            match gone {
                Ok(size) => {
                    deleted.push(rel.to_string());
                    freed += size;
                    // The folder goes with its last file (issue #259): the quant folder and the empty parents above it, up to the models
                    // root, as the other deletion paths do. Empty by what a folder holds — a file left in it, a `.part` of an interrupted
                    // download too, keeps it; a folder a cell reads from never empties here, its file is referenced and refused above.
                    if let Some(parent) = target.parent() {
                        Folders::prune_empty(parent, &root);
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(AppError::with_status(format!("delete failed for {rel}: {error}"), 500)),
            }
        }
        // The library quant is gone; its Strata work copies on the machines go with it (issue #2). Nothing deleted, nothing to cascade.
        let strata = if deleted.is_empty() {
            json!([])
        } else {
            crate::fleet::model_cache::ModelCache::of(self.app).delete_work_copies(&deleted)
        };
        Ok(
            json!({"ok": true, "deleted": deleted, "freedGb": Coerce::rounded(freed as f64 / 1_073_741_824.0, 2), "strata": strata, "cells": with.taken()}),
        )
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
        let nodes = record.get("llamaNodes").and_then(Value::as_array).into_iter().flatten();
        let node =
            nodes.filter(|node| node.is_object()).find(|node| ServerCells::node_cell(node).as_deref() == Some(cell.as_str()));
        node.is_some_and(|node| {
            Coerce::truthy(node.get("running"))
                || node.get("phase").and_then(Value::as_str).is_some_and(|phase| Self::BUSY_PHASES.contains(&phase))
        })
    }

    /// The cells READING these files right now, as "host:cell".
    pub fn holders(&self, rels: &[String]) -> Vec<String> {
        let found = self.references();
        let owners = Owners::of(&found);
        self.running_owners(rels.iter().flat_map(|rel| owners.of_file(rel)).collect()).into_iter().collect()
    }
}
