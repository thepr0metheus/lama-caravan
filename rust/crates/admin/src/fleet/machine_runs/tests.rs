#![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::fleet::reports::FleetReads;
use crate::hand_over::HandOver;
use crate::leaving::Leaving;
use crate::paths::CONTROLLER_HOST_ID;
use crate::store::topology::Topology;
use crate::tests::{HandClock, StuckDisk, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use os::clock::Clock;
use std::sync::Arc;

const SIERRA: &str = "Sierra-9B-GGUF/kestrel/Q4_K_M/Sierra-9B-Q4_K_M.gguf";
const TANGO: &str = "Tango-4B-GGUF/kestrel/Q8_0/Tango-4B-Q8_0.gguf";

/// A process a report names: its cell, its pid, for how many seconds it runs, the card its machine finds it on.
type Named<'n> = (&'n str, i64, i64, Option<u32>);

/// A report of machine `box`, which has two cards.
fn report(processes: &[Named<'_>]) -> Value {
    let node = |(cell, pid, uptime, _): &Named<'_>| json!({"id": cell, "running": true, "phase": "running", "pid": pid, "uptimeSec": uptime});
    let holds =
        |(_, pid, _, card): &Named<'_>| card.map(|card| json!({"pid": pid, "gpuUuid": format!("GPU-{card}"), "usedMiB": 900}));
    let card = |index: u32| json!({"index": index, "name": "RTX", "uuid": format!("GPU-{index}"), "memoryTotalMiB": 24_576});
    json!({
        "host": {"id": "box", "name": "Box", "ip": "10.0.0.2"},
        "gpus": [card(0), card(1)],
        "computeApps": processes.iter().filter_map(holds).collect::<Vec<_>>(),
        "llamaNodes": processes.iter().map(node).collect::<Vec<_>>(),
    })
}

/// The same where nothing runs, and `cell` fell: its scout's `count` of its deaths, none before its watchdog's next pass.
fn fell(cell: &str, count: Option<i64>) -> Value {
    let (crash, mut said) = (count.map(|count| json!({"count": count, "at": "t"})), report(&[]));
    said["llamaNodes"] = json!([{"id": cell, "running": false, "phase": "error", "lastError": "exit 1", "crash": crash}]);
    said
}

/// A controller in the test's hands.
struct Rig {
    folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
}

impl Rig {
    /// Two assemblies of `box`, `c1` of Sierra and `c2` of Tango, both on card 0 by their settings.
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(100_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        for (cell, model) in [("c1", SIERRA), ("c2", TANGO)] {
            Self::keep(&app, cell, model);
        }
        Self { folder, clock, app }.reads()
    }

    /// The thread that has the journal's file makes a pass, as it does every second.
    fn reads(self) -> Self {
        MachineRuns::of(&self.app, self.app.now_whole()).work();
        self
    }

    fn keep(app: &App, cell: &str, model: &str) {
        let slot =
            json!({"id": cell, "hostId": "box", "config": {"RUNNER": "llama-server", "MODEL_FILE": model, "DEVICE": "CUDA0"}});
        app.admin.saving(|doc| Topology::of(doc).put_slot(cell, slot));
    }

    /// `seconds` later the machine reports.
    fn hears(&self, seconds: u64, processes: &[Named<'_>]) {
        self.clock.pass(seconds);
        FleetReads::of(&self.app).record(&report(processes), false).unwrap();
    }

    /// `seconds` later a release takes this controller's place, and is handed how long that took. The journal of the next one is not read yet.
    fn starts_anew(self, seconds: u64) -> Self {
        self.clock.pass(seconds);
        let way_out = Leaving::of(&self.app);
        way_out.save();
        let said = HandOver::of_parts(None, None, Vec::new(), way_out.took()).said();
        self.replaced(&[(HandOver::VARIABLE, &said)])
    }

    /// The next controller over the same folder, started with `vars` in its environment.
    fn replaced(self, vars: &[(&str, &str)]) -> Self {
        let app = TestApp::with_clock(&self.folder.path, vars, self.clock.clone());
        Self { app, ..self }
    }

    /// `seconds` later a release takes the place of one from before the journal. That one knows of no such file: it saves the document alone, and says
    /// nothing of how long its way out took.
    fn comes_back(self, seconds: u64) -> Self {
        self.app.save_admin();
        self.clock.pass(seconds);
        self.replaced(&[]).reads()
    }

    /// The same, and it has read its journal.
    fn restarts(self, seconds: u64) -> Self {
        self.starts_anew(seconds).reads()
    }

    fn day(&self) -> Value {
        MachineRuns::of(&self.app, self.app.now_whole()).day("box").unwrap()
    }

    /// What the last stop of `c1` is by its row, and the times nobody can speak of by the strip.
    fn stop_and_gaps(&self) -> (Value, Value) {
        (self.row("c1")["lastStop"].clone(), self.day()["gaps"].clone())
    }

    /// The row of `cell` on the board.
    fn row(&self, cell: &str) -> Value {
        let rows = TopologyServer::of(&self.app).state()["llamaServers"].clone();
        rows.as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap().clone()
    }

    /// The runs of the day: (cell, from, to), a moment said from the rig's start.
    fn runs(&self) -> Vec<(String, Option<i64>, Option<i64>)> {
        let day = self.day();
        let moment = |run: &Value, key: &str| run[key].as_i64().map(|at| at - 100_000);
        let runs = day["runs"].as_array().unwrap().iter();
        runs.map(|run| (run["cellId"].as_str().unwrap().to_string(), moment(run, "from"), moment(run, "to"))).collect()
    }
}

fn ran(cell: &str, from: i64, to: Option<i64>) -> (String, Option<i64>, Option<i64>) {
    (cell.to_string(), Some(from), to)
}

#[test]
fn one_model_after_another_on_a_card_are_two_runs() {
    let rig = Rig::new("machine-runs-change");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[("c2", 42, 10, None)]);
    assert_eq!(
        rig.runs(),
        [ran("c1", -600, Some(50)), ran("c2", 50, None)],
        "the first ended before the second began on its card"
    );
    let day = rig.day();
    let first = json!({"cellId": "c1", "name": "Sierra-9B-GGUF", "kept": true, "cards": [0], "from": 99_400, "to": 100_050, "former": false});
    assert_eq!(day["runs"][0], first);
    assert_eq!(day["runs"][1]["cards"], json!([0]), "not found on a card yet: where its settings put it");
    assert_eq!((&day["since"], &day["heard"], &day["speaks"]), (&json!(100_000), &json!(100_060), &json!(180)));
    assert_eq!((&day["gaps"], &day["failed"]), (&json!([]), &json!(false)));
    rig.hears(5, &[("c2", 42, 15, Some(1))]);
    assert_eq!(rig.day()["runs"][1]["cards"], json!([1]), "found on another card than its settings say");
}

#[test]
fn a_release_leaves_a_run_whole() {
    let rig = Rig::new("machine-runs-release");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[("c1", 41, 660, Some(0))]);
    let rig = rig.restarts(20);
    assert_eq!(rig.runs(), [ran("c1", -600, None)], "before the machine's first report to the new controller");
    assert_eq!(rig.day()["heard"], json!(100_060), "and the page counts its silence from its last report to the one before");
    rig.hears(30, &[("c1", 41, 710, Some(0))]);
    assert_eq!(
        (rig.runs(), rig.day()["gaps"].clone()),
        (vec![ran("c1", -600, None)], json!([])),
        "one run, no time without data"
    );
    rig.hears(60, &[]);
    assert_eq!(rig.runs(), [ran("c1", -600, Some(170))]);
}

