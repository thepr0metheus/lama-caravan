//! One save of a build: what a request sends, and the values by alias ID it keeps (#651 step 5).

use super::*;
use crate::domain::aliases::{Aliases, ServiceFields};
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::{EngineIdRow, OwnLine};
use crate::store::base::Document;

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

/// What one save of a build sends, each part where the request sends it: its fields, its values by alias ID, its model, its name and its engine ID.
///
/// A build of a moved engine saved with values keeps them as sent, each held to its alias on the build's engine ID
/// (`BuildValues::check`). The save writes none of its fields from them (#651 step 5, the coordinator's variant 1): a release before
/// starts the build by the fields the move left, and this release by its values.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildSave<'req> {
    /// The fields of the build (`config`).
    pub config: Option<&'req Value>,
    /// Its values by alias ID (`values`).
    pub values: Option<&'req Value>,
    /// The model its record names.
    pub model: RecordModel<'req>,
    /// Its name on the board.
    pub label: Option<&'req Value>,
    /// The engine ID it is put on (`engineId`).
    pub engine_id: Option<&'req Value>,
    /// Whether the save is of a build the document keeps already, named by its cell's id (`save-config` with its `cellId`): one the document no longer keeps
    /// under the lock is not made again — 404, as a request that names no kept cell is answered, and nothing is written (the review's I1 on 03f2ef762: a save
    /// read before a delete put the deleted build back). A save that makes a build (added, reserved, an agent's draft, from its scout's report) makes it as before.
    pub kept: bool,
    /// For an explicit replacement of a waiting record only: its machine and version when Settings opened.
    pub recovery: Option<&'req Value>,
    /// The build as the page had read it (`OpenedBuild::hold`): none of a save that says nothing of it.
    pub read: Option<&'req Value>,
    /// What its request marks beside the settings (`cacheModels`, the set it was launched from), written with them: a second tab reads all of it or none.
    pub marks: Option<&'req Map<String, Value>>,
    /// The build a start read, where the save is the record the start keeps of the build it started (`ScoutStart::start`): the record
    /// keeps the build's decision whatever fields it writes, and is refused nothing for them (the coordinator's boundary 1.4 on !1149,
    /// and I1 point 3): the start ran, and its record is no operator's change of the build. Over a build changed or moved to another
    /// machine since the start read it the record writes nothing (the review's I3 on 03f2ef762 and B on 8ce751052, `finds`).
    pub started: Option<&'req Value>,
}

impl<'req> BuildSave<'req> {
    /// What request `body` sends of a build: its `config`, its `values` and its `engineId`. Its model and its name are the caller's.
    pub fn asked(body: &'req Value) -> Self {
        Self { config: body.get("config"), values: body.get("values"), engine_id: body.get("engineId"), ..Self::default() }
    }

