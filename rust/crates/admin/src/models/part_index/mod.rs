//! The selected original, once per file identity. Names never enter the model list, a heartbeat or the public preview.
mod catalog;
mod source;
pub(super) use catalog::CatalogParts;
#[cfg(test)]
pub(crate) mod tests;

use super::{basalt_header::BasaltHeader, gguf_header::GgufHeader, model_list::ModelList};
use crate::{app::App, domain::aliases::AliasPart};
use rules::AppError;
use serde_json::{Value, json};
use source::Source;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// One bounded, private index per whole model. None is an unreadable header; an empty index is a successful reading.
#[derive(Default)]
pub(crate) struct PartIndex {
    // GGUF spans partition each shard. Pack sections have a physical start and can overlap.
    pieces: Vec<(String, u64, Option<u64>)>,
    names: usize,
    // Local shard boundaries for the catalogue. Never part of the scout protocol.
    ends: Vec<usize>,
}

type Entry = (String, Option<Arc<PartIndex>>);

/// Process-local, beside HeaderMemory. A restart forgets all old formats. No lock spans a file read or a probe.
#[derive(Default)]
pub(super) struct PartCache(Mutex<Vec<Entry>>);

impl PartCache {
    fn snapshot(&self) -> Vec<Entry> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn remember(&self, stamp: &str, index: Option<PartIndex>) -> Option<Arc<PartIndex>> {
        let index = index.map(Arc::new);
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|(key, _)| key != stamp);
        if entries.len() >= 8 {
            entries.remove(0);
        }
        entries.push((stamp.to_string(), index.clone()));
        index
    }
}

impl PartIndex {
    const VERSION: u64 = 3;
    pub(super) const MAX_NAME: usize = 1024;
    pub(super) const MAX_NAMES: usize = 4 << 20;
    const MAX_PIECES: usize = 1 << 16;

    pub(super) fn push(&mut self, name: String, bytes: u64) -> Option<()> {
        self.add(name, bytes, None)
    }

    /// BASALTMF v2's kSectionAlign (model_format.hpp). The loader accepts overlapping aligned sections.
    pub(super) fn section(&mut self, name: String, offset: u64, bytes: u64) -> Option<()> {
        const ALIGN: u64 = 2 << 20;
        if offset == 0 || !offset.is_multiple_of(ALIGN) {
            return None;
        }
        offset.checked_add(bytes)?;
        self.add(name, bytes, Some(offset))
    }

    fn add(&mut self, name: String, bytes: u64, start: Option<u64>) -> Option<()> {
        if self.pieces.first().is_some_and(|(_, _, first)| first.is_some() != start.is_some()) {
            return None;
        }
        let names = self.names.checked_add(name.len())?;
        if names > Self::MAX_NAMES
            || self.pieces.len() >= Self::MAX_PIECES
            || name.is_empty()
            || name.len() > Self::MAX_NAME
            || name.contains(char::REPLACEMENT_CHARACTER)
        {
            return None;
        }
        self.names = names;
        self.pieces.push((name, bytes, start));
        Some(())
    }

    fn size(&self, part: &AliasPart) -> Value {
        self.union(&[part])
    }

    /// Each physical segment contributes once, even to an overlapping set of masks.
    pub(crate) fn union(&self, parts: &[&AliasPart]) -> Value {
        self.selection(&parts.iter().map(|&part| (part, None)).collect::<Vec<_>>())
    }

    /// --n-cpu-moe selects the first block numbers, not the first tensors in file order.
    /// An empty prefix of a measured expert set is a known zero. An unnumbered match is unknown.
    pub(crate) fn selection(&self, parts: &[(&AliasPart, Option<u32>)]) -> Value {
        Self::weigh(&self.pieces, parts)
    }

    fn weigh(spans: &[(String, u64, Option<u64>)], parts: &[(&AliasPart, Option<u32>)]) -> Value {
        let mut pieces = 0;
        let mut matched = false;
        let mut total = Some(0_u64);
        let mut sections = Vec::new();
        for (name, bytes, start) in spans {
            let mut selected = false;
            for &(part, limit) in parts {
                if !part.includes(name) {
                    continue;
                }
                matched = true;
                if let Some(limit) = limit {
                    let block =
                        name.strip_prefix("blk.").and_then(|s| s.split_once('.')).and_then(|(n, _)| n.parse::<u32>().ok());
                    let Some(block) = block.filter(|_| start.is_none()) else { return Value::Null };
                    selected |= block < limit;
                } else {
                    selected = true;
                }
            }
            if selected {
                pieces += 1;
                if let Some(start) = start {
                    // section() checked the end, including on the private wire.
                    sections.push((*start, start + bytes));
                } else {
                    total = total.and_then(|sum| sum.checked_add(*bytes));
                }
            }
        }
        sections.sort_unstable();
        let mut covered = 0;
        for (start, end) in sections {
            let extra = end.saturating_sub(covered.max(start));
            total = total.and_then(|sum| sum.checked_add(extra));
            covered = covered.max(end);
        }
        json!({"pieces":pieces,"bytes":total.filter(|_| matched)})
    }

