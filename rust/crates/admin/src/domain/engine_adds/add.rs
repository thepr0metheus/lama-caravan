//! An engine added to the caravan, and taken out of it (#224). An admin adds an engine of the catalog by its id; the licence its package
//! says is agreed to as it was shown — the licence and the version, by whom and when — and a licence the person did not see is refused,
//! not taken. A package by link is added no more (#715): an agent installs an engine by the words of the window «Install an engine»
//! (#714); the packages by link added before are read as they were (`EngineAdds::linked`). An engine leaves the caravan only when no
//! machine has a version of it; its saved assemblies stay, and say their engine is not added.

use super::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// What a person asks to add, as the body says it: an engine of the catalog by its id, and the licence agreed to with its version as
/// the page showed them — none when nothing was agreed to.
struct AddAsked {
    engine: String,
    license: Option<(String, Option<String>)>,
}

impl AddAsked {
    /// The fields of an add. A package by link (`toml`, `link`) and its picture are an add's no more (#715): a body that says one is
    /// refused by the field's name, before anything is written.
    const FIELDS: [&'static str; 2] = ["engine", "license"];

    fn of(body: &Value) -> Result<Self, AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("the body of an add is an object: {engine, license}"))?;
        if let Some(field) = fields.keys().find(|key| !Self::FIELDS.contains(&key.as_str())) {
            return Err(AppError::new(format!(
                "{field} is no field of an add: an add says engine and license — a package by link is added no more"
            )));
        }
        let engine = Coerce::stripped(body.get("engine"));
        if engine.is_empty() {
            return Err(AppError::new("engine is required: an engine of the catalog by its id"));
        }
        let license = match body.get("license").filter(|said| !said.is_null()) {
            Some(said) => {
                let spdx = Coerce::stripped(said.get("spdx"));
                if spdx.is_empty() {
                    return Err(AppError::new("license.spdx is the licence agreed to"));
                }
                let version = Some(Coerce::stripped(said.get("version"))).filter(|version| !version.is_empty());
                Some((spdx, version))
            }
            None => None,
        };
        Ok(Self { engine, license })
    }
}

impl EngineAdds {
    /// `{engine, license?}` added by `who` at `now`; answers `{ok, engine, added}`, the entry as a page reads it.
    pub fn add(doc: &mut Document, registry: &RunnerRegistry, body: &Value, who: &str, now: i64) -> Result<Value, AppError> {
        let asked = AddAsked::of(body)?;
        let mut set = Self::stored(doc)?;
        let (id, entry) = Self::of_catalog(registry, &set, &asked, who, now)?;
        set.insert(id.clone(), entry.clone());
        doc.insert(Self::KEY.to_string(), Value::Object(set));
        if doc.contains_key(crate::domain::engine_ids::EngineIds::KEY) {
            crate::domain::engine_ids::EngineIds::ensure_for_engine(doc, registry, &id)?;
        }
        Ok(json!({"ok": true, "engine": id, "added": Self::shown(&entry)}))
    }

    /// An engine of the program or of its catalog, by its id.
    fn of_catalog(
        registry: &RunnerRegistry,
        set: &Map<String, Value>,
        asked: &AddAsked,
        who: &str,
        now: i64,
    ) -> Result<(String, Value), AppError> {
        let id = asked.engine.as_str();
        if !registry.knows(id) {
            let words =
                if set.contains_key(id) { format!("{id} was added by link") } else { format!("no engine {id:?} in the catalog") };
            return Err(AppError::with_status(words, 404));
        }
        if registry.get(id).row().engine_cell {
            return Err(AppError::with_status(
                format!("{id} is the user's own engine, installed by him: the caravan adds none of it and takes none away"),
                409,
            ));
        }
        let facts = registry.catalog_facts(id);
        let licence = facts.and_then(|facts| facts.license.clone());
        let version = facts.and_then(|facts| facts.version().map(str::to_string));
        let consent = Self::consent(id, licence.as_deref(), version.as_deref(), asked.license.as_ref(), who, now)?;
        let entry = match set.get(id) {
            Some(kept) => Self::with_consent(kept, consent),
            None => json!({"from": "catalog", "by": who, "at": now, "agreed": consent.into_iter().collect::<Vec<_>>()}),
        };
        Ok((id.to_string(), entry))
    }

    /// The consent to record: the licence the package says, at its version, agreed to as it was shown; none for an engine of which the
    /// program says no licence, and nothing agreed to.
    fn consent(
        id: &str,
        licence: Option<&str>,
        version: Option<&str>,
        said: Option<&(String, Option<String>)>,
        who: &str,
        now: i64,
    ) -> Result<Option<Value>, AppError> {
        let at = version.map_or_else(String::new, |version| format!(" {version}"));
        match (licence, said) {
            (None, None) => Ok(None),
            (None, Some(_)) => {
                Err(AppError::with_status(format!("the program says no licence of {id}: there is none to agree to"), 409))
            }
            (Some(spdx), None) => {
                Err(AppError::with_status(format!("{id}{at} is under {spdx}: it is added once its licence is agreed to"), 409))
            }
            (Some(spdx), Some((agreed, agreed_version))) if agreed == spdx && agreed_version.as_deref() == version => {
                Ok(Some(json!({"spdx": spdx, "version": version, "by": who, "at": now})))
            }
            (Some(spdx), Some((agreed, agreed_version))) => Err(AppError::with_status(
                format!(
                    "{id}{at} is under {spdx}, and what was agreed to is {agreed} {}: read the licence again",
                    agreed_version.as_deref().unwrap_or("of no version")
                ),
                409,
            )),
        }
    }

    /// An entry kept, with the consent added when it is not there yet.
    fn with_consent(kept: &Value, consent: Option<Value>) -> Value {
        let mut entry = kept.clone();
        if let Some(consent) = consent
            && let Some(agreed) = entry.get_mut("agreed").and_then(Value::as_array_mut)
            && !Self::has_consent(agreed, &consent)
        {
            agreed.push(consent);
        }
        entry
    }

    /// Whether `agreed` holds a consent to the licence and version of `consent` already: whoever agreed to them first stays its record.
    fn has_consent(agreed: &[Value], consent: &Value) -> bool {
        agreed.iter().any(|kept| kept.get("spdx") == consent.get("spdx") && kept.get("version") == consent.get("version"))
    }

    /// `{engine}` taken out of the caravan, refused while a machine reports a version of it installed: its versions are removed there
    /// first. A package added by link leaves wholly — its row, its name and notes of the catalog, the carriers of /params bound to it;
    /// an engine of the catalog stays in the catalog, not added, its carriers kept for when it comes back.
    pub fn remove(doc: &mut Document, body: &Value) -> Result<Value, AppError> {
        let id = Coerce::stripped(body.get("engine"));
        if id.is_empty() {
            return Err(AppError::new("engine is required"));
        }
        let mut set = Self::stored(doc)?;
        let entry =
            set.get(&id).cloned().ok_or_else(|| AppError::with_status(format!("{id} is not added to the caravan"), 404))?;
        let standing = Self::installed_on(doc, &id);
        if !standing.is_empty() {
            return Err(AppError::with_status(
                format!("{id} is installed on {}: remove its versions there first", standing.join(", ")),
                409,
            ));
        }
        if entry.get("from").and_then(Value::as_str) == Some("link") {
            EngineCatalog::detach_package(doc, &id)?;
        }
        set.shift_remove(&id);
        doc.insert(Self::KEY.to_string(), Value::Object(set));
        Ok(json!({"ok": true, "engine": id}))
    }
}
