//! One candidate assembly for a gesture. Only the completed copy can reach BuildSave.
mod cards;
mod forecast;
mod memory;
mod need;
mod pack;
mod parts;
mod pins;
pub(crate) mod places;
mod share;
mod start;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use super::{CellRamPlan, PlannedCell, ScoutCellConfig};
use crate::app::App;
use crate::config::builder::{CellCommand, FoundFiles};
use crate::config::shell::ShellSplit;
use crate::domain::aliases::{AliasRoles, BuildValues};
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::fleet::build_line::{BuildLine, LineAliases};
use crate::models::model_list::ModelList;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// A proposed move and the facts of the machine on which it will run.
pub(crate) struct Train<'a> {
    app: &'a App,
    engine: String,
    version: Option<String>,
    id: String,
    aliases: LineAliases,
    values: BuildValues,
    fields: BuildFields,
    host: Option<Value>,
    gpus: Vec<Value>,
    machine: Vec<u32>,
    found: FoundFiles,
    header: Value,
    changes: Vec<Value>,
    /// Whether the model itself went to other boards.
    moved: bool,
    argv: Option<Vec<String>>,
}

impl<'a> Train<'a> {
    /// A simultaneous first gesture can make an older, unchecked edit stale after the request was read.
    pub(crate) fn require_layout(previous: Option<&Value>, config: Option<&Value>) -> Result<(), AppError> {
        if let Some(config) = config
            && previous.is_some_and(Self::requested)
            && !config.get(Self::LAYOUT.name()).is_some_and(Value::is_object)
        {
            return Err(AppError::with_status("placement changed, reload the assembly", 409)
                .said("trainReload", std::iter::empty::<(&str, &str)>()));
        }
        Ok(())
    }

    /// Old assemblies stay on their original paths, including their launch lines.
    pub(crate) fn requested(body: &Value) -> bool {
        body.get("placement").is_some()
            || body.get("train") == Some(&Value::Bool(true))
            || body.get("config").and_then(|v| v.get(Self::LAYOUT.name())).is_some()
            || body.get("values").and_then(Value::as_object).is_some_and(|v| v.values().any(Value::is_object))
    }

    /// A physical selector can arrive as a scalar, before the first drag.
    pub(crate) fn checked(app: &App, body: &Value) -> bool {
        if Self::requested(body) {
            return true;
        }
        let Some(values) = body.get("values").and_then(Value::as_object).filter(|v| !v.is_empty()) else { return false };
        let Ok(aliases) = BuildLine::of(app).aliases() else { return true };
        aliases.roles.holder(rules::AliasRole::DraftDevice).is_some_and(|alias| {
            body.get("engineId").and_then(Value::as_str).is_none_or(|id| alias.commands.contains_key(id))
                && values.get(&alias.id).is_some_and(|v| !v.is_null() && v.as_str().is_none_or(|s| !s.trim().is_empty()))
        })
    }

    /// The server remembers that this assembly has used placement, even if an older client drops all markers.
    pub(crate) fn editing(app: &App, body: &Value) -> bool {
        if Self::checked(app, body) {
            return true;
        }
        let Some(id) = Self::saved_cell(body) else { return false };
        app.admin.read(|doc| {
            doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(|slots| slots.get(&id)).is_some_and(Self::requested)
        })
    }

    /// The kept cell a save names, by its id alone or by the whole address of the record it was read from.
    fn saved_cell(body: &Value) -> Option<String> {
        let address = body.get("cellId")?;
        rules::CellId::read(address.get("id").unwrap_or(address))
    }

    /// Keep the old body's shape where no placement was requested.
    pub(crate) fn for_save(app: &'a App, body: &Value, host_id: &str) -> Result<Option<Value>, AppError> {
        if !Self::editing(app, body) {
            Self::check_pack_words(app, body)?;
            return Ok(None);
        }
        let train = Self::prepare(app, body, host_id)?;
        let mut candidate = train.candidate(body);
        let cell = Self::saved_cell(body).map_or_else(|| PlannedCell::asked(body), PlannedCell::Named);
        if let Some(config) = train.settled(host_id, &cell)? {
            Coerce::put(&mut candidate, "config", config);
        }
        // An empty editor map is not a request to migrate a fields-only build to aliases.
        if body.get("values").is_none()
            && train.values.is_empty()
            && !app.runners.get(&train.engine).starts_from_commands()
            && let Some(fields) = candidate.as_object_mut()
        {
            fields.remove("values");
        }
        Ok(Some(candidate))
    }

    fn target(app: &App, doc: &crate::store::base::Document, body: &Value) -> Result<(String, Option<String>, String), AppError> {
        let (engine, version, row) = EngineIds::slot_target(doc, &app.runners, body)?;
        let pins = EnginePins::of(doc, &app.runners)?;
        let release = version.resolved(pins.pin(&engine)).map(str::to_owned);
        let row = row.ok_or_else(|| {
            AppError::new("placement needs an engine ID").said("trainNeedsId", std::iter::empty::<(&str, &str)>())
        })?;
        Ok((engine, release, row.number))
    }

