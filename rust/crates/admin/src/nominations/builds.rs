//! Take a small snapshot before locking the nominations file. Never copy commands into it.
use super::Book;
use crate::app::App;
use crate::benchmarks::Benchmarks;
use crate::domain::aliases::{AliasLine, AliasRecord, Aliases, BuildValues, CaravanValues, LaunchWords};
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::domain::on_demand::OnDemandGroup;
use crate::domain::runner::{CheckLog, LayerPasses, PassEngines, Runner, Thinking};
use crate::fleet::cell_talk::CellTalk;
use crate::fleet::engine_moves::BuildOn;
use crate::store::{base::Document, topology::Topology};
use net::digest::Sha256;
use serde_json::{Value, json};
use std::collections::HashSet;

pub(crate) struct Builds;

impl Builds {
    pub(crate) fn snapshot(app: &App) -> Value {
        app.admin.read(|doc| Self::from(app, doc))
    }

    fn from(app: &App, doc: &Document) -> Value {
        let mut builds = json!({});
        let groups = doc.get("topology").and_then(|t| t.get("onDemandGroups")).and_then(Value::as_object);
        let members: HashSet<_> =
            groups.into_iter().flatten().filter_map(|(_, g)| OnDemandGroup::named(g).ok()).flat_map(|(_, cells)| cells).collect();
        let pins = EnginePins::of(doc, &app.runners).ok();
        let aliases = Aliases::rows(doc, &app.runners).ok().map(|(rows, _)| rows);
        // absent-ok: unreadable aliases cannot establish a capability.
        let mut engines = PassEngines::from_aliases(aliases.as_deref().unwrap_or_default());
        for (id, slot) in Topology::slots_in(doc).into_iter().flatten() {
            let Ok((engine, version, row)) = EngineIds::slot_target(doc, &app.runners, slot) else { continue };
            let config = EngineIds::slot_config(doc, &app.runners, slot);
            let runner = app.runners.get(&engine);
            let file = runner.row().model_field.map_or_else(|| config.word(Field::MODEL_FILE), |key| config.word_named(key));
            if file.is_empty() {
                continue;
            }
            let auto = members.contains(id) && CellTalk::of(app).takes_text(doc, slot);
            let (line, readable) = Self::line(runner, row.as_ref(), aliases.as_deref(), slot, &config);
            // The line of an engine ID takes no field of its build: they lie in the build, silent.
            let own_line = row.as_ref().is_some_and(|r| r.launch.is_some());
            let fields = if own_line { BuildFields::new() } else { config.clone() };
            let number = row.as_ref().map(|r| r.number.as_str());
            engines.observe(number, &line);
            let folder = Benchmarks::model_label(&file);
            let built = Benchmarks::has_loop(&file);
            let passes = readable.then(|| runner.passes(&fields, &line)).flatten();
            let explicit = LayerPasses::explicit(&line);
            let passes = if built && passes == Some(0) && !explicit { None } else { passes };
            let choices = runner.pass_choices(&file, &line);
            let thinking = readable.then(|| Thinking::read(&fields, &line)).flatten();
            let current = version.resolved(pins.as_ref().and_then(|p| p.pin(&engine)));
            let mut build = json!({"cell":id,"file":file,"name":folder,"engine":engine,"engineId":number,
                "version":current,"thinking":thinking,"auto":auto,"passes":passes,"explicitPasses":explicit,
                "builtIn":built && passes.is_none(),"passChoices":choices,"buildGone":false});
            build["id"] = Self::key(&build);
            Self::journal(doc, slot, runner.check_log(&engine, &line).with_env(&config), &mut build);
            builds[id] = build;
        }
        for build in builds.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
            if build["passChoices"].as_array().is_some_and(Vec::is_empty)
                && let Some(choices) = build["engineId"].as_str().and_then(|id| engines.choices(id))
            {
                build["passChoices"] = json!(choices);
            }
        }
        builds
    }

    /// What a start of the build writes after its program, to be read for how the model runs, and whether that is known: `false` where the commands of its
    /// values are not. The values and the own words lie in the build, silent, where the line of its engine ID names no place for them.
    fn line(
        runner: &dyn Runner,
        row: Option<&EngineIdRow>,
        records: Option<&[AliasRecord]>,
        slot: &Value,
        config: &BuildFields,
    ) -> (String, bool) {
        let launch = row.and_then(|row| row.launch.as_ref());
        let start = launch.map_or_else(|| config.word(Field::COMMAND), |launch| launch.command.clone());
        let written = BuildOn::line_writes(row, runner);
        let commands = if written { Self::commands(runner, records, slot, config) } else { Some(String::new()) };
        let takes_own = launch.map_or_else(|| runner.takes_extra_args(), |launch| launch.uses_extra());
        let own = if takes_own { config.word(Field::EXTRA_ARGS) } else { String::new() };
        let readable = commands.is_some();
        // absent-ok: an unreadable line gets an unknown count and no additional evidence for variants.
        (format!("{start} {} {own}", commands.unwrap_or_default()), readable)
    }

    fn commands(runner: &dyn Runner, records: Option<&[AliasRecord]>, slot: &Value, config: &BuildFields) -> Option<String> {
        let Some(values) = BuildValues::stored(slot).ok()? else { return Some(String::new()) };
        let caravan = CaravanValues::of(config, runner.zero_window(config, None), false);
        let line = AliasLine::new(records?, slot["engineId"].as_str()?, &values, &caravan);
        Some(LaunchWords::of(line.commands().ok()?).shell_line())
    }

    /// Keep launch requirements with the internal snapshot, without copying commands or paths.
    fn journal(doc: &Document, slot: &Value, log: CheckLog, build: &mut Value) {
        match log {
            CheckLog::Ordinary => {}
            CheckLog::OwnFile => build["checkRefusal"] = json!("logFile"),
            CheckLog::Quiet => {
                let machine = slot["hostId"].as_str().and_then(|id| Topology::hosts_in(doc)?.get(id));
                if machine.is_some_and(crate::fleet::start::ScoutVersion::quiet_checks) {
                    build["quietCheck"] = json!(true);
                } else {
                    build["checkRefusal"] = json!("quietScout");
                }
            }
        }
    }

    /// Launch evidence belongs neither in the book nor in the response.
    pub(super) fn public(build: &Value) -> Value {
        let mut row = build.clone();
        if let Some(fields) = row.as_object_mut() {
            fields.shift_remove("explicitPasses");
            fields.shift_remove("quietCheck");
            fields.shift_remove("checkRefusal");
        }
        row
    }

    pub(super) fn key(p: &Value) -> Value {
        let mut facts = json!([p["file"], p["engine"], p["passes"], p["thinking"]]);
        if let Some(reasoning) = p["reasoning"].as_str()
            && let Some(items) = facts.as_array_mut()
        {
            items.push(json!(reasoning));
        }
        json!(Sha256::of(facts.to_string().as_bytes()))
    }
}