    /// A configuration or a reassignment needs the target engine's values. A reservation or a label alone changes neither.
    pub(crate) fn require_values(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        previous: Option<&Value>,
    ) -> Result<(), AppError> {
        if self.kept {
            crate::fleet::ram_plan::train::Train::require_layout(previous, self.config)?;
        }
        if self.values.is_some_and(|value| !value.is_null()) {
            return Ok(());
        }
        let config = BuildFields::of_object(self.config);
        let target = self.engine_id.and_then(Value::as_str).map(Coerce::strip).filter(|id| !id.is_empty());
        let changed = target.is_some() && target != previous.and_then(|slot| slot.get("engineId")?.as_str());
        if config.is_none() && (!changed || previous.is_none()) {
            return Ok(());
        }
        let row = target.map(|id| EngineIds::find(doc, registry, id)).transpose()?.flatten();
        let engine = target
            .map_or_else(|| config.as_ref().map(RunnerRegistry::runner_id), |_| row.as_ref().and_then(|r| r.engine.clone()));
        if let Some(engine) = engine
            && OwnLine::values_kept(row.as_ref(), registry.get(&engine))
        {
            return Err(AppError::new(format!("{engine} needs alias values. Refresh the page and save again."))
                .said("buildValuesRequired", [("engine", engine)]));
        }
        Ok(())
    }
    /// What this save finds of build `id` under the lock, as the document keeps it then (`existing`), before it writes anything. A save
    /// of a kept build (`kept`) deleted since it was read makes nothing: 404, as a request that names no kept cell is answered (the review's
    /// I1 on 03f2ef762). A start's record (`started`) of a build changed since the start read it — its fields, engine ID, model,
    /// values or machine — writes nothing, and answers the build as it stands (the review's I3 on 03f2ef762, and B on 8ce751052: a move
    /// of its machine's cells was undone): none of the start's fields, model, engine ID or machine over the operator's save or move.
    /// `None` where the save writes.
    pub(super) fn finds(&self, host_id: &str, id: &str, existing: Option<&Value>) -> Result<Option<Value>, AppError> {
        if self.kept && !existing.is_some_and(|slot| Coerce::truthy(Some(slot))) {
            return Err(ServerCells::gone(id));
        }
        if let Some(recovery) = self.recovery
            && !existing.is_some_and(|slot| KeptCells::matches(slot, host_id, id, recovery))
        {
            return Err(AppError::with_status("The assembly changed. Reopen Settings and check its current configuration.", 409)
                .said("buildRecoveryChanged", [] as [(&str, &str); 0]));
        }
        let changed = self.started.filter(|read| BuildRead::changed(read, existing));
        Ok(changed.map(|_| existing.cloned().unwrap_or(Value::Null)))
    }

    /// The values this save keeps on build `slot`, as the save leaves its fields and its engine ID: none where it sends none (`null`
    /// is none). A build of a moved engine keeps the values sent. An engine not moved starts by its fields, and a build with no engine
    /// ID has no commands its values are read by: an empty object is no values there, and a value is refused with why.
    pub(crate) fn kept_values(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        slot: &Value,
    ) -> Result<Option<BuildValues>, AppError> {
        let Some(sent) = self.values.filter(|sent| !sent.is_null()) else {
            return Ok(None);
        };
        let values = BuildValues::read(Some(sent))?;
        let (engine, _, row) = EngineIds::slot_target(doc, registry, slot)?;
        let keeps = OwnLine::values_kept(row.as_ref(), registry.get(&engine));
        match row.as_ref().map(|row: &EngineIdRow| row.number.as_str()) {
            Some(engine_id) if keeps => {
                values.check(&Aliases::rows(doc, registry)?.0, engine_id)?;
                Ok(Some(values))
            }
            _ if values.is_empty() && !keeps => Ok(None),
            Some(_) => Err(AppError::new(format!("{engine} starts by its fields: a save of its build sends no values"))),
            None => Err(AppError::new(format!("{engine} has no engine ID: values are read by the commands of one"))),
        }
    }

    /// What this save leaves build `slot` on, its fields and its engine ID written over the build `before`. The values it sends, held
    /// to its engine ID (`kept_values`). A save that sends none translates none of the fields (the review's finding 1 on !1149): a build of
    /// a moved engine keeps its decision as it stands — its values, or the reasons it stays on its fields —, and one that keeps neither
    /// stays on its fields until the move decides it at the next start of the controller (`LaunchLines::move_saved`), the one decision
    /// that compares its lines. So does the record a start keeps of the build it started (`started`), whatever it writes, and a save
    /// that changes no field of the build's line and not its engine ID (`BuildBefore::changed_in`: its name is no part of its line). A
    /// build on values whose line the save changes, its values unsent, lets them go only where they say the line of its fields
    /// (`let_go`, `held`): an agent's draft keeps its cell by its config alone, and its line of fields starts it then, until the move
    /// decides it again. A build whose engine ID names an engine that starts by its fields keeps its decision as it lies, until the
    /// operator changes its own engine ID (the review's C on 8ce751052): its values start it again where its engine ID names an engine that
    /// starts from alias commands again.
    pub(super) fn decide(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        slot: &mut Value,
        before: &BuildBefore,
        held: Option<&HeldValues>,
    ) -> Result<(), AppError> {
        // Whether the fields saved are a build of an engine that starts from alias commands; none saved, none weighed.
        let of_moved = self.config.filter(|config| config.is_object()).and_then(|_| BuildFields::of_object(slot.get("config")));
        match self.kept_values(doc, registry, slot)? {
            Some(values) => LaunchLines::keep(slot, &Ok(values)),
            // A start's record keeps the build's decision whatever it writes, and lets no values go (the review's C on 8ce751052): the start
            // ran, and its record is no operator's change of the build.
            None if self.started.is_some() => {}
            None if of_moved.is_some_and(|kept| !registry.for_config(&kept).starts_from_commands()) => {
                // Values on an engine that starts by its fields lie as they are, and so do the reasons a build stays on its fields for:
                // where its engine ID names an engine that starts from alias commands again, they start it again (the review's C on
                // 8ce751052). A save without values, `values: {}` and an edit of its fields let none go; the operator's change of the
                // build's own engine ID does (`BuildBefore::left`) — held to the build as the save read it (the review's A), and values that
                // started it only where they say the line of its fields (the review's I4 on 03f2ef762).
                if before.left(slot) {
                    Self::let_go(doc, registry, slot, before, held, ValuesWay::FieldsFirst)?;
                    Coerce::take(slot, LaunchLines::REFUSED_KEY);
                }
            }
            None if !before.changed_in(slot, registry) => {}
            None => Self::let_go(doc, registry, slot, before, held, ValuesWay::Send)?,
        }
        Ok(())
    }