    /// Read scalar aliases for the legacy plan, without writing a layout marker or requesting a gesture.
    pub(crate) fn scalar_config(app: &App, body: &Value, config: Value) -> Result<Value, AppError> {
        if !body.get("values").and_then(Value::as_object).is_some_and(|v| !v.is_empty()) {
            return Ok(config);
        }
        let mut fields = BuildFields::of_value(&config);
        app.admin.read(|doc| EngineIds::project_values(doc, &app.runners, body, &mut fields))?;
        Ok(fields.to_value())
    }

    /// Resolve the same ID, values and model as a start. No mutation of a saved build.
    pub(crate) fn prepare(app: &'a App, body: &Value, host_id: &str) -> Result<Self, AppError> {
        let (engine, version, id) = app.admin.read(|doc| Self::target(app, doc, body))?;
        let mut fields = BuildFields::of_object(body.get("config")).ok_or_else(|| AppError::new("placement needs config"))?;
        if RunnerRegistry::runner_id(&fields) != engine {
            return Err(AppError::with_status(format!("config and engine ID {} disagree", id), 409)
                .said("trainMismatch", [("id", id.as_str())]));
        }
        // Also mark a completed proposal submitted without a gesture. Its next start must repeat these checks.
        if fields.get(Self::LAYOUT).is_none() {
            fields.put(Self::LAYOUT, json!({}));
        }
        Self::check_paths(app, &fields)?;
        fields.as_map_mut().remove(Field::LLAMA_MODELS_DIR.name());
        let aliases = BuildLine::of(app).aliases()?;
        let values = if app.runners.get(&engine).starts_from_commands() {
            BuildValues::for_start(body)?
        } else {
            BuildValues::of_slot(body)?
        };
        aliases.roles.lay(&mut fields, &values, &id);
        let host = CellRamPlan::heard(app, host_id);
        let gpus = Coerce::list(host.as_ref().and_then(|h| h.get("gpus")));
        let machine = gpus
            .iter()
            .filter(|g| g.get("available") != Some(&Value::Bool(false)))
            .filter_map(|g| Coerce::str_of(g.get("index")).parse::<u32>().ok())
            .collect();
        let models = app.models_dir().to_string_lossy().into_owned();
        let located = ScoutCellConfig::new(Some(&fields.to_value()), &models).located("");
        let found = CellCommand::of(app).model_paths(&located, Some(&ModelList::locations(app, false)));
        let header = CellRamPlan::weight_header(app, &found, None);
        let mut train = Self {
            app,
            engine,
            version,
            id,
            aliases,
            values,
            fields,
            host,
            gpus,
            machine,
            found,
            header,
            changes: Vec::new(),
            moved: false,
            argv: None,
        };
        if let Some(change) = body.get("placement") {
            train.apply(change)?;
        }
        train.aliases.roles.lay(&mut train.fields, &train.values, &train.id);
        train.check()?;
        Ok(train)
    }

    fn apply(&mut self, change: &Value) -> Result<(), AppError> {
        let kind = change.get("kind").and_then(Value::as_str);
        if change.as_object().is_none_or(|map| {
            map.keys().any(|key| match key.as_str() {
                "kind" => kind.is_none(),
                "card" | "place" => false,
                "cards" | "mode" | "shares" => kind != Some("model"),
                "aliasId" | "value" => !matches!(kind, Some("part" | "file") | None),
                _ => true,
            })
        }) {
            return Err(AppError::new("unexpected field for this placement"));
        }
        match kind {
            Some("model") => self.move_model(change)?,
            Some("projector" | "draft") => self.move_companion(change)?,
            Some("part" | "file") | None if change.get("aliasId").is_some() => self.move_alias(change)?,
            _ => return Err(AppError::new("choose model, projector, draft or aliasId")),
        }
        Ok(())
    }

    fn check_paths(app: &App, fields: &BuildFields) -> Result<(), AppError> {
        let root = app.models_dir();
        for field in [
            Field::MODEL_FILE,
            Field::MMPROJ_FILE,
            Field::SPEC_DRAFT_MODEL_FILE,
            Field::STRATA_META_FILE,
            Field::STRATA_ENGRAM_FILE,
        ] {
            let rel = fields.word(field);
            if !rel.is_empty() {
                crate::models::part_index::PartIndex::safe(&root, &rel)?;
            }
        }
        Ok(())
    }

    fn check(&mut self) -> Result<(), AppError> {
        self.values.check(&self.aliases.records, &self.id)?;
        self.check_layout()?;
        self.check_parts()?;
        self.app.runners.for_config(&self.fields).check_placement(&self.fields)?;
        if self.app.runners.for_config(&self.fields).starts_from_commands() {
            self.argv = Some(self.line(&self.fields)?);
        }
        Ok(())
    }

