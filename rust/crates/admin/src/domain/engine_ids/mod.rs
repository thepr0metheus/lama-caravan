//! Engine IDs (`engineIds` in `admin.json`, issue #648 step 1): each record pairs a number from the caravan (`E1`, `E2`, …: the smallest free one, a freed number goes to the next new row, #708)
//! and an optional human name with an engine and its version rule (`package`, `exact`, or `none`). Assemblies reference an engine ID
//! rather than a per-machine version choice, so two versions of one engine can run side by side on the same machine.

mod adapter;
mod adapter_ops;
mod adapter_store;
mod crud;
mod formats;
mod launch;
mod migrate;
mod own_line;
mod slots;

pub use adapter::{AdapterFile, AdapterReview, AdapterRevision, EngineIdAdapter};
pub use adapter_store::AdapterStore;
use formats::EngineIdFormats;
pub use launch::{EngineIdLaunch, LineRefusal};
pub use migrate::EngineIdsMove;
pub use own_line::OwnLine;

#[cfg(test)]
mod tests;

use super::engine_catalog::EngineCatalog;
use super::engine_choices::EnginePins;
use super::runner::RunnerRegistry;
use crate::models::fits::ModelFits;
use crate::store::base::Document;
use rules::{AppError, Coerce, EngineFolder};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Which version an engine ID runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineIdVersion {
    /// Follows the version pinned by the engine's package.
    Package,
    /// Pinned to one exact installed version folder.
    Exact(String),
    /// No package version: an engine ID without an engine, or a runner that does not run from package versions.
    None,
}

impl EngineIdVersion {
    /// Serialized form stored in `engineIds.ids[*].version`.
    pub fn json(&self) -> Value {
        match self {
            Self::Package => json!({"kind": "package"}),
            Self::Exact(value) => json!({"kind": "exact", "value": value}),
            Self::None => json!({"kind": "none"}),
        }
    }

    /// Exact version string when `Exact`, `None` otherwise (`Package` follows the package pin).
    pub fn exact(&self) -> Option<&str> {
        match self {
            Self::Exact(value) => Some(value.as_str()),
            Self::Package | Self::None => None,
        }
    }

    /// Concrete version string for display and machine checks, given the package's current `pin`.
    pub fn resolved<'a>(&'a self, pin: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Package => pin,
            Self::Exact(value) => Some(value.as_str()),
            Self::None => None,
        }
    }

    pub(super) fn read_stored(raw: Option<&Value>) -> Result<Self, String> {
        let obj = raw.and_then(Value::as_object).ok_or_else(|| "version is not an object".to_string())?;
        match obj.get("kind").and_then(Value::as_str) {
            Some("package") if obj.len() == 1 => Ok(Self::Package),
            Some("none") if obj.len() == 1 => Ok(Self::None),
            Some("exact") if obj.len() == 2 => {
                let value = obj.get("value").and_then(Value::as_str).ok_or_else(|| "exact version lacks value".to_string())?;
                if !EngineFolder::holds(value) {
                    return Err(format!("exact version {value:?} names no folder"));
                }
                Ok(Self::Exact(value.to_string()))
            }
            _ => Err("unknown version shape".to_string()),
        }
    }

    pub(super) fn read_input(
        raw: Option<&Value>,
        engine: Option<&str>,
        pins: &EnginePins<'_>,
        has_launch: bool,
    ) -> Result<Self, AppError> {
        let Some(eng) = engine else {
            return match raw {
                None => Ok(Self::None),
                Some(said) => match Self::read_stored(Some(said)).map_err(AppError::new)? {
                    Self::None => Ok(Self::None),
                    Self::Package | Self::Exact(_) => Err(AppError::new("an engine id without an engine must use version none")),
                },
            };
        };
        let versioned = pins.packaged(eng) && pins.pin(eng).is_some();
        if has_launch && !pins.packaged(eng) {
            return match raw {
                Some(said) => match Self::read_stored(Some(said)).map_err(AppError::new)? {
                    ver @ Self::Exact(_) => Ok(ver),
                    Self::Package | Self::None => {
                        Err(AppError::new(format!("{eng} has custom launch outside the catalog: version must be exact")))
                    }
                },
                None => Err(AppError::new(format!("{eng} has custom launch outside the catalog: version must be exact"))),
            };
        }
        let parsed = match raw {
            None => return Ok(if versioned { Self::Package } else { Self::None }),
            Some(said) => Self::read_stored(Some(said)).map_err(AppError::new)?,
        };
        match (versioned, parsed) {
            (true, ver @ (Self::Package | Self::Exact(_))) => Ok(ver),
            (true, Self::None) => Err(AppError::new(format!("{eng} runs from package versions: choose package or exact"))),
            (false, Self::None) => Ok(Self::None),
            (false, Self::Package | Self::Exact(_)) => {
                Err(AppError::new(format!("{eng} has no package versions: version must be none")))
            }
        }
    }
}