#[test]
fn a_run_that_ended_between_two_controllers_is_not_lost() {
    let rig = Rig::new("machine-runs-between");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    let rig = rig.restarts(20);
    rig.hears(30, &[("c2", 42, 10, Some(0))]);
    assert_eq!(
        rig.runs(),
        [ran("c1", -600, Some(40)), ran("c2", 40, None)],
        "the journal named it, and the next report does not"
    );
}

#[test]
fn the_first_controller_with_a_journal_knows_when_what_runs_began() {
    let rig = Rig::new("machine-runs-first-day");
    rig.hears(0, &[("c1", 41, 7_200, Some(0))]);
    let rig = rig.starts_anew(5);
    std::fs::remove_file(&rig.app.paths.run_journal_file).unwrap();
    let rig = rig.reads();
    rig.hears(5, &[("c1", 41, 7_210, Some(0))]);
    let day = rig.day();
    assert_eq!(rig.runs(), [ran("c1", -7_200, None)], "whole, though it began before the record");
    assert_eq!((&day["since"], &day["gaps"]), (&json!(100_005), &json!([])), "and before the record nobody can say who else ran");
}

#[test]
fn a_run_keeps_the_name_of_an_assembly_that_is_gone() {
    let rig = Rig::new("machine-runs-gone");
    rig.hears(0, &[("c1", 41, 600, Some(0)), ("c2", 42, 600, Some(1))]);
    rig.app.admin.saving(|doc| drop(Topology::of(doc).slots().shift_remove("c1")));
    Rig::keep(&rig.app, "c2", SIERRA);
    rig.hears(5, &[]);
    let day = rig.day();
    let said: Vec<_> = day["runs"].as_array().unwrap().iter().map(|run| (run["name"].clone(), run["former"].clone())).collect();
    assert_eq!(
        said,
        [(json!("Sierra-9B-GGUF"), json!(false)), (json!("Tango-4B-GGUF"), json!(true))],
        "deleted, and moved to another model: the name of the second is another one now"
    );
}

#[test]
fn a_start_nobody_saw_run_is_a_run() {
    let rig = Rig::new("machine-runs-fast-death");
    rig.hears(0, &[]);
    rig.clock.pass(5);
    FleetReads::of(&rig.app).record(&fell("c1", Some(1)), false).unwrap();
    assert_eq!(rig.runs(), [("c1".to_string(), None, Some(5))], "it failed between two reports");
    let far = json!({"host": {"id": "far", "name": "Far"}, "llamaNodes": fell("c1", Some(3))["llamaNodes"]});
    FleetReads::of(&rig.app).record(&far, false).unwrap();
    let day = MachineRuns::of(&rig.app, rig.app.now_whole()).day("far").unwrap();
    assert_eq!(day["runs"], json!([]), "negative: what fell before the machine was first heard of fell at a moment nobody knows");
    assert_eq!(day["since"], json!(100_005), "and what else it did before then is nobody's to say");
}