    /// The line a start of `fields` with this candidate's values runs.
    fn line(&self, fields: &BuildFields) -> Result<Vec<String>, AppError> {
        let root = self.app.models_dir();
        let located = ScoutCellConfig::new(Some(&fields.to_value()), &root.to_string_lossy()).located("");
        let locations = ModelList::locations(self.app, false);
        Ok(BuildLine::of(self.app).local(&located, &self.values, &self.id, &self.aliases, Some(&locations))?.argv())
    }

    fn unled(&self, flags: &[&str]) -> Result<(), AppError> {
        for word in ShellSplit::words(&self.fields.word(Field::EXTRA_ARGS)) {
            let flag = word.split('=').next().unwrap_or_default();
            if flags.contains(&flag) {
                return Err(AppError::with_status(format!("EXTRA_ARGS already controls {flag}"), 409)
                    .said("partMoveOwnWords", [("field", "EXTRA_ARGS"), ("flag", flag)]));
            }
        }
        Ok(())
    }

    fn shares(raw: &Value) -> Result<[f64; 2], AppError> {
        let pair = raw.as_array().and_then(|array| {
            let [a, b] = array.as_slice() else { return None };
            Some([a.as_f64()?, b.as_f64()?])
        });
        pair.filter(|[a, b]| *a > 0. && *b > 0. && (a + b).is_finite() && *a / (a + b) > 0. && *b / (a + b) > 0.).ok_or_else(
            || {
                AppError::new("shares must be two positive finite numbers")
                    .said("trainShares", std::iter::empty::<(&str, &str)>())
            },
        )
    }

    /// Weighed on `machine` and not on the last report of its own.
    pub(crate) fn stand_on(&mut self, machine: &Value) {
        self.gpus = Coerce::list(machine.get("gpus"));
        self.host = Some(machine.clone());
    }

    fn available(&self, card: u32) -> Result<(), AppError> {
        if !self.machine.contains(&card) {
            return Err(AppError::with_status(format!("GPU {card} is unavailable on this machine"), 409)
                .said("trainUnavailable", [("card", card.to_string())]));
        }
        Ok(())
    }

    /// Input for the existing atomic save. Role words are only a view of the values.
    pub(crate) fn candidate(&self, body: &Value) -> Value {
        let mut result = body.clone();
        let mut config = self.fields.clone();
        AliasRoles::unlay(config.as_map_mut());
        Coerce::put(&mut result, "config", config.to_value());
        Coerce::put(&mut result, "engineId", json!(self.id));
        Coerce::put(&mut result, "values", self.values.json());
        result
    }

    /// Combined preview of every affected wagon, with no writes.
    pub(crate) fn preview(&self, host_id: &str, cell: &PlannedCell) -> Result<Value, AppError> {
        let editor = super::part_places::WeightForm::Train(&self.id);
        let (mut plan, measured) =
            CellRamPlan::on_report(self.app, &self.fields.to_value(), host_id, cell, Some(editor), self.host.as_ref());
        let mut result = self.candidate(&json!({}));
        Coerce::put(&mut result, "changes", json!(self.changes));
        Coerce::put(&mut result, "argv", json!(self.argv));
        // A custom line with no registry runner has no parts calculation (#719).
        // Keep its checked legacy start. A missing parts array alone grants no exception.
        if !self.app.runners.knows(&self.engine) && CellRamPlan::custom_launch_by_id(self.app, &self.id).is_some() {
            Coerce::put(&mut plan, "trainUnsupported", json!(self.id));
            if !self.changes.is_empty() {
                Coerce::put(&mut result, "layout", self.layout()?);
                Coerce::put(&mut plan, "train", result);
            }
            return Ok(plan);
        }
        let mut rows = plan.get("parts").and_then(Value::as_array).cloned().ok_or_else(|| AppError::new("plan missing parts"))?;
        let load = self.parts(&mut rows, Some(&mut result))?;
        if self.is_pack() {
            self.pack_memory(&mut result, measured.as_ref())?;
        } else {
            self.weigh(&mut plan, &load, host_id, cell);
        }
        for row in rows.iter_mut().filter(|row| row.get("aliasId").is_some()) {
            let advice = row
                .get("places")
                .and_then(Value::as_array)
                .and_then(|lanes| Self::advice(row.get("now")?, lanes, plan.get("needVsBound")?));
            Coerce::put(row, "recommend", json!(advice));
        }
        self.card_forecast(&mut result, cell);
        self.settle(&mut result)?;
        self.totals(&mut result, &plan, &rows);
        Coerce::put(&mut result, "layout", self.layout()?);
        Coerce::put(&mut plan, "parts", json!(rows));
        Coerce::put(&mut plan, "train", result);
        Ok(plan)
    }
}
