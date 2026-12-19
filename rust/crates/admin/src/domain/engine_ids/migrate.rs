//! One-time migration from `engineCatalog`, `engineChoices`, and `serverSlots` into `engineIds` (issue #648 step 1), with a side-by-side
//! backup of `admin.json` kept before `engineChoices` leaves the file.

use super::{EngineIdRow, EngineIdVersion, EngineIds, EngineIdsState};
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_choices::EnginePins;
use crate::domain::runner::RunnerRegistry;
use crate::paths::HostIds;
use crate::store::base::{Document, Store};
use plumbing::Log;
use rules::{AppError, Coerce, EngineFolder};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Startup seed and one-off migration of `engineIds`.
pub struct EngineIdsMove;

impl EngineIdsMove {
    const BACKUP_SUFFIX: &'static str = "bak-before-engine-ids";
    const LEGACY_CHOICES: &'static str = "engineChoices";

    /// Default `engineIds` state for a fresh caravan (or an unseeded in-memory test document): one ID per catalog row in catalog order.
    pub(super) fn default_state(doc: &Document, registry: &RunnerRegistry) -> Result<EngineIdsState, AppError> {
        let rows = EngineCatalog::rows(doc, registry)?;
        let linked = EngineAdds::linked(doc, registry)?;
        let pins = EnginePins::of(doc, registry)?;
        let mut ids = Vec::with_capacity(rows.len());
        let mut next: u64 = 1;
        for row in rows {
            let Some(id) = row.get("id").and_then(Value::as_str) else {
                continue;
            };
            let place = i64::try_from(next).unwrap_or(i64::MAX);
            let is_engine = registry.knows(id) || linked.get(id).is_some();
            let (engine, version) = if is_engine {
                let ver =
                    if pins.packaged(id) && pins.pin(id).is_some() { EngineIdVersion::Package } else { EngineIdVersion::None };
                (Some(id.to_string()), ver)
            } else {
                (None, EngineIdVersion::None)
            };
            ids.push(EngineIdRow { number: format!("E{next}"), name: None, engine, version, place, launch: None });
            next += 1;
        }
        Ok(EngineIdsState { next, ids })
    }

    /// Seed `engineIds` into a brand-new document that had no file on disk yet.
    pub fn seed(doc: &mut Document, registry: &RunnerRegistry) -> Result<bool, AppError> {
        if doc.contains_key(EngineIds::KEY) {
            return Ok(false);
        }
        let state = Self::default_state(doc, registry)?;
        doc.insert(EngineIds::KEY.to_string(), state.value());
        Ok(true)
    }

    /// Whether an existing `admin.json` on disk needs the one-off migration to `engineIds`.
    pub fn pending(doc: &Document) -> bool {
        !doc.contains_key(EngineIds::KEY) || doc.contains_key(Self::LEGACY_CHOICES)
    }

    /// Keep a copy of `path` as `<name>.bak-before-engine-ids-<stamp>` before migrating an existing `admin.json`.
    pub fn keep_copy(path: &Path, stamp: &str) -> bool {
        if !path.is_file() {
            return true;
        }
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let copy = path.with_file_name(format!("{name}.{}-{stamp}", Self::BACKUP_SUFFIX));
        if copy.is_file() {
            return true;
        }
        match std::fs::copy(path, &copy) {
            Ok(_) => true,
            Err(error) => {
                Log::line(&format!("store: engineIds migration postponed: backup copy before the move was not kept ({error})"));
                false
            }
        }
    }

    /// Run the migration on `store` when `existed_on_disk` is true (keeping a backup copy first) or seed when new.
    pub fn apply_on_store(store: &Store, registry: &RunnerRegistry, stamp: &str, existed_on_disk: bool) -> bool {
        if !store.read(Self::pending) {
            return false;
        }
        if existed_on_disk && !Self::keep_copy(store.path(), stamp) {
            return false;
        }
        let outcome = store.change(|doc| {
            if existed_on_disk {
                Self::migrate(doc, registry)
            } else {
                Self::seed(doc, registry).map(|changed| changed.then_some(String::new()))
            }
        });
        match outcome {
            Ok(Some(note)) => {
                if !note.is_empty() {
                    Log::line(&note);
                }
                true
            }
            Ok(None) => false,
            Err(error) => {
                Log::line(&format!("store: engineIds migration skipped: {}", error.message));
                false
            }
        }
    }