/// One record in `engineIds.ids`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineIdRow {
    /// Number assigned by the caravan (`E1`, `E2`, …): it stays with the row until the row is deleted, then goes to the next new row.
    pub number: String,
    /// Optional human label (1–40 chars, unique).
    pub name: Option<String>,
    /// Catalog or linked engine id, or `None` for a command-only group.
    pub engine: Option<String>,
    /// Version selection rule.
    pub version: EngineIdVersion,
    /// Tab order position.
    pub place: i64,
    /// Optional custom launch line, readiness path, and versioned adapter (#719).
    pub launch: Option<EngineIdLaunch>,
    /// Optional weight file extensions declared by this engine ID (#719 step 4). Omitted from JSON when empty.
    pub weight_formats: Vec<String>,
}

impl EngineIdRow {
    /// Construct a plain row with no name, custom launch, or weight formats (used by seeding and migration).
    pub(super) fn bare(number: String, engine: Option<String>, version: EngineIdVersion, place: i64) -> Self {
        Self { number, name: None, engine, version, place, launch: None, weight_formats: Vec::new() }
    }

    /// Stored JSON representation of the record.
    pub fn json(&self) -> Value {
        let mut out = json!({
            "number": self.number,
            "name": self.name,
            "engine": self.engine,
            "version": self.version.json(),
            "place": self.place,
        });
        if let Some(launch) = &self.launch {
            Coerce::put(&mut out, "launch", launch.json());
        }
        if !self.weight_formats.is_empty() {
            Coerce::put(&mut out, "weightFormats", json!(self.weight_formats));
        }
        out
    }
}

pub(super) struct EngineIdsState {
    pub(super) next: u64,
    pub(super) ids: Vec<EngineIdRow>,
}

impl EngineIdsState {
    /// The number of the next new row: the smallest `E<n>` that no row holds and no saved assembly names (#708). A freed number goes
    /// to the next new row, so the list keeps no hole. `next` is not a counter of numbers any more but a bound kept above every
    /// number ever issued: a caravan of 2.2.5 refuses a table whose row is not below `next`, and a rollback must still read it.
    /// The number given starts with no mark of a model (#720): every mark of it left in `doc` goes in the same write.
    pub(super) fn issue(&mut self, doc: &mut Document) -> String {
        let mut taken: std::collections::HashSet<u64> =
            self.ids.iter().filter_map(|row| EngineIds::number_index(&row.number)).collect();
        taken.extend(EngineIds::named_by_assemblies(doc).iter().filter_map(|number| EngineIds::number_index(number)));
        let mut free = 1;
        while taken.contains(&free) {
            free += 1;
        }
        self.next = self.next.max(free + 1);
        let number = format!("E{free}");
        ModelFits::forget_number(doc, &number);
        number
    }

    pub(super) fn value(&self) -> Value {
        let mut sorted = self.ids.clone();
        sorted.sort_by_key(|row| (row.place, EngineIds::number_index(&row.number).unwrap_or(u64::MAX)));
        json!({
            "next": self.next,
            "ids": sorted.iter().map(EngineIdRow::json).collect::<Vec<_>>(),
        })
    }
}

/// Reader and editor of `engineIds` and assembly-to-engine resolution.
pub struct EngineIds;

impl EngineIds {
    /// Key in `admin.json`.
    pub const KEY: &'static str = "engineIds";
    pub(super) const NAME_MAX: usize = 40;
    pub(super) const MOST: usize = 512;

