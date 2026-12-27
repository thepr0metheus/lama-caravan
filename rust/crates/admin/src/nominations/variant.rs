//! A participant of a nomination with its own number of passes through the model's layers (#778): the saved build started with that
//! number for the time of a check, and no build made for it.
//!
//! What a check does, for every participant whose build is known, with a loop or without:
//!
//! 1. `start(cell, passes)`, or `start_saved(cell)` for a participant whose number nobody knows (`passes` is null), or whose number is that of the loop
//!    inside the file (`Plan::as_saved`): the check asks for the build. It answers at once and waits for no load. The number the build is saved with starts
//!    it as it is saved, and so does any number of a build whose file loops by itself and whose engine reads no count (`builtIn` with no `passChoices`):
//!    there is one participant of it.
//! 2. `ready(cell)` before a question, once a second while the model answers it, and once more 3 s after the end of the answer, before it is kept. The
//!    group looks once a second, and of a short request it knows only that it was answered: it says so for 5 s from then on. A look more than 3 s ago is no
//!    word on who waits, and it says `false` then: the groups stand still while a machine takes the start of a model for one of them. Of a model that
//!    fell it says `true` for up to 3 s more, until its machine reports. It reads this controller's memory alone, and may be called as often as wanted.
//!    It is the only word on a run with another number: the group says of one that it is held, never that it is open.
//!    `Ok(true)`: the model stands on the card with the number asked, and nobody else waits for it: ask, or keep the answer.
//!    `Ok(false)`: it loads, or it gave way to a request of somebody who works with the models, or one of those was answered in the last 5 s, or nobody can
//!    say who waits, for its machine or the proxy is silent, or with how many passes it runs, for its machine may have rebooted, and it is started anew:
//!    drop the question and its answer, and ask it again once this says `true`. A live request is worth more than a check: to any model of the group, on
//!    the other card of one with two as well, or to this very build, by the entry or by the conversation of the machine's page. The check has the card
//!    again once nobody was answered there for as long as the group's slice.
//!    `Err(word)`: the check of this build is over, and `end` need not be called for it, though it may.
//! 3. `end(cell)`: the check is over, however it ended. A model that ran with another number stops, and its next start goes by its saved settings.
//!    One started as it is saved goes on running: whoever puts the card back as it was finds it there. A second `end` does nothing.
//!
//! Who puts the card back calls `restore` for the model that was there before `end` for the last one checked: nobody else is started in between.
//! Where both are one build, `end` comes first and `restore` right after it: until `end` it is `busy`.
//!
//! The questions go straight to the model at its machine (`CellTalk`), not by the entry: while the model runs with a number of passes that is not
//! its build's, the entry holds the requests to it.
//!
//! The words of `start`: `gone`, no such build; `group`, it is in no on-demand group that is switched on, so nobody could say who gives the card to
//! whom; `passes`, its engine starts with no such number; `file`, the header of its model is not read, and the number goes by a name it says; `line`,
//! its line does not start with the number; `busy`, it is checked with another number now.
//! The words of `ready`: `load`, it did not start with this number, or fell; `hand`, a person stopped or started it; `changed`, its settings were saved
//! anew; `moved`, its engine was put on another version; `off`, its group was switched off; `left`, it was taken out of the group; `gone`, it was
//! deleted; `over`, nobody asked for it, or `end` was called.

use super::Builds;
use crate::app::App;
use crate::domain::runner::{CheckRun, LayerPasses, OtherPasses};
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::Wishes;
use crate::models::model_list::ModelList;
use rules::Coerce;
use serde_json::Value;

/// The temporary launches of the nominations' checks.
pub(crate) struct Variant<'app> {
    app: &'app App,
}

