//! The model being read can differ from the one saved for the next start (#772).
//!
//! A machine names the files of a run, and of a start the file it was asked to bring. For the seconds in which it puts a command up it says the first letters of
//! that command in the place of the model, so nobody says what this start reads. The settings of the build say it as long as they are those it was started by.
//! Once others are saved, any model may be the one: each is in use until the machine says that the command runs, and what it reads (#793).

use super::{ModelGc, ModelTables, References, Shelf};
use crate::app::App;
use crate::config::shown::ShownLine;
use crate::domain::assembly::AssemblyFields;
use crate::fleet::deleted_runs::DeletedRuns;
use crate::fleet::server_cells::{AssemblyRuns, RunEngine};
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{Coerce, StorePath};
use serde_json::Value;
use std::path::Path;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// Only the parts of a machine's report that identify an active model. A heartbeat or a memory reading changes none of them.
#[derive(PartialEq)]
pub(super) struct Reported<'doc> {
    cell: String,
    owner: String,
    path: &'doc str,
    /// Its machine puts the process up, and `path` may be the beginning of a command.
    rises: bool,
    cache: [Option<&'doc str>; 2],
}

impl<'doc> Reported<'doc> {
    /// Of the last reports of the machines in `doc`, but for what one says no more (`DeletedRuns::is_past`).
    pub(super) fn in_doc(app: &'doc App, doc: &'doc Document) -> impl Iterator<Item = Self> {
        Topology::hosts_in(doc).into_iter().flatten().flat_map(move |(host, record)| {
            let folder = |cache: Option<&'doc Value>| cache?.get("dir")?.as_str();
            let cache = record.get("modelCache");
            let roots = [folder(cache), folder(cache.and_then(|cache| cache.get("work")))];
            let reads =
                move |(cell, node): &(String, &Value)| ModelGc::busy(node) && !DeletedRuns::is_past(app, doc, record, cell);
            AssemblyRuns::nodes(record).into_iter().filter(reads).flat_map(move |(cell, node)| {
                let rises = node.get("phase").and_then(Value::as_str) == Some("loading") && !Coerce::truthy(node.get("running"));
                ["modelPath", "mmprojPath", "specPath"].into_iter().filter_map(move |field| {
                    // absent-ok: a run that names no such file reads none, but for a start, whose model is asked about below.
                    let path = node.get(field).and_then(Value::as_str).map_or("", str::trim);
                    let rises = rises && field == "modelPath";
                    let owner = || format!("{host}:{cell}");
                    (rises || !path.is_empty()).then(|| Self { cell: cell.clone(), owner: owner(), path, rises, cache: roots })
                })
            })
        })
    }

    /// A path under either cache root names the same relative file in the library. A machine mounting the library
    /// elsewhere gives us only the end of the path. Prefer the longest match, so two authors' files stay distinct.
    fn relative(&self, shelf: &Shelf, models_root: &str) -> Option<String> {
        let path = StorePath::plain(self.path);
        if !path.starts_with('/') {
            return Some(path);
        }
        let roots = self.cache.into_iter().flatten().chain([models_root]).filter(|root| !root.is_empty());
        let relative = roots.filter_map(|root| Path::new(&path).strip_prefix(root).ok()?.to_str()).min_by_key(|rel| rel.len());
        relative.or_else(|| shelf.known_end(&path)).map(str::to_owned)
    }

    /// What the machines of `doc` read now, added to `found`.
    pub(super) fn add_all(app: &App, doc: &Document, models_root: &str, found: &mut References) {
        let tables = ModelTables::new(&app.runners);
        // absent-ok: where the settings a run began by are told by no table, no run is known to go on them.
        let fields = AssemblyFields::read(&app.runners).ok();
        for run in Reported::in_doc(app, doc) {
            let rel = run.relative(&found.shelf, models_root).filter(|rel| !rel.is_empty());
            let is_told = |rel: &String| !ShownLine::may_be_line(run.path) && found.shelf.knows(rel);
            if run.rises && !rel.as_ref().is_some_and(is_told) && !run.is_as_saved(doc, fields.as_ref()) {
                found.untold.insert(run.owner.clone());
            }
            for path in rel.iter().filter_map(|rel| tables.holding(rel)).chain(rel.clone()) {
                found.refs.insert(path.clone());
                found.reported.entry(path).or_default().push(run.owner.clone());
            }
        }
    }

    /// Whether the settings saved now are known to be those this run began by: they name what it reads.
    fn is_as_saved(&self, doc: &Document, fields: Option<&AssemblyFields>) -> bool {
        let slot = Topology::slots_in(doc).and_then(|slots| slots.get(&self.cell));
        fields.zip(slot).and_then(|(fields, slot)| RunEngine::restart_pending(doc, fields, slot)) == Some(false)
    }
}