#[test]
fn a_run_is_called_as_the_list_of_models_calls_its_model() {
    let rig = Rig::new("machine-runs-names");
    let node = json!({"modelPath": "Tango-4B-GGUF/Tango-4B-Q8_0.gguf"});
    let line = |words: &str| json!({"modelPath": words});
    let (one, rooted) = (line("serve --pw ab/cd"), line("/opt/serve --pw ab/cd"));
    let file = |path: &str| Some(json!({"config": {"RUNNER": "llama-server", "MODEL_FILE": path}}));
    let checkpoint = Some(json!({"config": {"RUNNER": "vllm", "VLLM_MODEL": "kestrel/Sierra-9B"}}));
    for (slot, node, name, why) in [
        (file(SIERRA), Some(&node), "Sierra-9B-GGUF", "its folder of the library, whatever its scout says"),
        (checkpoint, None, "Sierra-9B", "a repository, by its own name"),
        (file("kestrel/sierra.GGUF"), None, "kestrel", "negative: a file is no repository"),
        (file("/mnt/far/sierra.gguf"), None, "sierra", "a file outside the library"),
        (None, Some(&node), "Tango-4B-GGUF", "no slot: the model its scout says"),
        (None, Some(&one), "serve --pw ab/cd", "the words of a command are no path: no piece of them stands alone"),
        (None, Some(&rooted), "/opt/serve --pw ab/cd", "nor of one that begins with a path"),
        (None, None, "cell-c1", "nothing is said of it: its cell"),
    ] {
        assert_eq!(MachineRuns::name_of(&rig.app, slot.as_ref(), node, "c1"), name, "{why}");
    }
}

#[test]
fn a_run_older_than_the_record_of_its_assembly_is_called_by_it_from_then_on() {
    let rig = Rig::new("machine-runs-adopted");
    let said = |rig: &Rig| {
        let run = rig.day()["runs"][0].clone();
        (run["name"].clone(), run["cards"].clone(), run["former"].clone())
    };
    let stranger = &[("c9", 41, 600, None)];
    rig.hears(0, stranger);
    assert_eq!(said(&rig), (json!("cell-c9"), json!(null), json!(false)), "its scout started it, and nobody here knows more");
    Rig::keep(&rig.app, "c9", SIERRA);
    rig.hears(5, stranger);
    assert_eq!(
        said(&rig),
        (json!("Sierra-9B-GGUF"), json!([0]), json!(false)),
        "the controller took the assembly over, and the run is its"
    );
    Rig::keep(&rig.app, "c9", TANGO);
    rig.hears(5, stranger);
    assert_eq!(
        said(&rig),
        (json!("Sierra-9B-GGUF"), json!([0]), json!(true)),
        "negative: another model saved while it runs is not what it runs"
    );
}

#[test]
fn the_revision_moves_with_the_runs_and_with_nothing_else() {
    let rig = Rig::new("machine-runs-revision");
    let revision = |rig: &Rig| {
        let said = MachineRuns::revision(&rig.app, "box");
        assert_eq!(rig.day()["revision"], json!(said), "the day and the board say one");
        said
    };
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    let began = revision(&rig);
    rig.hears(60, &[("c1", 41, 660, Some(0))]);
    assert_eq!(revision(&rig), began, "negative: a report that says the same");
    rig.hears(60, &[]);
    let ended = revision(&rig);
    assert_ne!(ended, began);
    Rig::keep(&rig.app, "c1", SIERRA);
    assert_eq!(revision(&rig), ended, "negative: an assembly saved with the model it had");
    Rig::keep(&rig.app, "c1", TANGO);
    let moved = revision(&rig);
    assert_ne!(moved, ended, "its runs of before are of a former name now");
    let far = json!({"id": "c3", "hostId": "far", "config": {"RUNNER": "llama-server", "MODEL_FILE": SIERRA}});
    rig.app.admin.saving(|doc| Topology::of(doc).put_slot("c3", far));
    assert_eq!(revision(&rig), moved, "negative: an assembly of another machine");
    let rig = rig.restarts(5);
    let fresh = revision(&rig);
    assert_ne!(
        revision(&rig.restarts(5)),
        fresh,
        "a controller that started again counts anew, and two of them nothing changed for are two"
    );
}

#[test]
fn a_day_is_asked_of_a_machine_this_controller_holds() {
    let rig = Rig::new("machine-runs-refusals");
    let refused = |host: &str| MachineRuns::of(&rig.app, 100_000).day(host).unwrap_err().status;
    assert_eq!((refused(""), refused("far"), refused(CONTROLLER_HOST_ID)), (400, 404, 400));
}

#[test]
fn a_day_forgets_what_ended_before_it() {
    let rig = Rig::new("machine-runs-window");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[]);
    rig.hears(86_400, &[]);
    assert_eq!(rig.runs().len(), 1, "it ended a day ago to the second");
    rig.hears(1, &[]);
    assert_eq!(rig.runs(), []);
}

/// What a report may name still though it comes a minute late (#778): the runs of the cell that went on till then, and nobody else's.
#[test]
fn the_runs_of_a_cell_lately_are_those_a_late_report_may_name() {
    let rig = Rig::new("machine-runs-lately");
    let lately = |rig: &Rig| -> Vec<Option<i64>> {
        MachineRuns::of(&rig.app, rig.app.now_whole()).lately("box", "c1", 60).iter().map(|run| run.pid).collect()
    };
    rig.hears(0, &[("c1", 41, 600, Some(0)), ("c2", 51, 600, Some(1))]);
    rig.hears(10, &[("c1", 42, 5, Some(0)), ("c2", 51, 610, Some(1))]);
    rig.hears(55, &[("c1", 42, 60, Some(0)), ("c2", 51, 665, Some(1))]);
    assert_eq!(lately(&rig), [Some(41), Some(42)], "the first ended a minute ago to the second");
    rig.hears(1, &[]);
    assert_eq!(lately(&rig), [Some(42)]);
}

/// Issue #737, the review: the row of an assembly and the strip under its card are two views of one run.
#[test]
fn the_row_says_the_end_the_strip_says() {
    let rig = Rig::new("machine-runs-one-end");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[("c2", 42, 10, None)]);
    let ended = rig.day()["runs"][0].clone();
    assert_eq!((&ended["from"], &ended["to"]), (&json!(99_400), &json!(100_050)));
    assert_eq!(rig.row("c1")["lastStop"], json!({"state": "known", "at": ended["to"], "from": ended["from"]}));
    assert_eq!(rig.row("c2")["startedAt"], rig.day()["runs"][1]["from"]);
}

