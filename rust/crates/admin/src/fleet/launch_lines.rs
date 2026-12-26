//! The lines of this caravan's builds (#650 step 1, #651 steps 1–4; plan #627 sections 2, 3 and 7). Three questions over one reading of
//! a build:
//!
//! - what a save keeps a build of a moved engine on (`tried` asks it before the save, for the trial of an engine ID and the line block of
//!   the form): the values it sends, held to its engine ID (`BuildSave::kept_values`), or else the decision the build keeps. A save
//!   translates none of a build's fields (the review's finding 1 on !1149: the record a start keeps of the build it started is a save with
//!   no values, and its translation, which compared no line, took a build the move had left on its fields onto values that changed its
//!   line). A build that keeps no decision stays on its fields, and the transitional line of fields starts it, until the move.
//! - the move of the saved builds of the moved engines onto their values at the start of a release (`move_saved`, in `moving`): the one
//!   decision that takes a build from its fields onto values. A build goes onto its values only where its line stays the same; every
//!   other stays on its fields with the reasons named (`valuesRefused`).
//! - the check of lines (`report`, `GET /api/aliases/lines`, in `checking`): for each build, its line of before, the line of its values, and every
//!   difference, and a count by engine. It writes nothing.

use crate::app::App;
use crate::domain::aliases::{AliasRecord, Aliases, BuildValues, OldLaunch};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::fleet::launch::LaunchScript;
use crate::fleet::server_cells::{BuildSave, ServerCells};
use crate::models::locator::Locations;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

mod checking;
mod moving;

pub use moving::MoveCheck;

/// One saved build as the check reads it out of the document.
struct SavedBuild {
    cell: String,
    slot: Value,
    engine: String,
    /// A failed lookup leaves only the old RUNNER for grouping, not a confirmed package.
    engine_resolved: bool,
    /// Its engine ID, or why it has none.
    engine_id: Result<String, String>,
    /// Its fields as a start reads them, with the port the scout leases at the start stood in by the first of the range: a saved build
    /// keeps no port, and both lines say the same one.
    config: BuildFields,
}

impl SavedBuild {
    /// Whether the build keeps no values: a build of before the move of its engine, or one kept on its fields with reasons.
    fn on_fields(&self) -> bool {
        self.slot.get(BuildValues::KEY).is_none()
    }

    /// The reasons the build was kept on its fields for, as it keeps them; none for a build of before the move of its engine.
    fn reasons(&self) -> Option<&Value> {
        self.slot.get(BuildValues::REFUSED_KEY)
    }
}

/// A build tried before its save, as the save would keep it (`LaunchLines::tried`).
pub struct TriedBuild {
    /// Its fields, cleaned as the save keeps them (`ServerCells::kept_config`).
    pub config: BuildFields,
    /// Its engine ID; "" where its engine has none.
    pub engine_id: String,
    /// The save's decision: its values, or why it stays on its fields; none for a build of an engine not moved.
    pub values: Option<BuildValues>,
    /// The aliases the decision read, in their order of groups and places.
    pub aliases: Vec<AliasRecord>,
}

impl TriedBuild {
    /// What the save would keep the build on: `values` or `fields`, as the form reads it.
    pub fn basis(&self) -> &'static str {
        match self.values {
            Some(_) => "values",
            None => "fields",
        }
    }
}

/// The lines of `app`'s builds.
pub struct LaunchLines<'app> {
    app: &'app App,
}

impl<'app> LaunchLines<'app> {
    /// The key a build keeps, while it stays on its fields, the reasons its move or its save named.
    pub const REFUSED_KEY: &'static str = BuildValues::REFUSED_KEY;

    /// The lines of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// A decision written on a build: its values, or the reasons it stays on its fields — never both.
    pub fn keep(slot: &mut Value, decided: &Result<BuildValues, Vec<String>>) {
        match decided {
            Ok(values) => {
                Coerce::put(slot, BuildValues::KEY, values.json());
                Coerce::take(slot, Self::REFUSED_KEY);
            }
            Err(reasons) => {
                Coerce::take(slot, BuildValues::KEY);
                Coerce::put(slot, Self::REFUSED_KEY, json!(reasons));
            }
        }
    }

