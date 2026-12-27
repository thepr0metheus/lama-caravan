//! Engine groups describe the dictionary; only RunnerRegistry supplies executable integrations.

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

/// The owner's labels, with registry identities protected on every write, and the order of the engines saved while a page set it: read
/// still, by the windows that offer engines, and written by nobody (#760).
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
            if row.get("name").is_some() {
                ParamEntries::text(row, "name", 80)?;
            }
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

    /// Every integration, including one without dictionary carriers, and every user group.
    pub fn list(doc: &Document, registry: &RunnerRegistry) -> Result<Value, AppError> {
        Ok(json!({"ok": true, "engines": Self::rows(doc, registry)?}))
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

    /// Names are editable; executable identity remains the registry's, never a name-match guess. The owner's name and note (issue #52) are
    /// kept by the Permanent ID: a put that states one of them leaves the other as it is; an empty note takes the note away. An engine nobody
    /// named has no name here (#787): every page calls it by its own word, in its own language, and an engine that starts by an engine ID's
    /// own line is known to that ID alone, so no id is refused for it. The icon comes ready (#723): whoever calls this has read the body's
    /// field, fetched what an address pointed at and made the picture to size, so that nothing slow happens while the state is locked.
    pub fn put(doc: &mut Document, registry: &RunnerRegistry, row: &Value, icon: IconGiven) -> Result<Value, AppError> {
        let id = row.get("id").and_then(Value::as_str).ok_or_else(|| AppError::new("engine id required"))?;
        Self::id(id)?;
        let name = row.get("name").filter(|name| !name.is_null()).map(|_| ParamEntries::text(row, "name", 80)).transpose()?;
        let note = Self::note(row.get("note"))?;
        let mut stored = Self::stored(doc)?;
        let groups = &mut stored.groups;
        if !groups.contains_key(id) && groups.len() >= 128 {
            return Err(AppError::new("engine catalog is full"));
        }
        if let Some(name) = name.as_deref().map(str::to_lowercase)
            && groups.iter().any(|(other, group)| {
                other != id && group.get("name").and_then(Value::as_str).is_some_and(|s| s.to_lowercase() == name)
            })
        {
            return Err(AppError::new("engine name is already in the catalog"));
        }
        let mut entry = json!({"id": id});
        for (field, stated) in [("name", name), ("note", note)] {
            let kept = || groups.get(id)?.get(field)?.as_str().map(str::to_string);
            if let Some(text) = stated.or_else(kept).filter(|text| !text.is_empty()) {
                Coerce::put(&mut entry, field, json!(text));
            }
        }
        icon.store(doc, id);
        // An entry is what the owner said of the engine: where nothing of it is left, there is none.
        if entry.as_object().is_some_and(|said| said.len() > 1) || EngineIcons::get(doc, id).is_some() {
            groups.insert(id.into(), entry);
        } else {
            groups.shift_remove(id);
        }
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
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
#[path = "engine_catalog_tests.rs"]
mod tests;
