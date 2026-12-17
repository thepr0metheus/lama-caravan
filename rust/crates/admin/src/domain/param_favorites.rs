//! One ordered set of alias IDs. The legacy field API translates at the boundary.

use super::{
    aliases::{AliasMeaning, LegacyFields, ready::ReadyAliasesTable},
    param_entries::ParamEntries,
    runner::RunnerRegistry,
};
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Value, json};

/// The controller-wide favorites and their legacy field projection.
pub struct ParamFavorites;

impl ParamFavorites {
    const KEY: &'static str = "paramFavorites";
    const LEGACY: &'static str = "favFields";

    fn words(value: Option<&Value>) -> impl Iterator<Item = &str> {
        value.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
    }

    fn alias_exists(doc: &Document, id: &str) -> bool {
        doc.get("paramEntries").and_then(|rows| rows.get(id)).and_then(|row| row.get("id")).and_then(Value::as_str) == Some(id)
            || (!doc.contains_key("paramEntries")
                && id != rules::AliasRole::AllExpertsInRam.id()
                && ReadyAliasesTable::get().is_ok_and(|rows| rows.by_key(id).is_some()))
    }

    /// The alias of `doc` that a legacy field's favorite means (`LegacyFields`), by its meaning (`AliasMeaning`): none where none is there.
    fn alias_for(doc: &Document, meaning: &str) -> Option<String> {
        AliasMeaning::alias_of(doc, meaning).or_else(|| Self::alias_exists(doc, meaning).then(|| meaning.to_string()))
    }

    fn push(ids: &mut Vec<String>, id: &str) {
        if !ids.iter().any(|kept| kept == id) {
            ids.push(id.to_string());
        }
    }

    /// Current alias IDs, in favorites order. Old documents fall back to their legacy fields.
    pub fn list(doc: &Document, registry: &RunnerRegistry) -> Vec<String> {
        let mut ids = Vec::new();
        if let Some(stored) = doc.get(Self::KEY) {
            for id in Self::words(Some(stored)) {
                if Self::alias_exists(doc, id) {
                    Self::push(&mut ids, id);
                }
            }
        } else {
            for field in Self::words(doc.get(Self::LEGACY)) {
                for id in LegacyFields::favorites(registry, field).filter_map(|meaning| Self::alias_for(doc, meaning)) {
                    Self::push(&mut ids, &id);
                }
            }
        }
        ids
    }

    /// Read legacy fields once and keep the result before an alias can be renamed or removed.
    pub fn migrate(doc: &mut Document, registry: &RunnerRegistry) {
        if !doc.contains_key(Self::KEY) {
            let ids = Self::list(doc, registry);
            if !ids.is_empty() {
                doc.insert(Self::KEY.into(), json!(ids));
            }
        }
    }

    /// Set membership under the document lock. A retry or another caller setting the same state is idempotent.
    pub fn set(doc: &mut Document, registry: &RunnerRegistry, id: &str, starred: bool) -> Result<Vec<String>, AppError> {
        ParamEntries::id(id)?;
        if !Self::alias_exists(doc, id) {
            return Err(AppError::with_status("unknown parameter alias", 404));
        }
        let mut ids = Self::list(doc, registry);
        if starred {
            Self::push(&mut ids, id);
        } else {
            ids.retain(|kept| kept != id);
        }
        doc.insert(Self::KEY.into(), json!(ids));
        Ok(ids)
    }

    /// Forget the star when its alias is removed.
    pub fn remove(doc: &mut Document, id: &str) {
        if let Some(ids) = doc.get_mut(Self::KEY).and_then(Value::as_array_mut) {
            ids.retain(|kept| kept != id);
        }
    }

    /// Legacy consumers keep fields without aliases and their preferred spelling for mapped favorites.
    pub fn fields(doc: &Document, registry: &RunnerRegistry) -> Vec<String> {
        let ids = Self::list(doc, registry);
        let mut fields = Vec::new();
        for field in Self::words(doc.get(Self::LEGACY)) {
            let mut aliases = LegacyFields::favorites(registry, field).peekable();
            if aliases.peek().is_none()
                || aliases.any(|meaning| ids.iter().any(|kept| AliasMeaning::in_doc(doc, kept) == meaning))
            {
                Self::push(&mut fields, field);
            }
        }
        for id in &ids {
            let meaning = AliasMeaning::in_doc(doc, id);
            if fields.iter().any(|field| LegacyFields::favorites(registry, field).any(|alias| alias == meaning)) {
                continue;
            }
            if let Some(field) = LegacyFields::favorite_field(registry, meaning) {
                Self::push(&mut fields, field);
            }
        }
        fields
    }

    /// Full replacement is retained for old clients. Aliases without config fields cannot be reached through that API.
    pub fn replace_fields(doc: &mut Document, registry: &RunnerRegistry, fields: &[String]) {
        let current = Self::list(doc, registry);
        let mut ids = Vec::new();
        for field in fields {
            for id in LegacyFields::favorites(registry, field).filter_map(|meaning| Self::alias_for(doc, meaning)) {
                Self::push(&mut ids, &id);
            }
        }
        for id in current {
            if LegacyFields::favorite_field(registry, AliasMeaning::in_doc(doc, &id)).is_none() {
                Self::push(&mut ids, &id);
            }
        }
        doc.insert(Self::KEY.into(), json!(ids));
        doc.insert(Self::LEGACY.into(), json!(fields));
    }
}
