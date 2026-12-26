//! Which version of an engine's package a start runs on (`EngineUse`, `EnginePins`, and machine-level `EngineChoices::uses` /
//! `standing` / `standings`), now backed by `EngineIds` (#648 step 1) instead of the retired `engineChoices` document.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

use super::engine_ids::EngineIds;
use super::installed_engines::InstalledEngines;
use super::runner::{LinkedPackages, RunnerRegistry};
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::{AppError, Coerce, EnginePlan};
use serde_json::{Value, json};

/// Which version of one engine a start on one machine runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineUse {
    /// An exact version from the assembly's engine ID, installed whole on the machine: a start runs on its folder.
    Chosen {
        /// The version.
        version: String,
        /// Its folder on the machine, `~/engines/<id>/<version>`.
        folder: String,
    },
    /// An exact version from the assembly's engine ID, which the machine does not have whole: a start is refused until installed or reassigned.
    Missing {
        /// The version.
        version: String,
    },
    /// `package` version rule: the version the package pins, installed there whole — a start runs on its folder.
    Pin {
        /// The version.
        version: String,
        /// Its folder on the machine.
        folder: String,
    },
    /// No version in use (#424): `package` version rule, and the machine has no whole install of the version the package pins — or its scout says
    /// nothing of its installs, or the package pins none. A start is refused in words (`refusal`).
    None {
        /// The version the package pins; none for a package that says no source.
        pin: Option<String>,
        /// Whether the machine's scout says what it installed (`installedEngines`, a scout of 2.56.0 and newer).
        listed: bool,
    },
}

impl EngineUse {
    /// What a start of `engine` runs on, by the machine's list `installed` (`installedEngines`, `null` when its scout does not say), the
    /// version its package pins (none for a package that says no source) and the exact version of the engine ID (none for `package`).
    pub fn of(installed: Option<&Value>, engine: &str, pin: Option<&str>, chosen: Option<&str>) -> Self {
        if let Some(version) = chosen {
            return match InstalledEngines::folder(installed, engine, version) {
                Some(folder) => Self::Chosen { version: version.to_string(), folder },
                None => Self::Missing { version: version.to_string() },
            };
        }
        let whole = pin.and_then(|pin| InstalledEngines::folder(installed, engine, pin).map(|folder| (pin, folder)));
        match whole {
            Some((version, folder)) => Self::Pin { version: version.to_string(), folder },
            None => Self::None { pin: pin.map(str::to_string), listed: installed.is_some_and(Value::is_array) },
        }
    }

    /// The folder a start names to the launcher; none when it names none.
    pub fn folder(&self) -> Option<&str> {
        match self {
            Self::Chosen { folder, .. } | Self::Pin { folder, .. } => Some(folder),
            Self::Missing { .. } | Self::None { .. } => None,
        }
    }

    /// The version a start runs on; none when it runs on no version of the package.
    pub fn version(&self) -> Option<&str> {
        match self {
            Self::Chosen { version, .. } | Self::Pin { version, .. } => Some(version),
            Self::Missing { .. } | Self::None { .. } => None,
        }
    }

    /// The exact version chosen by the engine ID; none when following the package.
    pub fn chosen(&self) -> Option<&str> {
        match self {
            Self::Chosen { version, .. } | Self::Missing { version } => Some(version),
            Self::Pin { .. } | Self::None { .. } => None,
        }
    }

    /// How it stands, in one word: `chosen`, `missing`, `pin`, `none`.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Chosen { .. } => "chosen",
            Self::Missing { .. } => "missing",
            Self::Pin { .. } => "pin",
            Self::None { .. } => "none",
        }
    }

    /// Why a start of `engine` on `machine` is refused, 409 in words, with the key a page says them by in the reader's language (#772);
    /// `None` for a start that goes.
    pub fn refusal(&self, engine: &str, machine: &str) -> Option<AppError> {
        let only = "runs only from a version of its package";
        let (words, key, version) = match self {
            Self::Chosen { .. } | Self::Pin { .. } => return None,
            Self::Missing { version } => (
                format!(
                    "{engine} {version} is not installed whole on {machine}: install the version on the machine or reassign the engine id on /engines"
                ),
                "engineStartNotWhole",
                Some(version),
            ),
            Self::None { pin: None, .. } => {
                (format!("{engine} {only}, and its package names no source to install one from"), "engineStartNoSource", None)
            }
            Self::None { listed: false, .. } => (
                format!(
                    "{engine} {only}, and the scout of {machine} says nothing of the versions it installed: update the scout, then install one on /engines"
                ),
                "engineStartNotSaid",
                None,
            ),
            Self::None { pin: Some(pin), listed: true } => (
                format!(
                    "{engine} {only}: none is in use on {machine} — {pin}, its package's version, is not installed there whole and no other is chosen: install it on /engines, «Install an engine»"
                ),
                "engineStartNoneInUse",
                Some(pin),
            ),
        };
        let params =
            [("engine", engine), ("machine", machine)].into_iter().chain(version.map(|version| ("version", version.as_str())));
        Some(AppError::with_status(words, 409).said(key, params))
    }

    /// As a page reads it: `{state, version, chosen}`.
    pub fn json(&self) -> Value {
        json!({"state": self.word(), "version": self.version(), "chosen": self.chosen()})
    }
}