impl<'app> Variant<'app> {
    /// Those of `app`.
    pub(crate) fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Build `cell` is asked for with `passes` passes, and 0 is one pass with no loop, until `end`. Its saved settings stay.
    pub(crate) fn start(&self, cell: &str, passes: u64) -> Result<(), &'static str> {
        let builds = Builds::snapshot(self.app);
        let other = self.prepared(builds.get(cell).ok_or(Wishes::GONE)?, passes)?;
        Wishes::ask(self.app, cell, other)
    }

    /// Validate the same launch for an offer and for dispatch, without placing a wish.
    pub(super) fn prepared(&self, build: &Value, passes: u64) -> Result<Option<OtherPasses>, &'static str> {
        let passes = LayerPasses::normalized(u32::try_from(passes).map_err(|_| "passes")?);
        let other = Self::output(build, self.other(build, passes)?)?;
        self.validate(build, other)
    }

    fn validate(&self, build: &Value, other: Option<OtherPasses>) -> Result<Option<OtherPasses>, &'static str> {
        if let Some(other) = &other {
            let cell = build["cell"].as_str().ok_or(Wishes::GONE)?;
            CellOps::of(self.app).takes_passes(cell, other).map_err(|_| "line")?;
        }
        Ok(other)
    }

    /// Build `cell` is asked for as it is saved, whatever number of passes that is, until `end`.
    pub(crate) fn start_saved(&self, cell: &str) -> Result<(), &'static str> {
        let builds = Builds::snapshot(self.app);
        let build = builds.get(cell).ok_or(Wishes::GONE)?;
        let other = self.validate(build, Self::output(build, None)?)?;
        Wishes::ask(self.app, cell, other)
    }

    fn output(build: &Value, other: Option<OtherPasses>) -> Result<Option<OtherPasses>, &'static str> {
        match build["checkRefusal"].as_str() {
            Some("logFile") => return Err("logFile"),
            Some(_) => return Err("quietScout"),
            None => {}
        }
        if build["quietCheck"] != true {
            return Ok(other);
        }
        let run = CheckRun::Quiet(other.as_ref().and_then(|o| o.run.count()));
        Ok(Some(OtherPasses { run, words: other.and_then(|o| o.words) }))
    }

    /// A restoration always uses the normal log, even for a build previously checked in quiet mode.
    pub(super) fn restore(&self, cell: &str) -> Result<(), &'static str> {
        Wishes::ask(self.app, cell, None)
    }

    /// Whether build `cell` may be asked a question of its check now.
    pub(crate) fn ready(&self, cell: &str) -> Result<bool, &'static str> {
        self.app.on_demand.wishes.ready(cell, self.app.now())
    }

    /// The check of build `cell` is over.
    pub(crate) fn end(&self, cell: &str) {
        self.app.on_demand.wishes.end(cell);
    }

    /// How a start of `build` (`Builds::snapshot`) says `passes` passes beside its saved line; none where that line, or the model's file by itself, does.
    fn other(&self, build: &Value, passes: u32) -> Result<Option<OtherPasses>, &'static str> {
        let choices: Vec<u64> = build["passChoices"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect();
        let saved = build["passes"].as_u64();
        // With no choice and a number nobody can read, nothing says of the build that it loops by its line.
        let one = choices.is_empty() && (build["builtIn"] == true || (saved.is_none() && passes == 0));
        if one || saved == Some(u64::from(passes)) {
            return Ok(None);
        }
        if passes != 0 && !choices.contains(&u64::from(passes)) {
            return Err("passes");
        }
        Ok(Some(OtherPasses { run: CheckRun::Passes(passes), words: self.words(build, passes)? }))
    }

    /// The own words that say `passes` on the line of `build` where it holds no count; none where it holds one, or the engine has a switch for it.
    fn words(&self, build: &Value, passes: u32) -> Result<Option<String>, &'static str> {
        let runner = self.app.runners.get(&Coerce::text(build.get("engine")));
        if build["explicitPasses"] == true || runner.passes_role().is_some() {
            return Ok(None);
        }
        let file = Coerce::text(build.get("file"));
        // A model whose own file loops says the count under its architecture's name (`Runner::pass_words`); an engine reads its flag of any other.
        if runner.pass_choices(&file, "").is_empty() {
            return Ok(Some(LayerPasses::flag_words(passes)));
        }
        runner.pass_words(&file, &self.architecture(&file), passes).map(Some).ok_or("file")
    }

    /// The architecture the header of model `file` names; empty where the library has not read it.
    fn architecture(&self, file: &str) -> String {
        let rows = ModelList::of(self.app).rows();
        let row = rows.iter().find(|row| row["path"] == *file);
        Coerce::text(row.and_then(|row| row.get("ggufMeta")?.get("architecture")))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aliases::Aliases;
    use crate::domain::engine_ids::EngineIds;
    use crate::fleet::on_demand::OnDemandGroups;
    use crate::fleet::reports::FleetReads;
    use crate::fleet::server_cells::ServerCells;
    use crate::store::topology::Topology;
    use crate::tests::{HandClock, OwnerAliases, PinsHeld, TestApp, TestFolder, gguf_of};
    use serde_json::json;
    use std::sync::Arc;

    const LOOPING: &str = "Sky-VarLoop/default/blue.gguf";
    const PLAIN: &str = "Sky/default/blue.gguf";

    /// A machine of one card with every engine installed, and the builds of the test in a group switched on.
    struct Fleet {
        _folder: TestFolder,
        app: Arc<App>,
    }

    impl Fleet {
        fn new(name: &str) -> Self {
            let folder = TestFolder::new(name);
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
            PinsHeld::on(&app, "hotel");
            app.admin.saving(|doc| {
                let hotel = &mut doc["topology"]["hosts"]["hotel"];
                hotel["gpus"] = json!([{"index": 0, "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607}]);
                hotel["modelCache"] = json!({"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}});
            });
            Self { _folder: folder, app }
        }

        fn build(&self, cell: &str, config: &Value, engine: Option<&Value>) {
            ServerCells::of(&self.app).fixture_on_engine("hotel", cell, Some(config), None, None, engine).unwrap();
        }

        fn group(&self, cells: &[&str]) {
            let groups = OnDemandGroups::of(&self.app);
            let made = groups.create(&json!({"hostId": "hotel", "cards": [0], "cellIds": cells})).unwrap();
            groups.switch(&json!({"groupId": made["group"]["id"], "on": true})).unwrap();
        }
    }

    /// How a start says the number follows what is known of the build: the count its line holds is said in its place, a file that loops says it under its
    /// architecture's name, an engine with a switch takes the switch, and a build that says the number already is started as it is saved.
    #[test]
    fn the_number_is_said_the_way_the_build_s_engine_reads_it() {
        let fleet = Fleet::new("variant-words");
        let path = fleet.app.models_dir().join(LOOPING);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, gguf_of(&[("general.architecture", json!("sky")), ("sky.context_length", json!(4_096))])).unwrap();
        let build = |file: &str, engine: &str, passes: Value, explicit: bool, choices: &[u64]| json!({"file": file, "engine": engine, "passes": passes, "explicitPasses": explicit, "builtIn": false, "passChoices": choices});
        let mut own = build("Sky-loop3/default/blue.gguf", "llama-server", Value::Null, false, &[]);
        own["builtIn"] = json!(true);
        let held = build(PLAIN, "llama-server", json!(2), true, &[2, 3, 4]);
        let flagged = build(PLAIN, "llama-server", json!(0), false, &[2, 3, 4]);
        let looping = build(LOOPING, "llama-server", Value::Null, false, &[2, 3, 4, 5, 6]);
        let unread = build("Sky-VarLoop/default/red.gguf", "llama-server", Value::Null, false, &[2, 3, 4, 5, 6]);
        let switched = build("deep/a.gguf", "strata", json!(0), false, &[2]);
        let bare = build(PLAIN, "llama-server", json!(0), false, &[]);
        let dark = build(PLAIN, "llama-server", Value::Null, false, &[]);
        let said = |words: Option<&str>| Some(words.map(str::to_string));
        for (build, passes, expected) in [
            (&held, 2, Ok(None)),
            (&held, 3, Ok(said(None))),
            (&held, 0, Ok(said(None))),
            (&held, 5, Err("passes")),
            (&flagged, 3, Ok(said(Some("--loop-passes 3")))),
            (&looping, 3, Ok(said(Some("--override-kv sky.loop.count=int:3")))),
            (&looping, 0, Ok(said(Some("--override-kv sky.loop.count=int:1")))),
            (&unread, 3, Err("file")),
            (&switched, 2, Ok(said(None))),
            (&switched, 3, Err("passes")),
            (&bare, 0, Ok(None)),
            (&bare, 3, Err("passes")),
            // Point 5 of the work: a loop of the file's own is one participant, whatever number is asked.
            (&own, 0, Ok(None)),
            (&own, 3, Ok(None)),
            (&dark, 0, Ok(None)),
            (&dark, 2, Err("passes")),
        ] {
            let other = Variant::of(&fleet.app).other(build, passes);
            let asked = other.as_ref().ok().and_then(Option::as_ref).and_then(|other| other.run.count());
            assert!(asked.is_none_or(|asked| asked == passes), "{build}");
            assert_eq!(other.map(|other| other.map(|other| other.words)), expected, "{passes} of {build}");
        }
    }

    /// The whole way of a start: by the builds as the page reads them, held to the line the machine would be asked with, and the word of each refusal.
    #[test]
    fn a_start_is_refused_in_a_word_or_the_check_waits_for_its_model() {
        let fleet = Fleet::new("variant-starts");
        let app = &fleet.app;
        let on = |command: &str| {
            let said = json!({"engine": "example", "version": {"kind": "exact", "value": "v1"}, "launch": {"command": command, "health": "/health"}});
            app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].clone())
        };
        let pinned = json!({"MODEL_FILE": PLAIN, "EXTRA_ARGS": "--loop-passes 2", "ENV": "CUDA_VISIBLE_DEVICES=0"});
        fleet.build("c0a1b2c31", &json!({"MODEL_FILE": PLAIN, "MODEL_NAME": "one", "EXTRA_ARGS": "--loop-passes 2"}), None);
        fleet.build("c0a1b2c32", &json!({"MODEL_FILE": PLAIN, "MODEL_NAME": "two"}), None);
        fleet.build("c0a1b2c33", &json!({"MODEL_FILE": LOOPING, "MODEL_NAME": "three"}), None);
        // An alias says that this engine ID reads the flag, and its line has no place for it: neither for the own words of the build.
        let closed = on("serve --port {port} --model {model} --alias four");
        let named = json!({"name": "Passes", "group": "tabChat", "comment": "A made-up one", "template": {"type": "boolean"},
            "commands": {closed.as_str().unwrap(): {"on": ["--loop-passes", "4"], "off": []}}});
        app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &named).unwrap());
        fleet.build("c0a1b2c34", &pinned, Some(&closed));
        fleet.build("c0a1b2c35", &json!({"MODEL_FILE": PLAIN, "MODEL_NAME": "five", "EXTRA_ARGS": "--loop-passes 2"}), None);
        fleet.group(&["c0a1b2c31", "c0a1b2c32", "c0a1b2c33", "c0a1b2c34"]);
        let check = Variant::of(app);
        assert_eq!(check.start("c0a1b2c30", 0), Err("gone"));
        assert_eq!(check.start_saved("c0a1b2c30"), Err("gone"));
        // Its engine reads the flag, as the line of the first says, and that many passes of any model.
        assert_eq!(check.start("c0a1b2c32", 5), Err("passes"));
        assert_eq!(check.start("c0a1b2c32", u64::MAX), Err("passes"));
        assert_eq!(check.start("c0a1b2c33", 3), Err("file"));
        assert_eq!(check.start("c0a1b2c34", 3), Err("line"));
        assert_eq!(check.start("c0a1b2c35", 3), Err("group"));
        assert_eq!(check.ready("c0a1b2c31"), Err("over"), "nobody asked for it");
        assert_eq!(check.start("c0a1b2c31", 3), Ok(()));
        assert_eq!(check.ready("c0a1b2c31"), Ok(false));
        assert_eq!(check.start("c0a1b2c31", 4), Err("busy"));
        assert_eq!(check.start("c0a1b2c31", 3), Ok(()));
        assert_eq!(check.start("c0a1b2c32", 1), Ok(()), "one pass, said as 1 or as 0");
        assert_eq!(check.start("c0a1b2c32", 0), Ok(()));
        assert_eq!(check.start_saved("c0a1b2c32"), Ok(()), "the number it is saved with and its saved line are one start");
        check.end("c0a1b2c31");
        check.end("c0a1b2c31");
        assert_eq!(check.ready("c0a1b2c31"), Err("over"));
        assert_eq!(check.start("c0a1b2c31", 4), Ok(()));
    }

    /// Trap 8 of #778: a person's press on the build ends its check, whatever comes of the order. An order of the caravan's own does not, and a press that
    /// is refused before anything is asked of the machine neither.
    #[test]
    fn a_person_s_press_on_the_build_ends_its_check() {
        let fleet = Fleet::new("variant-hand");
        let (one, two) = ("c0a1b2c31", "c0a1b2c32");
        fleet.build(one, &json!({"MODEL_FILE": PLAIN, "MODEL_NAME": "one", "EXTRA_ARGS": "--loop-passes 2"}), None);
        fleet.build(two, &json!({"MODEL_FILE": PLAIN, "MODEL_NAME": "two"}), None);
        fleet.group(&[one, two]);
        let (check, ops) = (Variant::of(&fleet.app), CellOps::of(&fleet.app));
        let said = |cell: &str, action: &str| json!({"hostId": "hotel", "cellId": cell, "action": action});
        for action in ["stop", "start", "restart"] {
            assert_eq!(check.start(one, 3), Ok(()));
            check.start_saved(two).unwrap();
            // The machine of this stand answers nobody.
            ops.act(&said(one, action), false).unwrap_err();
            assert_eq!(check.ready(one), Ok(false), "{action} of the caravan's own");
            ops.action(&said(one, action)).unwrap_err();
            assert_eq!((check.ready(one), check.ready(two)), (Err("hand"), Ok(false)), "{action}");
        }
        assert_eq!(check.start(one, 3), Ok(()));
        fleet.app.admin.saving(|doc| {
            Topology::of(doc).find_slot(one).unwrap()["valuesRefused"] = json!(["no alias for CTX_SIZE"]);
        });
        for action in ["start", "restart"] {
            assert_eq!(ops.action(&said(one, action)).unwrap_err().answer()["key"], "buildStartNeedsValues");
            assert_eq!(check.ready(one), Ok(false), "{action}: nothing was asked of the machine");
        }
    }

    /// The load of a model takes a part of its check, where a start of the build was measured (#784): once, and not for a model at work already.
    #[test]
    fn a_check_counts_a_measured_start_once() {
        use crate::nominations::{Book, checks::Checks};
        let fleet = Fleet::new("variant-measured");
        let app = &fleet.app;
        let (one, two) = ("c0a1b2c31", "c0a1b2c32");
        fleet.build(one, &json!({"MODEL_FILE": PLAIN, "MODEL_NAME": "one"}), None);
        fleet.build(two, &json!({"MODEL_FILE": LOOPING, "MODEL_NAME": "two"}), None);
        fleet.group(&[one, two]);
        let ready = json!({"at": 900, "healthSeconds": 42.6, "vramMiB": [{"card": 0, "mib": 9_000}], "ramMiB": 2_048});
        let node = json!({"id": one, "running": true, "phase": "running", "pid": 8, "uptimeSec": 30, "ready": ready});
        let report =
            json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": [{"index": 0, "name": "RTX"}], "llamaNodes": [node]});
        FleetReads::of(app).record(&report, false).unwrap();
        let builds = Builds::snapshot(app);
        let ids = [one, two].map(|cell| builds[cell]["id"].as_str().unwrap().to_string());
        let queue = json!([[ids[0], "a", one], [ids[0], "b", one], [ids[1], "a", two]]);
        let of = |queue: &Value, state: &str, done: u64| {
            let mut book = Book::initial();
            for id in ["a", "b"] {
                book["tasks"][id] = json!({"id": id, "nomination": "count", "text": "Solve", "answer": "1"});
            }
            book["check"] = json!({"state": state, "queue": queue, "total": 3, "done": done, "skipped": 0});
            Checks::page(app, &book, &book, &builds)
        };
        let page = |state: &str, done: u64| of(&queue, state, done);
        let told = page("running", 0);
        assert_eq!(ids.each_ref().map(|id| &told["offers"][id]["startSeconds"]), [&json!(42.6), &Value::Null]);
        assert_eq!(told["left"], json!({"people": 2, "seconds": 178}), "42.6 s, and three tasks of 45 s");
        assert_eq!(page("running", 1)["left"], json!({"people": 2, "seconds": 90}), "its model is at work");
        assert_eq!(
            page("scheduled", 1)["left"],
            json!({"people": 2, "seconds": 133}),
            "it broke off in the morning and starts anew"
        );
        let turned = json!([[ids[1], "a", two], [ids[0], "a", one], [ids[0], "b", one]]);
        assert_eq!(
            of(&turned, "running", 1)["left"],
            json!({"people": 1, "seconds": 133}),
            "the next model is still to be started"
        );
        app.admin.saving(|doc| Topology::of(doc).find_slot(one).unwrap()["lastRun"]["of"] = json!("the settings before"));
        let told = page("running", 0);
        assert_eq!((&told["offers"][&ids[0]]["startSeconds"], &told["left"]["seconds"]), (&Value::Null, &json!(135)));
        assert_eq!(page("scheduled", 0)["due"]["people"], 2);
        let groups = OnDemandGroups::of(app);
        groups.switch(&json!({"groupId": groups.list("").unwrap()["groups"][0]["id"], "on": false})).unwrap();
        let (told, nobody) = (page("scheduled", 0), json!({"people": 0, "seconds": 0}));
        assert_eq!((&told["left"], &told["due"]), (&nobody, &nobody), "their group was switched off since");
    }

    #[test]
    fn quiet_checks_need_a_capable_machine_and_never_use_an_engine_file() {
        use crate::nominations::checks::Checks;
        let fleet = Fleet::new("quiet-offers");
        let app = &fleet.app;
        let (verbose, own) = ("c0a1b2c31", "c0a1b2c32");
        fleet.build(verbose, &json!({"MODEL_FILE": PLAIN, "EXTRA_ARGS": "--verbose --loop-passes 2"}), None);
        fleet.build(own, &json!({"MODEL_FILE": LOOPING, "MODEL_NAME": "other", "EXTRA_ARGS": "--log-file own.log"}), None);
        fleet.group(&[verbose, own]);
        let check = Variant::of(app);
        let offer = |cell: &str| {
            let builds = Builds::snapshot(app);
            let id = builds[cell]["id"].as_str().unwrap();
            Checks::page(app, &json!({}), &json!({}), &builds)["offers"][id].clone()
        };
        for version in ["", "2.87.0"] {
            app.admin.saving(|doc| doc["topology"]["hosts"]["hotel"]["scoutVersion"] = json!(version));
            assert_eq!(offer(verbose)["reason"], "quietScout");
            assert_eq!(check.start(verbose, 2), Err("quietScout"));
            assert_eq!(check.start(verbose, 3), Err("quietScout"));
            assert_eq!(check.ready(verbose), Err("over"));
        }
        app.admin.saving(|doc| doc["topology"]["hosts"]["hotel"]["scoutVersion"] = json!("2.88.0"));
        assert_eq!(offer(own)["reason"], "logFile");
        assert_eq!(check.start_saved(own), Err("logFile"));
        assert_eq!(offer(verbose)["cell"], verbose);
        check.start(verbose, 2).unwrap();
        assert!(!app.on_demand.wishes.as_saved().contains(verbose));
        check.end(verbose);
        check.start_saved(verbose).unwrap();
        assert!(!app.on_demand.wishes.as_saved().contains(verbose));
        check.end(verbose);
    }
}
