//! The model being read can differ from the one saved for the next start (#772).

use super::{ModelGc, ModelTables, References, Shelf};
use crate::app::App;
use crate::fleet::deleted_runs::DeletedRuns;
use crate::fleet::server_cells::AssemblyRuns;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::StorePath;
use serde_json::Value;
use std::path::Path;

/// Only the parts of a machine's report that identify an active model. A heartbeat or a memory reading changes none of them.
#[derive(PartialEq)]
pub(super) struct Reported<'doc> {
    owner: String,
    path: &'doc str,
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
                ["modelPath", "mmprojPath", "specPath"].into_iter().filter_map(move |field| {
                    let path = node.get(field)?.as_str()?.trim();
                    (!path.is_empty()).then(|| Self { owner: format!("{host}:{cell}"), path, cache: roots })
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

    pub(super) fn add(self, found: &mut References, models_root: &str, tables: &ModelTables) {
        let Some(rel) = self.relative(&found.shelf, models_root).filter(|rel| !rel.is_empty()) else { return };
        for path in tables.holding(&rel).into_iter().chain([rel]) {
            found.refs.insert(path.clone());
            found.reported.entry(path).or_default().push(self.owner.clone());
        }
    }
}