/// The version each engine's package pins: a package of the catalog's (`RunnerRegistry::plan`) or one added by link (#224) that reads;
/// none for an engine whose package says no source.
pub struct EnginePins<'a> {
    pub(crate) registry: &'a RunnerRegistry,
    linked: std::sync::Arc<LinkedPackages>,
}

impl<'a> EnginePins<'a> {
    /// The pins, for the packages the document holds now.
    pub fn of(doc: &Document, registry: &'a RunnerRegistry) -> Result<Self, AppError> {
        Ok(Self { registry, linked: super::engine_adds::EngineAdds::linked(doc, registry)? })
    }

    /// The plan engine `id` installs from: its package's, of the catalog or by link.
    pub fn plan(&self, id: &str) -> Option<&EnginePlan> {
        self.registry.plan(id).or_else(|| self.linked.plan(id))
    }

    /// The version engine `id`'s package pins.
    pub fn pin(&self, id: &str) -> Option<&str> {
        self.plan(id).map(EnginePlan::version)
    }

    /// Whether engine `id` is a package's, of the catalog or added by link: one that runs only from a version of its package (#424).
    pub fn packaged(&self, id: &str) -> bool {
        self.registry.catalog_facts(id).is_some() || self.linked.get(id).is_some()
    }
}

/// Machine-wide readings of `EngineUse`, backed by `EngineIds`.
pub struct EngineChoices;

impl EngineChoices {
    /// What every engine a machine names starts on there — each engine of its list of installs, and each exact engine ID referenced on the
    /// machine: engine → `EngineUse::json`. `record` is the machine's record, `host_id` its id.
    pub fn uses(doc: &Document, pins: &EnginePins<'_>, host_id: &str, record: &Value) -> Result<Value, AppError> {
        let rows = EngineIds::rows(doc, pins.registry)?;
        let installed = record.get("installedEngines");
        let mut engines: Vec<String> = installed
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|row| row.get("engine").and_then(Value::as_str).map(str::to_string))
            .collect();
        let host = HostIds::canonical(host_id);
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        for (_, slot) in slots.into_iter().flatten() {
            if slot.is_object()
                && HostIds::canonical(&Coerce::text(slot.get("hostId"))) == host
                && let Some(num) = slot.get("engineId").and_then(Value::as_str)
                && let Some(row) = rows.iter().find(|r| r.number == num)
                && row.version.exact().is_some()
                && let Some(eng) = &row.engine
            {
                engines.push(eng.clone());
            }
        }
        engines.sort();
        engines.dedup();
        let mut uses = serde_json::Map::new();
        for engine in engines {
            let picked = EngineIds::host_exact_version(doc, pins.registry, host_id, Some(record), &engine)?;
            uses.insert(engine.clone(), EngineUse::of(installed, &engine, pins.pin(&engine), picked.as_deref()).json());
        }
        Ok(Value::Object(uses))
    }

    /// How the machine `record` (its id `host_id`) stands with `engine`'s package: `{versions, use, pin}`.
    pub fn standing(doc: &Document, registry: &RunnerRegistry, host_id: &str, record: &Value, engine: &str) -> Value {
        let installed = record.get("installedEngines");
        let versions = InstalledEngines::whole(installed, engine);
        if versions.is_empty() {
            return Value::Null;
        }
        let pin = registry.plan(engine).map(EnginePlan::version);
        let used = EngineIds::host_exact_version(doc, registry, host_id, Some(record), engine)
            .map(|chosen| EngineUse::of(installed, engine, pin, chosen.as_deref()).json())
            .unwrap_or_else(|refused| json!({"state": "unreadable", "why": refused.message}));
        let mut standing = json!({"versions": versions, "use": used, "pin": pin});
        // A replacement build can change peer support without changing its version.
        // Publish only the facts needed to invalidate an open placement preview.
        let builds: Vec<_> = installed
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|row| {
                row.get("engine").and_then(Value::as_str) == Some(engine)
                    && row.get("peerAmpere").and_then(Value::as_bool) == Some(true)
                    && row.get("state").and_then(Value::as_str) == Some("installed")
            })
            .map(|row| json!([row.get("version"), row.get("commit")]))
            .collect();
        if !builds.is_empty() {
            Coerce::put(&mut standing, "peerBuilds", json!(builds));
        }
        standing
    }

    /// How the machine `record` (its id `host_id`) stands with every engine it holds a version of whole: engine → `standing`.
    pub fn standings(doc: &Document, registry: &RunnerRegistry, host_id: &str, record: &Value) -> Value {
        let rows = record.get("installedEngines").and_then(Value::as_array).into_iter().flatten();
        let mut engines: Vec<&str> = rows.filter_map(|row| row.get("engine").and_then(Value::as_str)).collect();
        engines.sort_unstable();
        engines.dedup();
        let said = engines.into_iter().map(|engine| (engine.to_string(), Self::standing(doc, registry, host_id, record, engine)));
        Value::Object(said.filter(|(_, standing)| !standing.is_null()).collect())
    }
}