    /// Migrate `doc` in place: build `engineIds` from `engineCatalog` + `engineChoices`, assign `engineId` to every configured slot, and
    /// drop `engineChoices`. Returns the log summary when it ran.
    pub fn migrate(doc: &mut Document, registry: &RunnerRegistry) -> Result<Option<String>, AppError> {
        if !Self::pending(doc) {
            return Ok(None);
        }
        let choices = Self::legacy_choices(doc)?;
        let (state, by_default, by_exact, custom_groups, notes) = match EngineIds::stored_strict(doc)? {
            Some(existing) => Self::extend_existing(doc, registry, existing, &choices)?,
            None => Self::build_initial(doc, registry, &choices)?,
        };
        doc.insert(EngineIds::KEY.to_string(), state.value());
        Self::assign_slots(doc, &choices, &by_default, &by_exact);
        doc.shift_remove(Self::LEGACY_CHOICES);
        if !custom_groups.is_empty() {
            Self::remember_custom_group_ids(doc, &custom_groups);
        }
        let summary = state
            .ids
            .iter()
            .map(|r| match (&r.engine, &r.version) {
                (Some(eng), EngineIdVersion::Package) => format!("{}: {eng} (package)", r.number),
                (Some(eng), EngineIdVersion::Exact(v)) => format!("{}: {eng}@{v}", r.number),
                (Some(eng), EngineIdVersion::None) => format!("{}: {eng} (none)", r.number),
                (None, _) => format!("{}: (no engine)", r.number),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let exact_words = if notes.is_empty() { String::new() } else { format!("; exact choices: {}", notes.join(", ")) };
        Ok(Some(format!("engineIds: migrated [{}]{}", summary, exact_words)))
    }

    #[allow(clippy::type_complexity, reason = "internal tuple carrying the one-off maps from build_initial to migrate")]
    fn build_initial(
        doc: &Document,
        registry: &RunnerRegistry,
        choices: &BTreeMap<String, BTreeMap<String, String>>,
    ) -> Result<
        (EngineIdsState, BTreeMap<String, String>, BTreeMap<(String, String), String>, BTreeMap<String, String>, Vec<String>),
        AppError,
    > {
        let (rows, linked, pins) =
            (EngineCatalog::rows(doc, registry)?, EngineAdds::linked(doc, registry)?, EnginePins::of(doc, registry)?);
        let exact_hosts = Self::exact_by_engine(choices);
        let (mut ids, mut next) = (Vec::new(), 1_u64);
        let (mut by_default, mut by_exact, mut custom_groups, mut notes) =
            (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), Vec::new());
        for row in rows {
            let Some(id) = row.get("id").and_then(Value::as_str) else { continue };
            let (number, place) = (format!("E{next}"), i64::try_from(next).unwrap_or(i64::MAX));
            next += 1;
            if registry.knows(id) || linked.get(id).is_some() {
                let versioned = pins.packaged(id) && pins.pin(id).is_some();
                let version = if versioned { EngineIdVersion::Package } else { EngineIdVersion::None };
                ids.push(EngineIdRow {
                    number: number.clone(),
                    name: None,
                    engine: Some(id.to_string()),
                    version,
                    place,
                    launch: None,
                });
                by_default.insert(id.to_string(), number);
                for (ver, hosts) in exact_hosts.get(id).filter(|_| versioned).into_iter().flatten() {
                    let (exact_num, exact_place) = (format!("E{next}"), i64::try_from(next).unwrap_or(i64::MAX));
                    next += 1;
                    let ver_rule = EngineIdVersion::Exact(ver.clone());
                    ids.push(EngineIdRow {
                        number: exact_num.clone(),
                        name: None,
                        engine: Some(id.to_string()),
                        version: ver_rule,
                        place: exact_place,
                        launch: None,
                    });
                    by_exact.insert((id.to_string(), ver.clone()), exact_num.clone());
                    notes.push(format!("{exact_num} ({id}@{ver}) from {}", hosts.join("+")));
                }
            } else {
                ids.push(EngineIdRow {
                    number: number.clone(),
                    name: None,
                    engine: None,
                    version: EngineIdVersion::None,
                    place,
                    launch: None,
                });
                custom_groups.insert(id.to_string(), number);
            }
        }
        Ok((EngineIdsState { next, ids }, by_default, by_exact, custom_groups, notes))
    }

    #[allow(clippy::type_complexity, reason = "internal tuple matching build_initial when extending existing engineIds")]
    fn extend_existing(
        doc: &Document,
        registry: &RunnerRegistry,
        mut state: EngineIdsState,
        choices: &BTreeMap<String, BTreeMap<String, String>>,
    ) -> Result<
        (EngineIdsState, BTreeMap<String, String>, BTreeMap<(String, String), String>, BTreeMap<String, String>, Vec<String>),
        AppError,
    > {
        let pins = EnginePins::of(doc, registry)?;
        let mut by_default = BTreeMap::new();
        let mut by_exact = BTreeMap::new();
        let mut notes = Vec::new();
        for row in &state.ids {
            if let Some(eng) = &row.engine {
                match &row.version {
                    EngineIdVersion::Package | EngineIdVersion::None => {
                        by_default.entry(eng.clone()).or_insert_with(|| row.number.clone());
                    }
                    EngineIdVersion::Exact(v) => {
                        by_exact.entry((eng.clone(), v.clone())).or_insert_with(|| row.number.clone());
                    }
                }
            }
        }
        for (eng, versions) in Self::exact_by_engine(choices) {
            if !(pins.packaged(&eng) && pins.pin(&eng).is_some()) {
                continue;
            }
            for (ver, hosts) in versions {
                if by_exact.contains_key(&(eng.clone(), ver.clone())) {
                    continue;
                }
                let place = state.ids.iter().map(|r| r.place).max().unwrap_or(0) + 1; // absent-ok: first row takes place 1
                let num = format!("E{}", state.next);
                state.next += 1;
                state.ids.push(EngineIdRow {
                    number: num.clone(),
                    name: None,
                    engine: Some(eng.clone()),
                    version: EngineIdVersion::Exact(ver.clone()),
                    place,
                    launch: None,
                });
                by_exact.insert((eng.clone(), ver.clone()), num.clone());
                notes.push(format!("{num} ({eng}@{ver}) from {}", hosts.join("+")));
            }
        }
        Ok((state, by_default, by_exact, BTreeMap::new(), notes))
    }

    fn legacy_choices(doc: &Document) -> Result<BTreeMap<String, BTreeMap<String, String>>, AppError> {
        let Some(said) = doc.get(Self::LEGACY_CHOICES) else {
            return Ok(BTreeMap::new());
        };
        let machines = said.as_object().ok_or_else(|| {
            AppError::with_status("the stored versions chosen for the machines are unreadable: not a table of machines", 500)
        })?;
        let mut out = BTreeMap::new();
        for (host, engines) in machines {
            let engines = engines
                .as_object()
                .ok_or_else(|| AppError::with_status(format!("the stored versions chosen for {host} are unreadable"), 500))?;
            let mut host_map = BTreeMap::new();
            for (engine, version) in engines {
                let Some(ver) = version.as_str().filter(|v| EngineFolder::holds(engine) && EngineFolder::holds(v)) else {
                    return Err(AppError::with_status(format!("the stored versions chosen for {host:?} name no folder"), 500));
                };
                host_map.insert(engine.clone(), ver.to_string());
            }
            out.insert(HostIds::canonical(host), host_map);
        }
        Ok(out)
    }

    fn exact_by_engine(choices: &BTreeMap<String, BTreeMap<String, String>>) -> BTreeMap<String, BTreeMap<String, Vec<String>>> {
        let mut by_engine: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
        for (host, engines) in choices {
            for (engine, ver) in engines {
                by_engine.entry(engine.clone()).or_default().entry(ver.clone()).or_default().insert(host.clone());
            }
        }
        by_engine
            .into_iter()
            .map(|(eng, vers)| (eng, vers.into_iter().map(|(v, hosts)| (v, hosts.into_iter().collect())).collect()))
            .collect()
    }

    fn assign_slots(
        doc: &mut Document,
        choices: &BTreeMap<String, BTreeMap<String, String>>,
        by_default: &BTreeMap<String, String>,
        by_exact: &BTreeMap<(String, String), String>,
    ) {
        let Some(slots) = doc.get_mut("topology").and_then(|t| t.get_mut("serverSlots")).and_then(Value::as_object_mut) else {
            return;
        };
        for slot in slots.values_mut() {
            let Some(fields) = slot.as_object_mut() else {
                continue;
            };
            if fields.get("engineId").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                continue;
            }
            let Some(cfg) = fields.get("config").and_then(Value::as_object).filter(|c| !c.is_empty()) else {
                continue;
            };
            let engine = RunnerRegistry::runner_id(&BuildFields::of_map(cfg.clone()));
            let host = HostIds::canonical(&Coerce::stripped(fields.get("hostId")));
            let chosen = choices.get(&host).and_then(|m| m.get(&engine));
            let picked = chosen.and_then(|ver| by_exact.get(&(engine.clone(), ver.clone()))).or_else(|| by_default.get(&engine));
            if let Some(number) = picked {
                fields.insert("engineId".to_string(), json!(number));
            }
        }
    }

    /// Carry legacy custom-group bindings to the engineless IDs consumed by the alias migration.
    fn remember_custom_group_ids(doc: &mut Document, groups: &BTreeMap<String, String>) {
        if let Some(bindings) = doc.get_mut("paramBindings").and_then(Value::as_object_mut) {
            for binding in bindings.values_mut().filter_map(Value::as_object_mut) {
                if let Some(number) = binding.get("runner").and_then(Value::as_str).and_then(|runner| groups.get(runner)) {
                    binding.insert("runner".into(), json!(number));
                }
            }
        }
        if let Some(entries) = doc.get_mut("paramEntries").and_then(Value::as_object_mut) {
            for entry in entries.values_mut() {
                if let Some(carriers) = entry.get_mut("carriers").and_then(Value::as_object_mut) {
                    let keys: Vec<String> = carriers.keys().cloned().collect();
                    for key in keys {
                        if let Some(num) = groups.get(&key)
                            && let Some(carrier) = carriers.get(&key).cloned()
                        {
                            carriers.insert(num.clone(), carrier);
                        }
                    }
                }
            }
        }
    }
}