#[test]
fn two_processes_that_began_two_seconds_apart_are_two_runs() {
    let rig = Rig::new("machine-runs-two-seconds");
    rig.hears(0, &[("c1", 41, 0, Some(0))]);
    rig.hears(2, &[("c1", 42, 0, Some(0))]);
    assert_eq!(rig.runs(), [ran("c1", 0, Some(2)), ran("c1", 2, None)]);
    rig.hears(5, &[]);
    assert_eq!(rig.runs(), [ran("c1", 0, Some(2)), ran("c1", 2, Some(7))]);
}

#[test]
fn a_number_given_out_again_is_another_process() {
    let rig = Rig::new("machine-runs-number-again");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(10, &[("c1", 41, 9, Some(0))]);
    assert_eq!(rig.runs(), [ran("c1", -600, Some(1)), ran("c1", 1, None)], "a process does not grow younger");
    assert_eq!(rig.row("c1")["startedAt"], json!(100_001));
}

/// Issue #781: a scout that waits for a model that hangs reports late, and the start its report is reckoned to is later by as much.
#[test]
fn a_late_report_of_a_young_run_begins_no_other() {
    let rig = Rig::new("machine-runs-late-report");
    let journal = |rig: &Rig| {
        MachineRuns::of(&rig.app, rig.app.now_whole()).work();
        std::fs::read_to_string(&rig.app.paths.run_journal_file).unwrap()
    };
    rig.hears(0, &[("c1", 41, 5, Some(0))]);
    // What a machine's first report starts in the background, here and now: its first reading of the document makes the sections it reads.
    crate::topology::RouterOutputs::follow(&rig.app);
    let (known, said) = (journal(&rig), MachineRuns::revision(&rig.app, "box"));
    assert!(rig.app.admin.save().unwrap(), "negative: a run that began goes to the file");
    rig.hears(60, &[("c1", 41, 61, Some(0))]);
    assert_eq!((rig.runs(), rig.row("c1")["startedAt"].clone()), (vec![ran("c1", -5, None)], json!(99_995)));
    assert!(!rig.app.admin.save().unwrap(), "4 s late, it says nothing new of the machine");
    assert_eq!((journal(&rig), MachineRuns::revision(&rig.app, "box")), (known, said), "nor of its runs");
}

#[test]
fn a_start_soon_after_another_is_another_run_unless_its_process_is_the_same() {
    let nobody = |mut said: Value| {
        said["llamaNodes"][0]["pid"] = Value::Null;
        said
    };
    let first = report(&[("c1", 41, 5, None)]);
    for (name, seconds, (first, next), runs, why) in [
        (
            "another",
            5,
            (first.clone(), report(&[("c1", 42, 4, None)])),
            [ran("c1", -5, Some(1)), ran("c1", 1, None)],
            "another process, 6 s after the first",
        ),
        (
            "at-once",
            5,
            (first.clone(), report(&[("c1", 42, 9, None)])),
            [ran("c1", -5, Some(5)), ran("c1", -4, None)],
            "another process, 1 s after the first",
        ),
        (
            "unnamed",
            60,
            (nobody(first.clone()), nobody(report(&[("c1", 41, 61, None)]))),
            [ran("c1", -5, Some(-1)), ran("c1", -1, None)],
            "a start 4 s after the first, of a process its scout does not name",
        ),
    ] {
        let rig = Rig::new(&format!("machine-runs-soon-{name}"));
        let reads = FleetReads::of(&rig.app);
        reads.record(&first, false).unwrap();
        rig.clock.pass(seconds);
        reads.record(&next, false).unwrap();
        assert_eq!(rig.runs(), runs, "{why}");
        let began = runs[1].1.map(|from| json!(100_000 + from));
        assert_eq!(Some(rig.row("c1")["startedAt"].clone()), began, "{why}: and its row says when it began");
    }
}

/// The scout sees a process gone at once, and counts its death at its watchdog's next pass.
#[test]
fn a_death_the_scout_counts_later_is_of_the_run_that_ended() {
    let rig = Rig::new("machine-runs-late-count");
    let fell = |seconds: u64, crash: Value| {
        let mut said = report(&[]);
        said["llamaNodes"] = json!([{"id": "c1", "running": false, "phase": "error", "lastError": "exit 1", "crash": crash}]);
        rig.clock.pass(seconds);
        FleetReads::of(&rig.app).record(&said, false).unwrap();
    };
    rig.hears(0, &[("c1", 41, 5, Some(0))]);
    fell(5, Value::Null);
    fell(5, json!({"count": 1, "at": "a"}));
    assert_eq!(rig.runs(), [ran("c1", -5, Some(5))], "no start came between the two reports");
    fell(5, json!({"count": 1, "at": "a"}));
    fell(20, json!({"count": 2, "at": "b"}));
    assert_eq!(
        rig.runs(),
        [ran("c1", -5, Some(5)), ("c1".to_string(), None, Some(35))],
        "negative: the next death is another run's"
    );
}

#[test]
fn a_restart_of_the_controller_keeps_the_name_and_the_cards_of_a_run() {
    let rig = Rig::new("machine-runs-kept-facts");
    let mut both = report(&[("c1", 41, 600, Some(0))]);
    both["llamaNodes"][0]["pids"] = json!([41, 42]);
    both["computeApps"].as_array_mut().unwrap().push(json!({"pid": 42, "gpuUuid": "GPU-1", "usedMiB": 900}));
    FleetReads::of(&rig.app).record(&both, false).unwrap();
    let said = |rig: &Rig| {
        let run = rig.day()["runs"][0].clone();
        (run["name"].clone(), run["cards"].clone(), run["from"].clone())
    };
    let known = (json!("Sierra-9B-GGUF"), json!([0, 1]), json!(99_400));
    assert_eq!(said(&rig), known);
    Rig::keep(&rig.app, "c1", TANGO);
    let rig = rig.restarts(10);
    assert_eq!(said(&rig), known, "before the first report to the next controller");
    rig.hears(5, &[]);
    assert_eq!(said(&rig), known, "and once it is over: another model is saved for its next start");
}