    /// What a save of build `config` on engine ID `engine_id` would keep it on, written nowhere (#650: the build form's trial of an
    /// engine ID promises the line of its commands only for `values`).
    pub fn basis(&self, config: &BuildFields, engine_id: &str, values: Option<&Value>) -> Result<&'static str, AppError> {
        Ok(self.tried(config, engine_id, values)?.basis())
    }

    /// Build `config` with `values` (by alias ID, none for a build the form holds on its fields) as a save on engine ID `engine_id` would
    /// keep it, written nowhere: its fields cleaned as the save cleans them (`ServerCells::kept_config`, note 18165: one cleaning for the
    /// save, its trial and the line block), on the engine the ID names, and the save's decision (`BuildSave::kept_values`: the values sent,
    /// checked on the ID; without them `decide` on its fields). `engine_id` "" names none, and the build is read on its engine's first ID,
    /// as a save that names none keeps it; an ID that is not, or that names no engine, is refused, and so are values the save refuses.
    pub fn tried(&self, config: &BuildFields, engine_id: &str, values: Option<&Value>) -> Result<TriedBuild, AppError> {
        let registry = &self.app.runners;
        self.app.admin.read(|doc| {
            let slot = json!({"config": config, "engineId": engine_id});
            let (engine, _, row) = EngineIds::slot_target(doc, registry, &slot)?;
            let save = BuildSave { config: slot.get("config"), values, engine_id: slot.get("engineId"), ..BuildSave::default() };
            save.require_values(doc, registry, None)?;
            let config = ServerCells::kept_config(registry, config, Some(&engine));
            let values = save.kept_values(doc, registry, &slot)?;
            let aliases = if values.is_some() { Aliases::rows(doc, registry)?.0 } else { Vec::new() };
            // absent-ok: an engine with its own line needs no ID to read a command.
            let engine_id = row.map_or_else(String::new, |row| row.number);
            Ok(TriedBuild { config, engine_id, values, aliases })
        })
    }

    /// All builds and aliases read in one snapshot for migration.
    fn saved(&self) -> Result<(Vec<SavedBuild>, Vec<AliasRecord>), AppError> {
        self.app.admin.read(|doc| self.saved_in(doc))
    }

    /// The report reads the linked packages from this same snapshot.
    fn saved_in(&self, doc: &Document) -> Result<(Vec<SavedBuild>, Vec<AliasRecord>), AppError> {
        let registry = &self.app.runners;
        let port = self.app.paths.cell_ports.base.to_string();
        let (aliases, _) = Aliases::rows(doc, registry)?;
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        let saved = slots.into_iter().flatten().filter(|(_, slot)| slot.get("config").is_some_and(Value::is_object));
        Ok((saved.map(|(cell, slot)| Self::build(doc, registry, cell, slot, &port)).collect(), aliases))
    }

    fn build(doc: &Document, registry: &RunnerRegistry, cell: &str, slot: &Value, port: &str) -> SavedBuild {
        let mut config = EngineIds::slot_config(doc, registry, slot);
        if Coerce::stripped(config.get(Field::PORT)).is_empty() {
            config.put(Field::PORT, json!(port));
        }
        let target = EngineIds::slot_target(doc, registry, slot);
        let engine_resolved = target.is_ok();
        let (engine, engine_id) = match target {
            Ok((engine, _, Some(row))) => (engine, Ok(row.number)),
            Ok((engine, _, None)) => (engine.clone(), Err(format!("{cell}: {engine} has no engine ID"))),
            Err(error) => (RunnerRegistry::runner_id(&config), Err(format!("{cell}: {}", error.message))),
        };
        SavedBuild { cell: cell.to_string(), slot: slot.clone(), engine, engine_resolved, engine_id, config }
    }

    /// The line of before of `config` on this controller: the line of fields of its start script, with where its builder laid the build's
    /// own words in it (`LaunchScript::render_laid`) — never found by their text (the reader's A, C and D on !1149).
    fn old(&self, config: &BuildFields, locations: &Locations) -> Result<OldLaunch, String> {
        let (script, laid) = LaunchScript::of(self.app).render_laid(config, Some(locations)).map_err(|error| error.message)?;
        Ok(OldLaunch::from_script(&script)?.with_own(laid))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]
    #[path = "rejected_package/tests.rs"]
    mod rejected_package;
    #[path = "strata_window/tests.rs"]
    mod strata_window;

    use super::*;
    use crate::config::args::LlamaArgs;
    use crate::config::builder::CellCommand;
    use crate::config::builder::FoundFiles;
    use crate::config::fields::ConfigFields;
    use crate::config::text::ConfigText;
    use crate::domain::aliases::{AliasCommand, AliasTemplate, FieldsToValues, LineSource, OwnPlace, OwnWords};
    use crate::domain::param_entries::ParamEntries;
    use crate::domain::param_groups::ParamGroups;
    use crate::fleet::build_line::BuildLine;
    use crate::fleet::cell_ops::CellOps;
    use crate::fleet::server_cells::{BuildSave, HeldValues, KeptCells, RunMeasure};
    use crate::fleet::start::ScoutStart;
    use crate::routes::AllRoutes;
    use crate::store::topology::Topology;
    use crate::tests::{HandClock, OwnerAliases, PinsHeld, TestApp, TestFolder};
    use crate::web::server::ServedOnce;
    use rules::{AliasRole, RoleAnswer, RoleWords};
    use serde_json::Map;
    use std::collections::BTreeMap;
    use std::collections::BTreeMap as Commands;

    /// A caravan whose llama.cpp engine ID has two aliases: the window, by its role, and the temperature, by the key it kept from the
    /// dictionary (#648) — the two ways an alias reads its field until B11.
    fn caravan(app: &App) {
        caravan_saying(app, "--temp");
    }

    /// The same caravan, its temperature said behind `temperature`: a flag the start script does not write makes the two lines differ.
    fn caravan_saying(app: &App, temperature: &str) {
        app.admin.saving(|doc| {
            let groups: Map<String, Value> =
                ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
            doc.insert("paramGroups".into(), json!({"groups": groups, "order": ParamGroups::SEED}));
            let engine_id = EngineIds::ensure_for_engine(doc, &app.runners, "llama-server").unwrap().number;
            let alias = |id: &str, role: Option<AliasRole>, template: AliasTemplate, flag: &str| AliasRecord {
                id: id.to_string(),
                name: format!("Alias {id}"),
                comment: "made up".to_string(),
                group: "tabContext".to_string(),
                place: 1,
                role,
                template,
                commands: Commands::from([(
                    engine_id.clone(),
                    AliasCommand::Words { words: vec![flag.to_string(), "{v}".to_string()] },
                )]),
                part: None,
                notes: crate::domain::aliases::ValueNotes::none(),
                was: None,
            };
            let number = AliasTemplate::Number { integer: true, min: Some(0.0), max: Some(1_048_576.0), unit: None };
            let entries = ParamEntries::section(doc, "paramEntries").unwrap();
            for record in [
                alias("u-window", Some(AliasRole::Context), number, "--ctx-size"),
                alias("temperature", None, AliasTemplate::Text, temperature),
            ] {
                entries.insert(record.id.clone(), record.json());
            }
        });
    }

    fn save(app: &App, cell: &str, fields: Value, values: Value) -> Value {
        ServerCells::of(app)
            .save_build("box", cell, &BuildSave { config: Some(&config(fields)), values: Some(&values), ..BuildSave::default() })
            .unwrap()
    }

    fn refused_build(app: &App) -> Value {
        put_before(app, "c00000002", json!({"CTX_SIZE":"8192","TOP_P":"0.9"}));
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot("c00000002").unwrap();
            slot[LaunchLines::REFUSED_KEY] = json!(["TOP_P has no command"]);
            slot.clone()
        })
    }

    /// A llama.cpp build saved with its `fields` and the `values` it stands on, sent as the form sends them.
    fn save_on(app: &App, cell: &str, fields: Value, values: &Value) -> Value {
        let fields = config(fields);
        let save = BuildSave { config: Some(&fields), values: Some(values), ..BuildSave::default() };
        ServerCells::of(app).save_build("box", cell, &save).unwrap()
    }

    /// A llama.cpp build of before, `fields` over its model, that the move left on its fields with its reasons: the one decision that
    /// keeps a build there (the review's finding 1 on !1149: a save translates no field, so none keeps reasons of its own).
    fn left_on_fields(app: &App, cell: &str, fields: Value) -> Value {
        put_before(app, cell, fields);
        app.admin.save().unwrap();
        LaunchLines::move_saved(app).unwrap();
        let left = slot(app, cell);
        assert!(left[LaunchLines::REFUSED_KEY].is_array() && left.get(BuildValues::KEY).is_none(), "the condition: {left}");
        left
    }

    /// The review's builds on 8ce751052: llama.cpp builds of before, `cells`, on the engine ID `first` names, each with a window of 8192 in
    /// its fields and of 16384 in its values, and the command a custom engine runs. The ID of the window's alias.
    fn wider_on_values(app: &App, cells: &[&str], first: &str) -> String {
        for cell in cells {
            put_before(app, cell, json!({"CTX_SIZE": "8192", "COMMAND": "echo synthetic"}));
        }
        app.admin.save().unwrap();
        LaunchLines::move_saved(app).unwrap();
        let (window, engine_id) = (context_alias(app), json!(first));
        for cell in cells {
            let mut wider = slot(app, cell)[BuildValues::KEY].clone();
            wider[window.as_str()] = json!("16384");
            let save = BuildSave { values: Some(&wider), engine_id: Some(&engine_id), kept: true, ..BuildSave::default() };
            let saved = ServerCells::of(app).save_build("box", cell, &save).unwrap();
            assert_eq!((&saved["engineId"], &saved[BuildValues::KEY][window.as_str()]), (&engine_id, &json!("16384")), "{saved}");
        }
        window
    }

    /// Engine ID `number` put on engine `engine`, as /engines puts it (`EngineIds::put`): its builds' runner follows.
    fn put_on(app: &App, number: &str, engine: &str) {
        app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &json!({"number": number, "engine": engine}))).unwrap();
    }

    /// The number of the first engine ID of engine `engine`, made where there is none.
    fn engine_id_of(app: &App, engine: &str) -> Value {
        json!(app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, engine)).unwrap().number)
    }

    /// A llama.cpp build's fields, with `fields` over its model and port.
    fn config(fields: Value) -> Value {
        let mut config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "PORT": "22020"});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        config
    }

    /// The number of the llama.cpp engine's ID `caravan` made.
    fn llama_id(app: &App) -> String {
        app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "llama-server")).unwrap().number
    }

    /// The caravan as #648 left the owner's (`OwnerAliases`): the aliases the move of a real build reads. The number of the llama.cpp
    /// engine's ID.
    fn every_alias(app: &App) -> String {
        app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
        llama_id(app)
    }

    /// The command of the window's alias (`AliasRole::Context`) on engine ID `engine_id` made `words`, as the document keeps an edit of it.
    fn context_command(app: &App, engine_id: &str, words: &[&str]) {
        app.admin.saving(|doc| {
            let entries = ParamEntries::section(doc, "paramEntries").unwrap();
            let record = entries.values_mut().find(|record| record["role"] == json!("context")).unwrap();
            record["commands"][engine_id] = json!({"words": words});
        });
    }

    /// The ID of the window's alias (`AliasRole::Context`) as the document keeps it.
    fn context_alias(app: &App) -> String {
        app.admin.read(|doc| {
            let entries = doc.get("paramEntries").and_then(Value::as_object).unwrap();
            entries.values().find(|record| record["role"] == json!("context")).unwrap()["id"].as_str().unwrap().to_string()
        })
    }

    /// Engine ID `number` as the document keeps an edit of it on /engines: its `key` made `value`.
    fn engine_id_row(app: &App, number: &str, key: &str, value: Value) {
        app.admin.saving(|doc| {
            let rows = doc.get_mut(EngineIds::KEY).and_then(|ids| ids.get_mut("ids")).and_then(Value::as_array_mut).unwrap();
            rows.iter_mut().find(|row| row["number"] == json!(number)).unwrap()[key] = value;
        });
    }

    /// The start of cell `cell` on machine `box`, its build saved anew by `change` after the start read it and before its scout
    /// answered: the build after the start's record, and the build the save left.
    fn started_over(app: &App, cell: &str, change: &BuildSave<'_>) -> (Value, Value) {
        let read = slot(app, cell);
        let body = CellOps::of(app).scout_start_body("box", cell, &read, true).unwrap();
        ServerCells::of(app).save_build("box", cell, change).unwrap();
        let saved = slot(app, cell);
        let started = ScoutStart::of(app).start(&body, &read).unwrap();
        assert_eq!(started["ok"], json!(true), "the condition: the scout started it: {started}");
        (slot(app, cell), saved)
    }

    /// A build of before as a release of before saved it, `fields` over its model: no port, neither values nor reasons.
    fn put_before(app: &App, cell: &str, fields: Value) {
        let mut config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        app.admin.saving(|doc| Topology::of(doc).put_slot(cell, json!({"id": cell, "hostId": "box", "config": config})));
    }

    /// Cell `cell` as the document holds it; null where it holds none.
    fn slot(app: &App, cell: &str) -> Value {
        app.admin
            .read(|doc| doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(|s| s.get(cell)).cloned())
            .unwrap_or(Value::Null)
    }

    /// The line of build `slot` on its values, on this controller, without its binary.
    fn values_line(app: &App, slot: &Value, engine_id: &str) -> Vec<String> {
        let values = BuildValues::read(slot.get(BuildValues::KEY)).unwrap();
        let line = BuildLine::of(app);
        line.local(&BuildFields::of_value(&slot["config"]), &values, engine_id, &line.aliases().unwrap(), None).unwrap().argv()
    }

    /// The order of the line of values of cell `cell`, a build of an engine whose cell starts by a command line (docs/params.md
    /// «Порядок строки», the review of #651 steps 2–4, point 6): its service part's head first, then only the commands of its aliases, its
    /// service part's tail after them, and its own words last, with its runner's mark in front (`Runner::command_service`) — the mark
    /// the engine's, the words after it the operator's (the review's finding 5 on !1149); or, where a package's line says them (`{extra}`),
    /// the operator's words once and what that line says after them (item 10 of the fixes of !1149), the words of their group before
    /// them in the tail (the reader's C on !1149).
    fn holds_its_order(app: &App, cell: &str) {
        let slot = slot(app, cell);
        let config = Coerce::fields(&slot["config"]);
        let values = BuildValues::read(slot.get(BuildValues::KEY)).unwrap();
        let engine_id = app.admin.read(|doc| EngineIds::slot_target(doc, &app.runners, &slot)).unwrap().2.unwrap().number;
        let line = BuildLine::of(app);
        let said =
            line.command_line(&BuildFields::of_map(config.clone()), &values, &engine_id, &line.aliases().unwrap()).unwrap();
        let units = said.words().units();
        let written = app
            .runners
            .for_config(&BuildFields::of_map(config.clone()))
            .command_service(&ConfigText::merged(&BuildFields::of_map(config.clone())))
            .unwrap();
        let service = written.part().unwrap();
        let after_tail = match &service.own {
            OwnPlace::Last(_) => units.iter().rev().take_while(|unit| unit.source.of_own_run()).count(),
            OwnPlace::Said { own, after } => own.len() + after.len(),
        };
        let own = units.len() - after_tail;
        let (head, rest) = units[..own].split_at(service.head.len());
        let (commands, tail) = rest.split_at(rest.len() - service.tail.len());
        assert_eq!(head, service.head.as_slice(), "{cell}: the head first: {units:?}");
        assert!(commands.iter().all(|unit| matches!(unit.source, LineSource::Command(_))), "{cell}: the commands: {units:?}");
        assert!(!commands.is_empty(), "{cell}: {units:?}");
        assert_eq!(tail, service.tail.as_slice(), "{cell}: the tail after the commands: {units:?}");
        let own_words = units[own..].iter().flat_map(|unit| unit.words.clone()).collect::<Vec<_>>();
        let said_own = OwnWords::of(
            &ConfigText::merged(&BuildFields::of_map(config.clone())),
            app.runners.for_config(&BuildFields::of_map(config.clone())).takes_extra_args(),
            false,
        );
        // The text the start runs lays its parts by itself (`CommandLine::text`): the same order, each command and own word quoted, a
        // package's own words and what it says after them as written.
        let quoted = |words: Vec<String>| words.iter().map(|word| rules::ShellWord::quote(word)).collect::<Vec<_>>();
        let (laid_own, written_own) = match (&service.own, &written.own) {
            (OwnPlace::Last(mark), _) => {
                let marked: Vec<String> = mark.iter().cloned().chain(said_own.iter().cloned()).collect();
                let marked = if said_own.is_empty() { Vec::new() } else { marked };
                let by: Vec<&LineSource> = units[own..].iter().map(|unit| &unit.source).collect();
                let laid_by = mark.iter().map(|_| &LineSource::Mark).chain([&LineSource::Own]).filter(|_| !said_own.is_empty());
                assert_eq!(
                    by,
                    laid_by.collect::<Vec<_>>(),
                    "{cell}: the mark the engine's, the words after it the operator's: {units:?}"
                );
                (marked.clone(), quoted(marked))
            }
            (OwnPlace::Said { own, after }, OwnPlace::Said { own: text, after: behind }) => {
                let words = own.iter().chain(after).flat_map(|unit| unit.words.clone()).collect();
                (words, [text, behind].into_iter().filter(|text| !text.is_empty()).cloned().collect())
            }
            (OwnPlace::Said { .. }, OwnPlace::Last(_)) => panic!("{cell}: the part of a text that says its own words says them"),
        };
        assert_eq!(own_words, laid_own, "{cell}: the own words last, or where its line says them: {units:?}");
        let laid: Vec<String> = std::iter::once(written.head.clone())
            .chain(quoted(commands.iter().flat_map(|unit| unit.words.clone()).collect()))
            .chain(Some(written.tail.clone()).filter(|tail| !tail.is_empty()))
            .chain(written_own)
            .collect();
        assert_eq!(said.text(), laid.join(" "), "{cell}: the text the start runs, in the same order");
    }

    /// The flags of the line of fields of `config`, as its start script says them; a build saved keeps no port, and the start's stands
    /// in for it.
    fn fields_line(app: &App, config: &BuildFields) -> Vec<String> {
        let mut config = config.clone();
        if !config.has_named("PORT") {
            config.put(Field::PORT, json!("22020"));
        }
        OldLaunch::from_script(&LaunchScript::of(app).before_script(&config, None).unwrap()).unwrap().args
    }

    /// The answer of `POST <path>` with `body`, signed in as an administrator.
    fn asked(app: &App, path: &str, body: &Value) -> (String, Value) {
        let cookie = signed_in(app);
        let body = body.to_string();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             Cookie: {cookie}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        answered(app, &request)
    }

    /// `GET path` of the caravan's routes, signed in as an administrator: the status line and the answer.
    fn got(app: &App, path: &str) -> (String, Value) {
        let cookie = signed_in(app);
        answered(app, &format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n"))
    }

    #[test]
    fn admin_comparison_keeps_structured_words_but_no_secrets_in_diagnostics() {
        let folder = TestFolder::new("private-reasons");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        refused_build(&app);
        let cell = "c00000002";
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot(cell).unwrap();
            slot["valuesRefused"] = json!(["TOP_P = \"SEC-r6\": no alias reads it", "opaque SEC-r7"]);
        });
        let saved = slot(&app, cell);
        let _admin = signed_in(&app);
        app.auth.create_user("reader", "a test password", "viewer", 1000).unwrap();
        let reader = app.auth.create_session(2, "local", "test", app.now_whole()).unwrap();
        for path in ["/api/aliases/lines", "/api/aliases/lines?cell=c00000002"] {
            let (status, report) = got(&app, path);
            assert!(status.contains("200"));
            let row = &report["builds"][0];
            for key in ["reasons", "keptRefused", "refused", "nowError", "error"] {
                assert!(!row[key].to_string().contains("SEC-"), "{key}");
            }
            assert!(row["keptRefused"][0].as_str().unwrap().contains("TOP_P"));
            assert!(row["before"].as_array().unwrap().contains(&json!("0.9")));
            assert_eq!(row["values"]["u-window"], "8192");
            let request = format!(
                "GET {path} HTTP/1.1\r\nHost: localhost\r\nCookie: caravan_session={reader}\r\nConnection: close\r\n\r\n"
            );
            let (status, body) = answered(&app, &request);
            assert!(status.contains("403") && body.get("builds").is_none(), "{status}");
        }
        assert_eq!(slot(&app, cell), saved);
        let (_, report) = got(&app, "/api/aliases/lines?cell=c00000002");
        let values = &report["builds"][0]["values"];
        let applied = ServerCells::of(&app)
            .save_build(
                "box",
                cell,
                &BuildSave {
                    config: Some(&saved["config"]),
                    values: Some(values),
                    engine_id: Some(&json!(llama_id(&app))),
                    ..BuildSave::default()
                },
            )
            .unwrap();
        assert_eq!(applied["values"], *values);
        assert!(applied.get(LaunchLines::REFUSED_KEY).is_none());
    }

    /// The cookie of a session of the caravan's administrator, made at the first asking.
    fn signed_in(app: &App) -> String {
        if app.auth.list_users().unwrap().is_empty() {
            app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        }
        format!("caravan_session={}", app.auth.create_session(1, "local", "test", app.now_whole()).unwrap())
    }

    /// The status line and the answer of `request`, served once.
    fn answered(app: &App, request: &str) -> (String, Value) {
        let response = ServedOnce::answer(app, &AllRoutes::table().unwrap(), request).unwrap();
        let (head, answer) = response.split_once("\r\n\r\n").unwrap();
        (head.lines().next().unwrap_or_default().to_string(), serde_json::from_str::<Value>(answer).unwrap())
    }

    /// The check of lines reads each build as it is kept: one on its values by the line of its values, one the move left on its fields
    /// by what its move would do, with the reasons the move named; it writes nothing. An engine not moved is read by its fields. A build
    /// saved on its values says no `--no-jinja`, which the line of fields adds by itself (#651): the check names that difference.
    #[test]
    fn the_check_of_lines_says_each_build_and_writes_nothing() {
        let folder = TestFolder::new("launch-lines-read");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let values = json!({"u-window": "8192", "temperature": "0.70"});
        save_on(&app, "c00000001", json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"}), &values);
        left_on_fields(&app, "c00000002", json!({"CTX_SIZE": "8192", "TOP_P": "0.9"}));
        let file = std::fs::read(&app.paths.admin_state_file).unwrap();
        let doc = app.admin.read(Clone::clone);
        let report = LaunchLines::of(&app).report().unwrap();
        assert_eq!(std::fs::read(&app.paths.admin_state_file).unwrap(), file, "the file is the same");
        assert_eq!(app.admin.read(Clone::clone), doc, "and so is the document");
        let row = |report: &Value, cell: &str| {
            report["builds"].as_array().unwrap().iter().find(|row| row["cell"] == cell).unwrap().clone()
        };
        let on_values = row(&report, "c00000001");
        assert_eq!(
            (on_values["basis"].as_str(), on_values["verdict"].as_str()),
            (Some("values"), Some("differs")),
            "{on_values}"
        );
        assert_eq!(on_values["values"], json!({"u-window": "8192", "temperature": "0.70"}));
        assert_eq!(on_values["discrepancies"], json!([{"kind": "lost", "before": ["--no-jinja"]}]), "{on_values}");
        let before: Vec<&str> = on_values["before"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(before.windows(2).any(|pair| pair == ["--temp", "0.70"]), "{before:?}");
        let refused = row(&report, "c00000002");
        assert_eq!((refused["basis"].as_str(), refused["verdict"].as_str()), (Some("fields"), Some("refused")), "{refused}");
        assert!(refused["refused"][0].as_str().unwrap().starts_with("TOP_P"), "{refused}");
        assert!(refused["keptRefused"][0].as_str().unwrap().starts_with("TOP_P"), "the move's reasons, kept: {refused}");
        assert_eq!(report["engines"]["llama-server"], json!({"builds": 2, "differs": 1, "refused": 1, "discrepancies": 1}));
        assert_eq!(report["moved"], 2, "both are builds of an engine moved");
    }

    #[test]
    fn changing_the_controller_models_folder_changes_only_the_folder() {
        let folder = TestFolder::new("controller-models-folder");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let path = &app.paths.start_script;
        assert!(!path.exists());
        let write = |config: Value| {
            let (status, answer) = asked(&app, "/api/config", &json!({"config":config}));
            assert!(status.contains(" 200 "), "{status}: {answer}");
            let script = std::fs::read_to_string(path).unwrap();
            let parsed = ConfigText::parse(&script, "local test", "").unwrap();
            let words = OldLaunch::from_script(&script).unwrap().args;
            assert!(words.windows(2).any(|pair| pair == ["--ctx-size", "4096"]));
            assert!(words.iter().any(|word| word.ends_with("m.gguf")));
            parsed
        };
        let mut first = write(json!({"MODEL_FILE":"m.gguf","PORT":"8080","CTX_SIZE":"4096","LLAMA_MODELS_DIR":"/tmp/one"}));
        assert_eq!(first["LLAMA_MODELS_DIR"], "/tmp/one");
        first.insert("LLAMA_MODELS_DIR".into(), json!("/tmp/two"));
        assert_eq!(write(json!(first)), first);
    }

    #[test]
    fn saving_without_alias_values_refuses_before_writing() {
        let folder = TestFolder::new("save-values-required");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let cells = ServerCells::of(&app);
        let path = "/api/topology/server-cell/save-config";
        let build = config(json!({"CTX_SIZE": "8192"}));
        let id = "c00000001";
        let count = || app.admin.change(|doc| Topology::of(doc).slots().len());
        for null in [false, true] {
            let mut body = json!({"hostId": "box", "config": build});
            if null {
                body["values"] = Value::Null;
            }
            let (status, answer) = asked(&app, path, &body);
            assert!(status.contains("400"), "{status}: {answer}");
            assert_eq!(answer["key"], "buildValuesRequired");
            assert_eq!(count(), 0);
        }
        let kept = cells
            .save_build("box", id, &BuildSave { config: Some(&build), values: Some(&json!({})), ..BuildSave::default() })
            .unwrap();
        assert_eq!(kept["values"], json!({}));
        for values in [None, Some(&Value::Null)] {
            let changed = config(json!({"CTX_SIZE": "1024"}));
            let refused =
                cells.save_build("box", id, &BuildSave { config: Some(&changed), values, ..BuildSave::default() }).unwrap_err();
            assert_eq!(refused.status, 400);
            assert_eq!(refused.answer()["key"], "buildValuesRequired");
            assert_eq!(slot(&app, id), kept);
        }
        let other = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "vllm")).unwrap().number;
        for values in [None, Some(&Value::Null)] {
            let switch = BuildSave { engine_id: Some(&json!(other)), values, ..BuildSave::default() };
            let error = cells.save_build("box", id, &switch).unwrap_err();
            assert_eq!(error.status, 400);
            assert_eq!(error.answer()["params"]["engine"], "vllm");
            assert_eq!(slot(&app, id), kept);
        }
        let renamed = cells.fixture_slot("box", id, None, None, Some(&json!("renamed"))).unwrap();
        assert_eq!(renamed["values"], json!({}));
        assert_eq!(renamed["label"], "renamed");
        assert!(cells.reserve(&json!({"hostId": "box"})).is_ok());
    }

    #[test]
    fn both_previews_refuse_fields_without_disclosing_a_line() {
        let folder = TestFolder::new("launch-preview-no-values");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        for runner in ["llama-server", "vllm"] {
            for full in [false, true] {
                let body = json!({"config": {"RUNNER": runner, "MODEL_FILE": "model.gguf"}, "runnerCommand": full});
                let (_, shown) = asked(&app, "/api/llama-command-preview", &body);
                assert_eq!(shown["ok"], false, "{shown}");
                assert_eq!(shown["tokens"], json!([]));
                assert!(shown.get("command").is_none());
                assert_eq!(shown["key"], "buildValuesRequired");
                assert_eq!(shown["params"], json!({"engine":runner}));
                let mut bad = body;
                bad["values"] = json!({"private-command-text": "unknown"});
                let (_, refused) = asked(&app, "/api/llama-command-preview", &bad);
                assert_eq!(refused["tokens"], json!([]));
                assert_eq!(refused["ok"], false);
                assert_eq!(refused["key"], "buildPreviewRefused");
                assert_eq!(refused["params"], json!({}));
                assert!(!refused.to_string().contains("private-command-text") && refused.get("command").is_none());
            }
        }
    }

    /// #651 step 5 (the coordinator's variant 1): the build form of a build still on its fields asks the check of lines of that build
    /// alone (`GET /api/aliases/lines?cell=`): its row says what its move would make of its fields now — the values, and the reasons it
    /// stays, today's beside the ones kept. A build the caravan does not keep is a 404; no build named is every build. `GET /api/aliases`
    /// says of each engine ID whether a build on it starts from its values (`fromCommands`).
    #[test]
    fn the_form_reads_the_check_of_lines_of_one_build() {
        let folder = TestFolder::new("launch-lines-one");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let values = json!({"u-window": "8192", "temperature": "0.70"});
        save_on(&app, "c00000001", json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"}), &values);
        left_on_fields(&app, "c00000002", json!({"CTX_SIZE": "8192", "TOP_P": "0.9"}));
        let (status, one) = got(&app, "/api/aliases/lines?cell=c00000002");
        assert!(status.contains("200"), "{status}: {one}");
        let rows = one["builds"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "that build alone: {one}");
        let row = &rows[0];
        assert_eq!((row["cell"].as_str(), row["basis"].as_str()), (Some("c00000002"), Some("fields")), "{row}");
        assert_eq!(row["values"], json!({"u-window": "8192"}), "what its fields say: {row}");
        assert!(row["reasons"][0].as_str().unwrap().starts_with("TOP_P"), "today's reason: {row}");
        assert!(row["keptRefused"][0].as_str().unwrap().starts_with("TOP_P"), "beside the one kept: {row}");
        let (_, on_values) = got(&app, "/api/aliases/lines?cell=c00000001");
        assert_eq!(on_values["builds"][0].get("reasons"), None, "negative: a build on values has no reason to stay: {on_values}");
        let (status, none) = got(&app, "/api/aliases/lines?cell=c00000404");
        assert!(status.contains("404") && none["error"] == "no build c00000404", "{status}: {none}");
        let (_, all) = got(&app, "/api/aliases/lines");
        assert_eq!(all["builds"].as_array().unwrap().len(), 2, "no build named: every build: {all}");
        app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "seamless")).unwrap();
        let (_, aliases) = got(&app, "/api/aliases");
        let from = |engine: &str| {
            let rows = aliases["engineIds"].as_array().unwrap();
            rows.iter().find(|row| row["engine"] == engine).map(|row| row["fromCommands"].clone())
        };
        assert_eq!((from("llama-server"), from("seamless")), (Some(json!(true)), Some(json!(false))), "llama.cpp and seamless");
    }

    /// The review of !1147: the save of a build whose engine has not moved reads no alias — a dictionary it could not read answered a
    /// save already written with an error. A moved engine's build saved with values reads them (#651), and a save that cannot read them
    /// writes nothing; saved by its fields alone, it reads none either: a save translates no field (the review's finding 1 on !1149).
    #[test]
    fn a_save_of_a_build_whose_engine_has_not_moved_reads_no_alias() {
        let folder = TestFolder::new("launch-lines-unmoved");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.change(|doc| {
            doc.insert("paramGroups".into(), json!("unreadable"));
        });
        let cells = ServerCells::of(&app);
        let unmoved = json!({"RUNNER": "seamless", "MODEL_FILE": "seamless-m4t"});
        let saved = cells.fixture_slot("box", "c00000001", Some(&unmoved), None, None).unwrap();
        assert_eq!(saved["config"]["MODEL_FILE"], "seamless-m4t", "the save is written and said: {saved}");
        assert_eq!((saved.get(BuildValues::KEY), saved.get(LaunchLines::REFUSED_KEY)), (None, None), "on its fields, as saved");
        let (fields, values) = (config(json!({"CTX_SIZE": "8192"})), json!({"u-window": "8192"}));
        let llama = cells.save_build(
            "box",
            "c00000002",
            &BuildSave { config: Some(&fields), values: Some(&values), ..BuildSave::default() },
        );
        assert!(llama.is_err(), "negative: a moved engine's build saved with values reads the aliases");
        assert_eq!(slot(&app, "c00000002"), Value::Null, "and a save that cannot read them writes nothing of the build");
        let missing =
            cells.save_build("box", "c00000002", &BuildSave { config: Some(&fields), ..BuildSave::default() }).unwrap_err();
        assert_eq!(missing.status, 400);
        assert_eq!(slot(&app, "c00000002"), Value::Null);
    }

    #[test]
    fn a_save_that_lets_values_go_decides_on_the_commands_the_document_keeps_at_its_write() {
        let folder = TestFolder::new("launch-lines-save-commands");
        let app = TestApp::over(&folder.path, &[]);
        let first = every_alias(&app);
        let asked = json!({"name": "second", "engine": "llama-server", "copyCommandsFrom": first});
        let second = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &asked)).unwrap()["engineId"]["number"].clone();
        for cell in ["c00000001", "c00000002", "c00000003"] {
            put_before(&app, cell, json!({"CTX_SIZE": "8192"}));
        }
        app.admin.save().unwrap();
        LaunchLines::move_saved(&app).unwrap();
        let cells = ServerCells::of(&app);
        let fields = config(json!({"CTX_SIZE": "4096"}));
        let own = json!(app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "seamless")).unwrap().number);
        let smaller = BuildSave { config: Some(&fields), engine_id: Some(&own), ..BuildSave::default() };
        let held = HeldValues::read(&app, "c00000002", &smaller).unwrap();
        assert!(held.is_some(), "the condition: c00000002 is on values");
        save(&app, "c00000003", json!({"CTX_SIZE": "2048"}), json!({}));
        app.admin.saving(|doc| Topology::of(doc).hosts().insert("box".to_string(), json!({"id": "box", "seenAt": 1})));
        context_command(&app, second.as_str().unwrap(), &["--ctx-size", "{v}", "--seed", "42"]);
        let saved = cells.save_held("box", "c00000002", &smaller, held.as_ref()).unwrap();
        assert_eq!(
            (saved.get(BuildValues::KEY), &saved["config"]["CTX_SIZE"]),
            (None, &json!("4096")),
            "another build, a machine's record, another engine ID's commands: the values go as they say its line: {saved}"
        );
        let held = HeldValues::read(&app, "c00000001", &smaller).unwrap();
        context_command(&app, &first, &["--ctx-size", "{v}", "--seed", "42"]);
        let refused = cells.save_held("box", "c00000001", &smaller, held.as_ref()).unwrap_err();
        assert_eq!(refused.status, 409, "the commands its check read changed: {}", refused.message);
        assert!(refused.message.contains("send the save again"), "{}", refused.message);
        let kept = slot(&app, "c00000001");
        assert_eq!(
            (kept.get(BuildValues::KEY).is_some(), &kept["config"]["CTX_SIZE"]),
            (true, &json!("8192")),
            "nothing written: {kept}"
        );
        let again = cells.save_build("box", "c00000001", &smaller).unwrap_err();
        assert!(again.message.contains("another line"), "sent again, its values say another line now: {}", again.message);
    }

    /// The review's I2 on 03f2ef762, the engine ID the check of lines read: its version changed between the reading and the write — 409,
    /// send the save again, nothing written. Its name, which no line says, refuses nothing.
    #[test]
    fn a_save_that_lets_values_go_decides_on_the_engine_id_the_document_keeps_at_its_write() {
        let folder = TestFolder::new("launch-lines-save-engine-id");
        let app = TestApp::over(&folder.path, &[]);
        let first = every_alias(&app);
        for cell in ["c00000001", "c00000002"] {
            put_before(&app, cell, json!({"CTX_SIZE": "8192"}));
        }
        app.admin.save().unwrap();
        LaunchLines::move_saved(&app).unwrap();
        let cells = ServerCells::of(&app);
        let fields = config(json!({"CTX_SIZE": "4096"}));
        let own = json!(app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "seamless")).unwrap().number);
        let smaller = BuildSave { config: Some(&fields), engine_id: Some(&own), ..BuildSave::default() };
        let held = HeldValues::read(&app, "c00000001", &smaller).unwrap();
        engine_id_row(&app, &first, "version", json!({"kind": "exact", "value": "b1"}));
        let refused = cells.save_held("box", "c00000001", &smaller, held.as_ref()).unwrap_err();
        assert_eq!((refused.status, refused.message.contains("send the save again")), (409, true), "{}", refused.message);
        assert!(slot(&app, "c00000001").get(BuildValues::KEY).is_some(), "nothing written");
        let held = HeldValues::read(&app, "c00000002", &smaller).unwrap();
        engine_id_row(&app, &first, "name", json!("renamed"));
        let saved = cells.save_held("box", "c00000002", &smaller, held.as_ref()).unwrap();
        assert_eq!(saved.get(BuildValues::KEY), None, "a new name of its engine ID: the values go as they say its line: {saved}");
    }

    /// The review's I1 on 03f2ef762 (the coordinator's boundary): a save by its cell's id makes no build the document no longer keeps under
    /// its lock. The save read, the build deleted, the save goes on: 404, nothing written — the operator's delete stands. A save that
    /// makes a build, by a new id, makes it as before.
    #[test]
    fn a_save_of_a_kept_build_deleted_while_it_was_read_makes_no_build() {
        let folder = TestFolder::new("launch-lines-save-deleted");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        save_on(&app, "c00000001", json!({"CTX_SIZE": "8192"}), &json!({"u-window": "8192"}));
        let cells = ServerCells::of(&app);
        let fields = config(json!({"CTX_SIZE": "4096"}));
        let save = BuildSave { config: Some(&fields), kept: true, ..BuildSave::default() };
        let held = HeldValues::read(&app, "c00000001", &save).unwrap();
        assert!(cells.delete_slot("c00000001"), "the condition: the build deleted between the reading and the write");
        let refused = cells.save_held("box", "c00000001", &save, held.as_ref()).unwrap_err();
        assert_eq!(refused.status, 404, "{}", refused.message);
        assert_eq!(slot(&app, "c00000001"), Value::Null, "nothing written: the deleted build is not made again");
        let made = BuildSave { config: Some(&fields), values: Some(&json!({})), ..BuildSave::default() };
        let new = cells.save_build("box", "c00000002", &made).unwrap();
        assert_eq!((&new["id"], &new["config"]["CTX_SIZE"]), (&json!("c00000002"), &json!("4096")), "a new build is made: {new}");
    }

    /// The review's I1 on 03f2ef762, its second write: the mark of a cell the operator made (`ServerCells::mark_cell`) lays its marks on the
    /// record the document keeps under its lock — a cell deleted since its save is not made again, and a build saved since keeps its
    /// fields.
    #[test]
    fn a_mark_of_a_cell_deleted_since_its_save_makes_no_cell() {
        let folder = TestFolder::new("launch-lines-mark-deleted");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let cells = ServerCells::of(&app);
        cells
            .save_build(
                "box",
                "c00000001",
                &BuildSave { config: Some(&config(json!({}))), values: Some(&json!({})), ..BuildSave::default() },
            )
            .unwrap();
        assert!(cells.delete_slot("c00000001"), "the condition: deleted after its save, before its mark");
        let marks = Map::from_iter([("cacheModels".to_string(), json!(true))]);
        assert_eq!(cells.mark_cell("c00000001", &marks), None, "no cell to mark");
        assert_eq!(slot(&app, "c00000001"), Value::Null, "the deleted cell is not made again");
        assert_eq!(cells.marked("c00000001", &marks).unwrap_err().status, 404, "a request's mark of no kept cell is refused");
        save(&app, "c00000002", json!({"CTX_SIZE": "4096"}), json!({"u-window":"4096"}));
        save(&app, "c00000002", json!({"CTX_SIZE": "8192"}), json!({"u-window":"8192"}));
        cells.mark_cell("c00000002", &marks);
        let kept = slot(&app, "c00000002");
        assert_eq!(
            (&kept["config"]["CTX_SIZE"], &kept["kind"], &kept["cacheModels"]),
            (&json!("8192"), &json!("serverCell"), &json!(true)),
            "the later save kept, the marks laid on it: {kept}"
        );
    }

    /// The review's I4 on 03f2ef762 (the coordinator's boundary, as I1 point 2): a save that puts a build its values start on an engine ID
    /// of an engine that starts by its fields — a custom command, Seamless — lets its values go only where they say the line of its
    /// fields. Values of another line: 409 before anything is written, naming what differs and the way — fields that say the line of its
    /// values first, then the engine ID —, whether the save sends no values or `values: {}`. Values of the same line: 200, the build on
    /// its fields on its new engine ID.
    #[test]
    fn a_save_onto_an_engine_that_starts_by_its_fields_lets_values_go_only_where_they_say_its_line() {
        let folder = TestFolder::new("launch-lines-save-onto-fields");
        let app = TestApp::over(&folder.path, &[]);
        every_alias(&app);
        let cases = [("custom", "c00000001", "c00000002"), ("seamless", "c00000003", "c00000004")];
        for cell in cases.iter().flat_map(|(_, differs, alike)| [differs, alike]) {
            put_before(&app, cell, json!({"CTX_SIZE": "8192"}));
        }
        app.admin.save().unwrap();
        LaunchLines::move_saved(&app).unwrap();
        let (cells, window) = (ServerCells::of(&app), context_alias(&app));
        let fields = config(json!({"CTX_SIZE": "8192"}));
        for (engine, differs, alike) in cases {
            let number = json!(app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, engine)).unwrap().number);
            let mut wider = slot(&app, differs)[BuildValues::KEY].clone();
            wider[window.as_str()] = json!("16384");
            cells.save_build("box", differs, &BuildSave { values: Some(&wider), kept: true, ..BuildSave::default() }).unwrap();
            let before = slot(&app, differs);
            for values in [None, Some(json!({}))] {
                let save = BuildSave {
                    config: Some(&fields),
                    values: values.as_ref(),
                    engine_id: Some(&number),
                    kept: true,
                    ..BuildSave::default()
                };
                let refused = cells.save_build("box", differs, &save).unwrap_err();
                assert_eq!(refused.status, 409, "{engine}, values {values:?}: {}", refused.message);
                assert!(
                    !refused.message.contains("--ctx-size")
                        && !refused.message.contains("8192")
                        && refused.message.contains("Settings")
                        && refused.message.contains("then change its engine ID"),
                    "{engine}, values {values:?}: what differs and the way: {}",
                    refused.message
                );
                assert_eq!(slot(&app, differs), before, "{engine}, values {values:?}: nothing written");
            }
            let save = BuildSave { config: Some(&fields), engine_id: Some(&number), kept: true, ..BuildSave::default() };
            let saved = cells.save_build("box", alike, &save).unwrap();
            assert_eq!(
                (saved.get(BuildValues::KEY), &saved["engineId"], &saved["config"]["RUNNER"]),
                (None, &number, &json!(engine)),
                "{engine}: values of the same line go, the build on its fields on its new engine ID: {saved}"
            );
        }
    }

    /// The review's A on 8ce751052 (I2): a save that puts a build on an engine ID of an engine that starts by its fields lets its values go
    /// held to what it read — the build, the engine its engine ID named and the commands —, as every save that lets values go is held.
    /// The review's example: the save of E1's build onto E21 of a custom command is read, E1 is put on the custom command, and the save goes
    /// on: 409, send the save again, the build's values whole. With E1 as the save read it the same save is refused, as before, for
    /// what its values say other than its fields.
    #[test]
    fn a_save_onto_an_engine_that_starts_by_its_fields_holds_the_engine_its_build_was_on_to_the_one_it_read() {
        let folder = TestFolder::new("launch-lines-save-onto-fields-held");
        let app = TestApp::over(&folder.path, &[]);
        let first = every_alias(&app);
        let window = wider_on_values(&app, &["c00000001"], &first);
        let fields = config(json!({"CTX_SIZE": "8192", "COMMAND": "echo synthetic"}));
        let custom = engine_id_of(&app, "custom");
        let save = BuildSave { config: Some(&fields), engine_id: Some(&custom), kept: true, ..BuildSave::default() };
        let cells = ServerCells::of(&app);
        let held = HeldValues::read(&app, "c00000001", &save).unwrap();
        let refused = cells.save_held("box", "c00000001", &save, held.as_ref()).unwrap_err();
        assert!(
            refused.status == 409 && refused.message.contains("then change its engine ID"),
            "E1 as read: {}",
            refused.message
        );
        let held = HeldValues::read(&app, "c00000001", &save).unwrap();
        put_on(&app, &first, "custom");
        let kept = slot(&app, "c00000001");
        assert_eq!(kept["config"]["RUNNER"], json!("custom"), "the condition: E1 put on the custom command: {kept}");
        let refused = cells.save_held("box", "c00000001", &save, held.as_ref()).unwrap_err();
        assert_eq!((refused.status, refused.message.contains("send the save again")), (409, true), "{}", refused.message);
        let after = slot(&app, "c00000001");
        assert_eq!((&after, &after[BuildValues::KEY][window.as_str()]), (&kept, &json!("16384")), "nothing written");
    }

    /// The review's A on 8ce751052, its other side: values that lie on a build whose engine ID's engine starts by its fields started no line
    /// of it, and go at a save onto another such engine ID with nothing of its line lost — held to what the save read: E1 put back on
    /// llama.cpp between the reading and the write, the build starts by its values again, and the save is refused, to be sent again.
    #[test]
    fn values_that_lie_go_at_the_operator_s_change_of_the_build_s_own_engine_id() {
        let folder = TestFolder::new("launch-lines-values-lie-go");
        let app = TestApp::over(&folder.path, &[]);
        let first = every_alias(&app);
        wider_on_values(&app, &["c00000001", "c00000002"], &first);
        let custom = engine_id_of(&app, "custom");
        put_on(&app, &first, "custom");
        let fields = slot(&app, "c00000001")["config"].clone();
        let save = BuildSave { config: Some(&fields), engine_id: Some(&custom), kept: true, ..BuildSave::default() };
        let cells = ServerCells::of(&app);
        let saved = cells.save_build("box", "c00000001", &save).unwrap();
        assert_eq!((saved.get(BuildValues::KEY), &saved["engineId"]), (None, &custom), "its values go: {saved}");
        let held = HeldValues::read(&app, "c00000002", &save).unwrap();
        put_on(&app, &first, "llama-server");
        let kept = slot(&app, "c00000002");
        let refused = cells.save_held("box", "c00000002", &save, held.as_ref()).unwrap_err();
        assert_eq!((refused.status, refused.message.contains("send the save again")), (409, true), "{}", refused.message);
        assert_eq!(slot(&app, "c00000002"), kept, "nothing written: its values whole");
    }

    /// The review's C on 8ce751052 (I4): a build whose engine ID is put on an engine that starts by its fields keeps its values as they lie
    /// — its start's record, a save without values, `values: {}` and a new name of its model let none go —, and starts by them again
    /// when its engine ID names an engine that starts from alias commands again. The review's example: E1 of llama.cpp with a window of 8192
    /// in its fields and 16384 in its values; E1 put on a custom command; one start from the board; E1 put back on llama.cpp: the next
    /// start says the window of 16384.
    #[test]
    fn a_build_whose_engine_id_starts_by_its_fields_keeps_its_values_as_they_lie() {
        let folder = TestFolder::new("launch-lines-values-lie");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let first = every_alias(&app);
        PinsHeld::on(&app, "box");
        trained_for(&app, "m.gguf", 32_768);
        let window = wider_on_values(&app, &["c00000001"], &first);
        let wider = slot(&app, "c00000001")[BuildValues::KEY].clone();
        put_on(&app, &first, "custom");
        let scout = StartingScout::on_box(&app);
        let start = || CellOps::of(&app).action(&json!({"cellId": "c00000001", "action": "start", "force": true})).unwrap();
        assert_eq!(start()["ok"], json!(true), "the custom command started");
        let recorded = slot(&app, "c00000001");
        assert_eq!(
            (&recorded[BuildValues::KEY], recorded["model"].is_string()),
            (&wider, true),
            "the start's record is kept, and keeps its values: {recorded}"
        );
        let (fields, empty) = (recorded["config"].clone(), json!({}));
        let mut named = fields.clone();
        named["MODEL_NAME"] = json!("renamed");
        let kept = BuildSave { kept: true, ..BuildSave::default() };
        for (why, save) in [
            ("a save without values", BuildSave { config: Some(&fields), ..kept }),
            ("values: {}", BuildSave { config: Some(&fields), values: Some(&empty), ..kept }),
            ("a new name of its model", BuildSave { config: Some(&named), ..kept }),
        ] {
            let saved = ServerCells::of(&app).save_build("box", "c00000001", &save).unwrap();
            assert_eq!((&saved[BuildValues::KEY], &saved["engineId"]), (&wider, &json!(first)), "{why}: {saved}");
        }
        put_on(&app, &first, "llama-server");
        assert_eq!(start()["ok"], json!(true), "llama.cpp started");
        let args: Vec<String> =
            scout.starts()[1]["args"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
        let window_said = args.windows(2).find(|pair| pair[0] == "--ctx-size").map(|pair| pair[1].clone());
        assert_eq!(window_said.as_deref(), Some("16384"), "the window of its values ({window}): {args:?}");
    }

    /// The review's C on 8ce751052, the build's other decision: the reasons a build stays on its fields for lie as they are too while its
    /// engine ID names an engine that starts by its fields — a save without values lets none go —, and keep it on its fields where its
    /// engine ID names llama.cpp again.
    #[test]
    fn the_reasons_a_build_stays_on_its_fields_for_lie_as_they_are_too() {
        let folder = TestFolder::new("launch-lines-reasons-lie");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let first = llama_id(&app);
        let left = left_on_fields(&app, "c00000001", json!({"CTX_SIZE": "8192", "TOP_P": "0.9"}));
        let (cells, engine_id) = (ServerCells::of(&app), json!(first));
        app.admin.saving(|doc| Topology::of(doc).find_slot("c00000001").unwrap()["engineId"] = engine_id.clone());
        let named = BuildSave { engine_id: Some(&engine_id), kept: true, ..BuildSave::default() };
        assert_eq!(
            cells.save_build("box", "c00000001", &named).unwrap()["engineId"],
            engine_id,
            "the condition: its engine ID named"
        );
        put_on(&app, &first, "custom");
        let fields = slot(&app, "c00000001")["config"].clone();
        let saved = cells.save_build("box", "c00000001", &BuildSave { config: Some(&fields), ..named }).unwrap();
        assert_eq!(
            (&saved[LaunchLines::REFUSED_KEY], &saved["config"]["RUNNER"]),
            (&left[LaunchLines::REFUSED_KEY], &json!("custom")),
            "its reasons as they lie: {saved}"
        );
    }

    /// The review's I3 on 03f2ef762 (the coordinator's boundary): the record a start keeps writes nothing over a build changed since the
    /// start read it — its fields, its engine ID or its values. The review's example: a build on its fields with a window of 8192 is started;
    /// before its scout answers, the operator saves a window of 32768, a name and the window's value 16384; the scout answers, and the
    /// operator's build stands whole. So it does where the operator changed only its values, only its fields, or only its engine ID. A
    /// start from the board of the build as it stands keeps its record as before.
    #[test]
    fn a_start_s_record_writes_nothing_over_a_build_changed_since_the_start_read_it() {
        let folder = TestFolder::new("launch-lines-start-changed");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let asked = json!({"name": "second", "engine": "llama-server", "copyCommandsFrom": llama_id(&app)});
        let second = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &asked)).unwrap()["engineId"]["number"].clone();
        PinsHeld::on(&app, "box");
        trained_for(&app, "m.gguf", 32_768);
        save(&app, "c00000001", json!({"CTX_SIZE": "8192"}), json!({"u-window":"8192"}));
        let scout = StartingScout::on_box(&app);
        let changed = config(json!({"CTX_SIZE": "32768", "MODEL_NAME": "OVERRIDE_TEST"}));
        let fields = config(json!({"CTX_SIZE": "16384", "MODEL_NAME": "OVERRIDE_TEST"}));
        let (window, wider) = (json!({"u-window": "16384"}), json!({"u-window": "24576"}));
        let kept = BuildSave { kept: true, ..BuildSave::default() };
        for (why, change) in [
            ("the review's example", BuildSave { config: Some(&changed), values: Some(&window), ..kept }),
            ("its values alone", BuildSave { config: Some(&changed), values: Some(&wider), ..kept }),
            ("its fields alone", BuildSave { config: Some(&fields), values: Some(&wider), ..kept }),
            ("its engine ID alone", BuildSave { values: Some(&wider), engine_id: Some(&second), ..kept }),
        ] {
            let (after, saved) = started_over(&app, "c00000001", &change);
            assert_eq!(after, saved, "{why}: the operator's build stands whole, the start's record writes nothing");
        }
        assert_eq!(scout.starts().len(), 4, "each start reached the scout");
        let read = slot(&app, "c00000001");
        let started = CellOps::of(&app).action(&json!({"cellId": "c00000001", "action": "start", "force": true})).unwrap();
        assert_eq!(started["ok"], json!(true), "{started}");
        let recorded = slot(&app, "c00000001");
        assert_eq!(
            (read.get("model"), recorded["model"].is_string(), &recorded["engineId"], &recorded[BuildValues::KEY]),
            (None, true, &second, &wider),
            "a start from the board of the build as it stands keeps its record as before: {recorded}"
        );
    }

    /// A rename inside local while the scout has the request (#681). Only paths naming the moved file follow it. The start runs the file of
    /// the settings, as their preview names it, whatever file the record's own `model` still says (#772); the record then says the one run.
    #[test]
    fn a_late_start_keeps_the_moved_model() {
        use crate::models::moves::mover::{Mover, SharedJob};
        use crate::models::moves::planner::MovePlanner;
        const FROM: &str = "L/a/old.gguf";
        const TO: &str = "L/a/new.gguf";
        for (model, field, after, runs) in
            [(FROM, "m.gguf", TO, ["m.gguf", "m.gguf"]), (FROM, FROM, TO, [FROM, TO]), ("", FROM, "", [FROM, TO])]
        {
            let folder = TestFolder::new("launch-lines-start-rename");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            caravan(&app);
            PinsHeld::on(&app, "box");
            trained_for(&app, FROM, 32_768);
            trained_for(&app, "m.gguf", 32_768);
            let ops = CellOps::of(&app);
            let added = ops.slot_add(&json!({
                "hostId": "box", "model": model, "config": config(json!({"MODEL_FILE": field})), "values": {"u-window": "8192"}
            })).unwrap();
            let id = added["slot"]["id"].as_str().unwrap();
            // The last report still says stopped, so the library allows the rename.
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let host = topology.hosts().get_mut("box").unwrap();
                host["lastSeen"] = json!(app.now_whole());
                host["llamaNodes"] = json!([{"id": id, "running": false, "phase": "stopped"}]);
            });
            let mut moved = slot(&app, id);
            moved["model"] = json!(after);
            if field == FROM {
                moved["config"]["MODEL_FILE"] = json!(TO);
            }
            let during = app.clone();
            let cell = id.to_owned();
            let expected = moved.clone();
            let scout = StartingScout::before_first_reply(&app, move || {
                let plan = MovePlanner::of(&during).plan(&[json!(FROM)], "local", &Default::default(), Some("local"), Some(TO));
                let job = SharedJob::new(std::sync::Mutex::new(plan.map_err(|why| why.code).unwrap()));
                Mover::new(&during, job.clone(), &|_| {}).run();
                assert_eq!(job.lock().unwrap().status, "done");
                assert_eq!(slot(&during, &cell), expected);
            });
            let start = json!({"cellId": id, "action": "start", "force": true});
            assert_eq!(ops.action(&start).unwrap()["ok"], true);
            assert_eq!(scout.starts()[0]["modelPath"], runs[0]);
            assert_eq!(slot(&app, id), moved, "the late reply must leave the moved build whole");
            assert_eq!(ops.start_request("box", id)["request"]["modelPath"], runs[1]);
            assert_eq!(ops.action(&start).unwrap()["ok"], true);
            assert_eq!(scout.starts()[1]["modelPath"], runs[1]);
            moved["model"] = json!(runs[1]);
            assert_eq!(slot(&app, id), moved, "an unchanged start writes the model it ran and keeps the settings");
        }
    }

    /// The review's B on 8ce751052 (I3): the record a start keeps writes nothing over a build moved to another machine since the start read
    /// it. The review's example: a start on box; before its scout answers, the cells of box move to beta; the scout answers — the build
    /// stays on beta: a start beta asks for gets the build's request, and box gets none.
    #[test]
    fn a_start_s_record_writes_nothing_over_a_build_moved_to_another_machine_since_the_start_read_it() {
        let folder = TestFolder::new("launch-lines-start-moved");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        PinsHeld::on(&app, "box");
        PinsHeld::on(&app, "beta");
        trained_for(&app, "m.gguf", 32_768);
        save_on(&app, "c00000001", json!({"CTX_SIZE": "8192"}), &json!({"u-window": "16384"}));
        let _scout = StartingScout::on_box(&app);
        let read = slot(&app, "c00000001");
        let body = CellOps::of(&app).scout_start_body("box", "c00000001", &read, true).unwrap();
        let moved = ServerCells::of(&app).move_host_cells(&json!({"from": "box", "to": "beta"})).unwrap();
        assert_eq!(moved["cells"], json!(["c00000001"]), "the condition: the build moved to beta");
        let started = ScoutStart::of(&app).start(&body, &read).unwrap();
        assert_eq!(started["ok"], json!(true), "the condition: the scout started it: {started}");
        let ops = CellOps::of(&app);
        let (beta, home) = (ops.start_request("beta", "c00000001"), ops.start_request("box", "c00000001"));
        assert_eq!(
            (&slot(&app, "c00000001")["hostId"], beta["request"].is_object(), &home["request"]),
            (&json!("beta"), true, &Value::Null),
            "the move stands: {beta}"
        );
    }

    /// The coordinator's boundary I1, point 3 (boundary 1.4 in force): the record a start keeps of the build it started is never
    /// refused, and changes no decision. A start whose request sends no values and fields of another line, of a build whose values say
    /// another line than its fields: its fields are recorded, and the build keeps its values.
    #[test]
    fn a_start_s_record_without_values_is_never_refused_and_keeps_the_decision() {
        let folder = TestFolder::new("launch-lines-start-record");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        PinsHeld::on(&app, "box");
        trained_for(&app, "m.gguf", 32_768);
        let values = json!({"u-window": "16384"});
        save_on(&app, "c00000001", json!({"CTX_SIZE": "8192"}), &values);
        let scout = StartingScout::on_box(&app);
        let fields = config(json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.5"}));
        let body = json!({"hostId": "box", "cellId": "c00000001", "modelPath": "m.gguf", "config": fields});
        let before = slot(&app, "c00000001");
        let error = ScoutStart::of(&app).start(&body, &before).unwrap_err();
        assert_eq!(error.answer()["key"], "buildStartNeedsValues");
        assert!(scout.starts().is_empty());
        let save = BuildSave { config: Some(&fields), started: Some(&before), ..BuildSave::default() };
        ServerCells::of(&app).save_build("box", "c00000001", &save).unwrap();
        let kept = slot(&app, "c00000001");
        assert_eq!(
            (&kept[BuildValues::KEY], &kept["config"]["TEMPERATURE"]),
            (&values, &json!("0.5")),
            "its fields recorded, its decision kept: {kept}"
        );
    }

    /// The coordinator's boundary I1, point 4: an agent's draft sent again after the move — the fields of before the move, no values, by
    /// the request an agent's draft sends (`CellOps::save_config` with the machine, the cell and the fields; `agent_run` `draft_cell`) —
    /// is taken, and the build starts as it did: the same flags with the same values. The order of flags that do not depend on each
    /// other may change at the first such save (the review's precision on !1149): a line is compared as llama.cpp reads it.
    #[test]
    fn a_save_changes_only_explicit_values() {
        let folder = TestFolder::new("launch-lines-save");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let id = llama_id(&app);
        let saved = save(
            &app,
            "c00000001",
            json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"}),
            json!({"u-window":"8192","temperature":"0.70"}),
        );
        assert_eq!(saved[BuildValues::KEY], json!({"u-window": "8192", "temperature": "0.70"}), "{saved}");
        assert_eq!(saved.get(LaunchLines::REFUSED_KEY), None);
        let line = values_line(&app, &saved, &id);
        assert!(line.windows(2).any(|pair| pair == ["--temp", "0.70"]), "{line:?}");
        assert!(!line.iter().any(|word| word == "--no-jinja"), "no alias says jinja, and the code says none by itself: {line:?}");
        let fields = fields_line(&app, &BuildFields::of_value(&saved["config"]));
        assert!(
            fields.iter().any(|word| word == "--no-jinja"),
            "negative: the line of fields of the same build adds it: {fields:?}"
        );
        let stays = refused_build(&app);
        assert_eq!(stays.get(BuildValues::KEY), None, "a field no alias reads keeps the build on its fields");
        assert!(stays[LaunchLines::REFUSED_KEY][0].as_str().unwrap().starts_with("TOP_P"), "and the reason is named: {stays}");
        let again = save(&app, "c00000001", json!({"CTX_SIZE": "8192"}), json!({"u-window":"4096"}));
        assert_eq!(again[BuildValues::KEY], json!({"u-window": "4096"}), "only the submitted values change");
        let speech = json!({"RUNNER": "seamless", "MODEL_FILE": "seamless-m4t"});
        let unmoved = ServerCells::of(&app).fixture_slot("box", "c00000003", Some(&speech), None, None).unwrap();
        assert_eq!(unmoved.get(BuildValues::KEY), None, "negative: an engine not moved keeps its build on its fields");
    }

    /// #651 step 5 (the coordinator's variant 1): a save that sends a build's values keeps them as sent, held to the aliases of its
    /// engine ID, and writes none of its fields from them; the build's line says its values. A save of values alone keeps the fields. A
    /// value its alias does not take and an alias the caravan has not are refused with why, and nothing is written; an engine that starts
    /// by its fields takes no values, and an empty object is none there. The route of the form passes the values on.
    #[test]
    fn a_save_with_values_keeps_them_as_sent_and_writes_none_of_its_fields() {
        let folder = TestFolder::new("launch-lines-save-values");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let id = llama_id(&app);
        let cells = ServerCells::of(&app);
        let build = config(json!({"CTX_SIZE": "8192"}));
        let saving = |cell: &str, config: Option<&Value>, values: &Value| {
            cells.save_build("box", cell, &BuildSave { config, values: Some(values), ..BuildSave::default() })
        };
        let sent = json!({"u-window": "16384", "temperature": "0.7"});
        let saved = saving("c00000001", Some(&build), &sent).unwrap();
        assert_eq!(saved[BuildValues::KEY], sent, "kept as sent: {saved}");
        assert_eq!(saved["config"]["CTX_SIZE"], "8192", "the fields as sent: none written from the values");
        assert_eq!(saved.get(LaunchLines::REFUSED_KEY), None);
        assert_eq!(slot(&app, "c00000001"), saved);
        let says = |line: &[String], flag: &str, value: &str| line.windows(2).any(|pair| pair[0] == flag && pair[1] == value);
        let line = values_line(&app, &saved, &id);
        assert!(says(&line, "--ctx-size", "16384") && says(&line, "--temp", "0.7"), "the line says the values: {line:?}");
        let alone = saving("c00000001", None, &json!({"u-window": "4096"})).unwrap();
        assert_eq!((&alone["config"], &alone[BuildValues::KEY]), (&saved["config"], &json!({"u-window": "4096"})), "{alone}");
        let kept = slot(&app, "c00000001");
        let refused = saving("c00000001", Some(&build), &json!({"u-window": "lots"})).unwrap_err();
        assert!(refused.status == 400 && refused.message.contains("Alias u-window (u-window)"), "{}", refused.message);
        let unknown = saving("c00000001", Some(&build), &json!({"nothing": "1"})).unwrap_err();
        assert_eq!((unknown.status, unknown.message.as_str()), (404, "no alias nothing"));
        assert_eq!(slot(&app, "c00000001"), kept, "a refused save writes nothing");
        let speech = json!({"RUNNER": "seamless", "MODEL_FILE": "seamless-m4t"});
        let unmoved = saving("c00000002", Some(&speech), &json!({"temperature": "0.7"})).unwrap_err();
        assert!(unmoved.message.contains("seamless starts by its fields"), "{}", unmoved.message);
        let empty = saving("c00000002", Some(&speech), &json!({})).unwrap();
        assert_eq!((empty.get(BuildValues::KEY), empty.get(LaunchLines::REFUSED_KEY)), (None, None), "on its fields: {empty}");
        let body = json!({"hostId": "box", "config": config(json!({"CTX_SIZE": "8192"})), "values": {"u-window": "2048"}});
        let (status, answer) = asked(&app, "/api/topology/server-cell/save-config", &body);
        assert!(status.contains("200"), "{status}: {answer}");
        let made = slot(&app, answer["cellId"].as_str().unwrap());
        assert_eq!(
            (&made[BuildValues::KEY], &made["config"]["CTX_SIZE"]),
            (&json!({"u-window": "2048"}), &json!("8192")),
            "{made}"
        );
    }

    /// #651 step 5: the form's trial of an engine ID and its line block read the values the form holds, as the save would keep them
    /// (`LaunchLines::tried`, `BuildSave::kept_values`): values sent are the build's, checked on the ID, and the line says them, not what
    /// its fields say. A value its alias does not take is refused, as the save refuses it; an engine that starts by its fields takes
    /// none, and an empty object is none there. Without values the build stays on its fields: a save translates none of them (the review's
    /// finding 1 on !1149).
    #[test]
    fn the_trial_and_the_line_block_read_the_values_the_form_holds() {
        let folder = TestFolder::new("launch-lines-tried-values");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let id = llama_id(&app);
        let lines = LaunchLines::of(&app);
        let build = Coerce::fields(&config(json!({"CTX_SIZE": "8192"})));
        let sent = json!({"u-window": "16384", "temperature": "0.7"});
        let decided = |values: Option<&Value>| {
            lines.tried(&BuildFields::of_map(build.clone()), &id, values).unwrap().values.unwrap().json()
        };
        assert_eq!(decided(Some(&sent)), sent, "the values sent, as the save keeps them");
        assert!(lines.tried(&BuildFields::of_map(build.clone()), &id, None).is_err());
        assert_eq!(lines.basis(&BuildFields::of_map(build.clone()), &id, Some(&sent)).unwrap(), "values");
        let refused = lines.basis(&BuildFields::of_map(build.clone()), &id, Some(&json!({"u-window": "lots"}))).unwrap_err();
        assert!(refused.status == 400 && refused.message.contains("Alias u-window (u-window)"), "{}", refused.message);
        let preview = |values: Value| {
            let body = json!({"config": build, "engineId": id, "values": values});
            let (status, answer) = asked(&app, "/api/llama-command-preview", &body);
            assert!(status.contains("200"), "{status}: {answer}");
            answer
        };
        let shown = preview(sent.clone());
        let owners = shown["owners"].as_array().unwrap();
        assert_eq!(owners.len(), shown["tokens"].as_array().unwrap().len());
        assert_eq!(owners.len(), shown["sources"].as_array().unwrap().len());
        for (at, source) in shown["sources"].as_array().unwrap().iter().enumerate() {
            if source == "alias" {
                assert!(owners[at].is_null(), "an alias word cannot belong to the old field: {shown}");
            }
        }
        assert!(owners.contains(&json!("MODEL_FILE")), "the service field still owns its word: {shown}");
        let tokens: Vec<String> = serde_json::from_value(shown["tokens"].clone()).unwrap();
        let says = |flag: &str, value: &str| tokens.windows(2).any(|pair| pair[0] == flag && pair[1] == value);
        assert!(says("--ctx-size", "16384") && says("--temp", "0.7") && !says("--ctx-size", "8192"), "{tokens:?}");
        assert_eq!(shown["basis"], "values", "{shown}");
        let wrong = preview(json!({"u-window": "lots"}));
        assert_eq!(wrong["ok"], false, "the refusal the save gives: {wrong}");
        let (status, basis) = asked(&app, "/api/aliases/basis", &json!({"config": build, "engineId": id, "values": sent}));
        assert_eq!((status.contains("200"), &basis["basis"]), (true, &json!("values")), "{status}: {basis}");
    }

    /// #651 step 5: a build's values are its settings to the rule of one assembly (issue #110). Two builds of the same fields and other
    /// values are two assemblies, and a new one of the same values is refused, naming the one the machine keeps; only the copies are
    /// marked. A question by the fields alone reads the fields of each, as a save that sends no values decides by them.
    #[test]
    fn the_rule_of_one_assembly_reads_a_build_s_values() {
        let folder = TestFolder::new("launch-lines-assembly-values");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let ops = CellOps::of(&app);
        let build = config(json!({"CTX_SIZE": "8192"}));
        let made = |values: Value| ops.save_config(&json!({"hostId": "box", "config": build, "values": values}), "");
        let first = made(json!({"u-window": "16384"})).unwrap()["cellId"].as_str().unwrap().to_string();
        let second = made(json!({"u-window": "4096"})).unwrap()["cellId"].as_str().unwrap().to_string();
        assert_ne!(first, second, "other values: another assembly, saved");
        let refused = made(json!({"u-window": "4096"})).unwrap_err();
        assert_eq!(refused.status, 409, "the same values: {}", refused.message);
        assert!(refused.message.contains(&second), "the kept one named: {}", refused.message);
        let asked = |values: Option<Value>| {
            let mut body = json!({"hostId": "box", "config": build});
            if let Some(values) = values {
                body["values"] = values;
            }
            ops.same_assembly(&body, "").unwrap()["cellId"].clone()
        };
        assert_eq!(asked(Some(json!({"u-window": "16384"}))), json!(first));
        assert_eq!(asked(Some(json!({"u-window": "2048"}))), Value::Null, "negative: values no build keeps");
        assert!(asked(None).is_string(), "by the fields alone: a build whose fields are these");
        assert!(ServerCells::of(&app).repeated_assemblies().unwrap().is_empty(), "no copy kept: none marked");
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap();
            slots[&first][BuildValues::KEY] = json!({"u-window": "4096"});
        });
        let repeats = ServerCells::of(&app).repeated_assemblies().unwrap();
        app.admin.change(|doc| {
            doc.get_mut("topology").unwrap()["serverSlots"][&first].as_object_mut().unwrap().remove("values");
        });
        assert_eq!(asked(Some(json!({}))), Value::Null, "an old slot is no match for explicit empty values");
        assert_eq!(repeats.len(), 2, "values made alike: a copy, both marked: {repeats:?}");
    }

    /// The reader's Important 1 on !1149: a value that says where a build lies — the value of the alias that holds a role of the place
    /// (`contract/assembly.json` `placeRoles`) — is no part of its assembly, as the place fields are none (issue #110). Asked on card 1,
    /// a build kept on card 0 is that build, to be moved; a new one is refused, naming it; and two kept builds apart only so are copies.
    #[test]
    fn where_a_build_lies_by_its_values_is_no_part_of_its_assembly() {
        let folder = TestFolder::new("launch-lines-assembly-place-values");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let engine_id = llama_id(&app);
        app.admin.saving(|doc| {
            let card = AliasRecord {
                id: "u-main".to_string(),
                name: "Alias u-main".to_string(),
                comment: "made up".to_string(),
                group: "tabContext".to_string(),
                place: 2,
                role: Some(AliasRole::PrimaryGpu),
                template: AliasTemplate::Number { integer: true, min: Some(0.0), max: Some(255.0), unit: None },
                commands: Commands::from([(
                    engine_id.clone(),
                    AliasCommand::Words { words: vec!["--main-gpu".to_string(), "{v}".to_string()] },
                )]),
                part: None,
                notes: crate::domain::aliases::ValueNotes::none(),
                was: None,
            };
            ParamEntries::section(doc, "paramEntries").unwrap().insert(card.id.clone(), card.json());
        });
        let ops = CellOps::of(&app);
        let build = config(json!({"CTX_SIZE": "8192"}));
        let made = |values: Value| ops.save_config(&json!({"hostId": "box", "config": build, "values": values}), "");
        let kept = made(json!({"u-window": "8192", "u-main": "0"})).unwrap()["cellId"].as_str().unwrap().to_string();
        let asked = |values: Value| {
            ops.same_assembly(&json!({"hostId": "box", "config": build, "values": values}), "").unwrap()["cellId"].clone()
        };
        assert_eq!(asked(json!({"u-window": "8192", "u-main": "1"})), json!(kept), "on another card: the build kept, moved");
        assert_eq!(asked(json!({"u-window": "8192"})), json!(kept), "on no card named: the build kept");
        assert_eq!(
            asked(json!({"u-window": "16384", "u-main": "0"})),
            Value::Null,
            "negative: another window is another assembly, on the same card too"
        );
        let refused = made(json!({"u-window": "8192", "u-main": "1"})).unwrap_err();
        assert_eq!(refused.status, 409, "a new one on another card: {}", refused.message);
        assert!(refused.message.contains(&kept), "the kept one named: {}", refused.message);
        let other = made(json!({"u-window": "16384", "u-main": "1"})).unwrap()["cellId"].as_str().unwrap().to_string();
        assert!(ServerCells::of(&app).repeated_assemblies().unwrap().is_empty(), "negative: another window, no copy");
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap();
            slots[&other][BuildValues::KEY] = json!({"u-window": "8192", "u-main": "1"});
        });
        let repeats = ServerCells::of(&app).repeated_assemblies().unwrap();
        assert_eq!(
            (repeats.get(&kept), repeats.get(&other)),
            (Some(&other), Some(&kept)),
            "two kept builds apart only by their card are copies, as two of fields are: {repeats:?}"
        );
    }

    /// #651 step 5: a run is weighed by the values of its build (`RunMeasure`). The move puts a build of before onto its values with the
    /// line it ran, and its measurement stays its own, a stale one stale; an edit of its values after makes it the measurement of the
    /// settings before.
    #[test]
    fn a_moved_build_keeps_its_measurement_and_an_edit_of_its_values_makes_it_stale() {
        let folder = TestFolder::new("launch-lines-move-measure");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192"}));
        put_before(&app, "c00000002", json!({"CTX_SIZE": "8192"}));
        let fields = crate::domain::assembly::AssemblyFields::read(&app.runners).unwrap();
        let ready = json!({"at": 1_040, "healthSeconds": 4.0, "vramMiB": [{"card": 0, "mib": 9_000}], "ramMiB": 1});
        let node =
            |cell: &str| json!({"id": cell, "running": true, "phase": "running", "pid": 4242, "uptimeSec": 50, "ready": ready});
        let report = json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": [node("c00000001"), node("c00000002")]});
        app.admin.saving(|doc| RunMeasure::follow(&mut Topology::of(doc), &fields, "box", &report));
        put_before(&app, "c00000002", json!({"CTX_SIZE": "4096"}));
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap();
            slots["c00000002"]["lastRun"] = slots["c00000001"]["lastRun"].clone();
        });
        app.admin.save().unwrap();
        let state = |app: &App, cell: &str| RunMeasure::of(&fields, &slot(app, cell))["state"].clone();
        assert_eq!((state(&app, "c00000001"), state(&app, "c00000002")), (json!("measured"), json!("stale")));
        assert_eq!(LaunchLines::move_saved(&app).unwrap().unwrap()["moved"], json!(["c00000001", "c00000002"]));
        assert!(slot(&app, "c00000001").get(BuildValues::KEY).is_some());
        assert_eq!(state(&app, "c00000001"), json!("measured"), "the line it ran: its measurement stays its own");
        assert_eq!(state(&app, "c00000002"), json!("stale"), "negative: a measurement of the settings before stays theirs");
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap();
            slots["c00000001"][BuildValues::KEY]["context"] = json!("16384");
        });
        assert_eq!(state(&app, "c00000001"), json!("stale"), "an edit of its values: the measurement of the settings before");
    }

    /// #651: a save that sends values compares no line of before. Commands that say the temperature behind another flag than the start
    /// script did keep the build on its values all the same, the trial says so before the save, and its line says what the commands say.
    #[test]
    fn a_build_whose_commands_say_another_line_than_before_is_saved_on_its_values() {
        let folder = TestFolder::new("launch-lines-differs");
        let app = TestApp::over(&folder.path, &[]);
        caravan_saying(&app, "--temperature");
        let id = llama_id(&app);
        let said = Coerce::fields(&config(json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"})));
        assert_eq!(
            LaunchLines::of(&app).basis(&BuildFields::of_map(said.clone()), &id, Some(&json!({}))).unwrap(),
            "values",
            "the trial"
        );
        let saved = save(
            &app,
            "c00000001",
            json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"}),
            json!({"u-window":"8192","temperature":"0.70"}),
        );
        let line = values_line(&app, &saved, &id);
        assert!(line.windows(2).any(|pair| pair == ["--temperature", "0.70"]), "the commands' flag: {line:?}");
        let fields = fields_line(&app, &BuildFields::of_value(&saved["config"]));
        assert!(
            fields.windows(2).any(|pair| pair == ["--temp", "0.70"]),
            "negative: the line of fields said another: {fields:?}"
        );
    }

    /// #650 round 3 and note 18165: the trial of an engine ID says what a save of the build on that ID would keep it on, nothing
    /// written, and it is the save's own decision on the save's own cleaning: the fields it reads are the ones the save keeps — the role
    /// words the page lays are a view and go, thinking said beside the template's words is folded into them —, and an ID of another
    /// engine reads the build as that engine's. A save translates no field (the review's finding 1 on !1149): a build sent without values
    /// is tried on its fields, one sent with values its aliases read on its values, and values the save refuses the trial refuses. For
    /// every build asked, the trial says what the save then keeps. vLLM moved (#651 step 2): a build of it stands on the values it sends.
    #[test]
    fn a_build_tried_on_an_engine_id_is_said_on_the_basis_its_save_would_keep() {
        let folder = TestFolder::new("launch-lines-basis");
        let app = TestApp::over(&folder.path, &[]);
        caravan(&app);
        let id = llama_id(&app);
        let unmoved = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "seamless")).unwrap().number;
        let vllm = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "vllm")).unwrap().number;
        app.admin.saving(|doc| {
            let words = AliasRecord {
                id: "chat-template-kwargs".to_string(),
                name: "Alias chat-template-kwargs".to_string(),
                comment: "made up".to_string(),
                group: "tabContext".to_string(),
                place: 2,
                role: None,
                template: AliasTemplate::Text,
                commands: Commands::from([(
                    id.clone(),
                    AliasCommand::Words { words: vec!["--chat-template-kwargs".to_string(), "{v}".to_string()] },
                )]),
                part: None,
                notes: crate::domain::aliases::ValueNotes::none(),
                was: None,
            };
            ParamEntries::section(doc, "paramEntries").unwrap().insert(words.id.clone(), words.json());
        });
        let lines = LaunchLines::of(&app);
        let said = Coerce::fields(&config(json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"})));
        let file = std::fs::read(&app.paths.admin_state_file).unwrap();
        let doc = app.admin.read(Clone::clone);
        assert_eq!(
            lines.basis(&BuildFields::of_map(said.clone()), &id, Some(&json!({}))).unwrap(),
            "values",
            "explicit empty values"
        );
        assert_eq!(
            lines.basis(&BuildFields::of_map(said.clone()), "", Some(&json!({}))).unwrap(),
            "values",
            "no ID named: the engine's first, as a save reads it"
        );
        assert!(
            lines.basis(&BuildFields::of_map(said.clone()), "E404", None).is_err(),
            "negative: an ID that is not is refused, not read as none"
        );
        assert_eq!(std::fs::read(&app.paths.admin_state_file).unwrap(), file, "the file is the same");
        assert_eq!(app.admin.read(Clone::clone), doc, "and so is the document");
        let mut view = config(json!({"CTX_SIZE": "8192"}));
        let words = RoleWords::of([(AliasRole::Context, RoleAnswer::Present("8192".into()))]);
        view[RoleWords::KEY] = words.json();
        let asked = [
            (config(json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"})), id.clone(), "values"),
            (config(json!({"CTX_SIZE": "8192", "TOP_P": "0.9"})), id.clone(), "values"),
            (config(json!({})), id.clone(), "values"),
            (config(json!({"ENABLE_THINKING": "0", "CHAT_TEMPLATE_KWARGS": "{\"a\": 1}"})), id.clone(), "values"),
            (view, id.clone(), "values"),
            (config(json!({"CTX_SIZE": "8192"})), unmoved.clone(), "fields"),
            (json!({"RUNNER": "vllm", "VLLM_MODEL": "org/model"}), vllm.clone(), "values"),
            (json!({"RUNNER": "vllm", "VLLM_MODEL": "org/model", "MAX_MODEL_LEN": "8192"}), vllm.clone(), "values"),
        ];
        for (at, (build, engine_id, basis)) in asked.iter().enumerate() {
            let sent = match at {
                3 => json!({"chat-template-kwargs": "{\"a\":1,\"enable_thinking\":false}"}),
                4 => json!({"u-window":"8192"}),
                _ => json!({}),
            };
            let values = (*basis == "values").then_some(&sent);
            let tried = lines.tried(&BuildFields::of_value(build), engine_id, values).unwrap();
            assert_eq!(tried.basis(), *basis);
            if values.is_some() {
                assert!(lines.basis(&BuildFields::of_value(build), engine_id, None).is_err());
            }
            let cell = format!("c0000001{at}");
            let saved = ServerCells::of(&app)
                .save_build(
                    "box",
                    &cell,
                    &BuildSave { config: Some(build), engine_id: Some(&json!(engine_id)), values, ..BuildSave::default() },
                )
                .unwrap();
            let kept = if saved.get(BuildValues::KEY).is_some() { "values" } else { "fields" };
            assert_eq!(saved["config"], json!(tried.config));
            assert_eq!(kept, tried.basis(), "the save keeps what the trial said: {saved}");
            assert_eq!(saved["config"].get(RoleWords::KEY), None, "the view is never stored: {saved}");
        }
        let thinking = slot(&app, "c00000013");
        let folded = json!({"chat-template-kwargs": "{\"a\":1,\"enable_thinking\":false}"});
        assert_eq!(
            thinking[BuildValues::KEY],
            folded,
            "thinking folded into the template's words, as the trial read it: {thinking}"
        );
        let raw = Coerce::fields(&config(json!({"ENABLE_THINKING": "0", "CHAT_TEMPLATE_KWARGS": "{\"a\": 1}"})));
        let records = app.admin.read(|doc| Aliases::rows(doc, &app.runners)).unwrap().0;
        let uncleaned = FieldsToValues::new(&records, &id, app.runners.get("llama-server").row())
            .translate(&BuildFields::of_map(raw.clone()));
        assert!(!uncleaned.accepted(), "negative: uncleaned, its thinking reads no alias, and a trial of it would say fields");
        assert_eq!(slot(&app, "c00000014")[BuildValues::KEY], json!({"u-window": "8192"}), "the window by its role");
        assert_eq!(
            slot(&app, "c00000015")["config"]["RUNNER"],
            "seamless",
            "the build on the ID of another engine is that engine's"
        );
        let stays = slot(&app, "c00000017");
        assert_eq!(stays["values"], json!({}), "old fields are not translated");
    }

    /// #650 round 3: the page asks the basis at `POST /api/aliases/basis`, signed in, with the values its form keeps, and reads
    /// `{basis}`. A build sent without values is said on its fields: a save translates none (the review's finding 1 on !1149).
    #[test]
    fn the_basis_route_answers_the_save_s_basis_for_the_build_asked() {
        let folder = TestFolder::new("launch-lines-basis-route");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let id = llama_id(&app);
        let speech = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "seamless")).unwrap().number;
        let vllm = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "vllm")).unwrap().number;
        let (status, said) = asked(
            &app,
            "/api/aliases/basis",
            &json!({"config": config(json!({"CTX_SIZE": "8192"})), "engineId": id, "values":{}}),
        );
        assert!(status.contains(" 200 "), "{status}");
        assert_eq!(said, json!({"basis": "values"}), "llama.cpp moved, sent with its values: {said}");
        let (status, _) = asked(&app, "/api/aliases/basis", &json!({"config": config(json!({})), "engineId": id}));
        assert!(status.contains(" 400 "), "{status}");
        let build = json!({"RUNNER": "vllm", "VLLM_MODEL": "org/model"});
        let (_, command) = asked(&app, "/api/aliases/basis", &json!({"config": build, "engineId": vllm,"values":{}}));
        assert_eq!(command, json!({"basis": "values"}), "vLLM moved (#651 step 2): {command}");
        let (_, unmoved) = asked(&app, "/api/aliases/basis", &json!({"config": config(json!({})), "engineId": speech}));
        assert_eq!(unmoved, json!({"basis": "fields"}), "negative: an engine not moved: {unmoved}");
        let (status, refused) = asked(&app, "/api/aliases/basis", &json!({"config": config(json!({})), "engineId": "E404"}));
        assert!(!status.contains(" 200 "), "negative: an ID that is not is refused: {status} {refused}");
    }

    /// #651 step 1: the move at a release's start puts each build of before of a moved engine onto its values where its line stays the
    /// same — by its values, and by the line of fields on its moved fields, the way back —, and leaves every other on its fields with
    /// the reasons named: a field no alias says, a line its commands change. The document is copied beside it first; a build of an
    /// engine not moved, or one decided already, is not touched; a second start moves nothing.
    #[test]
    fn the_move_puts_the_builds_of_before_on_their_values_and_keeps_a_copy() {
        let folder = TestFolder::new("launch-lines-move");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let id = every_alias(&app);
        app.admin.saving(|doc| {
            let records = Aliases::rows(doc, &app.runners).unwrap().0;
            let temp = |record: &&AliasRecord| {
                matches!(record.commands.get(&id), Some(AliasCommand::Words { words }) if words.first().is_some_and(|w| w == "--temp"))
            };
            let mut temperature = records.iter().find(temp).unwrap().clone();
            temperature.commands.insert(id.clone(), AliasCommand::Words { words: vec!["--temperature".into(), "{v}".into()] });
            ParamEntries::section(doc, "paramEntries").unwrap().insert(temperature.id.clone(), temperature.json());
        });
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192", "MMAP": "0"}));
        put_before(&app, "c00000002", json!({"CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "q4_0"}));
        put_before(&app, "c00000003", json!({"TEMPERATURE": "0.70"}));
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let speech = json!({"RUNNER": "seamless", "MODEL_FILE": "seamless-m4t"});
            topology.put_slot("c00000004", json!({"id": "c00000004", "hostId": "box", "config": speech}));
            let decided = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"});
            topology.put_slot("c00000005", json!({"id": "c00000005", "hostId": "box", "config": decided, "values": {}}));
        });
        app.admin.save().unwrap();
        let file = std::fs::read(&app.paths.admin_state_file).unwrap();
        let kept: Vec<Value> = (1..=5).map(|n| slot(&app, &format!("c0000000{n}"))).collect();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000001"]), "{done}");
        let stayed: Vec<&str> = done["stayed"].as_array().unwrap().iter().filter_map(|row| row["cell"].as_str()).collect();
        assert_eq!(stayed, ["c00000002", "c00000003"], "{done}");
        let copies = || -> Vec<std::path::PathBuf> {
            let folder = app.paths.admin_state_file.parent().unwrap();
            let found = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
            found.filter(|path| path.to_string_lossy().contains(".bak-before-values-")).collect()
        };
        assert_eq!(copies().len(), 1, "{:?}", copies());
        assert_eq!(std::fs::read(&copies()[0]).unwrap(), file, "the copy is the document before the move");
        let moved = slot(&app, "c00000001");
        let fields = Coerce::fields(&moved["config"]);
        assert_eq!(
            (fields.get("MMAP"), fields["LOAD_MODE"].as_str()),
            (None, Some("none")),
            "the switch of before folded: {moved}"
        );
        assert_eq!(fields["ENABLE_JINJA"], "0", "the jinja the line of fields said by itself, said out loud");
        assert_eq!(fields.get("PORT"), None, "no port kept: a cell gets one when it starts");
        assert!(moved[BuildValues::KEY].as_object().is_some_and(|values| !values.is_empty()), "{moved}");
        assert_eq!(moved.get(LaunchLines::REFUSED_KEY), None);
        let before = fields_line(&app, &BuildFields::of_value(&kept[0]["config"]));
        assert_eq!(
            fields_line(&app, &BuildFields::of_map(fields.clone())),
            before,
            "the way back: a release of before starts it by its line"
        );
        let refused = slot(&app, "c00000002");
        assert_eq!(refused["config"], kept[1]["config"], "a build that stays keeps its fields as they were");
        assert!(refused[LaunchLines::REFUSED_KEY].to_string().contains("CACHE_TYPE_K"), "{refused}");
        let differs = slot(&app, "c00000003");
        assert_eq!(differs["config"], kept[2]["config"]);
        assert!(differs[LaunchLines::REFUSED_KEY].to_string().contains("--temp 0.70"), "the difference named: {differs}");
        assert_eq!(slot(&app, "c00000004"), kept[3], "negative: a build of an engine not moved");
        assert_eq!(slot(&app, "c00000005"), kept[4], "negative: a build decided already");
        let written: Value = serde_json::from_slice(&std::fs::read(&app.paths.admin_state_file).unwrap()).unwrap();
        assert_eq!(
            written["topology"]["serverSlots"]["c00000001"][BuildValues::KEY],
            moved[BuildValues::KEY],
            "the move is saved"
        );
        assert_eq!(LaunchLines::move_saved(&app).unwrap(), None, "nothing waits: a second start moves nothing");
        assert_eq!(copies().len(), 1, "and copies nothing");
    }

    /// #651 (the coordinator's mail 2 on step 1, point 7): a reason a build keeps is today's. The move decides a build kept on its fields
    /// again at each start: one its aliases say today moves, one that stays has its reasons written as today's, and a start that finds
    /// each build holding today's reasons writes nothing and copies nothing.
    #[test]
    fn a_build_kept_on_its_fields_holds_today_s_reasons() {
        let folder = TestFolder::new("launch-lines-move-today");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192"}));
        put_before(&app, "c00000002", json!({"CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "q4_0"}));
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap();
            for cell in ["c00000001", "c00000002"] {
                slots[cell][LaunchLines::REFUSED_KEY] = json!(["a reason of a release before"]);
            }
        });
        app.admin.save().unwrap();
        let copies = || {
            let folder = app.paths.admin_state_file.parent().unwrap();
            let found = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
            found.filter(|path| path.to_string_lossy().contains(".bak-before-values-")).count()
        };
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000001"]), "a build its aliases say today moves: {done}");
        let moved = slot(&app, "c00000001");
        assert!(moved.get(LaunchLines::REFUSED_KEY).is_none() && moved.get(BuildValues::KEY).is_some(), "{moved}");
        let refused = slot(&app, "c00000002");
        let reasons = refused[LaunchLines::REFUSED_KEY].to_string();
        assert!(reasons.contains("CACHE_TYPE_K") && !reasons.contains("a release before"), "today's reasons: {refused}");
        assert_eq!(copies(), 1, "the document copied before the move wrote");
        assert_eq!(LaunchLines::move_saved(&app).unwrap(), None, "today's reasons held: nothing to write");
        assert_eq!(copies(), 1, "and nothing copied");
        assert_eq!(slot(&app, "c00000002"), refused, "negative: the build that stays is not written again");
    }

    /// #651 step 5, the way back and again (the coordinator's answer, variant 1): a save of this release writes a build's values and
    /// none of its fields, and a save of the release before writes the fields it is sent and drops the build's values and reasons
    /// (`fixture_on_engine` there, since #650 step 1). (1) The release before starts a build by its fields as the move left them:
    /// an edit of its values after the deploy is not in that line. Back on this release, (2) a build that keeps its values starts by
    /// them, the edit with them, and the move does not touch it; (3) a build the release before saved has no values, and the move puts
    /// it onto them again from its fields.
    #[test]
    fn the_way_back_and_again_keeps_a_build_s_values_and_moves_one_the_release_before_saved() {
        let folder = TestFolder::new("launch-lines-move-back");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let id = every_alias(&app);
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192"}));
        put_before(&app, "c00000002", json!({"CTX_SIZE": "8192"}));
        app.admin.save().unwrap();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000001", "c00000002"]), "the deploy moves both: {done}");
        let says = |line: &[String], flag: &str, value: &str| line.windows(2).any(|pair| pair[0] == flag && pair[1] == value);
        // After the deploy, the window of c00000001 is edited by a save of this release: on its values, its fields as the move left them.
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap();
            slots["c00000001"][BuildValues::KEY]["context"] = json!("16384");
        });
        let edited = slot(&app, "c00000001");
        assert!(says(&values_line(&app, &edited, &id), "--ctx-size", "16384"), "{edited}");
        // (1) The way back: the release before starts it by its fields, which say the window the move left.
        let back = fields_line(&app, &BuildFields::of_value(&edited["config"]));
        assert!(says(&back, "--ctx-size", "8192") && !back.contains(&"16384".to_string()), "the edit not seen: {back:?}");
        // The release before saves c00000002 with another window: the fields it is sent, no values, no reasons.
        app.admin.saving(|doc| {
            let saved = &mut doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).unwrap()["c00000002"];
            saved["config"]["CTX_SIZE"] = json!("32768");
            Coerce::take(saved, BuildValues::KEY);
            Coerce::take(saved, LaunchLines::REFUSED_KEY);
        });
        app.admin.save().unwrap();
        clock.pass(60);
        // And again: this release starts, and its move runs.
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000002"]), "only the build without values: {done}");
        assert_eq!(slot(&app, "c00000001"), edited, "(2) its values and fields untouched");
        assert!(says(&values_line(&app, &edited, &id), "--ctx-size", "16384"), "(2) it starts with the edit");
        let again = slot(&app, "c00000002");
        assert_eq!(again[BuildValues::KEY]["context"], "32768", "(3) its values made from its fields again: {again}");
        assert!(says(&values_line(&app, &again, &id), "--ctx-size", "32768"), "{again}");
        assert_eq!(again.get(LaunchLines::REFUSED_KEY), None, "{again}");
        let copies = std::fs::read_dir(app.paths.admin_state_file.parent().unwrap()).unwrap();
        let copies = copies.filter(|entry| entry.as_ref().unwrap().file_name().to_string_lossy().contains(".bak-before-values-"));
        assert_eq!(copies.count(), 2, "a copy before each move that wrote");
        assert_eq!(LaunchLines::move_saved(&app).unwrap(), None, "nothing waits after that");
    }

    /// #651 (the review of step 1, point 4): no copy, no move. A document that is no file has no copy to keep, and a copy that cannot be
    /// written stops the move as well: the build that waits keeps neither values nor reasons, and nothing is written.
    #[test]
    fn the_move_writes_nothing_without_its_copy() {
        let folder = TestFolder::new("launch-lines-move-no-copy");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192"}));
        let file = app.paths.admin_state_file.clone();
        let unmoved = |app: &App| {
            let kept = slot(app, "c00000001");
            (kept.get(BuildValues::KEY).cloned(), kept.get(LaunchLines::REFUSED_KEY).cloned())
        };
        if file.exists() {
            std::fs::remove_file(&file).unwrap();
        }
        let refused = LaunchLines::move_saved(&app).unwrap_err();
        assert!(refused.message.contains("is no file"), "{}", refused.message);
        assert_eq!(unmoved(&app), (None, None), "the build waits as it was");
        assert!(!file.exists(), "nothing written");
        app.admin.save().unwrap();
        let before = std::fs::read(&file).unwrap();
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        std::fs::create_dir(file.with_file_name(format!("{name}.bak-before-values-{}", app.stamp()))).unwrap();
        let refused = LaunchLines::move_saved(&app).unwrap_err();
        assert!(refused.message.contains("was not kept"), "a folder stands where the copy goes: {}", refused.message);
        assert_eq!(unmoved(&app), (None, None), "the build waits as it was");
        assert_eq!(std::fs::read(&file).unwrap(), before, "nothing written");
    }

    /// A line as llama.cpp reads it: each flag with the words after it up to the next flag, in any order (`common_params_parse_ex`).
    fn flag_groups(words: &[String]) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = Vec::new();
        for word in words {
            let flag = word.starts_with("--") || (word.starts_with('-') && word.chars().nth(1).is_some_and(char::is_alphabetic));
            match out.last_mut() {
                Some(last) if !flag => last.push(word.clone()),
                _ => out.push(vec![word.clone()]),
            }
        }
        out.sort();
        out
    }

    /// The ID of the alias whose command on engine ID `engine_id` begins with `flag`.
    fn alias_saying(app: &App, engine_id: &str, flag: &str) -> String {
        let records = app.admin.read(|doc| Aliases::rows(doc, &app.runners)).unwrap().0;
        let says = |record: &&AliasRecord| {
            record.commands.get(engine_id).is_some_and(|command| command.flags().first().is_some_and(|f| f == flag))
        };
        records.iter().find(says).unwrap_or_else(|| panic!("no alias says {flag} on {engine_id}")).id.clone()
    }

    /// The groups of the live caravan's check of lines before #651 (the coordinator's letter of 13.12.2026), on step 1's move. Group 1:
    /// the loading of before (`MMAP`, `ENABLE_MLOCK`, `LlamaArgs::load_mode`), which no alias says, is said as the value of `load-mode`,
    /// on llama.cpp and on PrismML. Group 2: a draft file's layers on the cards, which the line of fields gave every draft by itself, are
    /// said as `draft-layers = 999`. Each such build moves, and the line its start sends says the flags of its line of before — on the
    /// machine's disk and over the network, where the model is never mapped. Group 3: a draft's numbers the line of before leaves out —
    /// a build that loads no draft, or embeddings beside it, a model's own head, a draft from the prompt — are no values: the build moves
    /// without them, its fields keep them as written (the owner's word of 13.12.2026: «Без них»), and its line is its line of before.
    /// Any other word the line of before leaves out keeps its build on its fields, refused by it: only the owner deletes a build's word.
    #[test]
    fn the_loading_and_a_draft_s_layers_are_said_as_values_and_a_draft_s_words_left_out_are_not() {
        let folder = TestFolder::new("launch-lines-live-groups");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let llama = every_alias(&app);
        let prism = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "prism")).unwrap().number;
        let loading = [
            (json!({"MMAP": "1"}), Some("mmap")),
            (json!({"MMAP": "1", "ENABLE_MLOCK": "1"}), Some("mmap+mlock")),
            (json!({"ENABLE_MLOCK": "1"}), Some("mmap+mlock")),
            (json!({"MMAP": "0", "ENABLE_MLOCK": "1"}), Some("mlock")),
            (json!({"MMAP": "0"}), Some("none")),
            (json!({"MMAP": "1", "ENABLE_MLOCK": "0"}), Some("mmap")),
            (json!({"MMAP": "0", "ENABLE_MLOCK": "0"}), Some("none")),
            (json!({"ENABLE_MLOCK": "0"}), None),
            (json!({"LOAD_MODE": "dio", "MMAP": "1"}), Some("dio")),
            (json!({"RUNNER": "prism", "MMAP": "1"}), Some("mmap")),
        ];
        let mut moving: Vec<(String, Value)> = Vec::new();
        for (n, (fields, _)) in loading.iter().enumerate() {
            let cell = format!("c000000{:02}", n + 1);
            put_before(&app, &cell, fields.clone());
            moving.push((cell, slot(&app, &format!("c000000{:02}", n + 1))));
        }
        let draft = json!({"SPEC_DRAFT_MODEL_FILE": "m/draft.gguf", "SPEC_TYPE": "draft-simple", "SPEC_DRAFT_N_MAX": "6", "CPU_MOE_DRAFT": "1"});
        put_before(&app, "c00000020", draft);
        moving.push(("c00000020".to_string(), slot(&app, "c00000020")));
        let numbers = json!({"SPEC_DRAFT_N_GPU_LAYERS": "999", "SPEC_DRAFT_N_MAX": "6", "SPEC_DRAFT_N_MIN": "0"});
        let with = |more: Value| {
            let mut fields = numbers.clone();
            fields.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            fields
        };
        // Group 3: a draft's numbers its line of before leaves out, which the move leaves out of its values — the flags of their
        // aliases. A model's own head drafts by its most and least tokens, and its line of before says them.
        let (layers, most, least) = ("--gpu-layers-draft", "--spec-draft-n-max", "--spec-draft-n-min");
        let unsaid = [
            ("c00000030", numbers.clone(), vec![layers, most, least]),
            ("c00000031", with(json!({"ENABLE_EMBEDDINGS": "1", "MMAP": "1"})), vec![layers, most, least]),
            ("c00000032", with(json!({"SPEC_TYPE": "draft-mtp", "SPEC_DRAFT_N_MAX": "4"})), vec![layers]),
            ("c00000033", json!({"SPEC_TYPE": "ngram-cache", "SPEC_DRAFT_N_MAX": "8"}), vec![most]),
        ];
        for (cell, fields, _) in &unsaid {
            put_before(&app, cell, fields.clone());
        }
        // Negative: a word the line of before leaves out that is no draft's keeps its build on its fields, draft's numbers or none.
        put_before(&app, "c00000034", with(json!({"ENABLE_THINKING": "auto"})));
        put_before(&app, "c00000035", json!({"ENABLE_EMBEDDINGS": "1", "ENABLE_JINJA": "1"}));
        app.admin.save().unwrap();
        let before: Vec<Value> = unsaid.iter().map(|(cell, _, _)| slot(&app, cell)).collect();
        let kept = [slot(&app, "c00000034"), slot(&app, "c00000035")];
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        let went: Vec<String> =
            moving.iter().map(|(cell, _)| cell.clone()).chain(unsaid.iter().map(|(cell, _, _)| cell.to_string())).collect();
        assert_eq!(done["moved"], json!(went), "{done}");
        let stayed: Vec<&str> = done["stayed"].as_array().unwrap().iter().filter_map(|row| row["cell"].as_str()).collect();
        assert_eq!(stayed, ["c00000034", "c00000035"], "{done}");
        let mode = alias_saying(&app, &llama, "--load-mode");
        assert_eq!(alias_saying(&app, &prism, "--load-mode"), mode, "one alias says the loading on both engines");
        let line = BuildLine::of(&app);
        let found = FoundFiles::default();
        for ((cell, before), (fields, said)) in
            moving.iter().zip(loading.iter().map(|(f, s)| (Some(f), *s)).chain([(None, None)]))
        {
            let after = slot(&app, cell);
            let values = &after[BuildValues::KEY];
            if fields.is_some() {
                assert_eq!(values.get(&mode).and_then(Value::as_str), said, "{fields:?}: the loading said out loud: {after}");
                let config = Coerce::fields(&after["config"]);
                assert_eq!(
                    (config.get("MMAP"), config.get("ENABLE_MLOCK")),
                    (None, None),
                    "{fields:?}: no switch of before kept"
                );
            } else {
                let layers = alias_saying(&app, &llama, "--gpu-layers-draft");
                assert_eq!(values[&layers], json!("999"), "the draft's layers said out loud: {after}");
            }
            for over_network in [false, true] {
                let then = |slot: &Value| {
                    let mut config = Coerce::fields(&slot["config"]);
                    config.insert("PORT".into(), json!("22020"));
                    if slot.get("values").is_none() {
                        return flag_groups(&LaunchScript::of(&app).remote_args(
                            &BuildFields::of_map(config.clone()),
                            over_network,
                            &found.path("MODEL_FILE"),
                        ));
                    }
                    flag_groups(&line.scout_line(slot, &BuildFields::of_map(config.clone()), &found, over_network).unwrap())
                };
                assert_eq!(then(&after), then(before), "{cell} {fields:?}, over the network {over_network}: the line of before");
            }
        }
        let net = |cell: &str| {
            let after = slot(&app, cell);
            let mut config = Coerce::fields(&after["config"]);
            config.insert("PORT".into(), json!("22020"));
            line.scout_line(&after, &BuildFields::of_map(config.clone()), &found, true).unwrap().join(" ")
        };
        assert!(net("c00000001").contains("--load-mode none"), "a model over the network is never mapped: {}", net("c00000001"));
        assert!(net("c00000002").contains("--load-mode mlock"), "{}", net("c00000002"));
        assert!(net("c00000008").contains("--load-mode none"), "nothing said is the server's own, unmapped over the network");
        assert!(
            !line
                .scout_line(&slot(&app, "c00000008"), &BuildFields::of_value(&slot(&app, "c00000008")["config"]), &found, false)
                .unwrap()
                .contains(&"--load-mode".to_string()),
            "negative: nothing said on the machine's disk"
        );
        for ((cell, fields, left), was) in unsaid.iter().zip(&before) {
            let after = slot(&app, cell);
            let values = after[BuildValues::KEY].as_object().unwrap();
            for flag in left {
                let draft = alias_saying(&app, &llama, flag);
                assert!(!values.contains_key(&draft), "{cell}: no {draft} among its values: {after}");
            }
            let config = Coerce::fields(&after["config"]);
            for (key, word) in fields.as_object().unwrap().iter().filter(|(key, _)| key.starts_with("SPEC_DRAFT_N_")) {
                assert_eq!(config.get(key), Some(word), "{cell}: {key} kept among its fields as written");
            }
            for over_network in [false, true] {
                let then = |slot: &Value| {
                    let mut config = Coerce::fields(&slot["config"]);
                    config.insert("PORT".into(), json!("22020"));
                    if slot.get("values").is_none() {
                        return flag_groups(&LaunchScript::of(&app).remote_args(
                            &BuildFields::of_map(config.clone()),
                            over_network,
                            &found.path("MODEL_FILE"),
                        ));
                    }
                    flag_groups(&line.scout_line(slot, &BuildFields::of_map(config.clone()), &found, over_network).unwrap())
                };
                assert_eq!(then(&after), then(was), "{cell}, over the network {over_network}: the line of before");
            }
        }
        let own_head = slot(&app, "c00000032");
        let said = |flag: &str| own_head[BuildValues::KEY][alias_saying(&app, &llama, flag)].clone();
        assert_eq!(
            (said("--spec-type"), said(most), said(least)),
            (json!("draft-mtp"), json!("4"), json!("0")),
            "negative: a model's own head keeps the words of its draft its line of before says: {own_head}"
        );
        for ((stays, word), was) in [("c00000034", "ENABLE_THINKING"), ("c00000035", "ENABLE_JINJA")].iter().zip(&kept) {
            let now = slot(&app, stays);
            assert_eq!(now["config"], was["config"], "{stays}: its words kept as written");
            assert_eq!(now.get(BuildValues::KEY), None, "{stays}: on its fields");
            let reasons = now[LaunchLines::REFUSED_KEY].to_string();
            assert!(reasons.contains(&format!("{word} = ")) && reasons.contains("the owner says whether it goes"), "{reasons}");
            assert!(!reasons.contains("SPEC_DRAFT_N_"), "{stays}: no draft's number refuses it: {reasons}");
        }
        let lines = LaunchLines::of(&app).report().unwrap();
        let llama_count = &lines["engines"]["llama-server"];
        assert_eq!((llama_count["refused"].as_u64(), llama_count["discrepancies"].as_u64()), (Some(2), Some(0)), "{lines}");
    }

    /// #651 (the coordinator's answer of 13.12.2026, point 2; the review's finding 1 on !1149): a build the move left on its fields goes onto
    /// its values only by a save that sends them — the values the form takes from its draft (`GET /api/aliases/lines?cell=`, «Перевести
    /// сборку на эти значения») —, and the line its start sends is the line the form's block showed before «Применить», but the two
    /// words the scout fills, its model's path and its port. A save of its fields alone keeps it on them, with its reasons.
    #[test]
    fn a_build_left_on_its_fields_goes_onto_its_values_at_its_save_and_starts_by_the_line_shown() {
        let folder = TestFolder::new("launch-lines-shown");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let id = llama_id(&app);
        PinsHeld::on(&app, "box");
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let left = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "CTX_SIZE": "8192", "TOP_P": "0.9"});
        let reasons = json!(["TOP_P = \"0.9\": no alias with a command reads it"]);
        app.admin.saving(|doc| {
            let slot =
                json!({"id": "c00000001", "hostId": "box", "engineId": id, "config": left, LaunchLines::REFUSED_KEY: reasons});
            Topology::of(doc).put_slot("c00000001", slot);
        });
        let form = config(json!({"CTX_SIZE": "8192", "TEMPERATURE": "0.70"}));
        let values = json!({"u-window":"8192","temperature":"0.70"});
        let (_, shown) = asked(&app, "/api/llama-command-preview", &json!({"config": form, "engineId": id,"values":values}));
        assert_eq!((shown["ok"].as_bool(), shown["basis"].as_str()), (Some(true), Some("values")), "{shown}");
        let tokens: Vec<String> = shown["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
        let sources: Vec<&str> = shown["sources"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(sources.len(), tokens.len(), "a source for each word: {shown}");
        let temp = tokens.iter().position(|word| word == "--temp").unwrap();
        assert_eq!((sources[temp], sources[temp + 1]), ("alias", "alias"), "{shown}");
        let saved = ServerCells::of(&app)
            .save_build(
                "box",
                "c00000001",
                &BuildSave { config: Some(&form), values: Some(&values), engine_id: Some(&json!(id)), ..BuildSave::default() },
            )
            .unwrap();
        assert_eq!(saved.get(LaunchLines::REFUSED_KEY), None, "{saved}");
        assert_eq!(saved[BuildValues::KEY], values);
        let body = CellOps::of(&app).scout_start_body("box", "c00000001", &saved, false).unwrap();
        let start = ScoutStart::of(&app).payload(&body).unwrap();
        let args: Vec<String> = start["args"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
        let from = tokens.iter().position(|word| word == "--host").unwrap();
        let mut line = tokens[from..].to_vec();
        for (flag, mark) in [("--model", CellCommand::MODEL_MARK), ("--port", LlamaArgs::LEASED_PORT)] {
            let at = line.iter().position(|word| word == flag).unwrap();
            line[at + 1] = mark.to_string();
        }
        assert_eq!(args, line, "the start's line is the line shown");
        // The template names a file on the machine. The controller's TLS files must never accompany it.
        let mut with = body.clone();
        with["config"]["SSL_CERT_FILE"] = json!("local.crt");
        with["config"]["SSL_KEY_FILE"] = json!("local.key");
        with["config"]["CHAT_TEMPLATE_FILE"] = json!("");
        assert_eq!(ScoutStart::of(&app).payload(&with).unwrap()["args"], start["args"]);
        let file = "templates/garden chat.jinja";
        with["config"]["CHAT_TEMPLATE_FILE"] = json!(file);
        let (_, preview) =
            asked(&app, "/api/llama-command-preview", &json!({"config": with["config"], "engineId": id, "values": values}));
        let shown = preview["tokens"].as_array().unwrap();
        let at = shown.iter().position(|word| word == "--chat-template-file").unwrap();
        assert_eq!(shown[at + 1], file);
        let sent = ScoutStart::of(&app).payload(&with).unwrap();
        let mut after = sent["args"].as_array().unwrap().clone();
        let at = after.iter().position(|word| word == "--chat-template-file").expect("the machine must get the template shown");
        assert_eq!(after.remove(at + 1), file);
        after.remove(at);
        assert_eq!(Value::Array(after), start["args"], "only the template pair may change");
    }

    /// The review's point 3 on !1149 (the comparison of a part's move): the line of a build on values is asked with its exact engine ID and
    /// values, and the build's fields need not say them — a save on values keeps none of its aliases' fields. The answer names the alias of
    /// each word (`aliases`: its ID for an alias's word, null for any other), so a page finds the words of the alias whose value a plan
    /// changes; and the field of each word (`owners`) stands at that word, not at the word of a line its fields would make.
    #[test]
    fn a_preview_of_a_build_on_its_values_names_the_alias_and_the_field_of_each_word_of_its_own_line() {
        let folder = TestFolder::new("launch-lines-aliases");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let id = llama_id(&app);
        PinsHeld::on(&app, "box");
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let body = json!({
            "config": config(json!({"EXTRA_ARGS": "--no-warmup"})),
            "engineId": id,
            "values": {"u-window": "8192", "temperature": "0.70"},
            "runnerCommand": true,
        });
        let (_, shown) = asked(&app, "/api/llama-command-preview", &body);
        assert_eq!((shown["ok"].as_bool(), shown["basis"].as_str()), (Some(true), Some("values")), "{shown}");
        let tokens: Vec<String> = shown["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
        let aliases = shown["aliases"].as_array().cloned().unwrap_or_default();
        let owners = shown["owners"].as_array().cloned().unwrap_or_default();
        assert_eq!((aliases.len(), owners.len()), (tokens.len(), tokens.len()), "an alias and a field for each word: {shown}");
        let temp = tokens.iter().position(|word| word == "--temp").unwrap();
        assert_eq!(
            (&tokens[temp + 1], &aliases[temp], &aliases[temp + 1]),
            (&"0.70".to_string(), &json!("temperature"), &json!("temperature"))
        );
        let sources: Vec<&str> = shown["sources"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        for (at, alias) in aliases.iter().enumerate() {
            assert_eq!(
                alias.is_string(),
                sources[at] == "alias",
                "word {at} «{}»: an alias's ID where its source is an alias: {shown}",
                tokens[at]
            );
        }
        let own = tokens.iter().position(|word| word == "--no-warmup").unwrap();
        assert_eq!(owners[own], json!("EXTRA_ARGS"), "the build's own words are its EXTRA_ARGS's: {shown}");
    }

    /// The reader's Important 4 on !1149: a build on values that starts with its machine keeps its engine ID and its values in the
    /// request its scout keeps (`ScoutStart::payload`), and a controller that has lost its record of the cell keeps the build's own from
    /// the scout's report of it (`KeptCells::adopt`) — not the one its fields would make again: the window of 16384 stays, not the
    /// fields' 8192, on the engine ID it was put on, not the engine's first. A request of before, with neither, is read by its fields
    /// on the engine's first ID, and stays on them until the move: a save translates none (the review's finding 1 on !1149).
    #[test]
    fn a_build_its_scout_keeps_comes_back_with_its_values_and_its_engine_id() {
        let folder = TestFolder::new("launch-lines-kept-by-scout");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let first = llama_id(&app);
        let asked = json!({"name": "second", "engine": "llama-server", "copyCommandsFrom": first});
        let second = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &asked)).unwrap()["engineId"]["number"]
            .as_str()
            .unwrap()
            .to_string();
        PinsHeld::on(&app, "box");
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let (fields, values, engine) = (config(json!({"CTX_SIZE": "8192"})), json!({"u-window": "16384"}), json!(second));
        let save = BuildSave { config: Some(&fields), values: Some(&values), engine_id: Some(&engine), ..BuildSave::default() };
        let saved = ServerCells::of(&app).save_build("box", "c00000001", &save).unwrap();
        assert_eq!((&saved["engineId"], &saved[BuildValues::KEY]), (&engine, &values), "the condition of this pin: {saved}");
        let body = CellOps::of(&app).scout_start_body("box", "c00000001", &saved, false).unwrap();
        let payload = ScoutStart::of(&app).payload(&body).unwrap();
        assert_eq!(
            (&payload["engineId"], &payload[BuildValues::KEY]),
            (&engine, &values),
            "the request the scout keeps: {payload}"
        );
        // The scout's report of the request it keeps (caravan-scout `Autostart::requests`): its settings, model and cache switch, and
        // the engine ID and the values where the request has them.
        let reported = |whole: bool| {
            let mut request =
                json!({"config": payload["config"], "modelPath": payload["modelPath"], "cacheModels": payload["cacheModels"]});
            if whole {
                request["engineId"] = payload["engineId"].clone();
                request[BuildValues::KEY] = payload[BuildValues::KEY].clone();
            }
            json!({"c00000001": request})
        };
        let lost_and_adopted = |whole: bool| {
            app.admin.saving(|doc| Topology::of(doc).slots().remove("c00000001"));
            assert_eq!(KeptCells::of(&app).adopt("box", Some(&reported(whole))).unwrap(), ["c00000001"]);
            slot(&app, "c00000001")
        };
        let back = lost_and_adopted(true);
        assert_eq!((&back["engineId"], &back[BuildValues::KEY]), (&engine, &values), "the build comes back as it was: {back}");
        let before = lost_and_adopted(false);
        assert!(before["engineId"].is_null());
        assert_eq!(before["config"]["CTX_SIZE"], "8192");
        assert!(before.get(BuildValues::KEY).is_none());
        assert!(before[LaunchLines::REFUSED_KEY].is_array());
        assert_eq!(CellOps::of(&app).start_request("box", "c00000001")["refused"], true);
    }

    /// The reader's B on !1149: a record its scout keeps that this controller cannot take — an engine ID it does not know, a value of
    /// an alias it no longer has — stops no other record of the report. The records after it come back; it waits as the scout sent it,
    /// with the reason (`KeptCells::REFUSED`), and none of its fields, its ID or its values is read: no engine's first ID, no value left
    /// out, no build on fields made of it. A start of it is refused by that reason, so its scout keeps its request and starts nothing in
    /// its place. The same report said again changes nothing, and a build already saved is not written over.
    #[test]
    fn a_record_its_scout_keeps_that_cannot_be_taken_waits_with_its_reason_and_stops_no_other() {
        for (bad, why) in [("engine", "no engine id E999"), ("alias", "obsolete-alias")] {
            let folder = TestFolder::new(&format!("launch-lines-kept-refused-{bad}"));
            let clock = HandClock::at(1_000);
            let app = TestApp::with_clock(&folder.path, &[], clock.clone());
            caravan(&app);
            let first = llama_id(&app);
            PinsHeld::on(&app, "box");
            std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
            let fields = config(json!({"CTX_SIZE": "8192"}));
            let record = |engine: Option<&str>, values: Option<Value>| {
                let mut request = json!({"config": fields, "modelPath": "m.gguf", "cacheModels": false});
                if let Some(engine) = engine {
                    request["engineId"] = json!(engine);
                }
                if let Some(values) = values {
                    request[BuildValues::KEY] = values;
                }
                request
            };
            let third = match bad {
                "engine" => record(Some("E999"), Some(json!({"u-window": "16384"}))),
                _ => record(Some(&first), Some(json!({"obsolete-alias": "1", "u-window": "16384"}))),
            };
            // In the order of their IDs: a request of before, a build on values, the record that cannot be taken, a build on values.
            let report = json!({
                "c00000001": record(None, None),
                "c00000002": record(Some(&first), Some(json!({"u-window": "16384"}))),
                "c00000003": third,
                "c00000004": record(Some(&first), Some(json!({"u-window": "4096"}))),
            });
            let made = KeptCells::of(&app).adopt("box", Some(&report)).unwrap();
            assert_eq!(made, ["c00000001", "c00000002", "c00000004"], "{bad}: the records after it come back");
            assert_eq!(slot(&app, "c00000004")[BuildValues::KEY], json!({"u-window": "4096"}), "{bad}: as it was");
            let waits = slot(&app, "c00000003");
            let refused = &waits[KeptCells::REFUSED];
            assert!(Coerce::text(refused.get("reason")).contains(why), "{bad}: its reason: {waits}");
            assert_eq!((&refused["request"], &refused["at"]), (&report["c00000003"], &json!(1_000)), "{bad}: as sent: {waits}");
            assert_eq!((&waits["hostId"], &waits["adoptedFrom"]), (&json!("box"), &json!("scout")), "{bad}: {waits}");
            for key in ["config", "engineId", BuildValues::KEY, LaunchLines::REFUSED_KEY] {
                assert_eq!(waits.get(key), None, "{bad}: nothing of it is read: {key}: {waits}");
            }
            let asked = CellOps::of(&app).start_request("box", "c00000003");
            assert_eq!((&asked["ok"], &asked["refused"]), (&json!(false), &json!(true)), "{bad}: its scout keeps it: {asked}");
            assert!(
                Coerce::text(asked.get("error")).contains("Settings") && !asked.to_string().contains(why),
                "{bad}: refused by its reason: {asked}"
            );
            assert_eq!(
                CellOps::of(&app).start_request("box", "c00000009")["request"],
                Value::Null,
                "negative: a cell this controller has no record of"
            );
            // A build saved since is not written over, and the same report changes nothing.
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                topology.slots().get_mut("c00000002").unwrap()[BuildValues::KEY] = json!({"u-window": "2048"});
            });
            let before = app.admin.read(|doc| doc.get("topology").cloned());
            clock.pass(60);
            assert!(KeptCells::of(&app).adopt("box", Some(&report)).unwrap().is_empty(), "{bad}: none made again");
            assert_eq!(app.admin.read(|doc| doc.get("topology").cloned()), before, "{bad}: the same report changes nothing");
            // Its request as this controller can take it, at a later report: the cell comes back, and waits no more.
            let mut fixed = report.clone();
            fixed["c00000003"] = record(Some(&first), Some(json!({"u-window": "16384"})));
            assert_eq!(KeptCells::of(&app).adopt("box", Some(&fixed)).unwrap(), ["c00000003"], "{bad}: taken once it can be");
            let back = slot(&app, "c00000003");
            assert_eq!(
                (back.get(KeptCells::REFUSED), &back["engineId"], &back[BuildValues::KEY]),
                (None, &json!(first), &json!({"u-window": "16384"})),
                "{bad}: {back}"
            );
            assert_eq!(CellOps::of(&app).start_request("box", "c00000003")["ok"], json!(true), "{bad}: its start goes");
            // A record that waited, its settings saved since by the release before, which knows no `KeptCells::REFUSED` and leaves
            // it beside them; its scout keeps the request that release sent, of no engine ID. The settings are the cell's record: no
            // report takes it again — not on the engine's first ID —, and no start goes by the reason left.
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let held = topology.slots().get_mut("c00000004").unwrap();
                held[KeptCells::REFUSED] = json!({"reason": why, "at": 1_000, "request": report["c00000003"]});
            });
            let left = app.admin.read(|doc| doc.get("topology").cloned());
            let mut again = report.clone();
            again["c00000004"] = record(None, None);
            assert!(KeptCells::of(&app).adopt("box", Some(&again)).unwrap().is_empty(), "{bad}: a record held stays");
            assert_eq!(app.admin.read(|doc| doc.get("topology").cloned()), left, "{bad}: its settings are not written over");
            assert_eq!(CellOps::of(&app).start_request("box", "c00000004")["ok"], json!(true), "{bad}: its start goes by them");
        }
    }

    /// A machine's report through its route — every engine's package installed at its pin (`PinsHeld`), the records its scout keeps
    /// (`autostartRequests`) —: the cells the answer says it, by id.
    fn cells_told(app: &App, host: &str, requests: &Value) -> BTreeMap<String, Value> {
        let answer = heartbeat_reply(app, host, requests, "");
        assert!(answer.get("autostartRecovery").is_none());
        answer["cells"].as_array().unwrap().iter().map(|row| (Coerce::text(row.get("id")), row.clone())).collect()
    }

    fn heartbeat_reply(app: &App, host: &str, requests: &Value, recovery: &str) -> Value {
        let token = app.auth.fleet_token_ensure().unwrap();
        let installed = PinsHeld::list(&app.runners);
        let body =
            json!({"host": {"id": host, "name": host}, "installedEngines": installed, "autostartRequests": requests}).to_string();
        let (status, answer) = answered(
            app,
            &format!(
                "POST /api/topology/client-heartbeat HTTP/1.1\r\nHost: localhost\r\nX-Caravan-Token: {token}\r\n{recovery}Content-Type: \
                 application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ),
        );
        assert!(status.contains("200"), "{status}: {answer}");
        answer
    }

    /// Issue #680: the same report that can restore a missing slot can also be in flight when the operator deletes it.
    #[test]
    fn a_boot_report_recovers_a_missing_slot_but_never_a_deleted_one() {
        let folder = TestFolder::new("boot-report-deletion");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let engine = llama_id(&app);
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let id = "c00000001";
        let report = json!({id: {"config": config(json!({"CTX_SIZE": "8192"})), "modelPath": "m.gguf",
                                 "cacheModels": false, "engineId": engine, "values": {"u-window": "16384"}}});
        let ops = CellOps::of(&app);
        assert_eq!(ops.start_request("box", id)["request"], Value::Null);
        let token = app.auth.fleet_token_ensure().unwrap();
        let ask = |header: &str| {
            let request = format!(
                "GET /api/fleet/cell-start?hostId=box&cell={id} HTTP/1.1\r\nHost: localhost\r\nX-Caravan-Token: {token}\r\n{header}Connection: close\r\n\r\n"
            );
            answered(&app, &request).1
        };
        assert_eq!(ask("")["refused"], true, "a legacy scout would delete on null");
        assert_eq!(ask("X-Caravan-Autostart-Recovery: 1\r\n"), json!({"ok": true, "request": null}));
        let ack = heartbeat_reply(&app, "box", &report, "X-Caravan-Autostart-Recovery: 1\r\n");
        assert_eq!(ack["autostartRecovery"], true);
        assert_eq!(ack["host"]["id"], "box");
        assert_eq!(ack["cells"][0]["id"], id);
        assert_eq!(ack["cells"][0].get("startRefused"), Some(&Value::Null));
        assert_eq!(ops.start_request("box", id)["request"]["cellId"], id);
        assert_eq!(ops.start_request("beta", id)["request"], Value::Null);
        assert_eq!(ops.start_request("beta", id)["forgetAutostart"], true);
        assert!(!cells_told(&app, "beta", &report).contains_key(id));
        ServerCells::of(&app).move_host_cells(&json!({"from":"box","to":"beta"})).unwrap();
        assert_eq!(ops.start_request("box", id)["forgetAutostart"], true);
        assert!(!cells_told(&app, "box", &report).contains_key(id));
        let moved = heartbeat_reply(&app, "box", &report, "X-Caravan-Autostart-Recovery: 1\r\n");
        assert_eq!(moved["forgetAutostartIds"], json!([id]));
        assert_eq!(ops.start_request("beta", id)["request"]["cellId"], id);
        assert_eq!(ops.slot_delete(&json!({"cellId":id})).unwrap()["removed"], true);
        assert_eq!(ops.start_request("box", id)["request"], Value::Null);
        assert_eq!(ask("")["forgetAutostart"], true);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_010));
        assert_eq!(CellOps::of(&app).start_request("box", id)["forgetAutostart"], true);
        let deleted = heartbeat_reply(&app, "beta", &report, "X-Caravan-Autostart-Recovery: 1\r\n");
        assert_eq!(deleted["forgetAutostartIds"], json!([id]));
        assert!(!cells_told(&app, "box", &report).contains_key(id), "a late report must not restore a deleted build");
        let invalid = json!({id: {"config": {}, "engineId": "E999", "values": {}}});
        assert!(!cells_told(&app, "beta", &invalid).contains_key(id), "even a waiting record would revive it");
        assert!(!app.admin.change(|doc| Topology::of(doc).has_slot(id)));
    }

    /// The review's finding 2 on !1149: a record that waits (`KeptCells::REFUSED`) is said to its machine in the answer to the report that
    /// made it, its start refused in the words a start of it hears (`startRefused`), its model and its names as its scout keeps them.
    /// The scout keeps the answer as the controller's last word (issue #355): while the controller does not answer, neither its boot
    /// nor its watchdog starts the cell (the scout's tests of the same words). Another machine is not told of the cell. A record taken
    /// since is said with no refusal, and its start goes; so is a cell whose settings the release before saved beside a reason.
    #[test]
    fn a_record_that_waits_is_said_to_its_machine_with_its_refusal_until_it_is_taken() {
        let folder = TestFolder::new("launch-lines-kept-said");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        let first = llama_id(&app);
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let record = |engine: &str| {
            json!({"config": config(json!({"CTX_SIZE": "8192"})), "modelPath": "m.gguf", "cacheModels": false, "engineId": engine,
                   "values": {"u-window": "16384"}})
        };
        let report = json!({"c00000001": record(&first), "c00000003": record("E999"), "c00000004": record(&first)});
        let cells = cells_told(&app, "box", &report);
        let waits = cells.get("c00000003").cloned().unwrap_or(Value::Null);
        let start = CellOps::of(&app).start_request("box", "c00000003");
        let words = Coerce::text(start.get("error"));
        assert!(words.contains("Settings") && start["refused"] == json!(true), "{start}");
        assert_eq!(waits["startRefused"], json!(words), "said with the words a start of it hears: {waits}");
        assert_eq!(
            (&waits["modelPath"], &waits["config"]),
            (&json!("m.gguf"), &json!({"MODEL_FILE": "m.gguf", "RUNNER": "llama-server"})),
            "as its scout keeps it: {waits}"
        );
        for taken in ["c00000001", "c00000004"] {
            assert_eq!(cells[taken]["startRefused"], Value::Null, "negative: a record taken: {}", cells[taken]);
        }
        assert!(!cells_told(&app, "beta", &json!({})).contains_key("c00000003"), "negative: another machine is not told of it");
        // Settings the release before saved beside a reason are the cell's record (`KeptCells::waits`): said by them, no refusal.
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let held = topology.slots().get_mut("c00000004").unwrap();
            held[KeptCells::REFUSED] = json!({"reason": "no engine id E999", "at": 1_000, "request": report["c00000003"]});
        });
        // A report that says no record: the cells as they are kept here.
        let cells = cells_told(&app, "box", &json!({}));
        assert_eq!(cells["c00000004"]["startRefused"], Value::Null, "negative: settings beside a reason: {}", cells["c00000004"]);
        assert_eq!(cells["c00000003"]["startRefused"], json!(words), "it waits still: {}", cells["c00000003"]);
        // Taken once it can be: said with no refusal, and its start goes.
        let mut fixed = report.clone();
        fixed["c00000003"] = record(&first);
        let cells = cells_told(&app, "box", &fixed);
        assert_eq!(cells["c00000003"]["startRefused"], Value::Null, "taken: {}", cells["c00000003"]);
        assert_eq!(CellOps::of(&app).start_request("box", "c00000003")["ok"], json!(true), "its start goes");
    }

    /// The review's finding 3 on !1149: a record that waits is the machine's whose scout keeps its request (its `hostId`). Another
    /// machine's report of the same cell — a request its scout kept from before a move, one this controller could take — neither
    /// takes the record nor writes over it, and the journal names both machines, once while the controller runs. The machine of the
    /// record gets its own answer: its start refused by its reason, the cell said to it with that refusal. The cells of a machine do
    /// not move while a record of it waits, and the refusal names it with its reason; once its settings are saved, they move.
    #[test]
    fn a_record_that_waits_is_its_machine_s_and_no_other_report_nor_move_takes_it() {
        let folder = TestFolder::new("launch-lines-kept-owner");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        caravan(&app);
        let first = llama_id(&app);
        std::fs::write(app.models_dir().join("m.gguf"), b"GGUF").unwrap();
        let fields = config(json!({"CTX_SIZE": "8192"}));
        let record = |engine: &str| {
            let values = json!({"u-window": "16384"});
            json!({"config": fields, "modelPath": "m.gguf", "cacheModels": false, "engineId": engine, "values": values})
        };
        let beta = json!({"c00000003": record("E999"), "c00000004": record(&first)});
        assert_eq!(KeptCells::of(&app).adopt("beta", Some(&beta)).unwrap(), ["c00000004"]);
        // A record of a third machine waits too: it is kilo's, and holds no move of beta's cells.
        assert!(KeptCells::of(&app).adopt("kilo", Some(&json!({"c00000005": record("E999")}))).unwrap().is_empty());
        let waits = slot(&app, "c00000003");
        assert_eq!(waits["hostId"], json!("beta"), "{waits}");
        clock.pass(60);
        // The scout of india kept the request of the cell from before it moved: one this controller could take.
        let india = json!({"c00000003": record(&first)});
        assert!(KeptCells::of(&app).adopt("india", Some(&india)).unwrap().is_empty(), "india's report takes nothing of it");
        assert_eq!(slot(&app, "c00000003"), waits, "nor writes over it: its machine, its reason and its request stay beta's");
        let claim = |before: Option<&Value>| KeptCells::claim(before, "c00000003", "india", "beta");
        let words = claim(None).unwrap_or_default();
        assert!(words.contains("india") && words.contains("beta"), "the journal names both machines: {words}");
        let other = json!({"id": "india", "autostart": ["c00000004"]});
        assert!(
            claim(Some(&other)).is_some(),
            "said by the report that makes the claim: its record before did not list the cell"
        );
        let listing = json!({"id": "india", "autostart": ["c00000003"]});
        assert_eq!(claim(Some(&listing)), None, "not again by the next one: india reports every minute");
        let after = KeptCells::of(&app).adopt_after("india", Some(&india), Some(&listing)).unwrap();
        assert!(after.is_empty(), "the next report of india neither");
        assert_eq!(slot(&app, "c00000003"), waits);
        let asked = CellOps::of(&app).start_request("beta", "c00000003");
        assert_eq!((&asked["ok"], &asked["refused"]), (&json!(false), &json!(true)), "beta gets its own answer: {asked}");
        assert!(Coerce::text(asked.get("error")).contains("Settings"), "by its reason: {asked}");
        assert_eq!(cells_told(&app, "beta", &json!({}))["c00000003"]["startRefused"], asked["error"], "beta is told of it");
        assert_eq!(CellOps::of(&app).start_request("india", "c00000003")["request"], Value::Null, "negative: no cell of india's");
        // The cells of beta do not move while one waits: none of them.
        let refused = crate::fleet::server_cells::ServerCells::of(&app).move_host_cells(&json!({"from": "beta", "to": "india"}));
        let refused = refused.unwrap_err();
        assert_eq!(refused.status, 409, "{}", refused.message);
        assert!(refused.message.contains("c00000003") && refused.message.contains("Settings"), "{}", refused.message);
        let hosts = || (slot(&app, "c00000003")["hostId"].clone(), slot(&app, "c00000004")["hostId"].clone());
        assert_eq!(hosts(), (json!("beta"), json!("beta")), "no cell of beta moved");
        // Its settings saved, the record is the cell's: the cells move.
        CellOps::of(&app).save_config(&json!({"cellId": "c00000003", "config": fields, "values":{}}), "").unwrap();
        let moved = crate::fleet::server_cells::ServerCells::of(&app).move_host_cells(&json!({"from": "beta", "to": "india"}));
        assert_eq!(moved.unwrap()["cells"], json!(["c00000003", "c00000004"]), "negative: no record of beta waits; kilo's stays");
        assert_eq!(slot(&app, "c00000005")["hostId"], json!("kilo"));
        assert_eq!(hosts(), (json!("india"), json!("india")));
    }

    /// A `vllm serve` line as vLLM's `argparse` reads it (#651 step 2): its first three words — the program, `serve` and the model —,
    /// and each flag after them with the words that follow it up to the next flag. The order of the flags says nothing there, and a flag
    /// said twice keeps the words of its last.
    fn read_by_vllm(line: &str) -> (Vec<String>, BTreeMap<String, Vec<String>>) {
        let words = crate::config::shell::ShellSplit::split(line).unwrap();
        let (head, rest) = words.split_at(3);
        let mut flags: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut last: Option<String> = None;
        for word in rest {
            if word.starts_with("--") {
                flags.insert(word.clone(), Vec::new());
                last = Some(word.clone());
            } else if let Some(flag) = &last {
                flags.get_mut(flag).unwrap().push(word.clone());
            }
        }
        (head.to_vec(), flags)
    }

    /// A vLLM build of before: `fields` over its model.
    fn vllm_before(app: &App, cell: &str, fields: &Value) {
        let mut config = json!({"RUNNER": "vllm", "VLLM_MODEL": "org/model"});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        app.admin.saving(|doc| Topology::of(doc).put_slot(cell, json!({"id": cell, "hostId": "box", "config": config})));
    }

    /// #651 step 2: the move puts each vLLM build of before onto its values where its line stays the same, as it does a llama.cpp one.
    /// Its fields are written as its line of fields reads them: `auto`, a tensor parallel of one card and no weights in RAM go, a word
    /// that line lower-cased is written so, the trust in the model's code is said `1`. A build whose value its alias's template refuses
    /// stays on its fields with the reason named. The line its start sends says the flags of its line of before, each by its alias —
    /// vLLM's `argparse` takes a flag by its name wherever it stands —, and the line of fields on its moved fields is that line word for
    /// word: the way back.
    #[test]
    fn the_move_puts_a_vllm_build_of_before_on_its_values_and_its_start_says_the_flags_of_before() {
        let folder = TestFolder::new("launch-lines-move-vllm");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let builds = [
            (
                "c00000001",
                json!({"MAX_MODEL_LEN": "8192", "GPU_MEMORY_UTILIZATION": "0.30", "DTYPE": "auto", "KV_CACHE_DTYPE": "AUTO",
                       "TENSOR_PARALLEL": "1", "CPU_OFFLOAD_GB": "0", "TRUST_REMOTE_CODE": "no"}),
            ),
            (
                "c00000002",
                json!({"TENSOR_PARALLEL": "2", "DTYPE": "BFloat16", "QUANTIZATION": "FP8", "TRUST_REMOTE_CODE": "yes",
                       "EXTRA_ARGS": "--enforce-eager"}),
            ),
            ("c00000003", json!({"GPU_MEMORY_UTILIZATION": "7"})),
        ];
        for (cell, fields) in &builds {
            vllm_before(&app, cell, fields);
        }
        app.admin.save().unwrap();
        let kept: Vec<Value> = builds.iter().map(|(cell, _)| slot(&app, cell)).collect();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000001", "c00000002"]), "{done}");
        assert_eq!(done["stayed"].as_array().map(Vec::len), Some(1), "{done}");
        assert_eq!(done["stayed"][0]["cell"], "c00000003", "{done}");
        assert!(done["stayed"][0]["reasons"].to_string().contains("GPU_MEMORY_UTILIZATION"), "the value refused, named: {done}");
        let fields = |cell: &str| Coerce::fields(&slot(&app, cell)["config"]);
        let first = fields("c00000001");
        for gone in ["DTYPE", "KV_CACHE_DTYPE", "TENSOR_PARALLEL", "CPU_OFFLOAD_GB", "TRUST_REMOTE_CODE"] {
            assert_eq!(first.get(gone), None, "{gone}: its line of fields said nothing of it: {first:?}");
        }
        assert_eq!((first["MAX_MODEL_LEN"].as_str(), first["GPU_MEMORY_UTILIZATION"].as_str()), (Some("8192"), Some("0.30")));
        let second = fields("c00000002");
        let said = ["DTYPE", "QUANTIZATION", "TRUST_REMOTE_CODE", "TENSOR_PARALLEL"].map(|field| second[field].as_str());
        assert_eq!(said, [Some("bfloat16"), Some("fp8"), Some("1"), Some("2")], "{second:?}");
        let runner = app.runners.get("vllm");
        for (at, (cell, _)) in builds.iter().enumerate().take(2) {
            let moved = slot(&app, cell);
            assert!(moved[BuildValues::KEY].as_object().is_some_and(|values| !values.is_empty()), "{moved}");
            let before = runner.command(&BuildFields::of_value(&kept[at]["config"])).unwrap();
            assert_eq!(runner.command(&BuildFields::of_value(&moved["config"])).unwrap(), before, "the way back: {cell}");
            let now = BuildLine::of(&app).command(&moved, &BuildFields::of_value(&moved["config"])).unwrap();
            assert_ne!(now, before, "{cell}: the line of its values, not the line of its fields");
            assert_eq!(read_by_vllm(&now), read_by_vllm(&before), "{cell}: {now}");
            holds_its_order(&app, cell);
        }
        assert_eq!(slot(&app, "c00000003"), {
            let mut stays = kept[2].clone();
            stays[LaunchLines::REFUSED_KEY] = done["stayed"][0]["reasons"].clone();
            stays
        });
    }

    /// #651 step 2: a vLLM build on values starts by the line of its values and is weighed by them. Its tensor parallel is the value its
    /// alias keeps: its line says it, and the weights its start keeps in memory are counted for that many cards, whatever its fields say;
    /// the scout is handed its fields. The same build on its fields starts by its fields.
    #[test]
    fn a_vllm_build_on_values_starts_by_its_values_and_counts_its_cards_by_them() {
        let folder = TestFolder::new("launch-lines-vllm-start");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        PinsHeld::on(&app, "box");
        std::fs::create_dir_all(app.models_dir().join("Qwen/nvidia/NVFP4")).unwrap();
        let build = json!({"RUNNER": "vllm", "VLLM_MODEL": "Qwen/nvidia/NVFP4", "TENSOR_PARALLEL": "2", "CPU_OFFLOAD_GB": "6"});
        let saved = ServerCells::of(&app)
            .save_build(
                "box",
                "c00000001",
                &BuildSave {
                    config: Some(&build),
                    values: Some(&json!({"tensor-parallel":"2","cpu-offload":"6"})),
                    ..BuildSave::default()
                },
            )
            .unwrap();
        assert!(saved[BuildValues::KEY].as_object().is_some_and(|values| values.len() == 2), "saved on its values: {saved}");
        // Its fields say one card now, behind the save's back: the values alone say two.
        app.admin.saving(|doc| {
            let slots = doc.get_mut("topology").and_then(|t| t.get_mut("serverSlots")).unwrap();
            slots["c00000001"]["config"].as_object_mut().unwrap().remove("TENSOR_PARALLEL");
        });
        let start = |slot: &Value| {
            let body = CellOps::of(&app).scout_start_body("box", "c00000001", slot, false).unwrap();
            ScoutStart::of(&app).payload(&body).unwrap()
        };
        let on_values = start(&slot(&app, "c00000001"));
        let command = Coerce::text(on_values.get("command"));
        assert!(command.contains(" --tensor-parallel-size 2"), "{command}");
        assert!(Coerce::text(on_values.get("shellLine")).ends_with(&format!("exec {command}")), "{on_values}");
        assert_eq!(on_values["ram"]["reserveMiB"], 12_288, "6 GiB of each of two cards: {on_values}");
        assert_eq!(on_values["ram"]["lower"], "alias role cpu-offload", "the start names the role a build on values gives");
        let sent = &on_values["config"];
        assert_eq!((sent.get("TENSOR_PARALLEL"), sent.get(RoleWords::KEY)), (None, None), "the fields, and no view: {sent}");
        let mut on_fields = slot(&app, "c00000001");
        on_fields.as_object_mut().unwrap().remove(BuildValues::KEY);
        let body = CellOps::of(&app).scout_start_body("box", "c00000001", &on_fields, false).unwrap();
        assert!(ScoutStart::of(&app).payload(&body).is_err());
        on_fields["values"] = json!({"cpu-offload":"6"});
        let said = start(&on_fields);
        assert!(
            !Coerce::text(said.get("command")).contains("--tensor-parallel-size"),
            "negative: one card on its fields: {said}"
        );
        assert_eq!(said["ram"]["reserveMiB"], 6_144, "negative: the weights of one card, by its field: {said}");
    }

    /// #651 step 2: a vLLM build saved from the form is kept as its line of fields read it — the save's cleaning, its trial and the line
    /// block read one build (note 18165) —, so a save of a build of before with its fields unchanged, on the values its draft says
    /// («Перевести сборку на эти значения»: a save translates no field, the review's finding 1 on !1149), keeps its line: `auto` and a tensor
    /// parallel of one card say no flag, as they never did. The line block shows the line its start runs, each word by its source, and
    /// the board says that line too (`savedCommand`).
    #[test]
    fn a_vllm_build_saved_from_the_form_keeps_its_line_and_the_block_and_the_board_say_it() {
        let folder = TestFolder::new("launch-lines-vllm-save");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let id = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "vllm")).unwrap().unwrap().number;
        let form = json!({"RUNNER": "vllm", "VLLM_MODEL": "org/model", "MAX_MODEL_LEN": "8192", "DTYPE": "Auto",
                          "TENSOR_PARALLEL": "1", "KV_CACHE_DTYPE": "FP8",
                          "EXTRA_ARGS": "--enforce-eager --chat-template '/tmp/a b.jinja'"});
        let before = app.runners.get("vllm").command(&BuildFields::of_value(&form)).unwrap();
        let values = json!({"context":"8192","kv-cache":"fp8"});
        let tried = LaunchLines::of(&app).basis(&BuildFields::of_value(&form), &id, Some(&values)).unwrap();
        let saved = ServerCells::of(&app)
            .save_build(
                "box",
                "c00000001",
                &BuildSave { config: Some(&form), values: Some(&values), engine_id: Some(&json!(id)), ..BuildSave::default() },
            )
            .unwrap();
        assert_eq!(
            (tried, saved.get(BuildValues::KEY).is_some()),
            ("values", true),
            "the trial says what the save keeps: {saved}"
        );
        let kept = Coerce::fields(&saved["config"]);
        assert_eq!((kept.get("DTYPE"), kept.get("TENSOR_PARALLEL")), (None, None), "its line said nothing of them: {kept:?}");
        assert_eq!(kept["KV_CACHE_DTYPE"], "fp8", "and the word it lower-cased is kept so");
        let line = BuildLine::of(&app).command(&saved, &BuildFields::of_map(kept.clone())).unwrap();
        assert_eq!(read_by_vllm(&line), read_by_vllm(&before), "the save keeps its line: {line}");
        let service = "$VLLM_VENV/bin/vllm serve org/model --host 127.0.0.1 --port \"$PORT\" --served-model-name model ";
        assert!(line.starts_with(service), "the service part as its runner writes it, for the shell to read: {line}");
        assert!(line.ends_with(" --enforce-eager --chat-template '/tmp/a b.jinja'"), "every other word one word: {line}");
        assert!(!line.contains("--dtype"), "negative: no `--dtype auto` its line of before never said: {line}");
        let asked_line = json!({"config": form, "engineId": id, "runnerCommand": true,"values":values});
        let (_, shown) = asked(&app, "/api/llama-command-preview", &asked_line);
        assert_eq!((shown["ok"].as_bool(), shown["basis"].as_str()), (Some(true), Some("values")), "{shown}");
        assert!(Coerce::text(shown.get("command")).ends_with(&line), "the block says the shell text its start runs: {shown}");
        let tokens: Vec<String> = shown["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
        let sources: Vec<&str> = shown["sources"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(sources.len(), tokens.len(), "a source for each word: {shown}");
        let from = tokens.iter().position(|word| word.ends_with("/bin/vllm")).unwrap();
        assert_eq!(
            tokens[from..],
            crate::config::shell::ShellSplit::split(&line).unwrap(),
            "the block shows the line its start runs"
        );
        let at = |word: &str| tokens.iter().position(|token| token == word).unwrap();
        let said = [at("serve"), at("--max-model-len"), at("--kv-cache-dtype"), at("--enforce-eager")].map(|at| sources[at]);
        assert_eq!(said, ["service", "alias", "alias", "own"], "{shown}");
        let model = [at("org/model"), at("--served-model-name"), at("--max-model-len")].map(|at| shown["owners"][at].clone());
        assert_eq!(model, [json!("VLLM_MODEL"), json!("VLLM_MODEL"), Value::Null], "the field behind each word: {shown}");
        let rows = crate::topology::server::TopologyServer::of(&app).state()["llamaServers"].clone();
        let row = rows.as_array().unwrap().iter().find(|row| row["cellId"] == "c00000001").unwrap().clone();
        assert_eq!(row["savedCommand"], json!(line), "the board says the line its start runs: {row}");
        let (_, legacy) = asked(&app, "/api/llama-command-preview", &json!({"config": form, "engineId": id}));
        assert_eq!(legacy["ok"], false, "negative: a caller that asks no full line reads llama.cpp's alone, as before: {legacy}");
    }

    /// A Basalt build of before, `fields` over its pack, as a release of before saved it.
    fn basalt_before(app: &App, cell: &str, fields: &Value) {
        let mut config = json!({"RUNNER": "basalt", "MODEL_FILE": "org/pack/m.basalt"});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        app.admin.saving(|doc| Topology::of(doc).put_slot(cell, json!({"id": cell, "hostId": "box", "config": config})));
    }

    /// #651 step 3: the move puts each Basalt build of before onto its values where its line stays the same. Its fields are written as
    /// its line of fields reads them: the words that line says for a field left out or empty — a window of 32768, or of 0 for an empty
    /// field, one slot, the KV cache `auto`, no images — written, and a conversation cache of 0 taken away: that line leaves its group
    /// out at 0. A budget of experts left empty moves with no value (the review's group 4): that line says `auto` for it, the word its
    /// launcher takes where a line names no budget (`BasaltRunner::LAUNCHER_DEFAULTS`), and the line of its values names none, its other
    /// words the same. The line its start sends says the flags of the line of before, the pack after them, where the launcher reads it;
    /// the line of fields on the moved fields is the line of before word for word.
    #[test]
    fn the_move_puts_a_basalt_build_of_before_on_its_values_and_a_budget_of_auto_with_no_value() {
        let folder = TestFolder::new("launch-lines-move-basalt");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let builds = [
            (
                "c00000001",
                json!({"BASALT_RESIDENT_GIB": "30", "BASALT_VISION": "dynamic", "CACHE_RAM": "4096", "CTX_SIZE": "262144",
                       "KV_CACHE_DTYPE": "q4_0", "PARALLEL": "1"}),
            ),
            ("c00000002", json!({"BASALT_RESIDENT_GIB": "30", "CACHE_RAM": "0", "CTX_SIZE": ""})),
            ("c00000003", json!({"BASALT_RESIDENT_GIB": "", "CACHE_RAM": "0", "CTX_SIZE": "262144", "PARALLEL": "4"})),
        ];
        for (cell, fields) in &builds {
            basalt_before(&app, cell, fields);
        }
        app.admin.save().unwrap();
        let kept: Vec<Value> = builds.iter().map(|(cell, _)| slot(&app, cell)).collect();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000001", "c00000002", "c00000003"]), "{done}");
        assert_eq!(done["stayed"], json!([]), "{done}");
        let fields = |cell: &str| Coerce::fields(&slot(&app, cell)["config"]);
        let first = fields("c00000001");
        assert_eq!((first["KV_CACHE_DTYPE"].as_str(), first["CACHE_RAM"].as_str()), (Some("q4_0"), Some("4096")), "{first:?}");
        let second = fields("c00000002");
        assert_eq!(second.get("CACHE_RAM"), None, "a cache of 0: its line of fields said nothing of it: {second:?}");
        let said = ["CTX_SIZE", "PARALLEL", "KV_CACHE_DTYPE", "BASALT_VISION", "BASALT_RESIDENT_GIB"]
            .map(|field| second[field].as_str());
        assert_eq!(said, [Some("0"), Some("1"), Some("auto"), Some("off"), Some("30")], "the five values said: {second:?}");
        let third = fields("c00000003");
        let said =
            ["CTX_SIZE", "PARALLEL", "KV_CACHE_DTYPE", "BASALT_VISION", "BASALT_RESIDENT_GIB"].map(|field| third[field].as_str());
        assert_eq!(said, [Some("262144"), Some("4"), Some("auto"), Some("off"), Some("")], "the budget as written: {third:?}");
        let runner = app.runners.get("basalt");
        let words = |line: &str| crate::config::shell::ShellSplit::split(line).unwrap();
        for (at, (cell, _)) in builds.iter().enumerate() {
            let moved = slot(&app, cell);
            assert!(moved[BuildValues::KEY].as_object().is_some_and(|values| !values.is_empty()), "{moved}");
            assert!(moved.get(LaunchLines::REFUSED_KEY).is_none(), "{cell}: {moved}");
            let before = runner.command(&BuildFields::of_value(&kept[at]["config"])).unwrap();
            assert_eq!(runner.command(&BuildFields::of_value(&moved["config"])).unwrap(), before, "the way back: {cell}");
            let now = BuildLine::of(&app).command(&moved, &BuildFields::of_value(&moved["config"])).unwrap();
            assert_ne!(now, before, "{cell}: the line of its values, not the line of its fields");
            // The flags stand in the order of the aliases' places, not of the line of fields: the launcher reads them by name.
            let mut said = words(&before);
            if let Some(at) = said.windows(2).position(|pair| pair == ["--resident-budget-gib", "auto"]) {
                said.drain(at..at + 2);
            }
            let (mut now_words, mut said) = (words(&now), said);
            now_words.sort_unstable();
            said.sort_unstable();
            assert_eq!(now_words, said, "{cell}: the words of before, but a budget its launcher takes by itself: {now}");
            assert!(now.starts_with("bash $HOME/run_basalt.sh \"$PORT\" --"), "{cell}: the launcher and its port first: {now}");
            assert!(now.ends_with("/org/pack/m.basalt"), "{cell}: the pack after the flags, where the launcher reads it: {now}");
            holds_its_order(&app, cell);
        }
        let line = |cell: &str| BuildLine::of(&app).command(&slot(&app, cell), &BuildFields::of_map(fields(cell))).unwrap();
        assert!(
            line("c00000001").contains(" --conversation-cache-mib 4096 "),
            "the cache before the pack: {}",
            line("c00000001")
        );
        assert!(!line("c00000002").contains("--conversation-cache-mib"), "negative: no cache flag at 0, as before");
        assert!(line("c00000002").contains("--resident-budget-gib 30 "), "a budget said: {}", line("c00000002"));
        let auto = runner.command(&BuildFields::of_value(&kept[2]["config"])).unwrap();
        assert!(auto.contains("--resident-budget-gib auto "), "the line of before says the launcher's own word: {auto}");
        assert!(!line("c00000003").contains("--resident-budget-gib"), "and the line of values none: {}", line("c00000003"));
        // The check of lines holds the launcher's own word as the move does: the build on its values (`values_check`), and the same
        // build read by its fields where its engine is held as not moved (`BuildLines`).
        {
            let report = LaunchLines::of(&app).report().unwrap();
            let third = report["builds"].as_array().unwrap().iter().find(|row| row["cell"] == "c00000003").unwrap().clone();
            assert_eq!((third["verdict"].as_str(), third["discrepancies"].clone()), (Some("same"), json!([])), "{third}");
        }
    }

    /// A Strata build of before as a release of before saved it, on the engine `engine`, `fields` over it.
    fn strata_before(app: &App, cell: &str, engine: &str, fields: &Value) {
        let mut config = json!({"RUNNER": engine});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        app.admin.saving(|doc| Topology::of(doc).put_slot(cell, json!({"id": cell, "hostId": "box", "config": config})));
    }

    /// #651 step 4: the move puts each Strata and Strata DeepSeek build of before onto its values where its line stays the same, its
    /// fields written as its line of fields reads them (plan #627 «Перевод»): the first KV type written, the first draft vocabulary of a
    /// pack written, a reserve of 0 taken away, a window of 0 or none kept as written: the start takes a build's own window from Strata's
    /// table (the review of steps 2–4, point 5). A build of Strata's own format that names a draft vocabulary moves without it as a
    /// value, and its field keeps it as written: its line leaves it out, for it drafts nothing (the owner's word of 13.12.2026). A pack
    /// that asks Loop stays with the refusal of its line of before. The line its start sends says the words of before, the launcher, its port and the
    /// model first, the own words last after `--`; the line of fields on the moved fields is the line of before word for word.
    #[test]
    fn the_move_puts_a_strata_build_of_before_on_its_values_with_the_words_its_line_wrote() {
        let folder = TestFolder::new("launch-lines-move-strata");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let pack = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";
        let build = "Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-Compact.strata";
        let set =
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        let builds = [
            (
                "c00000011",
                "strata",
                json!({"MODEL_FILE": pack, "STRATA_KV": "", "STRATA_DRAFT_VOCAB": "", "STRATA_VRAM_RESERVE_MIB": "0",
                       "STRATA_CONTEXT": "", "MODEL_NAME": "flash pack", "EXTRA_ARGS": "--seed 7"}),
            ),
            (
                "c00000012",
                "strata",
                json!({"MODEL_FILE": build, "STRATA_CONTEXT": "0", "STRATA_KV": "K8V4", "STRATA_LOOP": "yes",
                       "STRATA_DRAFT_VOCAB": "", "STRATA_VRAM_RESERVE_MIB": "0", "CACHE_RAM": "0", "ALIAS": "q4"}),
            ),
            (
                "c00000013",
                "strata-ds",
                json!({"MODEL_FILE": set, "STRATA_ENGRAM_FILE": "e/engram.gguf", "STRATA_META_FILE": "u/meta.gguf",
                       "SPEC_DRAFT_MODEL_FILE": "u/dspark.gguf", "STRATA_CONTEXT": "32768", "CACHE_RAM": "2048",
                       "STRATA_DEVICES": "CUDA1,CUDA0", "ALIAS": "ds", "EXTRA_ARGS": "--x 1"}),
            ),
            ("c00000014", "strata", json!({"MODEL_FILE": build, "STRATA_CONTEXT": "32768", "STRATA_DRAFT_VOCAB": "cjk"})),
            ("c00000015", "strata", json!({"MODEL_FILE": pack, "STRATA_LOOP": "1"})),
        ];
        for (cell, engine, fields) in &builds {
            strata_before(&app, cell, engine, fields);
        }
        app.admin.save().unwrap();
        let kept: Vec<Value> = builds.iter().map(|(cell, ..)| slot(&app, cell)).collect();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000011", "c00000012", "c00000013", "c00000014"]), "{done}");
        let stayed: Vec<&str> = done["stayed"].as_array().unwrap().iter().map(|row| row["cell"].as_str().unwrap()).collect();
        assert_eq!(stayed, ["c00000015"], "{done}");
        let reasons = done["stayed"].to_string();
        assert!(reasons.contains("is a Flash-Next pack, and Strata runs Loop"), "the refusal of its line of before: {reasons}");
        let unsaid = slot(&app, "c00000014");
        let strata_id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "strata")).unwrap().number;
        let vocabulary = alias_saying(&app, &strata_id, "--draft-vocab");
        assert_eq!(unsaid[BuildValues::KEY].get(&vocabulary), None, "no draft vocabulary among its values: {unsaid}");
        assert_eq!(unsaid["config"]["STRATA_DRAFT_VOCAB"], "cjk", "its field keeps it as written: {unsaid}");
        let fields = |cell: &str| Coerce::fields(&slot(&app, cell)["config"]);
        let first = fields("c00000011");
        let said = ["STRATA_KV", "STRATA_DRAFT_VOCAB"].map(|field| first[field].as_str());
        assert_eq!(said, [Some("int8"), Some("cyrillic")], "each set's first written: {first:?}");
        assert_eq!(first.get("STRATA_VRAM_RESERVE_MIB"), None, "a reserve of 0: its line said nothing of it: {first:?}");
        let second = fields("c00000012");
        assert_eq!(
            second["STRATA_CONTEXT"].as_str(),
            Some("0"),
            "a window of 0 kept as written, no number of the table's: {second:?}"
        );
        let before = app.runners.get("strata").command(&BuildFields::of_value(&kept[1]["config"])).unwrap();
        let context_of = |line: &str| line.split(' ').skip_while(|word| *word != "--context").nth(1).map(str::to_string);
        let own = context_of(&before).unwrap();
        assert_ne!(own, "0", "{before}");
        let now = BuildLine::of(&app).command(&slot(&app, "c00000012"), &BuildFields::of_map(second.clone())).unwrap();
        assert_eq!(context_of(&now), Some(own.clone()), "the start says the build's own window, which its line said: {now}");
        assert_eq!(second["STRATA_KV"].as_str(), Some("k8v4"), "in its set's spelling");
        assert_eq!((second.get("STRATA_DRAFT_VOCAB"), second.get("STRATA_VRAM_RESERVE_MIB")), (None, None), "{second:?}");
        for (at, (cell, engine, _)) in builds.iter().enumerate().take(4) {
            let runner = app.runners.get(engine);
            let moved = slot(&app, cell);
            assert!(moved[BuildValues::KEY].as_object().is_some_and(|values| !values.is_empty()), "{moved}");
            let before = runner.command(&BuildFields::of_value(&kept[at]["config"])).unwrap();
            assert_eq!(runner.command(&BuildFields::of_value(&moved["config"])).unwrap(), before, "the way back: {cell}");
            let now = BuildLine::of(&app).command(&moved, &BuildFields::of_value(&moved["config"])).unwrap();
            assert_ne!(now, before, "{cell}: the line of its values, not the line of its fields");
            let words = |line: &str| {
                let mut words = crate::config::shell::ShellSplit::split(line).unwrap();
                words.sort_unstable();
                words
            };
            assert_eq!(words(&now), words(&before), "{cell}: the words of before: {now}");
            assert!(now.starts_with("bash $HOME/run_strata.sh \"$PORT\" "), "{cell}: the launcher and its port first: {now}");
            let own = moved["config"].get("EXTRA_ARGS").and_then(Value::as_str).map(|own| format!(" -- {own}"));
            assert!(own.is_none_or(|own| now.ends_with(&own)), "{cell}: the own words last, after --: {now}");
            holds_its_order(&app, cell);
        }
        let loop_on = BuildLine::of(&app).command(&slot(&app, "c00000012"), &BuildFields::of_map(fields("c00000012"))).unwrap();
        assert!(loop_on.contains(" --family qwen4 ") && loop_on.contains(" --loop on"), "{loop_on}");
        let cards = BuildLine::of(&app).command(&slot(&app, "c00000013"), &BuildFields::of_map(fields("c00000013"))).unwrap();
        assert!(cards.contains(" --family deepseek41 --cards 1,0 "), "the cards in the service part: {cards}");
        // A window of 0 on values says what the runner says (`Runner::zero_window`) in the line a start sends: a build of Strata's own
        // format its own window, as its line of fields said; a pack and a DeepSeek set none, which their launcher takes itself.
        for (cell, window) in [("c00000012", Some(own.as_str())), ("c00000011", None), ("c00000013", None)] {
            let mut zero = slot(&app, cell);
            zero[BuildValues::KEY]["context"] = json!("0");
            let line = BuildLine::of(&app).command(&zero, &BuildFields::of_map(fields(cell))).unwrap();
            assert_eq!(line.split(' ').skip_while(|word| *word != "--context").nth(1), window, "{cell}: {line}");
        }
        assert_eq!(slot(&app, "c00000015")["config"], kept[4]["config"], "c00000015: its fields stay as they were");
    }

    /// The review's finding 5 on !1149: a Strata or Strata DeepSeek build on values says its own words last, behind the `--` its launcher
    /// takes them after, in the order of before; the line block says that `--` the engine's, a service word of no field, and only the
    /// words after it the operator's, of `EXTRA_ARGS` — the rule of a package's line, whose words in front of `{extra}` are its own.
    #[test]
    fn a_strata_build_s_mark_is_the_engine_s_word_and_only_the_words_after_it_are_the_operator_s() {
        let folder = TestFolder::new("launch-lines-strata-mark");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let pack = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";
        let set =
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        let builds = [
            (
                "c00000011",
                "strata",
                json!({"MODEL_FILE": pack, "STRATA_KV": "", "STRATA_DRAFT_VOCAB": "", "STRATA_VRAM_RESERVE_MIB": "0",
                       "STRATA_CONTEXT": "", "MODEL_NAME": "flash pack", "EXTRA_ARGS": "--seed 7"}),
                ["--seed", "7"],
            ),
            (
                "c00000013",
                "strata-ds",
                json!({"MODEL_FILE": set, "STRATA_ENGRAM_FILE": "e/engram.gguf", "STRATA_META_FILE": "u/meta.gguf",
                       "SPEC_DRAFT_MODEL_FILE": "u/dspark.gguf", "STRATA_CONTEXT": "32768", "CACHE_RAM": "2048",
                       "STRATA_DEVICES": "CUDA1,CUDA0", "ALIAS": "ds", "EXTRA_ARGS": "--x 1"}),
                ["--x", "1"],
            ),
        ];
        for (cell, engine, fields, _) in &builds {
            strata_before(&app, cell, engine, fields);
        }
        app.admin.save().unwrap();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000011", "c00000013"]), "the check of lines finds the line of before: {done}");
        for (cell, engine, _, own) in &builds {
            let moved = slot(&app, cell);
            let line = BuildLine::of(&app).command(&moved, &BuildFields::of_value(&moved["config"])).unwrap();
            assert!(line.ends_with(&format!(" -- {}", own.join(" "))), "{cell}: the own words last, after --, as before: {line}");
            holds_its_order(&app, cell);
            let id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, engine)).unwrap().number;
            let asked_line =
                json!({"config": moved["config"], "values": moved[BuildValues::KEY], "engineId": id, "runnerCommand": true});
            let (_, shown) = asked(&app, "/api/llama-command-preview", &asked_line);
            assert_eq!((shown["ok"].as_bool(), shown["basis"].as_str()), (Some(true), Some("values")), "{cell}: {shown}");
            assert!(
                Coerce::text(shown.get("command")).ends_with(&line),
                "{cell}: the block says the line its start runs: {shown}"
            );
            let tokens: Vec<String> = shown["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
            let (sources, owners) = (shown["sources"].as_array().unwrap(), shown["owners"].as_array().unwrap());
            assert_eq!(
                (sources.len(), owners.len()),
                (tokens.len(), tokens.len()),
                "{cell}: a source and a field a word: {shown}"
            );
            let mark = tokens.iter().rposition(|word| word == "--").unwrap();
            let said: Vec<(String, Value, Value)> =
                (mark..tokens.len()).map(|at| (tokens[at].clone(), sources[at].clone(), owners[at].clone())).collect();
            let wanted: Vec<(String, Value, Value)> = std::iter::once(("--", "service", Value::Null))
                .chain(own.iter().map(|word| (*word, "own", json!(OwnWords::FIELD))))
                .map(|(word, source, owner)| (word.to_string(), json!(source), owner))
                .collect();
            assert_eq!(said, wanted, "{cell}: the mark the engine's, of no field; the words after it the operator's: {shown}");
            let theirs = sources.iter().filter(|source| *source == "own").count();
            assert_eq!(theirs, own.len(), "{cell}: no other word the operator's: {shown}");
        }
    }

    /// The review's M2 on !1149: a Strata or Strata DeepSeek build on its fields, `EXTRA_ARGS="--seed 7"`: the line block's answer says the
    /// `--` the line of fields lays before the own words a word of no field — the engine's, as on values (finding 5) —, and only the
    /// words after it `EXTRA_ARGS`'s. Every other word keeps the field it has with no own words; an own word `--` stays the operator's.
    /// llama.cpp's own words, which no mark leads, keep their field, and the word before them keeps its own.
    #[test]
    fn a_strata_preview_refuses_fields_and_gives_its_mark_no_owner_on_values() {
        let folder = TestFolder::new("launch-lines-strata-mark-fields");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let pack = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";
        let set =
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        let builds = [
            json!({"RUNNER": "strata", "MODEL_FILE": pack, "STRATA_KV": "", "STRATA_DRAFT_VOCAB": "", "STRATA_VRAM_RESERVE_MIB": "0",
                   "STRATA_CONTEXT": "", "MODEL_NAME": "flash pack"}),
            json!({"RUNNER": "strata-ds", "MODEL_FILE": set, "STRATA_ENGRAM_FILE": "e/engram.gguf", "STRATA_META_FILE": "u/meta.gguf",
                   "SPEC_DRAFT_MODEL_FILE": "u/dspark.gguf", "STRATA_CONTEXT": "32768", "CACHE_RAM": "2048",
                   "STRATA_DEVICES": "CUDA1,CUDA0", "ALIAS": "ds"}),
        ];
        let shown = |build: &Value, own: &str| -> (Vec<String>, Vec<Value>) {
            let mut config = build.clone();
            if !own.is_empty() {
                config.as_object_mut().unwrap().insert(OwnWords::FIELD.to_string(), json!(own));
            }
            let (_, said) = asked(&app, "/api/llama-command-preview", &json!({"config": config, "runnerCommand": true}));
            assert_eq!(said["tokens"], json!([]));
            assert_eq!(said["key"], "buildValuesRequired");
            let (_, said) = asked(&app, "/api/llama-command-preview", &json!({"config":config,"runnerCommand":true,"values":{}}));
            assert_eq!(said["basis"], "values", "{said}");
            let tokens = said["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
            (tokens, said["owners"].as_array().unwrap().clone())
        };
        let field = json!(OwnWords::FIELD);
        for build in &builds {
            let (bare, bare_owners) = shown(build, "");
            let (tokens, owners) = shown(build, "--seed 7");
            let cut = tokens.len() - 3;
            assert_eq!(tokens[cut..], ["--", "--seed", "7"], "{build}: the own words last, after --: {tokens:?}");
            assert_eq!(
                owners[cut..],
                [Value::Null, field.clone(), field.clone()],
                "{build}: the mark of no field, the words after it the operator's: {owners:?}"
            );
            assert_eq!(
                (&tokens[..cut], &owners[..cut]),
                (&bare[..], &bare_owners[..]),
                "{build}: every other word keeps its field"
            );
            let (tokens, owners) = shown(build, "-- --x 1");
            let cut = tokens.len() - 4;
            assert_eq!(
                (&tokens[cut..], &owners[cut..]),
                (
                    &["--", "--", "--x", "1"].map(String::from)[..],
                    &[Value::Null, field.clone(), field.clone(), field.clone()][..]
                ),
                "{build}: an own word -- stays the operator's: {tokens:?} {owners:?}"
            );
        }
        let llama = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf", "CTX_SIZE": "8192", "EXTRA_ARGS": "--seed 7"});
        let (tokens, owners) = shown(&llama, "");
        let at = tokens.iter().position(|word| word == "--seed").unwrap();
        assert_eq!(
            owners[at..at + 2],
            [field.clone(), field.clone()],
            "negative: llama.cpp's own words keep their field: {owners:?}"
        );
        assert_ne!(owners[at - 1], Value::Null, "negative: the word before them keeps its own: {tokens:?} {owners:?}");
        let named = json!({"RUNNER": "strata", "MODEL_FILE": pack, "STRATA_KV": "", "STRATA_DRAFT_VOCAB": "",
                           "STRATA_VRAM_RESERVE_MIB": "0", "STRATA_CONTEXT": "", "MODEL_NAME": "--"});
        let name = json!("MODEL_NAME");
        let (tokens, owners) = shown(&named, "");
        let cut = tokens.len() - 2;
        assert_eq!(
            (&tokens[cut..], &owners[cut..]),
            (&["--name", "--"].map(String::from)[..], &[name.clone(), name.clone()][..]),
            "negative: with no own words no mark is laid, and a name that reads as it keeps its field: {tokens:?} {owners:?}"
        );
        let (tokens, owners) = shown(&named, "--seed 7");
        let cut = tokens.len() - 5;
        assert_eq!(
            &owners[cut..],
            &[name.clone(), name, Value::Null, field.clone(), field][..],
            "negative: the name keeps its field, the mark has none: {tokens:?} {owners:?}"
        );
    }

    /// The review's M2 on !1149: the mark is found where the line lays it, and is that word (`CellCommand::fields_owners`): a line of a runner
    /// that takes its own words after a mark, which ends with them and lays no mark in front of them, keeps the owner of every word.
    #[test]
    fn a_line_that_lays_no_mark_in_front_of_its_own_words_keeps_every_owner() {
        let folder = TestFolder::new("launch-lines-no-mark-laid");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let pack = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";
        let config: BuildFields = BuildFields::of_map(Coerce::fields(
            &json!({"RUNNER": "strata", "MODEL_FILE": pack, "STRATA_KV": "", "STRATA_DRAFT_VOCAB": "",
                                                     "STRATA_VRAM_RESERVE_MIB": "0", "STRATA_CONTEXT": "", "MODEL_NAME": "x",
                                                     "EXTRA_ARGS": "--seed 7"}),
        ));
        let said = app.runners.for_config(&config).command_service(&config).map(|service| service.own);
        assert!(
            matches!(said, Ok(OwnPlace::Last(Some("--")))),
            "the runner of the build takes its own words after a mark: {said:?}"
        );
        let build = |config: &BuildFields| -> Result<Vec<String>, AppError> {
            let name = Coerce::text(config.get_named("MODEL_NAME"));
            let own = Coerce::text(config.get_named(OwnWords::FIELD));
            let named = if name.is_empty() { Vec::new() } else { vec!["--name".to_string(), name] };
            Ok(["bash", "run.sh"]
                .map(String::from)
                .into_iter()
                .chain(named)
                .chain(own.split_whitespace().map(String::from))
                .collect())
        };
        let words = build(&config).unwrap();
        assert_eq!(words, ["bash", "run.sh", "--name", "x", "--seed", "7"].map(String::from));
        let field = |name: &str| json!(name);
        assert_eq!(
            CellCommand::of(&app).fields_owners(&config, &words, build),
            [Value::Null, Value::Null, field("MODEL_NAME"), field("MODEL_NAME"), field(OwnWords::FIELD), field(OwnWords::FIELD)],
            "the word in front of the own words is no mark: it keeps its field"
        );
    }

    /// #651 step 5: a Strata build on values is weighed by its values, never by the fields its move left (`BuildLine::command_line`
    /// lays the role words of its values on the config its service part reads), and a refusal names the role of an alias, not a field.
    /// A pack whose values ask Loop or a conversation cache of no limit is refused; a build of Strata's own format whose values ask a VRAM
    /// reserve, or a window wider than its table weighs, is refused. The same words in their fields, their values not saying them, start.
    #[test]
    fn a_strata_build_on_values_is_weighed_by_its_values_not_by_its_fields() {
        let folder = TestFolder::new("launch-lines-strata-weighed");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let pack = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";
        let build = "Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-Compact.strata";
        strata_before(&app, "c00000031", "strata", &json!({"MODEL_FILE": pack, "STRATA_CONTEXT": "8192", "CACHE_RAM": "1024"}));
        strata_before(
            &app,
            "c00000032",
            "strata",
            &json!({"MODEL_FILE": build, "STRATA_CONTEXT": "32768", "STRATA_LOOP": "yes"}),
        );
        app.admin.save().unwrap();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000031", "c00000032"]), "{done}");
        let strata_id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "strata")).unwrap().number;
        let [looping, reserve, window, cache] = ["--loop", "--vram-reserve-mib", "--context", "--conversation-cache-mib"]
            .map(|flag| alias_saying(&app, &strata_id, flag));
        let line = |slot: &Value| BuildLine::of(&app).command(slot, &BuildFields::of_value(&slot["config"]));
        let (packed, built) = (slot(&app, "c00000031"), slot(&app, "c00000032"));
        let asked_loop = built[BuildValues::KEY][&looping].clone();
        assert!(!asked_loop.is_null(), "the build of Strata's own format asks Loop by its values: {built}");
        let mut pack_loop = packed.clone();
        pack_loop[BuildValues::KEY][&looping] = asked_loop;
        let refused = line(&pack_loop).unwrap_err().message;
        assert!(refused.contains("is a Flash-Next pack, and Strata runs Loop"), "its values ask Loop: {refused}");
        assert!(refused.ends_with(": clear alias role loop"), "the role of an alias, not a field: {refused}");
        let mut field_loop = packed.clone();
        field_loop["config"]["STRATA_LOOP"] = json!("1");
        let started = line(&field_loop).unwrap();
        assert!(!started.contains("--loop"), "negative: its field asks Loop, its values do not: {started}");
        let mut unlimited = packed.clone();
        unlimited[BuildValues::KEY][&cache] = json!("-1");
        let refused = line(&unlimited).unwrap_err().message;
        assert!(
            refused.starts_with("alias role cache-ram must be 0..1048576 MiB for Strata"),
            "its values ask no limit: {refused}"
        );
        let mut field_unlimited = packed;
        field_unlimited["config"]["CACHE_RAM"] = json!("-1");
        let started = line(&field_unlimited).unwrap();
        assert!(
            started.contains(" --conversation-cache-mib 1024 "),
            "negative: its field asks no limit, its values 1024: {started}"
        );
        let mut reserved = built.clone();
        reserved[BuildValues::KEY][&reserve] = json!("2048");
        let refused = line(&reserved).unwrap_err().message;
        assert!(refused.contains("takes no VRAM reserve in the caravan yet"), "its values ask a reserve: {refused}");
        assert!(refused.ends_with(": clear alias role vram-reserve"), "the role of an alias, not a field: {refused}");
        let mut field_reserved = built.clone();
        field_reserved["config"]["STRATA_VRAM_RESERVE_MIB"] = json!("2048");
        let started = line(&field_reserved).unwrap();
        assert!(!started.contains("--vram-reserve-mib"), "negative: its field asks a reserve, its values do not: {started}");
        let mut wide = built.clone();
        wide[BuildValues::KEY][&window] = json!("1000000");
        let refused = line(&wide).unwrap_err().message;
        assert!(refused.contains("takes a window of at most"), "its values ask a window its table does not weigh: {refused}");
        let mut field_wide = built;
        field_wide["config"]["STRATA_CONTEXT"] = json!("1000000");
        let started = line(&field_wide).unwrap();
        assert!(started.contains(" --context 32768"), "negative: its field asks that window, its values 32768: {started}");
    }

    /// #651 step 5: a Basalt build on values is held to the pack's bounds by its values, never by the fields its move left
    /// (`BasaltRunner::validate`): a window, a number of slots, a budget of experts, a conversation cache and a type of KV cache its values
    /// ask outside them are refused, each named by the role of its alias. The same word in its field, its value inside them, starts.
    #[test]
    fn a_basalt_build_on_values_is_held_to_its_bounds_by_its_values_not_by_its_fields() {
        let folder = TestFolder::new("launch-lines-basalt-weighed");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let fields = json!({"BASALT_RESIDENT_GIB": "30", "CACHE_RAM": "4096", "CTX_SIZE": "262144", "KV_CACHE_DTYPE": "q4_0",
                            "PARALLEL": "1"});
        basalt_before(&app, "c00000033", &fields);
        app.admin.save().unwrap();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000033"]), "{done}");
        let basalt_id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "basalt")).unwrap().number;
        let line = |slot: &Value| BuildLine::of(&app).command(slot, &BuildFields::of_value(&slot["config"]));
        let built = slot(&app, "c00000033");
        for (flag, field, word, refusal) in [
            ("--context", "CTX_SIZE", "100", "alias role context must be 256..1048576"),
            ("--parallel", "PARALLEL", "9", "alias role parallel must be 1..8"),
            (
                "--resident-budget-gib",
                "BASALT_RESIDENT_GIB",
                "0",
                "alias role experts-in-ram-gib must be 1..4096 (GiB of experts in RAM)",
            ),
            ("--conversation-cache-mib", "CACHE_RAM", "-1", "alias role cache-ram must be 0..1048576 for Basalt"),
            ("--kv", "KV_CACHE_DTYPE", "q8_0", "alias role kv-cache must be auto, fp16, int8, q4_0, k8v4 or fp8 for Basalt"),
        ] {
            let alias = alias_saying(&app, &basalt_id, flag);
            let mut asked = built.clone();
            asked[BuildValues::KEY][&alias] = json!(word);
            let refused = line(&asked).unwrap_err().message;
            assert!(refused.starts_with(refusal), "its values ask {flag} {word}: {refused}");
            let mut said = built.clone();
            said["config"][field] = json!(word);
            let started =
                line(&said).unwrap_or_else(|why| panic!("negative: its field {field} says {word}, its values do not: {why}"));
            assert!(started.contains(&format!(" {flag} {} ", fields[field].as_str().unwrap())), "{field}: {started}");
        }
    }

    /// #651 step 5: a Strata DeepSeek set on values asks its conversation cache by its values, never by the field its move left
    /// (`StrataDsRunner::command_service`): no limit, -1, which Strata does not take, is refused, named by the role of its alias; its field
    /// saying it, its value a budget, starts with that budget.
    #[test]
    fn a_strata_deepseek_set_on_values_asks_its_conversation_cache_by_its_values() {
        let folder = TestFolder::new("launch-lines-strata-ds-weighed");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let set =
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        strata_before(
            &app,
            "c00000034",
            "strata-ds",
            &json!({"MODEL_FILE": set, "STRATA_ENGRAM_FILE": "e/engram.gguf", "STRATA_META_FILE": "u/meta.gguf",
                    "SPEC_DRAFT_MODEL_FILE": "u/dspark.gguf", "STRATA_CONTEXT": "32768", "CACHE_RAM": "2048",
                    "STRATA_DEVICES": "CUDA1,CUDA0"}),
        );
        app.admin.save().unwrap();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000034"]), "{done}");
        let ds_id = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "strata-ds")).unwrap().number;
        let cache = alias_saying(&app, &ds_id, "--conversation-cache-mib");
        let line = |slot: &Value| BuildLine::of(&app).command(slot, &BuildFields::of_value(&slot["config"]));
        let built = slot(&app, "c00000034");
        let mut unlimited = built.clone();
        unlimited[BuildValues::KEY][&cache] = json!("-1");
        let refused = line(&unlimited).unwrap_err().message;
        assert!(
            refused.starts_with("alias role cache-ram must be 0..1048576 MiB for Strata"),
            "its values ask no limit: {refused}"
        );
        let mut field = built;
        field["config"]["CACHE_RAM"] = json!("-1");
        let started = line(&field).unwrap();
        assert!(
            started.contains(" --conversation-cache-mib 2048 "),
            "negative: its field asks no limit, its values 2048: {started}"
        );
    }

    /// #651 step 5 (P5): a build on values keeps beside its values the fields the caravan reads of it, `serviceFields` of its engine ID's
    /// row of `GET /api/aliases`, and its form shows those alone. A field outside them changes nothing of its start — the line of its
    /// values and every export of its start —, whatever it says, for each engine whose builds start from their values: a field the form
    /// hides that the start read would be a word no one sees. An engine ID whose builds start from their fields names none: its form
    /// shows its fields.
    #[test]
    fn a_field_outside_the_service_fields_of_its_engine_id_changes_nothing_of_the_start_of_a_build_on_values() {
        let folder = TestFolder::new("launch-lines-service-fields");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let pack = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";
        let build = "Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-Compact.strata";
        let set =
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        put_before(&app, "c00000041", json!({"CTX_SIZE": "8192"}));
        put_before(
            &app,
            "c00000042",
            json!({"CTX_SIZE": "8192", "MMPROJ_FILE": "org/m/mmproj.gguf", "OFFLOAD_MMPROJ": "1",
            "SPEC_DRAFT_MODEL_FILE": "org/d/draft.gguf"}),
        );
        put_before(&app, "c00000043", json!({"RUNNER": "prism", "CTX_SIZE": "8192"}));
        vllm_before(&app, "c00000044", &json!({}));
        strata_before(&app, "c00000045", "strata", &json!({"MODEL_FILE": pack, "STRATA_CONTEXT": "8192"}));
        strata_before(&app, "c00000046", "strata", &json!({"MODEL_FILE": build, "STRATA_CONTEXT": "32768"}));
        strata_before(
            &app,
            "c00000047",
            "strata-ds",
            &json!({"MODEL_FILE": set, "STRATA_ENGRAM_FILE": "e/engram.gguf",
            "STRATA_META_FILE": "u/meta.gguf", "SPEC_DRAFT_MODEL_FILE": "u/dspark.gguf", "STRATA_CONTEXT": "32768",
            "STRATA_DEVICES": "CUDA1,CUDA0"}),
        );
        strata_before(&app, "c00000048", "inferssd", &json!({"MODEL_FILE": "org/ds/m.gguf"}));
        basalt_before(
            &app,
            "c00000049",
            &json!({"BASALT_RESIDENT_GIB": "30", "CACHE_RAM": "4096", "CTX_SIZE": "262144",
            "KV_CACHE_DTYPE": "q4_0", "PARALLEL": "1"}),
        );
        strata_before(&app, "c00000050", "gr00t", &json!({"MODEL_FILE": "org/gr00t/ckpt"}));
        app.admin.save().unwrap();
        LaunchLines::move_saved(&app).unwrap().unwrap();
        let answer = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
        let rows = answer["engineIds"].as_array().unwrap();
        for row in rows {
            assert_eq!(
                row["serviceFields"].is_array(),
                row["fromCommands"] == json!(true),
                "an engine ID names its service fields where its builds start from their values: {row}"
            );
        }
        let line = BuildLine::of(&app);
        let script = LaunchScript::of(&app);
        let aliases = line.aliases().unwrap();
        // A word of each shape a field reads: none, numbers, a word, a file, a card, a variable.
        let words = ["", "0", "1", "7", "x", "a/x.gguf", "CUDA1", "A=1"];
        for cell in [
            "c00000041",
            "c00000042",
            "c00000043",
            "c00000044",
            "c00000045",
            "c00000046",
            "c00000047",
            "c00000048",
            "c00000049",
            "c00000050",
        ] {
            let moved = slot(&app, cell);
            assert!(moved.get(BuildValues::KEY).is_some_and(Value::is_object), "{cell} moved onto its values: {moved}");
            let config = Coerce::fields(&moved["config"]);
            let values = BuildValues::read(moved.get(BuildValues::KEY)).unwrap();
            let engine_id = app.admin.read(|doc| EngineIds::slot_target(doc, &app.runners, &moved)).unwrap().2.unwrap().number;
            let row = rows.iter().find(|row| row["number"] == json!(engine_id)).unwrap();
            let kept: Vec<&str> = row["serviceFields"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            let start = |config: &BuildFields| {
                let said = if app.runners.for_config(config).row().llama_config {
                    line.local(config, &values, &engine_id, &aliases, None)
                        .and_then(|words| script.values_preview(config, &words, true))
                        .map(|said| said.tokens.join(" "))
                } else {
                    line.command_line(config, &values, &engine_id, &aliases)
                        .and_then(|command| script.command_cell_shell_line_on(config, None, &command.text()))
                };
                said.unwrap_or_else(|error| format!("refused: {}", error.message))
            };
            let before = start(&BuildFields::of_map(config.clone()));
            assert!(!before.starts_with("refused"), "{cell} starts: {before}");
            for field in ConfigFields::ALL.into_iter().filter(|field| !kept.contains(field)) {
                for word in words {
                    let mut probe = config.clone();
                    if word.is_empty() {
                        probe.remove(field);
                    } else {
                        probe.insert(field.to_string(), json!(word));
                    }
                    assert_eq!(
                        start(&BuildFields::of_map(probe.clone())),
                        before,
                        "{cell}: {field} = {word:?}, a field outside the service fields of its engine ID, changed its start"
                    );
                }
            }
        }
    }

    /// #651 step 5: the move puts each InferSSD and GR00T build of before onto its values where its line stays the same, its fields
    /// written as its line of fields reads them: InferSSD's batch sizes of 1024 for a field left out or empty, GR00T's robot profile of
    /// its server's own default, and the steps of denoising as written — none for an empty field, whose group that line leaves out. A
    /// batch size no number stays on its fields with the field named. The line its start sends says the flags of before, the model
    /// after InferSSD's flags and the name after GR00T's, where their launchers read them; the line of fields on the moved fields is the
    /// line of before word for word.
    #[test]
    fn the_move_puts_an_inferssd_and_a_gr00t_build_of_before_on_their_values() {
        let folder = TestFolder::new("launch-lines-move-packages");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let builds = [
            ("c00000021", "inferssd", json!({"MODEL_FILE": "org/ds/m.gguf", "BATCH_SIZE": "", "UBATCH_SIZE": "512"})),
            ("c00000022", "inferssd", json!({"MODEL_FILE": "org/ds/m.gguf"})),
            (
                "c00000023",
                "gr00t",
                json!({"MODEL_FILE": "org/gr00t/ckpt", "GR00T_EMBODIMENT": "", "GR00T_DENOISING_STEPS": "4", "ALIAS": "arm"}),
            ),
            ("c00000024", "gr00t", json!({"MODEL_FILE": "org/gr00t/ckpt", "GR00T_DENOISING_STEPS": ""})),
            ("c00000025", "inferssd", json!({"MODEL_FILE": "org/ds/m.gguf", "BATCH_SIZE": "lots"})),
        ];
        for (cell, engine, fields) in &builds {
            strata_before(&app, cell, engine, fields);
        }
        app.admin.save().unwrap();
        let kept: Vec<Value> = builds.iter().map(|(cell, ..)| slot(&app, cell)).collect();
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000021", "c00000022", "c00000023", "c00000024"]), "{done}");
        let stayed: Vec<&str> = done["stayed"].as_array().unwrap().iter().map(|row| row["cell"].as_str().unwrap()).collect();
        assert_eq!(stayed, ["c00000025"], "{done}");
        assert!(done["stayed"].to_string().contains("BATCH_SIZE"), "the field named: {done}");
        let fields = |cell: &str| Coerce::fields(&slot(&app, cell)["config"]);
        let said =
            |cell: &str, names: [&str; 2]| names.map(|field| fields(cell).get(field).and_then(Value::as_str).map(str::to_string));
        assert_eq!(said("c00000021", ["BATCH_SIZE", "UBATCH_SIZE"]), [Some("1024".into()), Some("512".into())]);
        assert_eq!(said("c00000022", ["BATCH_SIZE", "UBATCH_SIZE"]), [Some("1024".into()), Some("1024".into())]);
        let profile = Some("OXE_DROID_RELATIVE_EEF_RELATIVE_JOINT".to_string());
        assert_eq!(said("c00000023", ["GR00T_EMBODIMENT", "GR00T_DENOISING_STEPS"]), [profile.clone(), Some("4".into())]);
        assert_eq!(said("c00000024", ["GR00T_EMBODIMENT", "GR00T_DENOISING_STEPS"])[0], profile);
        let words = |line: &str| {
            let mut words = crate::config::shell::ShellSplit::split(line).unwrap();
            words.sort_unstable();
            words
        };
        for (at, (cell, engine, _)) in builds.iter().enumerate().take(4) {
            let runner = app.runners.get(engine);
            let moved = slot(&app, cell);
            assert!(moved[BuildValues::KEY].as_object().is_some_and(|values| !values.is_empty()), "{moved}");
            let before = runner.command(&BuildFields::of_value(&kept[at]["config"])).unwrap();
            assert_eq!(runner.command(&BuildFields::of_value(&moved["config"])).unwrap(), before, "the way back: {cell}");
            let now = BuildLine::of(&app).command(&moved, &BuildFields::of_value(&moved["config"])).unwrap();
            assert_eq!(words(&now), words(&before), "{cell}: the words of before: {now}");
            holds_its_order(&app, cell);
        }
        let line = |cell: &str| BuildLine::of(&app).command(&slot(&app, cell), &BuildFields::of_map(fields(cell))).unwrap();
        // Both launchers' lines of before said the flags in the order of the aliases' places, so the two lines are one text: a value
        // changed shows which of them a start sends.
        let mut changed = slot(&app, "c00000021");
        changed[BuildValues::KEY]["batch"] = json!("2048");
        let values = BuildLine::of(&app).command(&changed, &BuildFields::of_map(fields("c00000021"))).unwrap();
        assert!(values.contains(" --batch 2048 "), "the line of its values, not of its fields: {values}");
        let first = line("c00000021");
        assert!(first.starts_with("bash $HOME/run_inferssd.sh \"$PORT\" --context 32768 --"), "{first}");
        assert!(first.ends_with("/org/ds/m.gguf"), "the model after the flags, where the launcher reads it: {first}");
        assert!(first.contains(" --batch 1024 ") && first.contains(" --ubatch 512 "), "{first}");
        let arm = line("c00000023");
        assert!(
            arm.contains(" --embodiment OXE_DROID_RELATIVE_EEF_RELATIVE_JOINT ") && arm.contains(" --denoising-steps 4 "),
            "{arm}"
        );
        assert!(arm.ends_with(" --name arm"), "the name after the commands: {arm}");
        assert!(!line("c00000024").contains("--denoising-steps"), "negative: no steps for an empty field, as before");
        assert_eq!(slot(&app, "c00000025")["config"], kept[4]["config"], "its fields stay as they were");
    }

    /// A package added by link whose builds start from the commands of their aliases (#651 step 3), its window said by an alias of its
    /// own engine ID, whose two lines take the operator's words at their `{extra}` and say the words `after` behind them: the number of
    /// that engine ID. On machine `box`, its version installed. Item 10 of the fixes of !1149 (#670).
    fn linked_on_values(app: &App, after: &[&str]) -> String {
        let groups: &[&[&str]] = if after.is_empty() { &[&["{extra}"]] } else { &[&["{extra}"], after] };
        linked_with(app, groups, groups)
    }

    /// The same package, the groups of its line of values `values` and of its line of fields `fields` after its window's, each its words
    /// in their order (the reader's A, C and D on !1149: a group that says other words beside `{extra}`, groups in another order).
    fn linked_with(app: &App, values: &[&[&str]], fields: &[&[&str]]) -> String {
        let tables = |table: &str, groups: &[&[&str]]| -> String {
            groups.iter().map(|words| format!("[[{table}]]\nwords = {}\n\n", json!(words))).collect()
        };
        let window = "[[start.args]]\nwords = [\"--ctx\", \"{CTX_SIZE}\"]\n\n";
        let extra = "[[start.args]]\nwords = [\"{extra}\"]\n\n";
        let head = "{home}/bin/serve --host {host} --port {port} --model {model} {commands}";
        let package = crate::domain::runner::LINKED_SERVE
            .replace("fields = [\"CTX_SIZE\"]\n", "")
            .replace(&format!("{window}{extra}"), &format!("{window}{}", tables("start.fields_line.args", fields)))
            .replace(window, &window.replace("[[start.args]]", "[[start.fields_line.args]]"))
            .replace(
                "[start]\n",
                &format!("[start]\ncommand = \"{head}\"\n\n{}[start.fields_line]\n", tables("start.args", values)),
            );
        assert!(
            package.contains("{commands}") && package.contains("[[start.fields_line.args]]\nwords = [\"--ctx\", \"{CTX_SIZE}\"]"),
            "{package}"
        );
        app.admin.saving(|doc| {
            let commit = "0123456789abcdef0123456789abcdef01234567";
            let link = json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": commit});
            let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
            doc.insert("addedEngines".to_string(), json!({"sierra-serve": entry}));
            let home = "/home/u/engines/sierra-serve/v1";
            let installed = json!([{"engine": "sierra-serve", "version": "v1", "state": "installed", "path": home}]);
            Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "box", "installedEngines": installed}));
        });
        let linked = app.admin.read(|doc| crate::domain::engine_adds::EngineAdds::linked(doc, &app.runners)).unwrap();
        assert!(linked.get("sierra-serve").unwrap().reading.is_ok(), "the package reads");
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/q.gguf"), b"GGUF").unwrap();
        app.admin.saving(|doc| {
            let groups: Map<String, Value> =
                ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
            doc.insert("paramGroups".into(), json!({"groups": groups, "order": ParamGroups::SEED}));
            let engine_id = EngineIds::ensure_for_engine(doc, &app.runners, "sierra-serve").unwrap().number;
            let window = AliasRecord {
                id: "u-window".to_string(),
                name: "Alias u-window".to_string(),
                comment: "made up".to_string(),
                group: "tabContext".to_string(),
                place: 1,
                role: Some(AliasRole::Context),
                template: AliasTemplate::Number { integer: true, min: Some(0.0), max: Some(1_048_576.0), unit: None },
                commands: Commands::from([(
                    engine_id.clone(),
                    AliasCommand::Words { words: vec!["--ctx".to_string(), "{v}".to_string()] },
                )]),
                part: None,
                notes: crate::domain::aliases::ValueNotes::none(),
                was: None,
            };
            ParamEntries::section(doc, "paramEntries").unwrap().insert(window.id.clone(), window.json());
            engine_id
        })
    }

    /// Item 10 of the fixes of !1149 (#670): a package added by link whose line of values takes the operator's words at its `{extra}`
    /// says them once, where `{extra}` stands and as the operator wrote them — a flag said twice on purpose twice, a word of spaces one
    /// word —: in the line its start runs and the board says, in the line block's words with their source `own` and their field, and in
    /// the check of lines, which finds the line of its fields. The words its line says after `{extra}` stand after them, as its line of
    /// fields says them, and a build of before on its fields moves onto its values with the same line.
    #[test]
    fn a_linked_package_s_own_words_stand_once_where_its_line_says_extra() {
        for after in [&[][..], &["--log-format", "json"][..]] {
            let folder = TestFolder::new("launch-lines-linked-extra");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            let id = linked_on_values(&app, after);
            let own = "--label a --label a --note 'two words'";
            let form = json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192", "EXTRA_ARGS": own});
            let values = json!({"u-window": "8192"});
            let root = crate::domain::runner::MODELS_ROOT;
            let behind: String = after.iter().map(|word| format!(" {word}")).collect();
            let line = format!(
                "\"$CARAVAN_ENGINE_HOME\"/bin/serve --host 127.0.0.1 --port \"$PORT\" --model {root}m/q.gguf --ctx 8192 {own}{behind}"
            );
            assert_eq!(
                app.runners.get("sierra-serve").command(&BuildFields::of_value(&form)).unwrap(),
                line,
                "its line of fields"
            );
            let saving =
                BuildSave { config: Some(&form), values: Some(&values), engine_id: Some(&json!(id)), ..BuildSave::default() };
            let saved = ServerCells::of(&app).save_build("box", "c00000001", &saving).unwrap();
            assert_eq!(saved[BuildValues::KEY], values, "a build on its values: {saved}");
            let kept = Coerce::fields(&saved["config"]);
            assert_eq!(
                BuildLine::of(&app).command(&saved, &BuildFields::of_map(kept.clone())).unwrap(),
                line,
                "the line of its values: {after:?}"
            );
            holds_its_order(&app, "c00000001");
            let body = CellOps::of(&app).scout_start_body("box", "c00000001", &saved, false).unwrap();
            let started = ScoutStart::of(&app).payload(&body).unwrap();
            assert_eq!(started["command"], json!(line), "the line its start runs: {started}");
            let rows = crate::topology::server::TopologyServer::of(&app).state()["llamaServers"].clone();
            let row = rows.as_array().unwrap().iter().find(|row| row["cellId"] == "c00000001").unwrap().clone();
            assert_eq!(row["savedCommand"], json!(line), "the board says the line its start runs: {row}");
            let asked_line = json!({"config": form, "values": values, "engineId": id, "runnerCommand": true});
            let (_, shown) = asked(&app, "/api/llama-command-preview", &asked_line);
            assert_eq!((shown["ok"].as_bool(), shown["basis"].as_str()), (Some(true), Some("values")), "{shown}");
            assert!(Coerce::text(shown.get("command")).ends_with(&line), "the block says the line its start runs: {shown}");
            let tokens: Vec<String> = shown["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
            let from = tokens.iter().position(|word| word.ends_with("/bin/serve")).unwrap();
            assert_eq!(
                tokens[from..],
                crate::config::shell::ShellSplit::split(&line).unwrap(),
                "the words of that line: {shown}"
            );
            let sources: Vec<&str> = shown["sources"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            let owners = shown["owners"].as_array().unwrap();
            assert_eq!(
                (sources.len(), owners.len()),
                (tokens.len(), tokens.len()),
                "a source and a field for each word: {shown}"
            );
            let words = ["--label", "a", "--label", "a", "--note", "two words"];
            let at = tokens.iter().position(|word| word == "--label").unwrap();
            assert_eq!(tokens[at..at + words.len()], words, "the operator's words in their order: {shown}");
            assert_eq!(&tokens[at + words.len()..], after, "the words its line says after them stand after them: {shown}");
            assert!(sources[at..at + words.len()].iter().all(|source| *source == "own"), "said by the operator: {shown}");
            assert!(owners[at..at + words.len()].iter().all(|field| field == "EXTRA_ARGS"), "by the field of them: {shown}");
            assert_eq!(sources.iter().filter(|source| **source == "own").count(), words.len(), "once: {shown}");
            assert!(sources[at + words.len()..].iter().all(|source| *source == "service"), "the package's: {shown}");
            let report = LaunchLines::of(&app).report().unwrap();
            let checked = report["builds"].as_array().unwrap().iter().find(|row| row["cell"] == "c00000001").unwrap().clone();
            assert_eq!((checked["verdict"].as_str(), &checked["discrepancies"]), (Some("same"), &json!([])), "{checked}");
            app.admin.saving(|doc| {
                let before = json!({"id": "c00000002", "hostId": "box", "config": {"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf",
                                                                                   "CTX_SIZE": "8192", "EXTRA_ARGS": own}});
                Topology::of(doc).put_slot("c00000002", before);
            });
            app.admin.save().unwrap();
            let done = LaunchLines::move_saved(&app).unwrap().unwrap();
            assert_eq!((&done["moved"], &done["stayed"]), (&json!(["c00000002"]), &json!([])), "{done}");
            let moved = slot(&app, "c00000002");
            assert_eq!(BuildLine::of(&app).command(&moved, &BuildFields::of_value(&moved["config"])).unwrap(), line, "{moved}");
            assert_eq!(moved["values"], values);
            let board = crate::topology::server::TopologyServer::of(&app).state();
            let row = board["llamaServers"].as_array().unwrap().iter().find(|row| row["cellId"] == "c00000002").unwrap();
            assert_eq!(row["savedCommand"], json!(line));
            assert!(LaunchLines::move_saved(&app).unwrap().is_none());
            assert_eq!(slot(&app, "c00000002"), moved);
        }
    }

    #[test]
    fn linked_transfer_requires_one_matching_command_on_the_selected_id() {
        for case in ["two", "other", "literal"] {
            let folder = TestFolder::new("linked-match");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            let id = linked_on_values(&app, &[]);
            let config = json!({"RUNNER":"sierra-serve","MODEL_FILE":"m/q.gguf","CTX_SIZE":"8192"});
            app.admin.saving(|doc| {
                let aliases = &mut doc["paramEntries"];
                match case {
                    "two" => {
                        let mut second = aliases["u-window"].clone();
                        second["id"] = json!("u-second");
                        second["name"] = json!("Another number");
                        second["role"] = Value::Null;
                        aliases["u-second"] = second;
                    }
                    "other" => aliases["u-window"]["commands"] = json!({"E919":{"words":["--ctx","{v}"]}}),
                    _ => aliases["u-window"]["commands"][&id]["words"][0] = json!("--another"),
                }
                Topology::of(doc).put_slot("c00000002", json!({"id":"c00000002","hostId":"box","config":config,"engineId":id}));
            });
            app.admin.save().unwrap();
            let result = LaunchLines::move_saved(&app).unwrap().unwrap();
            let kept = slot(&app, "c00000002");
            assert_eq!(kept["config"], config);
            assert!(kept.get("values").is_none() && kept.get("valuesRefused").is_some(), "{case}: {result}");
        }
    }

    /// The reader's A, C and D on !1149: where the operator's words stand in each line is its builder's word, never found by their text,
    /// and they are the words of `EXTRA_ARGS` alone — the other words of the group that holds `{extra}` are the package's (`--tag x`,
    /// `--wrap`). The check says the two lines are one only where the same words follow the operator's in both: a flag of the package
    /// said after them in one line and before them in the other changes which of the two a server keeps, so such a build stays on its
    /// fields at the move, with why. The line block's sources and fields stand on the same words.
    #[test]
    fn the_operator_s_words_stand_where_each_line_s_builder_lays_them() {
        struct Case {
            name: &'static str,
            values: &'static [&'static [&'static str]],
            fields: &'static [&'static [&'static str]],
            own: &'static str,
            /// The words after the window, with the source and the field of each; none where the check finds a difference.
            tail: Option<&'static [(&'static str, &'static str, Option<&'static str>)]>,
        }
        const EXTRA: &[&str] = &["{extra}"];
        const JSON_LOG: &[&str] = &["--log-format", "json"];
        const TAGGED: &[&str] = &["{extra}", "--tag", "x"];
        let cases = [
            Case {
                name: "A",
                values: &[JSON_LOG, EXTRA],
                fields: &[EXTRA, JSON_LOG],
                own: "--log-format plain --label a --label a",
                tail: None,
            },
            Case {
                name: "A back",
                values: &[EXTRA, JSON_LOG],
                fields: &[JSON_LOG, EXTRA],
                own: "--log-format plain --label a --label a",
                tail: None,
            },
            Case {
                name: "C1",
                values: &[TAGGED, JSON_LOG],
                fields: &[TAGGED, JSON_LOG],
                own: "--label a",
                tail: Some(&[
                    ("--label", "own", Some("EXTRA_ARGS")),
                    ("a", "own", Some("EXTRA_ARGS")),
                    ("--tag", "service", None),
                    ("x", "service", None),
                    // A word of the line's own no field says is held as the words of its service part are: the runner's, whose
                    // emptying takes them away (`CellCommand::token_owners`). Never the operator's.
                    ("--log-format", "service", Some("RUNNER")),
                    ("json", "service", Some("RUNNER")),
                ]),
            },
            Case {
                name: "C2",
                values: &[EXTRA, JSON_LOG],
                fields: &[EXTRA, JSON_LOG],
                own: "--log-format json",
                tail: Some(&[
                    ("--log-format", "own", Some("EXTRA_ARGS")),
                    ("json", "own", Some("EXTRA_ARGS")),
                    ("--log-format", "service", None),
                    ("json", "service", None),
                ]),
            },
            Case {
                name: "10.11",
                values: &[&["--wrap", "{extra}"]],
                fields: &[&["--wrap", "{extra}"]],
                own: "--label a",
                tail: Some(&[
                    ("--wrap", "service", None),
                    ("--label", "own", Some("EXTRA_ARGS")),
                    ("a", "own", Some("EXTRA_ARGS")),
                ]),
            },
        ];
        for case in cases {
            let name = case.name;
            let folder = TestFolder::new("launch-lines-own-run");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            let id = linked_with(&app, case.values, case.fields);
            let form = json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192", "EXTRA_ARGS": case.own});
            let values = json!({"u-window": "8192"});
            let saving =
                BuildSave { config: Some(&form), values: Some(&values), engine_id: Some(&json!(id)), ..BuildSave::default() };
            ServerCells::of(&app).save_build("box", "c00000001", &saving).unwrap();
            let report = LaunchLines::of(&app).report().unwrap();
            let checked = report["builds"].as_array().unwrap().iter().find(|row| row["cell"] == "c00000001").unwrap().clone();
            let kinds: Vec<&str> =
                checked["discrepancies"].as_array().unwrap().iter().filter_map(|said| said["kind"].as_str()).collect();
            app.admin.saving(|doc| {
                let before = json!({"id": "c00000002", "hostId": "box", "config": {"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf",
                                                                                   "CTX_SIZE": "8192", "EXTRA_ARGS": case.own}});
                Topology::of(doc).put_slot("c00000002", before);
            });
            app.admin.save().unwrap();
            let done = LaunchLines::move_saved(&app).unwrap().unwrap();
            let moved = slot(&app, "c00000002");
            let Some(tail) = case.tail else {
                assert_eq!((checked["verdict"].as_str(), kinds.as_slice()), (Some("differs"), &["own"][..]), "{name}: {checked}");
                assert_eq!(done["moved"], json!([]), "{name}: the move leaves it on its fields: {done}");
                assert!(moved[LaunchLines::REFUSED_KEY].is_array() && moved.get(BuildValues::KEY).is_none(), "{name}: {moved}");
                continue;
            };
            assert_eq!((checked["verdict"].as_str(), kinds.as_slice()), (Some("same"), &[][..]), "{name}: {checked}");
            assert_eq!((&done["moved"], &done["stayed"]), (&json!(["c00000002"]), &json!([])), "{name}: {done}");
            let asked_line = json!({"config": form, "values": values, "engineId": id, "runnerCommand": true});
            let (_, shown) = asked(&app, "/api/llama-command-preview", &asked_line);
            let tokens: Vec<String> = shown["tokens"].as_array().unwrap().iter().map(|word| Coerce::text(Some(word))).collect();
            let sources = shown["sources"].as_array().unwrap();
            let owners = shown["owners"].as_array().unwrap();
            let from = tokens.iter().position(|word| word == "8192").unwrap() + 1;
            let said: Vec<(String, Value, Value)> =
                (from..tokens.len()).map(|at| (tokens[at].clone(), sources[at].clone(), owners[at].clone())).collect();
            let wanted: Vec<(String, Value, Value)> =
                tail.iter().map(|(word, source, owner)| ((*word).to_string(), json!(source), json!(owner))).collect();
            assert_eq!(said, wanted, "{name}: each word after the window, its source and its field: {shown}");
        }
    }

    /// The reader's A on !1149, for llama.cpp: a window past the one the model was trained for adds YaRN words to the line of fields
    /// after the own words (`LlamaArgs::auto_yarn_args`), and the move says the window the model is told it has after the own words
    /// (`MovedFields::yarn`). Where the line of fields says no YaRN word after the own words but that one, both lines say the same words
    /// after them, and the build moves; where it says more, the line of values says those before the own words, by the commands of
    /// their aliases — another order after the operator's words, so the build stays on its fields. With no own words the rule is silent.
    #[test]
    fn the_words_a_long_window_adds_after_the_own_words_are_held_to_the_line_of_before() {
        use std::os::unix::fs::MetadataExt;
        let folder = TestFolder::new("launch-lines-yarn");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        let model = app.models_dir().join("m.gguf");
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(&model, b"GGUF").unwrap();
        let meta = std::fs::metadata(&model).unwrap();
        let header = Coerce::fields(&json!({"general.architecture": "qwen3", "qwen3.context_length": 4096}));
        app.header_memory.remember(&model.to_string_lossy(), meta.mtime(), meta.size() as i64, &header);
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192"}));
        put_before(&app, "c00000002", json!({"CTX_SIZE": "8192", "EXTRA_ARGS": "--seed 1"}));
        let rope = json!({"CTX_SIZE": "8192", "EXTRA_ARGS": "--seed 1", "ROPE_SCALING": "yarn", "ROPE_SCALE": "2", "YARN_ORIG_CTX": "4096"});
        put_before(&app, "c00000003", rope);
        app.admin.save().unwrap();
        let kept = slot(&app, "c00000002");
        let done = LaunchLines::move_saved(&app).unwrap().unwrap();
        assert_eq!(done["moved"], json!(["c00000001", "c00000003"]), "{done}");
        let stayed = slot(&app, "c00000002");
        assert_eq!(stayed["config"], kept["config"], "it keeps its fields as they were");
        let reasons = stayed[LaunchLines::REFUSED_KEY].to_string();
        assert!(reasons.contains("own words: --seed 1 --rope-scaling yarn"), "the words after the own words named: {stayed}");
        for cell in ["c00000001", "c00000003"] {
            let moved = slot(&app, cell);
            let extra = Coerce::text(moved["config"].get("EXTRA_ARGS"));
            assert!(
                extra.ends_with("--override-kv qwen3.context_length=int:8192"),
                "{cell}: the window told, after the own words: {moved}"
            );
        }
    }

    /// A scout of machine `box` that answers every start it is asked with `ok` and a port, and keeps, whole, the request of each start.
    struct StartingScout {
        asked: std::sync::Arc<std::sync::Mutex<Vec<Value>>>,
    }

    impl StartingScout {
        /// The scout, its address written on machine `box` beside what the machine keeps already.
        fn on_box(app: &App) -> Self {
            Self::before_first_reply(app, || {})
        }

        /// Run once after receiving the first start, before acknowledging it.
        fn before_first_reply(app: &App, change: impl FnOnce() + Send + 'static) -> Self {
            let mut change = Some(change);
            use std::io::{BufRead, Read, Write};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let kept = std::sync::Arc::clone(&asked);
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                    let (mut first, mut length) = (String::new(), 0_usize);
                    reader.read_line(&mut first).unwrap();
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        if line == "\r\n" || line.is_empty() {
                            break;
                        }
                        if let Some(said) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                            length = said.trim().parse().unwrap();
                        }
                    }
                    let mut body = vec![0_u8; length];
                    reader.read_exact(&mut body).unwrap();
                    if first.contains(" /api/llama-node/start ") {
                        kept.lock().unwrap().push(serde_json::from_slice(&body).unwrap_or(Value::Null));
                        if let Some(change) = change.take() {
                            change();
                        }
                    }
                    let text = if first.starts_with("GET /api/pairing ") {
                        json!({"hostId":"box"})
                    } else {
                        json!({"ok": true, "port": 23001})
                    }
                    .to_string();
                    let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
                    let mut stream = stream;
                    stream.write_all(answer.as_bytes()).unwrap();
                }
            });
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let host = topology.hosts().entry("box".to_string()).or_insert_with(|| json!({"name": "box"}));
                Coerce::put(host, "agentUrl", json!(address));
            });
            Self { asked }
        }

        /// The requests of a start it was asked, in their order.
        fn starts(&self) -> Vec<Value> {
            self.asked.lock().unwrap().clone()
        }
    }

    /// #712, the owner 19.12.2026: «пусть не запрещает а просто предупреждает». An engine with no rule of its own for its memory whose peak
    /// is above what the machine has free is started all the same, and the answer of the start carries the warning, with the figures.
    #[test]
    fn a_start_whose_peak_may_not_fit_goes_and_carries_the_warning() {
        use crate::domain::assembly::AssemblyFields;
        use crate::fleet::server_cells::PeakKeep;
        let folder = TestFolder::new("launch-lines-peak-warn");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        caravan(&app);
        PinsHeld::on(&app, "box");
        let scout = StartingScout::on_box(&app);
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let host = topology.hosts().get_mut("box").unwrap();
            Coerce::put(host, "cpu", json!({"ram": {"totalGb": 62.6, "usedGb": 10.0}}));
            Coerce::put(host, "gpus", json!([{"index": 0, "uuid": "A", "memoryFreeMiB": 20_000}]));
            topology.put_slot("c00000001", json!({"id": "c00000001", "hostId": "box", "config": {"RUNNER": "voice-clone"}}));
        });
        let fields = AssemblyFields::read(&app.runners).unwrap();
        let report = json!({"host": {"id": "box"}, "llamaNodes": [{"id": "c00000001", "pid": 4242, "running": true, "peak":
            {"ramMiB": 51_000, "ramAt": 900, "vramMiB": [{"card": 0, "mib": 10_000, "at": 900}]}}]});
        app.admin.saving(|doc| PeakKeep::follow(&mut Topology::of(doc), &fields, "box", &report));
        let started = CellOps::of(&app).action(&json!({"cellId": "c00000001", "action": "start", "force": true})).unwrap();
        assert_eq!(started["ok"], json!(true), "the start goes: {started}");
        assert_eq!(scout.starts().len(), 1, "and the scout is asked, with no word of the peak: the check is this controller's");
        assert!(scout.starts()[0].get("peak").is_none(), "{}", scout.starts()[0]);
        assert_eq!(
            (started["peak"]["warn"].clone(), started["peak"]["ram"]["fit"].clone(), started["peak"]["ram"]["mib"].clone()),
            (json!(true), json!("above"), json!(51_000)),
            "the answer carries the warning and the figures it is worded by: {started}"
        );
        assert_eq!(started["peak"]["cards"][0]["fit"], "fits");
        let stopped = CellOps::of(&app).action(&json!({"cellId": "c00000001", "action": "enable"}));
        assert!(stopped.is_ok_and(|said| said.get("peak").is_none()), "negative: only a start or a restart weighs a peak");
    }

    /// Repeated refusals must neither dispatch the old line nor change the decision.
    fn refused_twice(app: &App, cell: &str) {
        let scout = StartingScout::on_box(app);
        let kept = slot(app, cell);
        assert!(kept.get(LaunchLines::REFUSED_KEY).is_some());
        for _ in 0..2 {
            let error = CellOps::of(app).action(&json!({"cellId":cell,"action":"start","force":true})).unwrap_err();
            assert_eq!(error.answer()["key"], "buildStartNeedsValues");
            let after = slot(app, cell);
            for key in ["config", BuildValues::KEY, LaunchLines::REFUSED_KEY] {
                assert_eq!(after.get(key), kept.get(key));
            }
        }
        assert!(scout.starts().is_empty());
    }

    /// Two starts of cell `cell` from the board, and no save of its form between them: the decision its build keeps — its values, or
    /// the reasons it stays on its fields —, the line the board says and the line its scout is asked hold at each. The requests of the
    /// two starts, for a look at their words.
    fn started_twice_alike(app: &App, cell: &str) -> Vec<Value> {
        let scout = StartingScout::on_box(app);
        let decision = |app: &App| {
            let kept = slot(app, cell);
            (kept.get(BuildValues::KEY).cloned(), kept.get(LaunchLines::REFUSED_KEY).cloned())
        };
        let board = |app: &App| {
            let rows = crate::topology::server::TopologyServer::of(app).state()["llamaServers"].clone();
            rows.as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap()["savedCommand"].clone()
        };
        let (decided, said) = (decision(app), board(app));
        for start in 1..=2 {
            let started = CellOps::of(app).action(&json!({"cellId": cell, "action": "start", "force": true})).unwrap();
            assert_eq!(started["ok"], json!(true), "{cell}, start {start}: {started}");
            assert_eq!(decision(app), decided, "{cell}, start {start}: the start keeps the decision of the move");
            assert_eq!(board(app), said, "{cell}, start {start}: the board says the line it said");
        }
        let starts = scout.starts();
        assert_eq!(starts.len(), 2, "{cell}: two starts asked of its scout");
        for key in ["command", "args"] {
            assert_eq!(starts[1][key], starts[0][key], "{cell}: the second start runs the line of the first ({key})");
        }
        starts
    }

    /// The review's finding 1 on !1149: the record a start keeps of the build it started (`ScoutStart::start`, a save that sends no values)
    /// keeps the decision of the move. A package whose line of values says its flag before the operator's words and whose line of fields
    /// says it after them stays on its fields with why, in both orders of its groups, and refuses both starts before dispatch.
    #[test]
    fn a_package_left_on_fields_refuses_both_starts() {
        const EXTRA: &[&str] = &["{extra}"];
        const JSON_LOG: &[&str] = &["--log-format", "json"];
        for (values, fields) in [([JSON_LOG, EXTRA], [EXTRA, JSON_LOG]), ([EXTRA, JSON_LOG], [JSON_LOG, EXTRA])] {
            let folder = TestFolder::new("launch-lines-start-keeps");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            linked_with(&app, &values, &fields);
            app.admin.saving(|doc| {
                let config = json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192",
                                    "EXTRA_ARGS": "--log-format plain --label a --label a"});
                Topology::of(doc).put_slot("c00000001", json!({"id": "c00000001", "hostId": "box", "config": config}));
            });
            app.admin.save().unwrap();
            assert_eq!(LaunchLines::move_saved(&app).unwrap().unwrap()["moved"], json!([]), "{fields:?}: on its fields");
            refused_twice(&app, "c00000001");
        }
    }

    /// The review's finding 1 on !1149, for llama.cpp: a build whose window past the one its model was trained for adds YaRN words after the
    /// operator's stays on its fields with why at the move, and its starts keep it there: each runs the line of before, the YaRN words
    /// after the operator's and `--no-jinja` in their place. A build the move took onto its values stays on them, and starts by them.
    #[test]
    fn only_the_moved_llama_build_starts_when_yarn_changes_the_order() {
        let folder = TestFolder::new("launch-lines-start-keeps-yarn");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        every_alias(&app);
        PinsHeld::on(&app, "box");
        trained_for(&app, "m.gguf", 4096);
        put_before(&app, "c00000001", json!({"CTX_SIZE": "8192"}));
        put_before(&app, "c00000002", json!({"CTX_SIZE": "8192", "EXTRA_ARGS": "--seed 1"}));
        app.admin.save().unwrap();
        assert_eq!(LaunchLines::move_saved(&app).unwrap().unwrap()["moved"], json!(["c00000001"]));
        refused_twice(&app, "c00000002");
        let on_values = started_twice_alike(&app, "c00000001");
        assert!(on_values[0].get(BuildValues::KEY).is_some_and(Value::is_object), "its start carries its values: {on_values:?}");
    }

    /// The model `file` under the models' folder, its header remembered as saying the window `window` it was trained for, in qwen3's words.
    fn trained_for(app: &App, file: &str, window: i64) {
        use std::os::unix::fs::MetadataExt;
        let model = app.models_dir().join(file);
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(&model, b"GGUF").unwrap();
        let meta = std::fs::metadata(&model).unwrap();
        let header = Coerce::fields(&json!({"general.architecture": "qwen3", "qwen3.context_length": window}));
        app.header_memory.remember(&model.to_string_lossy(), meta.mtime(), meta.size() as i64, &header);
    }
}