    /// The values of build `slot`, whose line a save that sends none changes (the review's I1 on !1149, the coordinator's boundary I1 point
    /// 2): values that say the line of its fields go, nothing of the build lost, and the line of its new fields starts it until the move
    /// decides it again; values that say another line are the build's and are not let go — the save is refused with 409 before anything
    /// is written, naming what differs and the way (`way`). What they say was read before the save held the document (`HeldValues::read`),
    /// and is held to `doc` as the lock holds it: a build changed since, or the commands its check read (`CheckedCommands`, the review's I2 on
    /// 03f2ef762), refuses the save, to be sent again — whatever way the values go (the review's A on 8ce751052: an engine ID put on an
    /// engine that starts by its fields between the reading and the write let them go unchecked). Then the snapshot is the document's,
    /// and what the values say is weighed where the way weighs it (`ValuesWay::weighs`). A build on its fields keeps the reasons it stays
    /// there for.
    fn let_go(
        doc: &Document,
        registry: &RunnerRegistry,
        slot: &mut Value,
        before: &BuildBefore,
        held: Option<&HeldValues>,
        way: ValuesWay,
    ) -> Result<(), AppError> {
        let Some(values) = slot.get(BuildValues::KEY).cloned() else {
            return Ok(());
        };
        let cell = Coerce::text(slot.get("id"));
        let again = |what: &str| {
            AppError::with_status(format!("{cell}: {what} changed while its save was read: send the save again"), 409)
        };
        let Some(held) = held.filter(|held| held.before == *before && held.values == values) else {
            return Err(again("the build"));
        };
        if held.commands != CheckedCommands::of(doc, registry, &before.slot())? {
            return Err(again("its engine ID or the commands of its aliases"));
        }
        if way.weighs(held.commands.on_moved(registry)) && !held.reasons.is_empty() {
            return Err(AppError::with_status(
                format!(
                    "{cell}: its values say another line than its fields: {}. {}",
                    held.reasons.iter().map(|why| BuildValues::diagnosis(why)).collect::<Vec<_>>().join("; "),
                    way.words()
                ),
                409,
            ));
        }
        Coerce::take(slot, BuildValues::KEY);
        Ok(())
    }
}

/// What a save refused for values that say another line than the build's fields does instead (`BuildSave::let_go`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValuesWay {
    /// The build stays on an engine that starts from alias commands: the save sends the values the build is to keep.
    Send,
    /// The save puts the build on an engine that starts by its fields and keeps no values (the review's I4 on 03f2ef762): fields that say
    /// the line of its values are saved first, and then its engine ID changes.
    FieldsFirst,
}