/// The first seconds of a controller: its journal is not read yet, and the machine has reported. The row and the strip say nothing against
/// each other, and the run is one run once the journal is read.
#[test]
fn the_row_and_the_strip_agree_before_the_journal_is_read_and_after() {
    let rig = Rig::new("machine-runs-first-seconds");
    rig.hears(0, &[("c1", 41, 600, Some(0)), ("c2", 42, 60, Some(1))]);
    rig.hears(60, &[("c1", 41, 660, Some(0))]);
    let stopped = json!({"state": "known", "at": 100_060, "from": 99_940});
    assert_eq!(rig.row("c2")["lastStop"], stopped);
    let rig = rig.starts_anew(10);
    rig.hears(5, &[("c1", 41, 675, Some(0))]);
    let day = rig.day();
    assert_eq!(
        (&day["failed"], &day["since"]),
        (&json!(true), &json!(100_070)),
        "the past is not read, and the strip hatches it"
    );
    assert_eq!(rig.runs(), [ran("c1", -600, None)], "what runs is known by the report");
    assert_eq!(rig.row("c1")["startedAt"], day["runs"][0]["from"]);
    assert_eq!(
        rig.row("c2")["lastStop"],
        json!({"state": "known", "at": 100_060}),
        "the slot's word: the hour of its stop, with no beginning"
    );
    let rig = rig.reads();
    assert_eq!(rig.runs(), [ran("c2", -60, Some(60)), ran("c1", -600, None)]);
    assert_eq!((rig.row("c1")["startedAt"].clone(), rig.row("c2")["lastStop"].clone()), (json!(99_400), stopped));
}

/// A start that came to no process is no run: the strip has none, and the row says the last one there was.
#[test]
fn a_start_that_came_to_no_process_leaves_the_last_run_as_it_was() {
    let rig = Rig::new("machine-runs-no-process");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[]);
    let last = rig.row("c1")["lastStop"].clone();
    assert_eq!(last, json!({"state": "known", "at": 100_060, "from": 99_400}));
    let mut refused = report(&[]);
    refused["llamaNodes"] = json!([{"id": "c1", "running": false, "phase": "error", "lastError": "no such file"}]);
    rig.clock.pass(60);
    FleetReads::of(&rig.app).record(&refused, false).unwrap();
    assert_eq!((rig.runs().len(), rig.row("c1")["lastStop"].clone()), (1, last.clone()));
    let slot = rig.app.admin.change(|doc| Topology::of(doc).slot("c1"));
    assert_eq!(
        slot["runs"]["stoppedAt"],
        json!(100_120),
        "the slot keeps when the start failed: the switch of the card goes by it"
    );
    let rig = rig.restarts(5);
    assert_eq!(
        rig.row("c1")["lastStop"],
        last,
        "nor does it look like a stop another release heard: this one heard the machine then"
    );
    rig.hears(5, &[]);
    assert_eq!(rig.stop_and_gaps(), (last, json!([])));
}

#[test]
fn a_run_that_ended_unheard_has_no_moment_in_its_row() {
    let rig = Rig::new("machine-runs-unheard-end");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(600, &[]);
    assert_eq!(
        rig.row("c1")["lastStop"],
        json!({"state": "unknown", "heard": 100_000}),
        "its place among the others, and no hour"
    );
    assert_eq!(rig.runs(), [ran("c1", -600, Some(0))], "the strip knows it to the last report");
    let slot = rig.app.admin.change(|doc| Topology::of(doc).slot("c1"));
    assert_eq!(slot["runs"], json!({"state": "lost"}), "and the slot keeps nothing more than before the record");
}

/// A scout of long ago says no number of a process, and one before it not even its uptime.
#[test]
fn a_report_with_no_number_of_a_process_is_told_by_its_start_or_by_its_cell() {
    let rig = Rig::new("machine-runs-old-scout");
    let says = |seconds: u64, uptime: Option<i64>| {
        let mut said = report(&[]);
        said["llamaNodes"] = json!([{"id": "c1", "running": true, "phase": "running", "uptimeSec": uptime}]);
        rig.clock.pass(seconds);
        FleetReads::of(&rig.app).record(&said, false).unwrap();
    };
    says(0, Some(600));
    says(60, Some(660));
    assert_eq!(rig.runs(), [ran("c1", -600, None)], "one start, one run");
    says(60, Some(20));
    assert_eq!(rig.runs(), [ran("c1", -600, Some(100)), ran("c1", 100, None)], "a start after the last report is another run");
    says(60, None);
    says(60, None);
    assert_eq!(
        rig.runs().len(),
        2,
        "negative: a report that says neither tells no restart: the cell runs, and that is all it says"
    );
    rig.hears(60, &[]);
    assert_eq!(rig.runs(), [ran("c1", -600, Some(100)), ran("c1", 100, Some(300))]);
}

/// The end of a run is reckoned in one place: the slot keeps the one the record says, for whoever reads it there.
#[test]
fn the_slot_keeps_the_end_the_record_says() {
    let rig = Rig::new("machine-runs-slot");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[("c2", 42, 10, None)]);
    let slot = rig.app.admin.change(|doc| Topology::of(doc).slot("c1"));
    assert_eq!(slot["runs"], json!({"state": "stopped", "stoppedAt": 100_050}));
}