    /// The child only sends names when none of the controller's held identities matches.
    pub(super) fn probe(root: &Path, rel: &str, known: &[&str]) -> Value {
        let Some(source) = Source::at(root, rel) else { return Value::Null };
        let mut answer = json!({"version":Self::VERSION, "stamp":source.stamp});
        if !known.contains(&source.stamp.as_str()) {
            rules::Coerce::put(&mut answer, "pieces", json!(source.read().map(|index| index.pieces)));
        }
        answer
    }

    fn library(cache: &PartCache, held: &[Entry], answer: &Value) -> Option<Arc<Self>> {
        if answer.get("version")?.as_u64()? != Self::VERSION {
            return None;
        }
        let stamp = answer.get("stamp")?.as_str()?;
        if stamp.len() != 64 || !stamp.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        if let Some((_, hit)) = held.iter().find(|(key, _)| key == stamp) {
            return hit.clone();
        }
        let pieces = answer.get("pieces")?;
        if pieces.is_null() {
            return cache.remember(stamp, None);
        }
        let mut index = Self::default();
        for pair in pieces.as_array()? {
            let [name, bytes, start] = pair.as_array()?.as_slice() else { return None };
            let (name, bytes) = (name.as_str()?.to_string(), bytes.as_u64()?);
            if start.is_null() {
                index.push(name, bytes)?;
            } else {
                index.section(name, start.as_u64()?, bytes)?;
            }
        }
        cache.remember(stamp, Some(index))
    }

    /// Validate before any header or size lookup. A remote or missing file can still be unknown.
    pub(crate) fn safe(root: &Path, rel: &str) -> Result<(), AppError> {
        if !Source::valid(rel) {
            return Err(AppError::new("placement requires a relative library file")
                .said("trainRelative", std::iter::empty::<(&str, &str)>()));
        }
        let mut path = root.to_path_buf();
        for component in rel.split('/') {
            path.push(component);
            if path.symlink_metadata().is_ok_and(|meta| meta.is_symlink()) {
                return Err(
                    AppError::new("placement cannot follow model links").said("trainLinks", std::iter::empty::<(&str, &str)>())
                );
            }
        }
        Ok(())
    }

    /// A single snapshot for all masks, only for files in the model catalogue.
    pub(crate) fn for_plan(app: &App, rel: &str) -> Option<Arc<Self>> {
        if !Source::valid(rel) || app.runners.weight_formats().of_name(rel).is_none() {
            return None;
        }
        Self::selected(app, rel)
    }

    fn local(app: &App, source: &Source<'_>) -> Option<Arc<Self>> {
        let cache = &app.header_memory.parts;
        if let Some((_, hit)) = cache.snapshot().into_iter().find(|(key, _)| key == &source.stamp) {
            return hit;
        }
        cache.remember(&source.stamp, source.read())
    }

    fn selected(app: &App, rel: &str) -> Option<Arc<Self>> {
        let root = app.models_dir();
        if Source::checked(&root, rel).is_some() {
            return Self::local(app, &Source::at(&root, rel)?);
        }
        let cache = &app.header_memory.parts;
        let held = cache.snapshot();
        // A scout's cache is a copy. Its path or a size-only report (including from an older scout)
        // is never authority to open a file or to claim that an old reading still applies.
        let locations = ModelList::locations(app, false);
        let (_, store, _) = locations.library_entries().find(|(name, _, _)| name.as_str() == rel)?;
        let known: Vec<_> = held.iter().map(|(key, _)| key.as_str()).collect();
        let answer = app.store_memory.probe().part_index(&store.root, rel, &known);
        Self::library(cache, &held, &answer)
    }

    /// A weight file relative to the configured models folder or a listed library file, never a host path.
    pub(crate) fn measure(app: &App, rel: &str, part: &AliasPart) -> Result<Value, AppError> {
        if !Source::valid(rel) || app.runners.weight_formats().of_name(rel).is_none() {
            return Err(AppError::new("modelPath must be a relative model file name"));
        }
        Ok(Self::selected(app, rel).map_or_else(|| json!({"pieces":null,"bytes":null}), |index| index.size(part)))
    }
}