impl ValuesWay {
    /// Whether values that say another line than the build's fields refuse the way, the build as the save read it on an engine that
    /// starts from alias commands or not (`on_moved`). A build that stays on such an engine keeps its values where they say another
    /// line, as the operator sends them. The values of a build an engine that starts by its fields started said no line of it: they go
    /// onto another such engine with nothing of its line lost, and the way of such a refusal — fields that say the line of its values
    /// first — no build of such an engine could take.
    fn weighs(self, on_moved: bool) -> bool {
        match self {
            Self::Send => true,
            Self::FieldsFirst => on_moved,
        }
    }

    /// The words of the way. They name none of the values the build keeps (the review's Minor 1 on 03f2ef762): the reasons say what
    /// differs, and an agent's draft carries the words on as the reason of its operation (`agent_run`).
    fn words(self) -> &'static str {
        match self {
            Self::Send => {
                "A save that changes a field of its line or its engine ID sends the values the build is to keep (`values`)"
            }
            Self::FieldsFirst => {
                "Its new engine ID starts by its fields and keeps no values: save fields that say the line of its values first, then \
                 change its engine ID"
            }
        }
    }
}

/// What a save that sends no values read of the values build `slot` keeps, before the save held the document — the check of lines reads
/// it (`LaunchLines::values_against_fields`): the build as it stood, its values, why they say another line than its fields (none where
/// they say the same line), and what the check read beside the build (`CheckedCommands`). One read of the document gives all of it.
#[derive(Debug, Clone)]
pub(crate) struct HeldValues {
    before: BuildBefore,
    values: Value,
    reasons: Vec<String>,
    commands: CheckedCommands,
}

impl HeldValues {
    /// What `app` reads of the values cell `id` keeps, for save `save`: none for recovery (a wait has no values), a save sending values or a start's record — it
    /// lets none go —, or where the cell keeps none. `values: {}` lets them go onto an engine that starts by its fields (the review's I4 on
    /// 03f2ef762): it is read.
    pub(crate) fn read(app: &App, id: &str, save: &BuildSave<'_>) -> Result<Option<Self>, AppError> {
        if save.recovery.is_some()
            || save.started.is_some()
            || save.values.and_then(Value::as_object).is_some_and(|sent| !sent.is_empty())
        {
            return Ok(None);
        }
        let lines = LaunchLines::of(app);
        let read = app.admin.read(|doc| {
            let slot = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(|s| s.get(id))?;
            let values = slot.get(BuildValues::KEY)?.clone();
            Some((slot.clone(), values, CheckedCommands::of(doc, &app.runners, slot), lines.lines_read(doc, id, slot)))
        });
        let Some((slot, values, commands, read)) = read else {
            return Ok(None);
        };
        let reasons = lines.values_against_fields(&slot, read?)?;
        Ok(Some(Self { before: BuildBefore::of(&slot), values, reasons, commands: commands? }))
    }
}

/// What the check of a build's lines read of the document beside the build (the review's I2 on 03f2ef762): the engine its engine ID names,
/// with the version and the number, and the aliases its line is laid from — of each alias with a command on that number its ID, its role,
/// its template and that command, in the order the line lays them, and of every other alias the role it holds. A save lets the build's
/// values go on these as the document keeps them at its write (`BuildSave::let_go`): changed since the check read them, the save is
/// refused, to be sent again. An edit of another build, of a machine's record or of the commands of another engine ID changes none.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CheckedCommands {
    target: Value,
    aliases: Vec<Value>,
}

