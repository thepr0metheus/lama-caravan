//! A build as a page read it when a person typed over it (#787). Two tabs hold the settings of one build, both change it, and the save of the second wrote over
//! the first with nobody told. A save says now what it was typed over (`read`), and the controller holds that to the build as it is saved: another save since,
//! and nothing is written. A save that says nothing of it, an agent's or one of a page of before, writes as it did.

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use super::*;
use crate::domain::aliases::Aliases;
use crate::store::base::Document;

/// The settings of a build as its row of the board says them: the four parts a page's form stands on (`BuildEdit.recorded`, build-edit.js).
#[derive(Debug, Clone)]
pub(crate) struct OpenedBuild {
    config: Map<String, Value>,
    /// None for a build that starts from its fields.
    values: Option<Map<String, Value>>,
    /// Empty for a build on no engine ID.
    engine_id: String,
    cache_models: bool,
}

impl OpenedBuild {
    /// The part of a save's request that says what the page had read.
    pub(crate) const FIELD: &'static str = "read";
    const CONFIG: &'static str = "config";
    const ENGINE_ID: &'static str = "engineId";
    const CACHE: &'static str = "cacheModels";

    /// What the request `body` of a save says the page had read. None where it says nothing of it.
    pub(crate) fn read(body: &Value) -> Option<&Value> {
        body.get(Self::FIELD).filter(|read| !read.is_null())
    }

    /// Those of build `slot`, as `doc` has the engine IDs. The words of its roles are a view of its values, and no page sends them back.
    pub(crate) fn of(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> Self {
        let mut config = EngineIds::slot_config(doc, registry, slot).into_map();
        AliasRoles::unlay(&mut config);
        Self::parts(config, |key| slot.get(key))
    }

    /// Those a page says it read.
    fn said(read: &Value) -> Result<Self, AppError> {
        let config = read.get(Self::CONFIG).and_then(Value::as_object).cloned().ok_or_else(|| {
            AppError::new(
                "read must hold config, values, engineId and cacheModels as the build's row of GET /api/topology says them",
            )
        })?;
        Ok(Self::parts(config, |key| read.get(key)))
    }

    fn parts<'said>(config: Map<String, Value>, part: impl Fn(&str) -> Option<&'said Value>) -> Self {
        Self {
            config,
            values: part(BuildValues::KEY).and_then(Value::as_object).cloned(),
            engine_id: Coerce::stripped(part(Self::ENGINE_ID)),
            cache_models: Coerce::truthy(part(Self::CACHE)),
        }
    }

    /// The same four parts for the answer of a save: what the controller keeps of it is not word by word what it was sent.
    pub(crate) fn json(&self) -> Value {
        json!({Self::CONFIG: self.config, BuildValues::KEY: self.values, Self::ENGINE_ID: self.engine_id, Self::CACHE: self.cache_models})
    }

    /// Refuses to put `slot`, a save typed over `read`, where `doc` keeps build `id` otherwise by now, and names what is changed. A save that says what is kept
    /// already takes nothing from anybody: so a second press goes through when the answer of the first was lost on its way. None for a save that is refused for
    /// words of its own. A build deleted since is refused by the save itself (`BuildSave::finds`).
    pub(crate) fn hold(
        doc: &Document,
        registry: &RunnerRegistry,
        id: &str,
        slot: Option<&Value>,
        read: Option<&Value>,
    ) -> Result<(), AppError> {
        let Some((read, kept)) = read.zip(Topology::slots_in(doc).and_then(|slots| slots.get(id))) else { return Ok(()) };
        let (was, is) = (Self::said(read)?, Self::of(doc, registry, kept));
        let mut names = was.differs(&is);
        if names.is_empty() || slot.is_some_and(|slot| Self::of(doc, registry, slot).differs(&is).is_empty()) {
            return Ok(());
        }
        // absent-ok: aliases that do not read name nothing, and a value is said by its ID.
        let aliases = Aliases::rows(doc, registry).map(|(rows, _)| rows).unwrap_or_default();
        for name in &mut names {
            if let Some(alias) = aliases.iter().find(|alias| alias.id == *name) {
                name.clone_from(&alias.name);
            }
        }
        let fields = names.join(", ");
        let words = format!(
            "The assembly was saved by another hand since these settings were read: {fields}. Nothing was written. Read it again and save it anew."
        );
        Err(AppError::with_status(words, 409).said("buildChangedMeanwhile", [("fields", fields)]))
    }

    /// What is another in `now`: the engine ID with its number of now, the values by the IDs of their aliases, the fields by their keys.
    fn differs(&self, now: &Self) -> Vec<String> {
        let mut names = Vec::new();
        if self.engine_id != now.engine_id {
            names.push(format!("{} {}", Self::ENGINE_ID, now.engine_id).trim_end().to_string());
        }
        // A build that begins to keep values, or lets them go, is another build though none is said yet.
        if self.values.is_some() != now.values.is_some() {
            names.push(BuildValues::KEY.to_string());
        }
        let none = Map::new();
        names.extend(Self::differing(self.values.as_ref().unwrap_or(&none), now.values.as_ref().unwrap_or(&none)));
        names.extend(Self::differing(&self.config, &now.config));
        if self.cache_models != now.cache_models {
            names.push(Self::CACHE.to_string());
        }
        names
    }

    /// The keys whose words are not the same in the two maps, in their order. A word that is not there and none are one.
    fn differing(was: &Map<String, Value>, now: &Map<String, Value>) -> Vec<String> {
        let keys: BTreeSet<&String> = was.keys().chain(now.keys()).collect();
        let word = |map: &Map<String, Value>, key: &str| map.get(key).cloned().unwrap_or(Value::Null);
        keys.into_iter().filter(|key| !Self::same(&word(was, key), &word(now, key))).cloned().collect()
    }

    /// Whether two words are one. A page writes a number as its language does: 24.0 comes back as 24.
    fn same(was: &Value, now: &Value) -> bool {
        match (was, now) {
            (Value::Number(was), Value::Number(now)) => was.as_f64() == now.as_f64(),
            (Value::Array(was), Value::Array(now)) => {
                was.len() == now.len() && was.iter().zip(now).all(|(was, now)| Self::same(was, now))
            }
            (Value::Object(was), Value::Object(now)) => Self::differing(was, now).is_empty(),
            _ => was == now,
        }
    }
}