impl Book {
    pub(super) fn same_build(person: &Value, build: &Value) -> bool {
        ["file", "engine", "thinking"].iter().all(|k| person[*k] == build[*k])
    }

    /// Whether a loop inside the model's file makes them one model: a person named its count, and the line of the build names none.
    pub(super) fn same_loop(person: &Value, build: &Value) -> bool {
        (build["passes"].is_null() || build["passes"] == 0)
            && build["explicitPasses"] != true
            && person["reasoning"].is_null()
            && person["builtIn"] == true
            && person["passes"].as_u64().is_some_and(|n| n > 0)
            && Self::same_build(person, build)
    }

    fn named_builtin(book: &Value, b: &Value) -> bool {
        Self::rows(&book["participants"]).any(|p| Self::same_loop(p, b))
    }

    pub(super) fn people(book: &Value, builds: &Value) -> Value {
        let mut people = book["participants"].clone();
        if let Some(rows) = people.as_object_mut() {
            for p in rows.values_mut() {
                // One file may be in several builds: the one that runs as the participant did goes first, and then the one in its former cell.
                let build = Self::rows(builds)
                    .filter(|b| Self::same_build(p, b))
                    .min_by_key(|b| (b["passes"] != p["passes"] && !Self::same_loop(p, b), b["cell"] != p["cell"]));
                p["buildGone"] = json!(build.is_none());
                p["version"] = build.map_or(Value::Null, |b| b["version"].clone());
                if let Some(b) = build {
                    p["cell"] = b["cell"].clone();
                    p["passChoices"] = b["passChoices"].clone();
                }
            }
        }
        for b in Self::rows(builds).filter(|b| b["auto"] == true) {
            if let Some(id) = b["id"].as_str()
                && people[id].is_null()
                // A saved built-in count identifies the build itself, even if hidden.
                && !Self::named_builtin(book,b)
            {
                people[id] = Builds::public(b);
            }
        }
        people
    }
}