impl CheckedCommands {
    /// What the check of build `slot`'s lines reads of `doc` beside the build.
    pub(crate) fn of(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> Result<Self, AppError> {
        let target = match EngineIds::slot_target(doc, registry, slot) {
            Ok((engine, version, row)) => {
                json!({"engine": engine, "version": version.json(), "number": row.map(|row| row.number)})
            }
            Err(error) => json!({"refused": error.message}),
        };
        let number = target.get("number").and_then(Value::as_str);
        let aliases = Aliases::rows(doc, registry)?.0.iter().filter_map(|alias| Self::alias(&alias.json(), number)).collect();
        Ok(Self { target, aliases })
    }

    /// Whether the engine the build's engine ID named, as the check read it, starts from alias commands. An engine ID
    /// the check could not read names none.
    fn on_moved(&self, registry: &RunnerRegistry) -> bool {
        self.target.get("engine").and_then(Value::as_str).is_some_and(|engine| registry.get(engine).starts_from_commands())
    }

    /// What the line of a build on engine ID `number` reads of alias `record`: none where it has no command on it and holds no role.
    fn alias(record: &Value, number: Option<&str>) -> Option<Value> {
        let (id, role) = (record.get("id"), record.get("role").filter(|role| !role.is_null()));
        match number.and_then(|number| record.get("commands")?.get(number)) {
            Some(command) => Some(json!({"id": id, "role": role, "template": record.get("template"), "command": command})),
            None => role.map(|role| json!({"id": id, "role": role})),
        }
    }
}

/// A build as it stood before a save: its fields and its engine ID. A save that sends no values keeps the build's decision where it
/// leaves its engine ID and every field of its line as they were (`changed_in`, `BuildSave::decide`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct BuildBefore {
    config: Option<Value>,
    engine_id: Option<Value>,
}

impl BuildBefore {
    /// Build `slot` as it stands.
    pub(super) fn of(slot: &Value) -> Self {
        Self { config: slot.get("config").cloned(), engine_id: slot.get("engineId").cloned() }
    }

    /// The build as it stood, as a slot: its fields and its engine ID, what the target of its engine ID reads (`EngineIds::slot_target`).
    fn slot(&self) -> Value {
        json!({"config": self.config, "engineId": self.engine_id})
    }

    /// Whether `slot` is on another engine ID than this build was on: the operator's change of the build's own engine ID.
    fn left(&self, slot: &Value) -> bool {
        Self::of(slot).engine_id != self.engine_id
    }

    /// Whether `slot` is another build than this one: its engine ID changed, or a field of its line. A service field of its runner's
    /// builds on values (`ServiceFields`: its name, its model's, its own words, …) is none: its values say the build as they did
    /// (the review's I1 on !1149: a new name let a window of 16384 go back to the 8192 of its fields).
    fn changed_in(&self, slot: &Value, registry: &RunnerRegistry) -> bool {
        if self.left(slot) {
            return true;
        }
        let fields = |config: Option<&Value>| config.map_or_else(BuildFields::new, BuildFields::of_value);
        let (was, is) = (fields(self.config.as_ref()), fields(slot.get("config")));
        // absent-ok: a runner whose builds start from their fields has no service fields: every field is one of its line.
        let service = ServiceFields::of(registry.for_config(&is)).unwrap_or_default();
        was.names()
            .chain(is.names())
            .any(|field| !service.contains(&field.as_str()) && was.get_named(field) != is.get_named(field))
    }
}

impl ServerCells<'_> {
    /// The fields a save keeps of `config`, on the engine an engine ID names (`engine`, none where it names none): no empty value, no
    /// port (a cell gets one when it starts), no role words (a view of the values, never stored), its runner the engine's; and for a
    /// build of a moved engine the save's cleaning — `LlamaFields::cleaned` for the llama.cpp family, the fields as the runner's line of
    /// fields reads them for any other (`Runner::fields_as_read`, #651 step 2: a vLLM build saved with `auto` keeps no `--dtype auto`
    /// its line of before never said). The one cleaning of the save, of the trial of an engine ID and of the line block of the form
    /// (`LaunchLines::tried`, note 18165): the three read one build.
    pub fn kept_config(registry: &RunnerRegistry, config: &BuildFields, engine: Option<&str>) -> BuildFields {
        let mut kept: BuildFields =
            config.iter().filter(|(k, v)| !v.is_null() && k.as_str() != "PORT").map(|(k, v)| (k.clone(), v.clone())).collect();
        // The role words are a view of the values a build keeps by alias ID (#650 step 2): never stored.
        AliasRoles::unlay(kept.as_map_mut());
        if let Some(engine) = engine
            && RunnerRegistry::runner_id(&kept) != engine
        {
            kept.put(Field::RUNNER, json!(engine));
        }
        let runner = registry.for_config(&kept);
        if !runner.starts_from_commands() {
            return kept;
        }
        if runner.row().llama_config {
            return LlamaFields::of(&kept).cleaned().config();
        }
        runner.fields_as_read(&kept)
    }
}
