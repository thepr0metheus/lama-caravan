//! The engines of the catalog one repository is (#224): a link to Strata's repository is Strata and Strata · DeepSeek. A look reads one
//! of them — the one the person chose, else the first in the catalog's order that is not in the caravan yet, else the first — and says
//! them all as the page offers them: each by its name, what it is, its version, and whether it is in the caravan already. One is added at
//! a time: each has its licence and its consent.

use super::super::engine_adds::EngineAdds;
use super::super::engine_catalog::EngineCatalog;
use super::super::runner::{PackageFacts, RunnerRegistry};
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Map, Value, json};

/// The engines a link is, and the one a look reads.
pub struct EngineChoice {
    /// The engines of the catalog made in the repository, in the catalog's order; none for a repository the catalog does not know.
    ids: Vec<String>,
    /// The one read; none when there is none to read.
    read: Option<String>,
    /// The set of engines added to the caravan, as the choice was made.
    set: Map<String, Value>,
    rows: Vec<Value>,
}

impl EngineChoice {
    /// The engines made in the repository `url`, in the order of the catalog's rows (`EngineCatalog::rows`: the operator's order, the
    /// ones he did not place at its end), and the one to read: `chosen`, which must be one of them; when none is chosen, the first not
    /// added, else the first. Refused: a `chosen` that is no engine of the catalog (404), or one not made in this repository (409).
    pub fn of(doc: &Document, registry: &RunnerRegistry, url: &str, chosen: &str) -> Result<Self, AppError> {
        let rows = EngineCatalog::rows(doc, registry)?;
        let place = |id: &str| rows.iter().position(|row| row.get("id").and_then(Value::as_str) == Some(id));
        let mut ids: Vec<String> = registry.catalog_by_link(url).into_iter().map(str::to_string).collect();
        // absent-ok: every engine of the catalog has its row; one with none would go after those that have.
        ids.sort_by_key(|id| place(id).unwrap_or(usize::MAX));
        let set = EngineAdds::set(doc)?;
        let read = if chosen.is_empty() {
            ids.iter().find(|id| !set.contains_key(*id)).or(ids.first()).cloned()
        } else if ids.iter().any(|id| id == chosen) {
            Some(chosen.to_string())
        } else if registry.catalog_facts(chosen).is_some() {
            return Err(AppError::with_status(format!("{chosen} is not made in {url}: a look reads an engine made there"), 409));
        } else {
            return Err(AppError::with_status(format!("no engine {chosen:?} in the catalog"), 404));
        };
        Ok(Self { ids, read, set, rows })
    }

    /// The engine the look reads; none when no engine of the catalog is made in the repository.
    pub fn read(&self) -> Option<&str> {
        self.read.as_deref()
    }

    /// Every engine of the repository as the page offers it, in the catalog's order: `{id, icon, labelKey, aboutKey, name, about, version,
    /// added}` — its name and what it is in its package's own words where it says them, else by the words of the caravan's dictionary
    /// (the note key, else its own benefits or the benefits key); its version, none for a package that says no source; `added`, the
    /// set's entry or `false`.
    pub fn json(&self, registry: &RunnerRegistry) -> Value {
        let offered = self.ids.iter().filter_map(|id| {
            let facts = registry.catalog_facts(id)?;
            let row = registry.get(id).row();
            let resolved = self.rows.iter().find(|row| row.get("id").and_then(Value::as_str) == Some(id))?;
            let mut offered = json!({
                "id": id, "icon": resolved.get("icon"), "iconImage": resolved.get("iconImage"), "labelKey": row.label_key, "name": facts.name.json(),
                "about": facts.about.json(), "version": facts.version(), "added": EngineAdds::said(&self.set, id),
            });
            Self::say_description(&mut offered, facts, row.note_key, row.benefits_key);
            Some(offered)
        });
        Value::Array(offered.collect())
    }

    fn say_description(offered: &mut Value, facts: &PackageFacts, note_key: &str, benefits_key: &str) {
        if note_key.is_empty() && facts.benefits.said() {
            if !facts.about.said() {
                offered["about"] = facts.benefits.json();
            }
        } else {
            let key = if note_key.is_empty() { benefits_key } else { note_key };
            offered["aboutKey"] = json!(key);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::runner::PackageShelf;

    #[test]
    fn an_engine_choice_can_use_benefits_from_the_package_as_its_description() {
        let text = "format = 1\n[engine]\nid = \"sample\"\n[words.benefits]\nen = \"Runs locally\"\n";
        let facts = PackageShelf::of(&[("sample", text)]).unwrap().facts().remove("sample").unwrap();
        let mut offered = json!({"about": facts.about.json()});
        EngineChoice::say_description(&mut offered, &facts, "", "");
        assert_eq!(offered, json!({"about": {"en": "Runs locally"}}));
        let mut offered = json!({"about": facts.about.json()});
        EngineChoice::say_description(&mut offered, &facts, "sharedNote", "");
        assert_eq!(offered, json!({"about": {}, "aboutKey": "sharedNote"}));
    }
}