#[test]
fn a_clock_put_right_moves_no_start() {
    let rig = Rig::new("machine-runs-clock");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    rig.hears(60, &[("c1", 41, 1_000, Some(0))]);
    assert_eq!(rig.runs(), [ran("c1", -600, None)], "the same process, which was there at the report before");
    assert_eq!(rig.row("c1")["startedAt"], json!(99_400), "and its row counts from the start the strip draws");
}

/// The journal is read after the machine's first report, which names nothing any more.
#[test]
fn the_first_report_names_nobody_and_the_journal_is_read_after_it() {
    let rig = Rig::new("machine-runs-nobody");
    rig.hears(0, &[("c1", 41, 600, Some(0))]);
    let rig = rig.starts_anew(20);
    rig.hears(30, &[]);
    rig.hears(5, &[("c2", 42, 1, Some(0))]);
    assert_eq!(rig.runs(), [ran("c2", 54, None)], "all that this controller heard");
    let rig = rig.reads();
    assert_eq!(rig.runs(), [ran("c1", -600, Some(50)), ran("c2", 54, None)], "it was over by the first of the two reports");
    assert_eq!(rig.row("c1")["lastStop"], json!({"state": "known", "at": 100_050, "from": 99_400}));
}

/// A release from before the journal ran for a while, and this one came back: the stops it heard are in the slots.
#[test]
fn a_stop_another_release_heard_is_the_last_one() {
    let rig = Rig::new("machine-runs-rollback");
    rig.hears(0, &[("c1", 41, 600, Some(0)), ("c2", 42, 600, Some(1))]);
    rig.hears(60, &[("c1", 41, 660, Some(0))]);
    let rig = rig.starts_anew(5);
    for (cell, at) in [("c1", 103_000), ("c2", 104_000)] {
        rig.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.find_slot(cell).unwrap()["runs"] = json!({"state": "stopped", "stoppedAt": at});
            let machine = &mut topology.hosts()["box"];
            (machine["llamaNodes"], machine["llamaNode"]) = (json!([]), json!({}));
        });
    }
    let rig = rig.comes_back(6_995);
    assert_eq!(
        rig.row("c1")["lastStop"],
        json!({"state": "known", "at": 103_000, "from": 99_400}),
        "the run the journal knew ended there"
    );
    assert_eq!(
        rig.row("c2")["lastStop"],
        json!({"state": "known", "at": 104_000}),
        "of the run it did not know, the hour of its stop alone"
    );
    rig.hears(5, &[]);
    let gap = json!([{"from": 100_060, "to": 107_065, "silent": "caravan"}]);
    assert_eq!((rig.day()["gaps"].clone(), rig.runs().len()), (gap, 2), "and the strip says that nobody wrote those hours down");
}

/// Issue #737, the second review: what was heard while the last word went to the disk was in the answer of the day, and in no file.
#[test]
fn what_is_heard_during_the_last_write_is_in_the_history() {
    let (stands, up, nothing) = (vec![("c1", 41, 660, Some(0))], report(&[("c2", 42, 0, None)]), report(&[]));
    let (first, died) = (ran("c1", -600, Some(60)), ("c2".to_string(), None, Some(61)));
    for (written, (before, reports, next, runs)) in [
        (vec![], vec![fell("c2", Some(1))], nothing.clone(), vec![first.clone(), died.clone()]),
        // Its scout names a fallen cell in every report, with its count: the next controller hears of the same death.
        (vec![], vec![fell("c2", Some(1))], fell("c2", Some(1)), vec![first.clone(), died]),
        (vec![], vec![up, nothing.clone()], nothing, vec![first, ran("c2", 61, Some(62))]),
        // And counts a death after it says that the process is gone.
        (stands, vec![fell("c1", None)], fell("c1", Some(1)), vec![ran("c1", -600, Some(61))]),
    ]
    .into_iter()
    .flat_map(|case| [(false, case.clone()), (true, case)])
    {
        let rig = Rig::new("machine-runs-last-write");
        rig.hears(0, &[("c1", 41, 600, Some(0))]);
        rig.hears(60, &before);
        // The thread passes every second: what was heard before the way out is in the file already, or goes there with the last word.
        let rig = if written { rig.reads() } else { rig };
        let (app, clock, mut reports, known) =
            (Arc::downgrade(&rig.app), Arc::clone(&rig.clock), reports.into_iter(), runs.len());
        rig.app.journal.runs.disk.takes(move || {
            let app = app.upgrade().unwrap();
            for said in reports.by_ref() {
                clock.pass(1);
                FleetReads::of(&app).record(&said, false).unwrap();
            }
            let day = MachineRuns::of(&app, app.now_whole()).day("box").unwrap();
            assert_eq!(day["runs"].as_array().unwrap().len(), known, "the report was taken: the day says it");
        });
        let rig = rig.restarts(0);
        rig.clock.pass(u64::try_from(100_067 - rig.app.now_whole()).unwrap());
        FleetReads::of(&rig.app).record(&next, false).unwrap();
        assert_eq!((rig.runs(), rig.day()["gaps"].clone()), (runs, json!([])), "the file had it before the way out: {written}");
    }
}

/// A run began while the disk took the last word, and the word is not said again: what was taken of the machine is in no file.
fn begins_amid_the_write(app: &App, clock: &HandClock) {
    clock.pass(1);
    FleetReads::of(app).record(&report(&[("c2", 42, 0, None)]), false).unwrap();
}

