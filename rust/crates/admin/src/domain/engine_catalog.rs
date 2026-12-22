//! Engine groups describe the dictionary; only RunnerRegistry supplies executable integrations.

use super::comments::CommentFeeds;
use super::comments::subject::SubjectKind;
use super::engine_adds::EngineAdds;
use super::engine_icon::{EngineIcon, EngineIcons, IconGiven};
use super::engine_versions::VersionOffer;
use super::runner::{LinkedPackage, PackageFacts, RunnerRow};
use super::{param_entries::ParamEntries, runner::RunnerRegistry};
use crate::models::notes::ModelNotes;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

struct CatalogState {
    groups: Map<String, Value>,
    order: Vec<Value>,
}

impl CatalogState {
    fn value(self) -> Value {
        json!({"groups": self.groups, "order": self.order})
    }
}

/// The shared order and owner labels, with registry identities protected on every write.
pub struct EngineCatalog;

impl EngineCatalog {
    fn stored(doc: &Document) -> Result<CatalogState, AppError> {
        let value = doc.get("engineCatalog").cloned().unwrap_or_else(|| json!({"groups": {}, "order": []}));
        let stored = CatalogState {
            groups: value
                .get("groups")
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| AppError::new("stored engine catalog is unreadable"))?,
            order: value
                .get("order")
                .and_then(Value::as_array)
                .cloned()
                .ok_or_else(|| AppError::new("stored engine catalog is unreadable"))?,
        };
        if value.as_object().is_none_or(|fields| fields.len() != 2) {
            return Err(AppError::new("stored engine catalog has an unknown shape"));
        }
        if stored.groups.len() > 128 {
            return Err(AppError::new("engine catalog is too large"));
        }
        for (id, row) in &stored.groups {
            Self::id(id)?;
            if row.get("id").and_then(Value::as_str) != Some(id) {
                return Err(AppError::new("stored engine identity is unreadable"));
            }
            ParamEntries::text(row, "name", 80)?;
            Self::stored_note(row.get("note"))?;
        }
        let mut seen = std::collections::HashSet::new();
        for id in &stored.order {
            let id = id.as_str().ok_or_else(|| AppError::new("stored engine order is unreadable"))?;
            Self::id(id)?;
            if !seen.insert(id) {
                return Err(AppError::new("stored engine order has duplicates"));
            }
        }
        Ok(stored)
    }

    /// An engine's id: a group's here, a package's too (`runner::package`), for they are one space of ids — a package added later is
    /// the integration of the group already named so.
    pub(crate) fn id(id: &str) -> Result<(), AppError> {
        ParamEntries::id(id)?;
        if id != id.to_ascii_lowercase() {
            return Err(AppError::new("engine id must be lowercase"));
        }
        Ok(())
    }

    /// An engine's permanent id as the catalog keeps it, or the catalog's refusal of it: the one rule an engine's comments are keyed by
    /// (issue #226), so a feed and a catalog row can never name one engine two ways.
    pub fn identity(id: &str) -> Result<String, AppError> {
        Self::id(id)?;
        Ok(id.to_string())
    }

    /// Whether the caravan knows engine `id` now: a registered runner, a package added by link (#224), or a group of the catalog (issue
    /// #226). A group taken out of the catalog, or a package out of the caravan, is known no longer; what is kept about it by its id — its
    /// comments — stays all the same, and is read again when it comes back under that id.
    pub fn knows(doc: &Document, registry: &RunnerRegistry, id: &str) -> Result<bool, AppError> {
        let linked = EngineAdds::linked(doc, registry)?;
        Ok(registry.knows(id) || linked.get(id).is_some() || Self::stored(doc)?.groups.contains_key(id))
    }

    /// The note a put states (issue #52): `None` when the body states none — a rename keeps what is kept; `Some("")` when it takes the
    /// note away; the cleaned text otherwise. Anything but text is a refusal, not a guess.
    fn note(value: Option<&Value>) -> Result<Option<String>, AppError> {
        match value {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(ModelNotes::cleaned(text, ModelNotes::LIMIT)?)),
            Some(_) => Err(AppError::new("engine note must be text")),
        }
    }

    /// A stored note is cleaned text or absent: non-empty, bounded, no carriage returns left, no surrounding whitespace.
    fn stored_note(note: Option<&Value>) -> Result<(), AppError> {
        let Some(note) = note else {
            return Ok(());
        };
        let bad = note.as_str().is_none_or(|text| {
            text.is_empty() || text.chars().count() > ModelNotes::LIMIT || Coerce::strip(text) != text || text.contains('\r')
        });
        if bad {
            return Err(AppError::new("stored engine note is unreadable"));
        }
        Ok(())
    }

    /// The owner's note, said only when there is one (issue #52): no note is no key, never an empty text.
    fn say_note(row: &mut Value, groups: &Map<String, Value>, id: &str) {
        if let Some(note) = groups.get(id).and_then(|group| group.get("note")) {
            Coerce::put(row, "note", note.clone());
        }
    }

    /// Whether the start of engine `id` takes the operator's own words (`EXTRA_ARGS`): its runner says it of itself
    /// (`Runner::takes_extra_args`) — a runner of the program, or of a package added by link by the reading last made (#322, #398: a
    /// package's line takes them where it says `{extra}`). No for an engine no runner starts: the stand-in takes none.
    pub fn raw_args(registry: &RunnerRegistry, id: &str) -> bool {
        registry.get(id).takes_extra_args()
    }

    /// Every integration, including one without dictionary carriers, and every user group — each row with the number of comments the
    /// owner left about that engine (#339), so the board's list draws its mark of comments from the request that draws the row. A row
    /// whose feed of comments does not read says why instead of a number; the other rows keep theirs.
    pub fn list(doc: &Document, registry: &RunnerRegistry) -> Result<Value, AppError> {
        let mut rows = Self::rows(doc, registry)?;
        let ids = rows.iter().filter_map(|row| row.get("id").and_then(Value::as_str)).collect::<Vec<_>>();
        let tally = CommentFeeds::tally(doc, SubjectKind::Engine, &ids);
        for row in &mut rows {
            // Every row this file builds has an id; one without it names no subject, so it is told nothing.
            let id = row.get("id").and_then(Value::as_str).map(str::to_string);
            if let Some(id) = id.as_deref() {
                tally.tell(id, row);
            }
        }
        Ok(json!({"ok": true, "engines": rows}))
    }

    /// Typed rows for dictionary consumers, without serializing and indexing the endpoint answer: every engine of the registry, then every
    /// package added by link (#224), then every user group. An engine's row says whether it is added — `false`, or the set's entry — and,
    /// for an engine the caravan installs, its licence, the version a scout installs (none where its package says no source), the versions
    /// its package offers beside it (#306, `VersionOffer`) and whether a package of the catalog stands behind it; an engine next to the
    /// cells (Ollama, LM Studio) is the user's own and says none of them.
    pub fn rows(doc: &Document, registry: &RunnerRegistry) -> Result<Vec<Value>, AppError> {
        let stored = Self::stored(doc)?;
        let groups = &stored.groups;
        let added = EngineAdds::set(doc)?;
        let mut rows: Vec<Value> = registry.all().map(|r| Self::runner_row(doc, r.row(), registry, groups, &added)).collect();
        let linked = EngineAdds::linked_of(&added, registry);
        rows.extend(linked.all().map(|package| Self::linked_row(doc, registry, package, groups, &added)));
        for (id, row) in groups {
            if !rows.iter().any(|r| r.get("id").and_then(Value::as_str) == Some(id)) {
                let mut said = json!({"id": id, "name": row.get("name"), "icon": "", "registered": false, "arguments": false});
                EngineIcons::say(doc, id, &mut said, || None);
                Self::say_note(&mut said, groups, id);
                rows.push(said);
            }
        }
        let order = &stored.order;
        // New integrations join the end, without replacing the operator's saved order.
        rows.sort_by_key(|row| order.iter().position(|id| row.get("id") == Some(id)).unwrap_or(order.len()));
        Ok(rows)
    }

    /// A runner's row: its id, its name and words, and where it stands with the caravan.
    fn runner_row(
        doc: &Document,
        row: &RunnerRow,
        registry: &RunnerRegistry,
        groups: &Map<String, Value>,
        added: &Map<String, Value>,
    ) -> Value {
        let mut said = json!({"id": row.id, "name": groups.get(row.id).and_then(|v| v.get("name")),
            "labelKey": row.label_key, "icon": "", "registered": true,
            "arguments": Self::raw_args(registry, row.id)});
        if !row.engine_cell {
            let facts = registry.catalog_facts(row.id);
            if let Some(facts) = facts {
                facts.say_words(&mut said);
                facts.say_jobs(&mut said);
            }
            Coerce::put(&mut said, "package", json!(facts.map(|_| "catalog")));
            Coerce::put(&mut said, "license", json!(facts.and_then(|facts| facts.license.as_deref())));
            // The models' licence the window that adds the engine shows beside its own, before anybody agrees (#715).
            Coerce::put(&mut said, "licenseModels", json!(facts.and_then(|facts| facts.license_models.as_deref())));
            Coerce::put(&mut said, "version", json!(facts.and_then(PackageFacts::version)));
            Coerce::put(&mut said, "versions", facts.map_or(Value::Null, VersionOffer::said));
            Coerce::put(&mut said, "added", EngineAdds::said(added, row.id));
        }
        Self::say_runner_icon(doc, registry, row.id, &mut said);
        Self::say_note(&mut said, groups, row.id);
        row.say_note_key(&mut said);
        said
    }

    /// A package added by link's row: its words of its own, its jobs and its licence, and whether its start takes the operator's words
    /// (`raw_args`: a fork of llama.cpp's does, a start line's where it says `{extra}`, #398); a package that does not read any more says
    /// why, and nothing it can no longer be taken to say.
    fn linked_row(
        doc: &Document,
        registry: &RunnerRegistry,
        package: &LinkedPackage,
        groups: &Map<String, Value>,
        added: &Map<String, Value>,
    ) -> Value {
        let id = package.id.as_str();
        let mut said = json!({"id": id, "name": groups.get(id).and_then(|v| v.get("name")), "registered": false, "package": "link",
            "arguments": Self::raw_args(registry, id)});
        match &package.reading {
            Ok(facts) => {
                facts.say_words(&mut said);
                // A linked catalog row has always supplied about, even when the package leaves it out.
                if let Some(words) = said.get_mut("words") {
                    Coerce::put(words, "about", facts.about.json());
                }
                facts.say_jobs(&mut said);
                Coerce::put(&mut said, "license", json!(facts.license));
                Coerce::put(&mut said, "version", json!(facts.version()));
                Coerce::put(&mut said, "versions", VersionOffer::said(facts));
            }
            Err(refusal) => Coerce::put(&mut said, "unreadable", json!(refusal.to_string())),
        }
        EngineIcons::say(doc, id, &mut said, || {
            let facts = package.reading.as_ref().ok()?;
            let image = added.get(id).and_then(EngineIcons::linked_image);
            image.or_else(|| EngineIcon::package(facts))
        });
        Coerce::put(&mut said, "added", EngineAdds::said(added, id));
        Self::say_note(&mut said, groups, id);
        said
    }

    /// Names are editable; executable identity remains the registry's, never a name-match guess. The owner's note (issue #52) is kept by
    /// the Permanent ID: a put that states no note keeps it, so a rename cannot erase it; a stated note replaces it, an empty one takes it away.
    /// The icon comes ready (#723): whoever calls this has read the body's field, fetched what an address pointed at and made the
    /// picture to size, so that nothing slow happens while the state is locked.
    pub fn put(doc: &mut Document, registry: &RunnerRegistry, row: &Value, icon: IconGiven) -> Result<Value, AppError> {
        let id = row.get("id").and_then(Value::as_str).ok_or_else(|| AppError::new("engine id required"))?;
        Self::id(id)?;
        let name = ParamEntries::text(row, "name", 80)?;
        let stated = Self::note(row.get("note"))?;
        let mut stored = Self::stored(doc)?;
        let groups = &mut stored.groups;
        if !groups.contains_key(id) && groups.len() >= 128 {
            return Err(AppError::new("engine catalog is full"));
        }
        if groups.iter().any(|(other, group)| {
            other != id && group.get("name").and_then(Value::as_str).is_some_and(|s| s.to_lowercase() == name.to_lowercase())
        }) {
            return Err(AppError::new("engine name is already in the catalog"));
        }
        let kept = groups.get(id).and_then(|group| group.get("note")).and_then(Value::as_str);
        let note = stated.as_deref().or(kept).filter(|text| !text.is_empty()).map(str::to_string);
        let mut entry = json!({"id": id, "name": name});
        if let Some(note) = note {
            Coerce::put(&mut entry, "note", json!(note));
        }
        groups.insert(id.into(), entry);
        icon.store(doc, id);
        doc.insert("engineCatalog".into(), stored.value());
        Self::list(doc, registry)
    }

    /// The registry's mark rows with the owner's note joined by Permanent ID (issue #52): the pages that draw a model's engine marks read
    /// the note from the same rows, without a catalog reading of their own. The note lives once, with the catalog entry; this only joins it.
    pub fn mark_rows(doc: &Document, registry: &RunnerRegistry) -> Result<Value, AppError> {
        let stored = Self::stored(doc)?;
        let mut rows = registry.marks_json();
        if let Some(list) = rows.as_array_mut() {
            for row in list {
                let id = row.get("id").and_then(Value::as_str).map(str::to_string);
                if let Some(id) = id {
                    Self::say_runner_icon(doc, registry, &id, row);
                    Self::say_note(row, &stored.groups, &id);
                }
            }
        }
        Ok(rows)
    }

    /// Keep state and launch-set runner rows on the same resolved icon as the catalog and model marks.
    pub fn runner_rows(doc: &Document, registry: &RunnerRegistry) -> Value {
        let mut rows = registry.registry_json();
        for row in rows.as_array_mut().into_iter().flatten() {
            if let Some(id) = row.get("id").and_then(Value::as_str).map(str::to_string) {
                Self::say_runner_icon(doc, registry, &id, row);
            }
        }
        rows
    }

    fn say_runner_icon(doc: &Document, registry: &RunnerRegistry, id: &str, row: &mut Value) {
        EngineIcons::say(doc, id, row, || match registry.catalog_facts(id) {
            Some(facts) => EngineIcon::package(facts),
            None => EngineIcon::emoji(registry.get(id).row().icon),
        });
    }

    /// A complete permutation, so stale pages cannot silently erase another editor's new group.
    pub fn order(doc: &mut Document, registry: &RunnerRegistry, ids: &Value) -> Result<Value, AppError> {
        let rows = Self::rows(doc, registry)?;
        let ids = ids.as_array().ok_or_else(|| AppError::new("engine order must be a list"))?;
        let mut seen = std::collections::HashSet::new();
        if ids.len() != rows.len()
            || ids
                .iter()
                .any(|id| !id.as_str().is_some_and(|word| seen.insert(word)) || !rows.iter().any(|row| row.get("id") == Some(id)))
        {
            return Err(AppError::new("engine catalog changed: reload before saving its order"));
        }
        let mut stored = Self::stored(doc)?;
        stored.order = ids.clone();
        doc.insert("engineCatalog".into(), stored.value());
        Self::list(doc, registry)
    }

    /// Remove only a user group and its carrier bindings; meanings and saved values survive. A package added by link leaves the caravan
    /// by its own door (`EngineAdds::remove`), which forgets it here too.
    pub fn remove(doc: &mut Document, registry: &RunnerRegistry, id: &str) -> Result<Value, AppError> {
        Self::id(id)?;
        if registry.all().any(|r| r.row().id == id) {
            return Err(AppError::new("a registered engine integration cannot be deleted"));
        }
        if EngineAdds::linked(doc, registry)?.get(id).is_some() {
            return Err(AppError::with_status("an engine added by link leaves the caravan by /api/engines/remove", 409));
        }
        Self::forget(doc, id)?;
        EngineIcons::put(doc, id, None);
        Self::list(doc, registry)
    }

    /// Remove a linked package's catalog label and order, retaining its operator mappings across re-add.
    pub fn detach_package(doc: &mut Document, id: &str) -> Result<(), AppError> {
        let mut stored = Self::stored(doc)?;
        stored.groups.shift_remove(id);
        stored.order.retain(|word| word != id);
        doc.insert("engineCatalog".into(), stored.value());
        Ok(())
    }

    /// Engine `id` forgotten by the catalog: its name and notes, its place in the order, and every carrier of /params bound to it.
    pub(crate) fn forget(doc: &mut Document, id: &str) -> Result<(), AppError> {
        let mut stored = Self::stored(doc)?;
        let mut entries = doc.get("paramEntries").cloned().unwrap_or_else(|| json!({}));
        let entries_map = entries.as_object_mut().ok_or_else(|| AppError::new("stored paramEntries is unreadable"))?;
        let mut bindings = doc.get("paramBindings").cloned().unwrap_or_else(|| json!({}));
        let bindings_map = bindings.as_object_mut().ok_or_else(|| AppError::new("stored parameter bindings are unreadable"))?;
        bindings_map.retain(|_, row| row.get("runner").and_then(Value::as_str) != Some(id));
        for entry in entries_map.values_mut() {
            if let Some(carriers) = entry.get_mut("carriers").and_then(Value::as_object_mut) {
                carriers.shift_remove(id);
            }
        }
        stored.groups.shift_remove(id);
        stored.order.retain(|word| word != id);
        doc.insert("engineCatalog".into(), stored.value());
        if doc.contains_key("paramEntries") {
            doc.insert("paramEntries".into(), entries);
        }
        if doc.contains_key("paramBindings") {
            doc.insert("paramBindings".into(), bindings);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "engine_catalog_tests.rs"]
mod tests;