    pub(super) fn number_index(number: &str) -> Option<u64> {
        let digits = number.strip_prefix('E')?;
        if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse::<u64>().ok().filter(|n| *n >= 1)
    }

    pub(super) fn clean_name(raw: Option<&Value>) -> Result<Option<String>, AppError> {
        let Some(value) = raw else {
            return Ok(None);
        };
        if value.is_null() {
            return Ok(None);
        }
        let text = value.as_str().ok_or_else(|| AppError::new("engine id name must be text or null"))?;
        if text.chars().any(char::is_control) {
            return Err(AppError::new("engine id name cannot contain control characters"));
        }
        let trimmed = Coerce::strip(text);
        if trimmed.is_empty() {
            return Ok(None);
        }
        if trimmed.chars().count() > Self::NAME_MAX {
            return Err(AppError::new(format!("engine id name must be 1–{} characters", Self::NAME_MAX)));
        }
        Ok(Some(trimmed.to_string()))
    }

    pub(super) fn stored_strict(doc: &Document) -> Result<Option<EngineIdsState>, AppError> {
        let Some(raw) = doc.get(Self::KEY) else {
            return Ok(None);
        };
        let obj = raw.as_object().ok_or_else(|| Self::unreadable("not an object"))?;
        let next =
            obj.get("next").and_then(Value::as_u64).filter(|n| *n >= 1).ok_or_else(|| Self::unreadable("bad next counter"))?;
        let list = obj.get("ids").and_then(Value::as_array).ok_or_else(|| Self::unreadable("ids is not a list"))?;
        if list.len() > Self::MOST {
            return Err(Self::unreadable("too many engine ids"));
        }
        let mut ids = Vec::with_capacity(list.len());
        let mut seen_numbers = std::collections::HashSet::new();
        let mut seen_names = std::collections::HashSet::new();
        for item in list {
            let row = Self::read_row(item, next)?;
            if !seen_numbers.insert(row.number.clone()) {
                return Err(Self::unreadable(&format!("duplicate number {}", row.number)));
            }
            if let Some(name) = &row.name
                && !seen_names.insert(name.to_lowercase())
            {
                return Err(Self::unreadable(&format!("duplicate name {name:?}")));
            }
            ids.push(row);
        }
        ids.sort_by_key(|row| (row.place, Self::number_index(&row.number).unwrap_or(u64::MAX)));
        Ok(Some(EngineIdsState { next, ids }))
    }