/// The disk takes longer than the way out waits. What was heard and is in no file is a time nobody can speak of, however short: the file may end with
/// the last word of a write after which another report came.
#[test]
fn what_the_last_write_does_not_take_in_time_is_a_gap() {
    // Whether the file had the run before, and whether the disk still took one write of the way out.
    let late = |(written, first): (bool, bool)| {
        let rig = Rig::new(&format!("machine-runs-last-write-late-{written}-{first}"));
        rig.hears(0, &[("c1", 41, 600, Some(0))]);
        let rig = if written { rig.reads() } else { rig };
        rig.hears(60, &[]);
        let (before, app, clock) = (Arc::clone(&rig.app), Arc::downgrade(&rig.app), Arc::clone(&rig.clock));
        let mut takes = first;
        let disk = StuckDisk::unless(&rig.app.journal.runs.disk, move || {
            let answers = std::mem::take(&mut takes);
            if answers {
                begins_amid_the_write(&app.upgrade().unwrap(), &clock);
            }
            answers
        });
        let rig = rig.restarts(1);
        rig.hears(u64::try_from(100_067 - rig.app.now_whole()).unwrap(), &[]);
        let said = rig.stop_and_gaps();
        assert!(disk.answers(), "the way out ended before the disk answered");
        // The thread it left behind goes on in a test, as in no process that ended: its folder stays till it is over.
        let late = std::time::Instant::now() + Duration::from_secs(10);
        while Arc::strong_count(&before) > 1 && std::time::Instant::now() < late {
            std::thread::yield_now();
        }
        said
    };
    let gap = |from: i64| json!([{"from": from, "to": 100_067, "silent": "caravan"}]);
    let (alone, whole) = (json!({"state": "known", "at": 100_060}), json!({"state": "known", "at": 100_060, "from": 99_400}));
    let cases = [
        ((false, false), (alone, gap(100_000))),
        ((true, false), (whole.clone(), gap(100_000))),
        ((true, true), (whole, gap(100_060))),
    ];
    // Each waits for its disk for the three seconds of the way out: all of them at once.
    std::thread::scope(|scope| {
        let waits = cases.map(|(case, expected)| (case, expected, scope.spawn(move || late(case))));
        for (case, expected, said) in waits {
            assert_eq!(
                said.join().unwrap(),
                expected,
                "(the row, the gaps) of (the file had the run, it took one write): {case:?}"
            );
        }
    });
}

/// Issue #737, the third review. A short way out is no trust by itself: a controller hands over how long it took only where the file took its own last
/// word. Its disk refused from its first reading on, or from the second write of the way out on: a report came during the first.
#[test]
fn a_controller_whose_last_word_the_file_did_not_take_hands_nothing_over() {
    for (refuses_from, heard) in [(1, 100_060), (4, 100_062)] {
        let rig = Rig::new("machine-runs-word-refused");
        rig.hears(0, &[("c1", 41, 600, Some(0))]);
        rig.hears(60, &[("c1", 41, 660, Some(0))]);
        let rig = rig.starts_anew(1);
        let (file, aside) = (rig.app.paths.run_journal_file.clone(), rig.folder.path.join("aside"));
        let (there, away, app, clock) = (file.clone(), aside.clone(), Arc::downgrade(&rig.app), Arc::clone(&rig.clock));
        let mut asked = 0;
        rig.app.journal.runs.disk.takes(move || {
            asked += 1;
            if asked == refuses_from {
                std::fs::rename(&there, &away).unwrap();
                std::fs::create_dir(&there).unwrap();
            } else if asked == 3 {
                begins_amid_the_write(&app.upgrade().unwrap(), &clock);
            }
        });
        let rig = rig.reads();
        rig.hears(1, &[("c1", 41, 662, Some(0))]);
        let way_out = Leaving::of(&rig.app);
        way_out.save();
        assert_eq!(way_out.took(), None, "from the time {refuses_from} on");
        // The disk is well again for the next one.
        std::fs::remove_dir(&file).unwrap();
        std::fs::rename(&aside, &file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.lines().last().unwrap().contains(r#""left""#), "the file ends with a last word all the same: {text}");
        let said = HandOver::of_parts(None, None, Vec::new(), way_out.took()).said();
        let rig = rig.replaced(&[(HandOver::VARIABLE, &said)]).reads();
        rig.hears(5, &[("c1", 41, 668, Some(0))]);
        let gap = json!([{"from": heard, "to": rig.app.now_whole(), "silent": "caravan"}]);
        assert_eq!(rig.day()["gaps"], gap, "from the time {refuses_from} on");
    }
}

/// How one controller follows another.
struct Change {
    /// What passes before the settings are written, while the journal's disk takes the last word, and till the next one listens: thousandths of a second.
    ms: [u64; 3],
    /// Whether `exec` starts the next one, which hands over how long the way out took, or the container.
    exec: bool,
    /// By how many seconds the time of day is put meanwhile.
    put: i64,
    /// Whether the time nobody listened for is one with no data.
    gap: bool,
}

/// Issue #737, the third review. Nobody listens to the machines from one controller to the next, and the last word of the one before says nothing of
/// that time. It holds where that time is known to be short, by clocks nobody can put; the time of day may be put back by as much as the container's
/// restart took.
#[test]
fn a_time_nobody_listened_for_is_one_with_no_data_unless_a_release_says_it_was_short() {
    let exec = |ms: [u64; 3], put: i64, gap: bool| Change { ms, exec: true, put, gap };
    let container = |ms: u64, put: i64| Change { ms: [0, 0, ms], exec: false, put, gap: true };
    for (change, why) in [
        (exec([10, 5, 900], 0, false), "an ordinary release"),
        (exec([900, 0, 1_940], 0, false), "a slow one, which three whole seconds of the clock began in"),
        (exec([0, 0, 2_999], 0, false), "a slow start"),
        (exec([500, 520, 2_000], 0, true), "just over 3 s in all"),
        (exec([8_000, 0, 500], 0, true), "a disk that takes 8 s for the settings"),
        (exec([0, 8_000, 500], 0, true), "a disk that takes 8 s for the last word"),
        (exec([10, 5, 900], -3_600, false), "an ordinary release, and the clock put back"),
        (exec([8_000, 0, 500], -8, true), "a long one, and the clock put back by as much"),
        (container(900, 0), "the container, however quick"),
        (container(7_000, 0), "the container"),
        (container(7_000, -5), "the container, and the clock put back by about as much"),
        (container(7_000, -3_600), "the same by an hour"),
        (container(7_000, 5), "and put on by about as much"),
        (container(7_000, 3_600), "and by an hour"),
    ] {
        for late in [false, true] {
            let rig = Rig::new("machine-runs-unheard");
            let began = rig.clock.monotonic() - 600.0;
            let stands = |rig: &Rig| rig.hears(0, &[("c1", 41, (rig.clock.monotonic() - began) as i64, Some(0))]);
            stands(&rig);
            rig.clock.sleep(Duration::from_millis(60_900));
            stands(&rig);
            let ([settings, disk, start], clock) = (change.ms.map(Duration::from_millis), Arc::clone(&rig.clock));
            let way_out = Leaving::of(&rig.app);
            rig.clock.sleep(settings);
            let mut writes = Some(disk);
            rig.app.journal.runs.disk.takes(move || {
                if let Some(disk) = writes.take() {
                    clock.sleep(disk);
                }
            });
            way_out.save();
            let said = HandOver::of_parts(None, None, Vec::new(), way_out.took()).said();
            rig.clock.put(change.put);
            let vars: &[(&str, &str)] = if change.exec { &[(HandOver::VARIABLE, &said)] } else { &[] };
            let rig = rig.replaced(vars);
            rig.clock.sleep(start);
            RunJournal::of(&rig.app).listens(start);
            let rig = if late { rig } else { rig.reads() };
            rig.clock.pass(2);
            stands(&rig);
            let mut first = rig.app.now_whole();
            // An ordinary release comes before the clock is right again.
            let rig = if late { rig.reads() } else { rig }.restarts(1);
            rig.clock.pass(u64::try_from((100_070 - rig.app.now_whole()).max(60)).unwrap());
            stands(&rig);
            if first <= 100_060 {
                first = rig.app.now_whole();
            }
            let gap = if change.gap { json!([{"from": 100_060, "to": first, "silent": "caravan"}]) } else { json!([]) };
            // By a clock put on by more than it runs, its process began after the last report: another run.
            let runs = if change.put > 660 {
                vec![ran("c1", -600, Some(60)), ran("c1", change.put - 600, None)]
            } else {
                vec![ran("c1", -600, None)]
            };
            let day = (rig.day()["gaps"].clone(), rig.runs());
            assert_eq!(day, (gap, runs), "{why}; the file is read after the first report: {late}");
        }
    }
}

/// A release from before the journal ran for a while and heard no stop. It says nothing of what it heard, nor that it was there.
#[test]
fn a_rollback_that_heard_no_stop_is_a_time_with_no_data_too() {
    let rig = Rig::new("machine-runs-quiet-rollback");
    let stands = |rig: &Rig, seconds: u64| {
        rig.clock.pass(seconds);
        rig.hears(0, &[("c1", 41, rig.app.now_whole() - 99_400, Some(0))]);
    };
    stands(&rig, 0);
    stands(&rig, 60);
    let rig = rig.starts_anew(1);
    stands(&rig, 30);
    let rig = rig.comes_back(1);
    stands(&rig, 3);
    let gap = json!([{"from": 100_060, "to": 100_095, "silent": "caravan"}]);
    assert_eq!((rig.day()["gaps"].clone(), rig.runs()), (gap, vec![ran("c1", -600, None)]));
}

/// Issue #737, the second review: a release from before the journal ran for a while and heard a stop. The row said it until the next restart only, and
/// the strip said of a short rollback that nobody ran.
#[test]
fn a_stop_heard_during_a_rollback_stays_the_last_one_and_its_time_is_a_gap() {
    let moments = [
        (100_150, 100_155, "caravan"),
        (100_150, 100_255, "caravan"),
        (100_150, 107_065, "machine"),
        (107_060, 107_065, "caravan"),
    ];
    let (mut said, mut expected) = (Vec::new(), Vec::new());
    for (back, first, silent) in moments {
        let rig = Rig::new("machine-runs-short-rollback");
        rig.hears(0, &[("c1", 41, 600, Some(0))]);
        rig.hears(60, &[]);
        let rig = rig.starts_anew(10);
        rig.hears(0, &[("c1", 42, 0, Some(0))]);
        rig.hears(30, &[]);
        let mut rig = rig.comes_back(back - 100_100);
        rig.hears(first - back, &[]);
        for _ in 0..3 {
            said.push((first, rig.stop_and_gaps()));
            let gaps = json!([{"from": 100_060, "to": first, "silent": silent}]);
            expected.push((first, (json!({"state": "known", "at": 100_100}), gaps)));
            rig = rig.restarts(5);
            rig.hears(5, &[]);
        }
        rig.hears(5, &[("c1", 43, 0, Some(0))]);
        rig.hears(60, &[]);
        let stop = rig.app.now_whole();
        assert_eq!(rig.row("c1")["lastStop"], json!({"state": "known", "at": stop, "from": stop - 60}), "until the next stop");
    }
    assert_eq!(
        said, expected,
        "(the first report to the release that came back, what the row and the strip say after each start of it)"
    );
}