    fn read_row(item: &Value, next: u64) -> Result<EngineIdRow, AppError> {
        let fields = item.as_object().ok_or_else(|| Self::unreadable("row is not an object"))?;
        let number = fields.get("number").and_then(Value::as_str).ok_or_else(|| Self::unreadable("row has no number"))?;
        let idx = Self::number_index(number).ok_or_else(|| Self::unreadable(&format!("bad number {number:?}")))?;
        if idx >= next {
            return Err(Self::unreadable(&format!("number {number} is not below next ({next})")));
        }
        let name = match fields.get("name") {
            None | Some(Value::Null) => None,
            Some(Value::String(s))
                if !s.is_empty() && s.chars().count() <= Self::NAME_MAX && !s.chars().any(char::is_control) =>
            {
                Some(s.clone())
            }
            _ => return Err(Self::unreadable(&format!("{number}: bad name"))),
        };
        let launch = match fields.get("launch") {
            None | Some(Value::Null) => None,
            Some(said) => Some(EngineIdLaunch::read_stored(said).map_err(|why| Self::unreadable(&format!("{number}: {why}")))?),
        };
        let engine = match fields.get("engine") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => {
                if launch.is_some() {
                    if !EngineFolder::holds(s) {
                        return Err(Self::unreadable(&format!("{number}: engine {s:?} names no folder")));
                    }
                } else {
                    EngineCatalog::id(s).map_err(|e| Self::unreadable(&format!("{number}: {}", e.message)))?;
                }
                Some(s.clone())
            }
            _ => return Err(Self::unreadable(&format!("{number}: bad engine"))),
        };
        let version =
            EngineIdVersion::read_stored(fields.get("version")).map_err(|why| Self::unreadable(&format!("{number}: {why}")))?;
        if engine.is_none() && version != EngineIdVersion::None {
            return Err(Self::unreadable(&format!("{number}: engine is null with non-none version")));
        }
        let place =
            fields.get("place").and_then(Value::as_i64).ok_or_else(|| Self::unreadable(&format!("{number}: bad place")))?;
        let weight_formats = EngineIdFormats::read_stored(fields.get("weightFormats"))
            .map_err(|why| Self::unreadable(&format!("{number}: {why}")))?;
        Ok(EngineIdRow { number: number.to_string(), name, engine, version, place, launch, weight_formats })
    }

    fn unreadable(why: &str) -> AppError {
        AppError::with_status(format!("stored engineIds is unreadable: {why}"), 500)
    }

    pub(super) fn state(doc: &Document, registry: &RunnerRegistry) -> Result<EngineIdsState, AppError> {
        match Self::stored_strict(doc)? {
            Some(state) => Ok(state),
            None => EngineIdsMove::default_state(doc, registry),
        }
    }

    /// Every engine ID in place order.
    pub fn rows(doc: &Document, registry: &RunnerRegistry) -> Result<Vec<EngineIdRow>, AppError> {
        Ok(Self::state(doc, registry)?.ids)
    }

    /// Find one engine ID by its `number` (`E1`, …).
    pub fn find(doc: &Document, registry: &RunnerRegistry, number: &str) -> Result<Option<EngineIdRow>, AppError> {
        Ok(Self::rows(doc, registry)?.into_iter().find(|row| row.number == number))
    }

    /// The engines an engine ID starts by its own line (#719): the controller starts a build on such an ID by the line, whether or not
    /// its code describes the engine as a runner (`OwnLine`). The trial gate offers them as engines of the program's (#721).
    pub fn own_line_engines(doc: &Document, registry: &RunnerRegistry) -> Result<BTreeSet<String>, AppError> {
        Ok(Self::rows(doc, registry)?.into_iter().filter(|row| row.launch.is_some()).filter_map(|row| row.engine).collect())
    }

    /// First engine ID of `engine` in place order.
    pub fn first_of_engine(doc: &Document, registry: &RunnerRegistry, engine: &str) -> Result<Option<EngineIdRow>, AppError> {
        let canonical = Coerce::strip(engine).to_lowercase();
        Ok(Self::rows(doc, registry)?.into_iter().find(|row| row.engine.as_deref() == Some(canonical.as_str())))
    }

    /// Ensure an engine ID exists for a newly added engine (such as a package added by link), appending one when absent.
    pub fn ensure_for_engine(doc: &mut Document, registry: &RunnerRegistry, engine: &str) -> Result<EngineIdRow, AppError> {
        let mut state = Self::state(doc, registry)?;
        if let Some(found) = state.ids.iter().find(|row| row.engine.as_deref() == Some(engine)).cloned() {
            if !doc.contains_key(Self::KEY) {
                doc.insert(Self::KEY.to_string(), state.value());
            }
            return Ok(found);
        }
        let pins = EnginePins::of(doc, registry)?;
        let version =
            if pins.packaged(engine) && pins.pin(engine).is_some() { EngineIdVersion::Package } else { EngineIdVersion::None };
        let place = state.ids.iter().map(|r| r.place).max().unwrap_or(0) + 1; // absent-ok: first row takes place 1
        let row = EngineIdRow {
            number: state.issue(doc),
            name: None,
            engine: Some(engine.to_string()),
            version,
            place,
            launch: None,
            weight_formats: Vec::new(),
        };
        state.ids.push(row.clone());
        doc.insert(Self::KEY.to_string(), state.value());
        Ok(row)
    }

    /// Pass every weight format declared by engine IDs in `doc` to `runners` (#719 step 4).
    /// Called at controller startup (`ToldAtStart::read`) and after every engine ID write (`put`, `remove`).
    pub fn tell_formats(doc: &Document, runners: &RunnerRegistry) {
        let words = match Self::stored_strict(doc) {
            Ok(Some(state)) => EngineIdFormats::collect(&state.ids),
            Ok(None) | Err(_) => Vec::new(),
        };
        runners.id_formats(words);
    }
}
