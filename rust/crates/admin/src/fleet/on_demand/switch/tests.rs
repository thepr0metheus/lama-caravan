//! The switch of an on-demand group (issue #302) on a controller of the test's own, with hands of the test's own: the machine `hotel`
//! of one card, a group of two assemblies on it and one assembly of no group, the proxy's word written as its state file, and the clock
//! in the test's hand. Each rule of the swap is held here with the step that breaks it.

use super::*;
use crate::domain::runner::{CheckRun, OtherPasses};
use crate::fleet::on_demand::hands::{FilesSay, ScoutHands};
use crate::fleet::on_demand::stopping::StopAsked;
use crate::fleet::on_demand::{OnDemandGroups, Readiness};
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::{ServerCells, VariantRun};
use crate::tests::{HandClock, TestApp, TestFolder};
use os::clock::Clock;
use rules::{OnDemandMark, YieldWhy};
use serde_json::json;
use std::sync::Arc;

const ON: &str = "c0a1b2c3d";
const NEXT: &str = "c0a1b2c3e";
const LONE: &str = "c0a1b2c3f";
const LAST: &str = "c0a1b2c44";
/// How a start is refused before its machine is asked for it.
const NO_FILE: &str = "m.gguf: model file missing";

/// What the hands were asked, and what they answer.
#[derive(Default)]
struct Asked {
    done: Mutex<Vec<String>>,
    refusal: Mutex<Option<rules::AppError>>,
    starts: Mutex<VecDeque<Result<(), String>>>,
    stops: Mutex<VecDeque<Result<(), String>>>,
    /// What somebody else does while the machine takes the next start.
    amid_start: Mutex<Option<Box<dyn Fn() + Send>>>,
    delayed: Mutex<Option<StopAsked>>,
    ready: Mutex<Option<Readiness>>,
    /// The cells whose last start was refused: their machine names no run of theirs, unless the test says another word (`ready`).
    refused: Mutex<BTreeSet<String>>,
    /// The cells whose model the controller itself sees nowhere (#787).
    gone: Mutex<BTreeSet<String>>,
    /// The controller that looks by itself whether a start would be refused; none where the test says it (`gone`).
    sees: Mutex<Option<Arc<App>>>,
    /// Each start that was looked at before anybody left for it, with the card it was looked at on.
    looked: Mutex<Vec<(String, u32)>>,
    reports: Mutex<usize>,
    /// How many times it was asked what became of a start.
    looks: Mutex<usize>,
    /// The runs the machine began and those it ended: what the slot of each is told (`Stand::tick`).
    runs: Mutex<Vec<(String, Told)>>,
    /// How many runs of each cell the machine began: each is a process of its own.
    begun: Mutex<BTreeMap<String, i64>>,
}

/// What a machine said of a run it was asked for.
#[derive(Clone, Copy)]
enum Told {
    Stopped,
    BySavedLine,
    /// With so many passes, for a check.
    Passes(CheckRun),
}

#[derive(Clone, Default)]
struct TestHands(Arc<Asked>);

impl CardHands for TestHands {
    fn stop(&self, _host: &str, cell: &str) -> StopAsked {
        self.0.done.lock().unwrap().push(format!("stop {cell}"));
        if let Some(stop) = self.0.delayed.lock().unwrap().take() {
            return stop;
        }
        let said = self.0.stops.lock().unwrap().pop_front().unwrap_or(Ok(())).map_err(rules::AppError::new);
        StopAsked::over(said.inspect(|()| self.0.runs.lock().unwrap().push((cell.to_string(), Told::Stopped))))
    }

    fn can_start(&self, cell: &str, card: u32) -> FilesSay {
        self.0.looked.lock().unwrap().push((cell.to_string(), card));
        if let Some(app) = self.0.sees.lock().unwrap().as_ref() {
            return ScoutHands { app }.can_start(cell, card);
        }
        let gone = self.0.gone.lock().unwrap().contains(cell);
        let said = || rules::AppError::with_status(NO_FILE, 409).said("engineRestartFile", [("file", "m.gguf")]);
        FilesSay::Seen(if gone { Err(said()) } else { Ok(()) })
    }

    fn start(&self, cell: &str) -> Result<(), rules::AppError> {
        self.begins(cell, None)
    }

    fn start_passes(&self, cell: &str, other: &OtherPasses) -> Result<(), rules::AppError> {
        self.begins(cell, Some(other.run))
    }

    fn readiness(&self, _host: &str, cell: &str) -> Readiness {
        *self.0.looks.lock().unwrap() += 1;
        let refused = self.0.refused.lock().unwrap().contains(cell);
        let of_the_start = if refused { Readiness::Absent } else { Readiness::NotYet };
        self.0.ready.lock().unwrap().clone().unwrap_or(of_the_start)
    }

    fn publish(&self) {
        self.0.done.lock().unwrap().push("publish".to_string());
    }

    fn report(&self, host: &str) {
        assert_eq!(host, "hotel");
        *self.0.reports.lock().unwrap() += 1;
    }
}

impl TestHands {
    /// The machine is asked for a run of `cell`, by its saved line or with the passes of a check.
    fn begins(&self, cell: &str, passes: Option<CheckRun>) -> Result<(), rules::AppError> {
        let with = match passes {
            None => String::new(),
            Some(CheckRun::Passes(n)) => format!(" x{n}"),
            Some(CheckRun::Quiet(None)) => " quiet".to_owned(),
            Some(CheckRun::Quiet(Some(n))) => format!(" quiet x{n}"),
        };
        self.0.done.lock().unwrap().push(format!("start {cell}{with}"));
        if let Some(does) = self.0.amid_start.lock().unwrap().take() {
            does();
        }
        if let Some(why) = self.0.refusal.lock().unwrap().take() {
            return Err(why);
        }
        let said = self.0.starts.lock().unwrap().pop_front().unwrap_or(Ok(()));
        let mut refused = self.0.refused.lock().unwrap();
        match &said {
            Ok(()) => refused.remove(cell),
            Err(_) => refused.insert(cell.to_string()),
        };
        said.map_err(rules::AppError::new).inspect(|()| {
            *self.0.begun.lock().unwrap().entry(cell.to_string()).or_default() += 1;
            let told = passes.map_or(Told::BySavedLine, Told::Passes);
            self.0.runs.lock().unwrap().push((cell.to_string(), told));
        })
    }

    fn done(&self) -> Vec<String> {
        self.0.done.lock().unwrap().iter().filter(|said| *said != "publish").cloned().collect()
    }

    /// The process of `cell` now: the one it had before the hands began any run, or another for each they began.
    fn pid(&self, cell: &str) -> i64 {
        7 + self.0.begun.lock().unwrap().get(cell).copied().unwrap_or_default()
    }

    /// How many times they were told to write the marks.
    fn publishes(&self) -> usize {
        self.0.done.lock().unwrap().iter().filter(|said| *said == "publish").count()
    }

    /// How many times the machine was asked for its report.
    fn asked(&self) -> usize {
        *self.0.reports.lock().unwrap()
    }

    fn looks(&self) -> usize {
        *self.0.looks.lock().unwrap()
    }
}

/// A controller of the test's own: the machine heard, its three assemblies kept, the group made of two and switched on by the operator,
/// as a group is made off (issue #460).
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    clock: Arc<HandClock>,
    hands: TestHands,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("switch-{name}"));
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let stand = Self { _folder: folder, app, clock, hands: TestHands::default() };
        stand.report(&[ON], 10.0);
        for (cell, name) in [(ON, "sierra-a"), (NEXT, "sierra-b"), (LONE, "sierra-c")] {
            let config = json!({"MODEL_FILE": format!("proton/{name}.gguf"), "MODEL_NAME": name});
            ServerCells::of(&stand.app).fixture_slot("hotel", cell, Some(&config), None, None).unwrap();
        }
        let body = json!({"hostId": "hotel", "cards": [0], "cellIds": [ON, NEXT], "sliceMinutes": 1, "waitSeconds": 10});
        OnDemandGroups::of(&stand.app).create(&body).unwrap();
        stand.switch(true).unwrap();
        stand
    }

    /// The machine reports now: these cells run, so much RAM is used of 64 GiB.
    fn report(&self, running: &[&str], used_gb: f64) {
        self.report_with_card(running, used_gb, None);
    }

    fn report_with_card(&self, running: &[&str], used_gb: f64, free_mib: Option<f64>) {
        let nodes: Vec<Value> = running
            .iter()
            .map(|cell| json!({"id": cell, "running": true, "phase": "running", "pid": self.hands.pid(cell)}))
            .collect();
        self.report_nodes(nodes, used_gb, free_mib);
    }

    fn report_nodes(&self, nodes: Vec<Value>, used_gb: f64, free_mib: Option<f64>) {
        FleetReads::of(&self.app).record(&Self::payload(nodes, used_gb, free_mib), false).unwrap();
    }

    fn payload(nodes: Vec<Value>, used_gb: f64, free_mib: Option<f64>) -> Value {
        json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": [{"index": 0, "name": "NVIDIA GeForce RTX 5090",
            "memoryTotalMiB": 32_607, "memoryFreeMiB": free_mib}],
            "cpu": {"ram": {"usedGb": used_gb, "totalGb": 64}}, "llamaNodes": nodes,
            // The fast disk this machine's group keeps its assemblies' files on (issue #303): a scout says its shelves in every report.
            "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}})
    }

    /// Record a completed measurement for the current configuration: a run that answered, and took a MiB more of the card then than as it got ready.
    fn measure(&self, cell: &str, card_mib: i64, ram_mib: i64) {
        let ready = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": card_mib}], "ramMiB": ram_mib});
        let peak = json!({"ramMiB": ram_mib, "ramAt": 950, "vramMiB": [{"card": 0, "mib": card_mib + 1, "at": 950}]});
        let node =
            json!({"id": cell, "running": true, "phase": "running", "pid": 7, "uptimeSec": 30, "ready": ready, "peak": peak});
        self.report_nodes(vec![node], 40.0, None);
        let view = GroupView::all(&self.app);
        let kept = view.iter().find_map(|group| group.cell(cell)).unwrap();
        assert_eq!(kept.last_run["state"], "measured");
    }

    fn measured_pair(name: &str, free_mib: f64) -> Self {
        let stand = Self::new(name);
        stand.measure(ON, 8_192, 4_096);
        stand.measure(NEXT, 8_192, 4_096);
        stand.report_with_card(&[ON], 40.0, Some(free_mib));
        stand
    }

    fn tight_with_two_residents(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
        stand.measure(LONE, 8_192, 4_096);
        stand.report_with_card(&[ON, LONE], 40.0, Some(1_000.0));
        stand.proxy(&[]);
        stand.tick();
        stand.pass(60);
        stand.report_with_card(&[ON, LONE], 40.0, Some(1_000.0));
        stand
    }

    /// The first report after the stop showed only 0.7 GiB of free video memory (#741).
    fn awaiting_card(name: &str) -> Self {
        let stand = Self::new(name);
        stand.measure(ON, 31_666, 37_133);
        stand.measure(NEXT, 21_342, 20_429);
        stand.report_with_card(&[ON], 40.0, Some(462.0));
        let waiting = [(NEXT, Some(995.0), 0, None)];
        for seconds in [0, 60, 1] {
            stand.pass(seconds);
            stand.proxy(&waiting);
            stand.tick();
        }
        assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
        stand.pass(3);
        stand.report_with_card(&[], 10.0, Some(717.0));
        stand.tick();
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
        assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
        stand
    }

    /// The output of `cell`: an assembly of a group of the machine, or one that holds a group's cards (issue #355).
    fn output(&self, cell: &str) -> String {
        let views = GroupView::all(&self.app);
        let own = views.iter().find_map(|view| view.cell(cell).map(|cell| cell.output.clone()));
        let held =
            views.iter().flat_map(|view| &view.held_by).find(|holder| holder.cell == cell).map(|holder| holder.output.clone());
        own.or(held).unwrap()
    }

    /// The machine reports now: these cells run, and its card — named by its uuid, as `nvidia-smi` names it — lists their processes.
    fn found(&self, running: &[&str]) {
        let pid = |at: usize| 70 + i64::try_from(at).unwrap();
        let nodes: Vec<Value> = running
            .iter()
            .enumerate()
            .map(|(at, cell)| json!({"id": cell, "running": true, "phase": "running", "pid": pid(at)}))
            .collect();
        let apps: Vec<Value> =
            (0..running.len()).map(|at| json!({"gpuUuid": "GPU-0", "pid": pid(at), "usedMiB": 9_000})).collect();
        let payload = json!({"host": {"id": "hotel", "name": "hotel"},
            "gpus": [{"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607}],
            "cpu": {"ram": {"usedGb": 10.0, "totalGb": 64}}, "llamaNodes": nodes, "computeApps": apps});
        FleetReads::of(&self.app).record(&payload, false).unwrap();
    }

    /// The proxy says now: each output's requests, as `(cell, waiting since, running, last answer's end)`.
    fn proxy(&self, said: &[(&str, Option<f64>, usize, Option<f64>)]) {
        let mut active = Vec::new();
        let mut recent = Vec::new();
        for (cell, waiting, running, done) in said {
            let output = self.output(cell);
            if let Some(since) = waiting {
                active.push(
                    json!({"id": format!("w-{cell}"), "routedOutputId": output, "phase": "queued", "queue": {"since": since}}),
                );
            }
            for at in 0..*running {
                active
                    .push(json!({"id": format!("r-{cell}-{at}"), "routedOutputId": output, "phase": "streaming", "slotAt": 1.0}));
            }
            if let Some(done) = done {
                recent.push(json!({"routedOutputId": output, "finishedAt": done}));
            }
        }
        let state = json!({"time": self.clock.epoch(), "agents": {"client-a": {"active": active, "recent": recent}}});
        self.proxy_state(&state);
    }

    /// Replaces the file whole, as the proxy does. A check reads it on a thread of its own, and half a file is a proxy that says nothing.
    fn proxy_state(&self, state: &Value) {
        files::AtomicFile::write(&self.app.paths.agent_proxy_state_file, state.to_string().as_bytes()).unwrap();
        // The file's stamp is what tells a new reading: two writes in one tick of the file system's clock would read as one.
        self.app.on_demand.demand.forget();
    }

    fn tick(&self) {
        let before = self.hands.publishes();
        OnDemandSwitch::with_hands(&self.app, Box::new(self.hands.clone())).tick();
        self.recorded();
        // These hands write no file: the marks they were told to write count as written.
        if self.hands.publishes() > before {
            self.app.outputs.wrote(OnDemandSwitch::of(&self.app).marks(), &[], self.app.now());
        }
    }

    /// Writes of the runs the hands began and ended what the orders of a running controller write (`ScoutStart`): whether each is a check's.
    fn recorded(&self) {
        for (cell, told) in self.hands.0.runs.lock().unwrap().drain(..) {
            match told {
                Told::Stopped => self.let_go_of(&cell),
                Told::BySavedLine => {
                    VariantRun::followed(&self.app, &cell);
                    VariantRun::over(&self.app, &cell);
                }
                Told::Passes(passes) => drop(VariantRun::asked(&self.app, &cell, passes, || Ok(json!({"ok": true}))).unwrap()),
            }
        }
    }

    /// The machine let go of the run `cell` keeps, as `ScoutStart::stop_heard` writes it.
    fn let_go_of(&self, cell: &str) {
        VariantRun::now(&self.app, cell).into_iter().for_each(|run| run.stopped(&self.app, cell));
    }

    fn swap(&self) -> GroupSwap {
        let id = GroupView::all(&self.app)[0].group.id.clone();
        self.app.on_demand.swap_of(&id)
    }

    /// The controller sees that the model of `cell` is gone, or that it is there again.
    fn loses(&self, cell: &str, gone: bool) {
        let mut models = self.hands.0.gone.lock().unwrap();
        if gone {
            models.insert(cell.to_string())
        } else {
            models.remove(cell)
        };
    }

    /// The machine's one card, GPU 0.
    fn lane(&self) -> Lane {
        self.swap().lanes.get(&0).cloned().unwrap_or_default()
    }

    fn said_group(&self, id: &str) -> Value {
        let said = OnDemandGroups::of(&self.app).list("hotel").unwrap();
        said["groups"].as_array().unwrap().iter().find(|group| group["id"] == id).unwrap().clone()
    }

    fn mark(&self, cell: &str) -> rules::OnDemandState {
        let marks = OnDemandSwitch::of(&self.app).marks();
        OnDemandMark::read(&json!({"onDemand": marks[&self.output(cell)]})).unwrap().state
    }

    fn pass(&self, seconds: u64) {
        self.clock.pass(seconds);
    }
}

#[test]
fn the_room_of_a_card_keeps_what_it_and_the_machine_leave() {
    use crate::fleet::on_demand::beside::MachineStarts;
    use rules::on_demand::Room;

    let stand = Stand::new("room");
    stand.report_with_card(&[ON], 40.0, Some(12_000.0));
    let view = GroupView::all(&stand.app).remove(0);
    let room = stand.swap().room_of(&view, 0, &[], &MachineStarts::default());
    assert_eq!(room, Room { card: Some(12_000.0), ram: Some((24.0 - 2.0) * 1_024.0) });
    assert_eq!(room.takes(Some(12_000.0), Some(2_000.0)), Some(true));
    assert_eq!(room.takes(Some(12_001.0), Some(2_000.0)), Some(false));
    assert_eq!(room.takes(Some(2_000.0), Some(24_000.0)), Some(false));
}

#[test]
fn a_card_that_says_nothing_leaves_the_machine_to_say() {
    use crate::fleet::on_demand::beside::MachineStarts;
    use rules::on_demand::Room;

    let stand = Stand::new("room-without-vram");
    stand.report(&[ON], 40.0);
    let view = GroupView::all(&stand.app).remove(0);
    let room = stand.swap().room_of(&view, 0, &[], &MachineStarts::default());
    assert_eq!(room, Room { card: None, ram: Some((24.0 - 2.0) * 1_024.0) });
    assert_eq!(room.takes(Some(12_000.0), Some(2_000.0)), Some(true));
}

#[test]
fn no_figure_says_no_room() {
    use crate::fleet::on_demand::beside::MachineStarts;
    use rules::on_demand::Room;

    let stand = Stand::new("no-room-figures");
    let mut view = GroupView::all(&stand.app).remove(0);
    view.free_ram_mib = None;
    let room = stand.swap().room_of(&view, 0, &[], &MachineStarts::default());
    assert_eq!(room, Room::default());
    let need = Room { card: Some(12_000.0), ram: Some(24_000.0) };
    assert_eq!(room.takes(need.card, need.ram), None);
    assert_eq!(room.shortage(need), None);
}

fn holder_ids(lane: &Lane) -> Vec<&str> {
    lane.holders.iter().map(|(cell, _)| cell.as_str()).collect()
}

#[test]
fn a_card_holds_two_of_the_group_at_once() {
    let stand = Stand::new("two-residents");
    stand.report(&[ON, NEXT], 40.0);
    stand.proxy(&[]);
    stand.tick();
    let lane = stand.lane();
    assert_eq!(lane.phase, SwapPhase::Steady);
    assert_eq!(lane.holders, [(ON.to_string(), 1_000.0), (NEXT.to_string(), 1_000.0)]);
    assert_eq!(stand.swap().holds(NEXT), Some((0, 1_000.0)));
    let said = &stand.said_group(&stand.group())["switch"];
    let expected = json!([{"cellId": ON, "since": 1_000.0}, {"cellId": NEXT, "since": 1_000.0}]);
    assert_eq!(said["holders"], expected);
    assert_eq!(said["lanes"][0]["holders"], expected);
    assert!(said["lanes"][0].get("holder").is_none());
    assert!(said["lanes"][0].get("holderSince").is_none());
}

#[test]
fn both_residents_are_open_to_the_proxy() {
    let stand = Stand::new("two-open");
    stand.report(&[ON, NEXT], 40.0);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Open));
    let mut swaps = stand.app.on_demand.swaps();
    let swap = swaps.values_mut().next().unwrap();
    swap.lanes.get_mut(&0).unwrap().phase = SwapPhase::Leaving { from: ON.to_string(), since: 1_000.0 };
    swap.settled_at = 1_000.0;
    drop(swaps);
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Held, rules::OnDemandState::Open));
}

#[test]
fn a_card_without_holders_holds_none() {
    let stand = Stand::new("no-residents");
    stand.report(&[], 40.0);
    let view = GroupView::all(&stand.app).remove(0);
    let mut swap = stand.swap();
    swap.keep_to(&view, 1_000.0, true);
    assert!(swap.lanes[&0].holders.is_empty());
    assert_eq!(swap.holds(ON), None);
    assert!(swap.free_for(&view, None).contains(&0));
}

#[test]
fn an_assembly_the_machine_stopped_naming_leaves_the_card() {
    let stand = Stand::new("resident-gone");
    stand.report(&[ON, NEXT], 40.0);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(1);
    stand.report(&[ON], 40.0);
    stand.tick();
    let lane = stand.lane();
    assert_eq!(lane.phase, SwapPhase::Steady);
    assert_eq!(lane.holders, [(ON.to_string(), 1_000.0)]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
}

#[test]
fn a_losing_lane_keeps_the_others() {
    let stand = Stand::new("lane-lost");
    stand.report(&[ON, NEXT], 40.0);
    let mut view = GroupView::all(&stand.app).remove(0);
    view.cells.iter_mut().find(|cell| cell.cell == NEXT).unwrap().card = Some(1);
    let mut swap = stand.swap();
    swap.keep_to(&view, 1_000.0, true);
    assert!(matches!(&swap.lanes[&1].phase, SwapPhase::Leaving { from, .. } if from == NEXT));
    assert_eq!(holder_ids(&swap.lanes[&0]), [ON]);
    assert_eq!(swap.lanes[&0].phase, SwapPhase::Steady);
}

#[test]
fn a_group_switched_off_drains_its_residents_in_order() {
    let stand = Stand::new("two-off");
    stand.report(&[ON, NEXT], 40.0);
    stand.proxy(&[]);
    stand.tick();
    stand.switch(false).unwrap();
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Leaving { ref from, .. } if from == ON));
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    assert_eq!(holder_ids(&stand.lane()), [NEXT]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Leaving { ref from, .. } if from == NEXT));
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {NEXT}")]);
    assert!(stand.lane().holders.is_empty());
}

#[test]
fn a_group_started_on_its_card_takes_the_next_of_its_assemblies() {
    let stand = Stand::measured_pair("join", 1_000.0);
    stand.proxy(&[]);
    stand.tick();
    // Room for the start of NEXT, and for the MiB that each of the two takes more as it answers (`measure`).
    stand.report_with_card(&[ON], 40.0, Some(8_194.0));
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 1, None)]);
    let said = cards::said(&stand, &stand.group(), NEXT);
    assert_eq!(said["waits"], json!({"reason": "free", "card": 0, "expectSeconds": 30.0}));
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, ref from, .. } if to == NEXT && from.is_empty()));
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Held));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    stand.ready();
    stand.tick();
    assert_eq!(holder_ids(&stand.lane()), [ON, NEXT]);
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Open));
}

#[test]
fn the_second_start_is_one_at_a_pass() {
    let stand = Stand::measured_pair("one-join", 20_000.0);
    OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
    stand.measure(LONE, 8_192, 4_096);
    stand.report_with_card(&[ON], 40.0, Some(20_000.0));
    stand.proxy(&[(NEXT, Some(996.0), 0, None), (LONE, Some(995.0), 0, None)]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, .. } if to == LONE));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {LONE}")]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
}

#[test]
fn an_unmeasured_resident_does_not_stop_the_next() {
    let stand = Stand::new("unmeasured-resident");
    stand.measure(NEXT, 8_192, 4_096);
    stand.report_with_card(&[ON], 40.0, Some(20_000.0));
    stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, .. } if to == NEXT));
    assert_eq!(holder_ids(&stand.lane()), [ON]);
}

#[test]
fn an_idle_assembly_starts_beside_a_resident_only_when_it_fits() {
    let stand = Stand::measured_pair("idle-beside", 8_191.0);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "the GPU has one MiB less than the last run held");
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    assert!(stand.hands.done().is_empty());
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);

    // Room for the start of NEXT, and for the MiB that each of the two takes more as it answers (`measure`).
    stand.report_with_card(&[ON], 59.0, Some(8_194.0));
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "there is enough GPU memory and too little RAM");

    stand.report_with_card(&[ON], 40.0, Some(8_194.0));
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, ref from, .. } if to == NEXT && from.is_empty()));
    assert_eq!(stand.lane().idle.as_deref(), Some(NEXT), "there is room without a waiting request");
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    stand.ready();
    stand.tick();
    assert_eq!(holder_ids(&stand.lane()), [ON, NEXT]);
}

#[test]
fn the_rule_of_turns_no_longer_moves_a_steady_card() {
    let stand = Stand::measured_pair("slice-with-room", 1_000.0);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(60);
    stand.report_with_card(&[ON], 40.0, Some(20_000.0));
    stand.proxy(&[(NEXT, Some(1_050.0), 0, None), (ON, None, 1, Some(1_055.0))]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, ref from, .. } if to == NEXT && from.is_empty()));
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    assert_eq!(stand.mark(ON), rules::OnDemandState::Open);
}

#[test]
fn the_card_silences_its_oldest_silent_assembly() {
    let stand = Stand::tight_with_two_residents("oldest-quiet");
    let requests = [(ON, None, 0, Some(460.0)), (LONE, None, 1, None), (NEXT, Some(1_059.0), 0, None)];
    stand.proxy(&requests);
    stand.tick();
    assert!(matches!(
        stand.lane().phase,
        SwapPhase::Draining { ref from, ref to, why: YieldWhy::NoRoom, .. } if *from == [ON] && to == NEXT
    ));
    let (group, open) = (stand.group(), rules::OnDemandState::Open);
    assert_eq!(stand.mark(LONE), open);
    assert_eq!(cards::said(&stand, &group, ON)["waits"]["reason"], "leaving");
    let waits = cards::said(&stand, &group, NEXT)["waits"].clone();
    assert_eq!((waits["reason"].clone(), waits["why"].clone()), (json!("draining"), json!("no-room")));
    stand.pass(1);
    stand.proxy(&requests);
    stand.tick();
    assert!(matches!(
        stand.lane().phase,
        SwapPhase::Starting { ref to, ref from, asked: false, .. } if to == NEXT && *from == [ON]
    ));
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    assert_eq!(holder_ids(&stand.lane()), [LONE]);
    assert_eq!(stand.mark(LONE), open);
}

#[test]
fn a_card_after_a_stop_waits_for_measured_memory_then_starts_once() {
    let stand = Stand::awaiting_card("returning-vram");
    stand.pass(2);
    stand.report_with_card(&[], 10.0, Some(31_000.0));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "the retry is not due yet");
    stand.pass(1);
    stand.report(&[], 10.0);
    stand.tick();
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "missing VRAM is not proof of release");
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.pass(3);
    stand.report_with_card(&[], 10.0, Some(21_342.0));
    stand.tick();
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Ready(None));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open);
}

#[test]
fn controller_and_scout_share_one_vram_retry_budget() {
    let stand = Stand::awaiting_card("one-budget");
    for _ in 1..19 {
        stand.pass(3);
        stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
        stand.report_with_card(&[], 10.0, Some(717.0));
        stand.tick();
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
    }
    stand.pass(3);
    stand.report_with_card(&[], 10.0, Some(31_000.0));
    stand.hands.0.starts.lock().unwrap().push_back(Err("VRAM still busy".into()));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Failed("VRAM still busy".into()));
}

#[test]
fn a_card_after_a_stop_does_not_start_for_a_cancelled_waiter() {
    let stand = Stand::awaiting_card("cancel-while-waiting");
    stand.pass(3);
    stand.report_with_card(&[], 10.0, Some(31_000.0));
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    assert!(!stand.lane().moving().contains(&NEXT));
}

#[test]
fn a_card_after_a_stop_rechecks_machine_ram_before_starting() {
    let stand = Stand::awaiting_card("ram-while-waiting");
    stand.pass(3);
    stand.report_with_card(&[], 60.0, Some(31_000.0));
    stand.tick();
    assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(words) if words.contains("GiB of RAM")));
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

#[test]
fn a_fresh_report_can_refuse_a_start_after_the_stop() {
    let stand = Stand::tight_with_two_residents("room-did-not-return");
    let requests = [(ON, None, 0, Some(460.0)), (LONE, None, 1, None), (NEXT, Some(1_059.0), 0, None)];
    stand.proxy(&requests);
    stand.tick();
    stand.pass(1);
    stand.proxy(&requests);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.pass(3);
    stand.report_with_card(&[LONE], 40.0, Some(1_000.0));
    stand.tick();
    for _ in 1..20 {
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
        stand.pass(3);
        stand.report_with_card(&[LONE], 40.0, Some(1_000.0));
        stand.proxy(&requests);
        stand.tick();
    }
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "the reported VRAM is still too small");
    assert_eq!(holder_ids(&stand.lane()), [LONE]);
    assert_eq!(stand.mark(LONE), rules::OnDemandState::Open);
    let rules::OnDemandState::Failed(words) = stand.mark(NEXT) else { panic!("expected a refusal") };
    assert_eq!(words, format!("{NEXT} needs 8.0 GiB of VRAM as its last start took, and GPU 0 has 1.0 GiB free"));
}

#[test]
fn a_stale_proxy_reading_silences_nobody() {
    let stand = Stand::tight_with_two_residents("stale-proxy");
    stand.proxy(&[(ON, None, 0, Some(460.0)), (LONE, None, 1, None), (NEXT, Some(1_059.0), 0, None)]);
    stand.pass(16);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    assert_eq!(holder_ids(&stand.lane()), [ON, LONE]);
    assert!(stand.hands.done().is_empty());
}

#[test]
fn the_waiting_one_hears_why_it_waits() {
    let stand = Stand::tight_with_two_residents("why-no-room");
    stand.proxy(&[(ON, None, 1, None), (LONE, None, 1, None), (NEXT, Some(1_059.0), 0, None)]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    let said = cards::said(&stand, &stand.group(), NEXT);
    assert_eq!(said["waits"]["reason"], "no-room");
    assert_eq!(said["waits"]["card"], 0);
    assert!(said["waits"].get("sliceEndsAt").is_none());
    assert!(stand.hands.done().is_empty());
}

#[test]
fn a_resident_s_queued_request_protects_it_without_a_timestamp() {
    let stand = Stand::tight_with_two_residents("undated-queue");
    let on = stand.output(ON);
    stand.proxy_state(&json!({"time": stand.clock.epoch(), "agents": {"client-a": {"active": [
        {"routedOutputId": on, "phase": "queued"},
        {"routedOutputId": stand.output(LONE), "phase": "streaming"},
        {"routedOutputId": stand.output(NEXT), "phase": "queued", "queue": {"since": 1_059.0}}
    ], "recent": [{"routedOutputId": on, "finishedAt": 460.0}]}}}));
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    assert_eq!(cards::said(&stand, &stand.group(), ON)["queue"]["waiting"], 1);
    assert_eq!(stand.mark(ON), rules::OnDemandState::Open);
    assert!(stand.hands.done().is_empty());
}

#[test]
fn no_more_than_one_is_silenced_in_one_pass() {
    let stand = Stand::tight_with_two_residents("two-waiting");
    let config = json!({"MODEL_FILE": "proton/last.gguf", "MODEL_NAME": "sierra-last"});
    ServerCells::of(&stand.app).fixture_slot("hotel", LAST, Some(&config), None, None).unwrap();
    OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LAST})).unwrap();
    stand.measure(LAST, 8_192, 4_096);
    stand.report_with_card(&[ON, LONE], 40.0, Some(1_000.0));
    let requests = [
        (ON, None, 0, Some(460.0)),
        (LONE, None, 0, Some(600.0)),
        (NEXT, Some(1_050.0), 0, None),
        (LAST, Some(1_055.0), 0, None),
    ];
    stand.proxy(&requests);
    stand.tick();
    assert_eq!(stand.swap().lanes.values().filter(|lane| matches!(lane.phase, SwapPhase::Draining { .. })).count(), 1);
    assert_eq!(stand.mark(LONE), rules::OnDemandState::Open);
    assert_eq!(cards::said(&stand, &stand.group(), LAST)["waits"]["first"], NEXT);
    stand.pass(1);
    stand.proxy(&requests);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    assert_eq!(stand.mark(LONE), rules::OnDemandState::Open);
}

#[test]
fn two_passes_decide_the_same_victim() {
    let stand = Stand::tight_with_two_residents("stable-victim");
    stand.proxy(&[(LONE, None, 0, Some(460.0)), (ON, None, 0, Some(460.0)), (NEXT, Some(1_059.0), 0, None)]);
    stand.tick();
    let phase = stand.lane().phase;
    assert!(matches!(phase, SwapPhase::Draining { ref from, .. } if *from == [ON]));
    stand.tick();
    assert_eq!(stand.lane().phase, phase);
    assert!(stand.hands.done().is_empty());
}

#[test]
fn an_idle_start_absent_from_proxy_history_makes_room_for_a_waiting_request() {
    let stand = Stand::measured_pair("idle-no-history", 1_000.0);
    let waiting = [(NEXT, Some(995.0), 0, None)];
    stand.proxy(&waiting);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    stand.pass(60);
    stand.proxy(&waiting);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { from, to, .. } if from == [ON] && to == NEXT));
    assert!(stand.hands.done().is_empty());
    stand.pass(1);
    stand.proxy(&waiting);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.pass(3);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
}

#[test]
fn a_resident_gives_up_its_place_when_the_next_needs_it() {
    let stand = Stand::measured_pair("share-swap", 1_000.0);
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 0, Some(980.0))]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "a resident keeps its place for at least the slice");
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Held));
    stand.pass(60);
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 0, Some(980.0))]);
    stand.tick();
    assert!(
        matches!(stand.lane().phase, SwapPhase::Draining { ref from, ref to, why: YieldWhy::NoRoom, .. } if *from == [ON] && to == NEXT)
    );
    assert_eq!(stand.mark(ON), rules::OnDemandState::Held, "held: its new requests wait in its queue");
    stand.tick();
    assert_eq!(
        stand.hands.done(),
        Vec::<String>::new(),
        "negative: no stop while the proxy's last word is from before the hold — a request let in meanwhile is not in it"
    );
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
    let stopped_at = stand.app.now();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    assert_eq!(stand.swap().yielded.get(ON), Some(&(0, stopped_at)));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "negative: the start waits for the card's memory to come back");
    stand.hands.0.starts.lock().unwrap().push_back(Err("only 0.3 GiB VRAM is free on GPU 0".to_string()));
    stand.pass(3);
    stand.tick();
    stand.pass(3);
    stand.tick();
    assert_eq!(
        stand.hands.done(),
        [format!("stop {ON}"), format!("start {NEXT}"), format!("start {NEXT}")],
        "asked again while the card was still taken"
    );
    stand.tick();
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "negative: started is not ready");
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Ready(None));
    stand.pass(1);
    stand.tick();
    let swap = stand.swap();
    let lane = stand.lane();
    assert_eq!((&lane.phase, holder_ids(&lane)), (&SwapPhase::Steady, vec![NEXT]));
    assert_eq!((stand.mark(NEXT), stand.mark(ON)), (rules::OnDemandState::Open, rules::OnDemandState::Held));
    let said = swap.history.back().unwrap().clone();
    assert_eq!((said["from"].clone(), said["to"].clone(), said["seconds"].clone()), (json!(ON), json!(NEXT), json!(8.0)));
    stand.proxy(&[]);
    let done = stand.hands.done();
    for _ in 0..2 {
        stand.pass(1);
        stand.tick();
        let lane = stand.lane();
        assert_eq!((&lane.phase, holder_ids(&lane)), (&SwapPhase::Steady, vec![NEXT]));
        assert_eq!(stand.hands.done(), done, "two passes without a new report ask for no further action");
        assert_eq!(stand.swap().yielded.get(ON), Some(&(0, stopped_at)));
    }

    stand.pass(1);
    stand.report_with_card(&[NEXT], 40.0, Some(9_000.0));
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, ref from, .. } if to == ON && from.is_empty()));
    assert_eq!(stand.lane().idle.as_deref(), Some(ON), "the new report confirms room for the stopped assembly");
    assert!(!stand.hands.done().iter().any(|done| done.contains(LONE)), "an assembly of no group is never stopped nor started");
}

#[test]
fn a_resident_keeps_its_place_while_it_answers_and_drains_only_after() {
    let stand = Stand::measured_pair("drain", 1_000.0);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 1, None)]);
    stand.tick();
    stand.pass(70);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 1, None)]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "an expired slice does not make a busy resident yield");
    for _ in 0..3 {
        stand.pass(5);
        stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 1, None)]);
        stand.tick();
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: an answer that runs is never cut");
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 0, Some(1_085.0))]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "its answer ended 1 s ago: its agent's pause of 10 s runs (issue #744)");
    stand.pass(9);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 0, Some(1_085.0))]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { ref from, .. } if *from == [ON]));
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 1, Some(1_085.0))]);
    stand.tick();
    assert!(stand.hands.done().is_empty(), "an answer started before the proxy read the hold can finish");
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 0, Some(1_097.0))]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "its answer done, the card goes");
}

#[test]
fn a_resident_with_a_queue_keeps_its_place_even_after_its_slice() {
    let stand = Stand::measured_pair("keep", 1_000.0);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, Some(999.0), 0, Some(999.0))]);
    stand.tick();
    stand.pass(60);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, Some(1_059.0), 0, Some(1_058.0))]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "its queued request protects it after the slice");
    stand.pass(5);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 0, Some(1_058.0))]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "its queue is gone, but its agent had its answer 7 s ago (issue #744)");
    stand.pass(3);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 0, Some(1_058.0))]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { ref from, .. } if *from == [ON]));
}

#[test]
fn a_resident_gives_its_place_up_only_after_its_agent_s_pause() {
    // Issue #744: the group waits its 10 s for the resident's agent after its last answer, its slice over or not.
    let stand = Stand::measured_pair("agent-pause", 1_000.0);
    stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
    stand.tick();
    stand.pass(60);
    let answered = stand.app.now() - 2.0;
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 0, Some(answered))]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "its slice is over, but its agent had its answer 2 s ago");
    stand.pass(7);
    stand.report_with_card(&[ON], 40.0, Some(1_000.0));
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 0, Some(answered))]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "9 s of quiet");
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 0, Some(answered))]);
    stand.tick();
    assert!(
        matches!(stand.lane().phase, SwapPhase::Draining { ref from, ref to, .. } if *from == [ON] && to == NEXT),
        "10 s of quiet"
    );
}

#[test]
fn a_group_that_waits_for_nobody_gives_the_card_up_as_the_answer_ends() {
    let stand = Stand::measured_pair("no-pause", 1_000.0);
    OnDemandGroups::of(&stand.app).change(&json!({"groupId": stand.group(), "waitSeconds": 0})).unwrap();
    stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
    stand.tick();
    stand.pass(60);
    stand.report_with_card(&[ON], 40.0, Some(1_000.0));
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 0, Some(stand.app.now()))]);
    stand.tick();
    assert!(
        matches!(stand.lane().phase, SwapPhase::Draining { ref from, .. } if *from == [ON]),
        "negative of the pause: 0 waits for nothing"
    );
}

#[test]
fn a_different_machine_cannot_confirm_the_start_it_refused() {
    let stand = Stand::new("other-start");
    stand.report_with_card(&[], 10.0, None);
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    let why = rules::AppError::with_status("other machine", 502).said("driverOtherMachine", [("other", "Lab")]);
    *stand.hands.0.refusal.lock().unwrap() = Some(why);
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Ready(None));
    stand.tick();
    stand.tick();
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Failed("other machine".into()));
    assert_eq!(stand.hands.looks(), 0);
}

#[test]
fn a_start_that_fails_tells_the_waiting_requests_why_and_the_group_may_try_again() {
    for (case, free_mib) in [("first-start", None), ("measured-exact-fit", Some(8_192.0))] {
        let stand = Stand::new(case);
        if free_mib.is_some() {
            stand.measure(NEXT, 8_192, 4_096);
        }
        stand.report_with_card(&[], 10.0, free_mib);
        stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
        stand.hands.0.starts.lock().unwrap().push_back(Err("the model file is not there".to_string()));
        stand.tick();
        stand.tick();
        assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "{case}: a waiting request starts on a free card");
        let failed = rules::OnDemandState::Failed("the model file is not there".to_string());
        assert_eq!(stand.mark(NEXT), failed, "{case}: the waiting request hears the refusal");
        stand.pass(10);
        stand.proxy(&[(NEXT, Some(1_005.0), 0, None)]);
        stand.tick();
        assert_eq!(stand.mark(NEXT), failed, "{case}: a request that comes in its 30 s hears it too");
        assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "{case}: no restart while the refusal is shown");
        stand.pass(21);
        stand.proxy(&[]);
        stand.tick();
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "{case}: its failure said, its requests wait again");
        assert_eq!(
            cards::said(&stand, &stand.group(), NEXT)["waits"]["error"],
            "the model file is not there",
            "{case}: the reason stays visible after requests can wait again"
        );

        stand.hands.0.starts.lock().unwrap().push_back(Err("the model could not be loaded".to_string()));
        stand.pass(1);
        stand.report_with_card(&[], 10.0, free_mib);
        stand.proxy(&[(NEXT, Some(1_032.0), 0, None)]);
        stand.tick();
        stand.tick();
        assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"]["error"], "the model could not be loaded");

        stand.pass(31);
        stand.report_with_card(&[], 10.0, free_mib);
        stand.proxy(&[(NEXT, Some(1_063.0), 0, None)]);
        stand.tick();
        stand.tick();
        assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"]["error"], "the model could not be loaded");
        stand.pass(1);
        stand.report_with_card(&[NEXT], 10.0, free_mib);
        stand.tick();
        assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"]["error"], "the model could not be loaded");
        *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Ready(None));
        stand.tick();
        let ready = cards::said(&stand, &stand.group(), NEXT);
        assert_eq!(ready["mark"], "open");
        assert!(ready["waits"].is_null());
    }
}

#[test]
fn an_engine_failure_after_the_scout_accepts_the_start_keeps_the_cell_closed() {
    let stand = Stand::new("engine-failed");
    stand.measure(NEXT, 31_962, 4_096);
    stand.report_with_card(&[], 10.0, Some(32_202.0));
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
    assert!(holder_ids(&stand.lane()).is_empty());

    let words = "the engine ran out of memory";
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed(words.to_string()));
    stand.tick();
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Failed(words.to_string()));
    assert!(holder_ids(&stand.lane()).is_empty());
    let swap = stand.swap();
    let history = swap.history.back().unwrap();
    assert_eq!(history["error"], words);
    assert!(history["failedAt"].is_number());
    assert!(history.get("readyAt").is_none());
}

#[test]
fn a_scout_failure_is_used_only_when_the_group_has_no_refusal_and_the_run_is_current() {
    let stand = Stand::new("scout-failure");
    let id = stand.group();
    let waits = || cards::said(&stand, &id, NEXT)["waits"].clone();
    let report_failure = || {
        let node = json!({"id": NEXT, "running": false, "phase": "error", "lastError": "the engine exited"});
        stand.report_nodes(vec![node], 10.0, None);
    };
    stand.pass(1);
    report_failure();
    assert_eq!(waits(), json!({"reason": "failed", "error": "the engine exited"}));
    stand.app.on_demand.swaps().get_mut(&id).unwrap().record_failure(NEXT, "not enough VRAM".to_string(), stand.app.now());
    assert_eq!(waits(), json!({"reason": "failed", "error": "not enough VRAM", "retryAt": stand.app.now_whole() + 30}));

    stand.switch(false).unwrap();
    assert!(waits().is_null());
    stand.switch(true).unwrap();
    stand.pass(1);
    report_failure();
    assert!(waits().is_null(), "repeating the old report does not bring back the refusal");

    stand.report(&[], 10.0);
    stand.pass(1);
    report_failure();
    assert_eq!(waits()["error"], "the engine exited", "a new failed run can be shown");
    stand.pass(1);
    stand.measure(NEXT, 8_192, 4_096);
    assert!(waits().is_null(), "the next run is ready in the report");
}

#[test]
fn changing_the_card_and_taking_an_assembly_out_clear_its_refusal() {
    let stand = cards::stand("forget-failure");
    let id = cards::group(&stand, 0, &[cards::SMALL]);
    stand.app.on_demand.swaps().get_mut(&id).unwrap().record_failure(cards::SMALL, "no memory".to_string(), stand.app.now());
    let groups = OnDemandGroups::of(&stand.app);
    groups.change(&json!({"groupId": id, "sliceMinutes": 2})).unwrap();
    assert_eq!(cards::said(&stand, &id, cards::SMALL)["waits"]["error"], "no memory");
    groups.change(&json!({"groupId": id, "cards": [1]})).unwrap();
    assert!(cards::said(&stand, &id, cards::SMALL)["waits"].is_null());
    stand.app.on_demand.swaps().get_mut(&id).unwrap().record_failure(cards::SMALL, "no memory".to_string(), stand.app.now());
    groups.remove(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
    assert!(stand.app.on_demand.swap_of(&id).failed.is_empty());
}

#[test]
fn a_start_the_machine_s_memory_cannot_hold_is_refused_in_words() {
    let stand = Stand::new("ram");
    let ready = json!({"at": 900, "healthSeconds": 42.6, "vramMiB": [{"card": 0, "mib": 31_000}], "ramMiB": 50_000});
    let node = json!({"id": NEXT, "running": true, "phase": "running", "pid": 8, "uptimeSec": 30, "ready": ready});
    let payload = json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": [{"index": 0, "name": "RTX"}], "llamaNodes": [node]});
    FleetReads::of(&stand.app).record(&payload, false).unwrap();
    // The memory is another's, not the card: an assembly of no group running on the card would hold it (issue #333), and nothing starts.
    stand.report(&[], 50.0);
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: nothing is started that the memory cannot hold");
    let rules::OnDemandState::Failed(words) = stand.mark(NEXT) else { panic!("refused") };
    assert_eq!(
        words,
        format!(
            "{NEXT} needs 48.8 GiB of RAM as its last start took, and hotel has 12.0 GiB free once 2.0 GiB is kept for the machine"
        ),
        "the reserve of issue #316 is kept: 14 GiB free is 12 to give"
    );
}

#[test]
fn a_proxy_that_says_nothing_decides_nothing() {
    let stand = Stand::new("no-proxy");
    stand.report(&[], 10.0);
    stand.tick();
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::<String>::new()));
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    stand.pass(20);
    stand.tick();
    stand.pass(1);
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: a stale word of the proxy is no word");
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "a fresh word is");
}

/// The marks reach the file the proxy reads them from: the routers' outputs in its settings, written by the switch's own hands. On
/// 2026-11-30 the output's normalizer let the mark fall on its way in: the switch decided, the API said `held`, and the proxy refused
/// the request as of a stopped model. A report has the outputs written on a thread of its own, and the switch writes no marks that one
/// said already (#755): that thread ends while the group is off, so the words read here are the switch's own.
#[test]
fn the_marks_reach_the_settings_the_proxy_reads() {
    let stand = Stand::new("settings");
    stand.switch(false).unwrap();
    let model = |name: &str, state: &str| json!({"id": name, "caravan": {"state": state, "copies": []}});
    let payload = json!({"host": {"id": "hotel", "name": "hotel"}, "agentUrl": "http://127.0.0.1:8092",
        "llamaNodes": [{"id": ON, "running": true, "phase": "running", "pid": 7}],
        "entryModels": [model("sierra-a", "running"), model("sierra-b", "stopped"), model("sierra-c", "stopped")]});
    FleetReads::of(&stand.app).record(&payload, false).unwrap();
    assert!(stand.app.cells_follow.idle(std::time::Duration::from_secs(10)), "the report's own write ends");
    stand.switch(true).unwrap();
    OnDemandSwitch::of(&stand.app).publish();
    let config = crate::proxies::config::ProxiesConfig::of(&stand.app).load().unwrap();
    let outputs: Vec<Value> =
        config["routers"].as_array().unwrap().iter().flat_map(|router| router["outputs"].as_array().unwrap().clone()).collect();
    let mark_of = |name: &str| outputs.iter().find(|out| out["upstreamModel"] == name).map(|out| out.get("onDemand").cloned());
    let group = GroupView::all(&stand.app)[0].group.id.clone();
    assert_eq!(mark_of("sierra-a"), Some(Some(json!({"group": group, "state": "open"}))), "on the card");
    assert_eq!(mark_of("sierra-b"), Some(Some(json!({"group": group, "state": "held"}))), "off the card: its requests wait");
    assert_eq!(mark_of("sierra-c"), Some(None), "negative: an assembly of no group carries no mark");
}

impl Stand {
    fn group(&self) -> String {
        GroupView::all(&self.app)[0].group.id.clone()
    }

    fn switch(&self, on: bool) -> Result<Value, rules::AppError> {
        OnDemandGroups::of(&self.app).switch(&json!({"groupId": self.group(), "on": on}))
    }

    fn ready(&self) {
        *self.hands.0.ready.lock().unwrap() = Some(Readiness::Ready(None));
    }
}

/// Issue #333, the owner's decision of 2026-11-30: «когда активирую группу — она занимает карту/карты, которые в ней указаны». No
/// request needed: the first assembly in the group's order goes on its free cards, and keeps them while nobody else waits.
#[test]
fn a_group_switched_on_takes_its_free_cards_with_no_request_and_keeps_them() {
    let stand = Stand::new("idle");
    stand.report(&[], 10.0);
    stand.proxy(&[]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}")], "the first of the group, in the order its assemblies joined");
    stand.ready();
    stand.pass(1);
    stand.tick();
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    for _ in 0..5 {
        stand.pass(60);
        stand.report(&[ON], 40.0);
        stand.proxy(&[]);
        stand.tick();
    }
    assert_eq!(
        stand.hands.done(),
        [format!("start {ON}")],
        "negative: nobody waits, the holder stays — no assembly turns for nobody"
    );
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Held));
}

/// A start for nobody goes by its machine's word: a machine not heard for longer than its reports' life may run an assembly of the group
/// already, and a second would go beside it.
#[test]
fn a_group_switched_on_takes_no_card_its_machine_has_not_said_free_lately() {
    let stand = Stand::new("idle-silent");
    stand.report(&[], 10.0);
    stand.pass(stand.app.paths.host_report_ttl as u64 + 1);
    stand.proxy(&[]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: a silent machine's free cards are not known free");
    stand.report(&[], 10.0);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}")], "heard again, the group takes them");
}

/// A start with no request that fails is not tried again for nobody every half a minute: the next one of the group is, and then
/// nothing until a request comes or the group is switched off and on.
#[test]
fn an_idle_start_that_fails_is_not_tried_again_for_nobody() {
    let stand = Stand::new("idle-broken");
    stand.report(&[], 10.0);
    stand.proxy(&[]);
    stand
        .hands
        .0
        .starts
        .lock()
        .unwrap()
        .extend([Err("the model file is not there".to_string()), Err("nor this one".to_string())]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    stand.tick();
    assert_eq!(stand.hands.done().len(), 1, "negative: after a start that failed, the machine's next word first");
    stand.pass(1);
    stand.report(&[], 10.0);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}"), format!("start {NEXT}")], "each tried once, in the group's order");
    for _ in 0..3 {
        stand.pass(40);
        stand.report(&[], 10.0);
        stand.proxy(&[]);
        stand.tick();
    }
    assert_eq!(stand.hands.done().len(), 2, "negative: after the retry delay neither is started again for nobody");
    assert_eq!(cards::said(&stand, &stand.group(), ON)["waits"]["error"], "the model file is not there");
    stand.proxy(&[(NEXT, Some(1_100.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done().last(), Some(&format!("start {NEXT}")), "a request still starts it by the rule");
    stand.ready();
    stand.pass(1);
    stand.tick();
    assert!(
        stand.swap().idle_refused.contains(ON) && !stand.swap().idle_refused.contains(NEXT),
        "the one that came is tried again"
    );
    stand.switch(false).unwrap();
    assert!(stand.swap().failed.is_empty());
    stand.switch(true).unwrap();
    assert!(cards::said(&stand, &stand.group(), ON)["waits"].is_null());
    assert!(stand.swap().idle_refused.is_empty(), "switched on anew, every one is tried again");
}

/// Switched off, the group gives its cards up: the assembly on them is held, its answer ends, and it stops; the requests to its
/// assemblies hear at once that the group is off, and nothing comes onto the cards.
#[test]
fn a_group_switched_off_gives_its_cards_up_once_the_answers_end() {
    let stand = Stand::new("off");
    stand.proxy(&[(ON, None, 1, None)]);
    stand.tick();
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    stand.switch(false).unwrap();
    stand.pass(1);
    stand.proxy(&[(ON, None, 1, None)]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Leaving { ref from, .. } if from == ON));
    let off = rules::OnDemandState::Off(format!(
        "the on-demand group {} is off: its assemblies take no card until it is switched on",
        stand.group()
    ));
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (off.clone(), off), "its requests hear why at once, and wait for nothing");
    for _ in 0..3 {
        stand.pass(5);
        stand.proxy(&[(ON, None, 1, None)]);
        stand.tick();
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: an answer that runs is never cut");
    stand.pass(1);
    stand.proxy(&[(ON, None, 0, Some(1_015.0)), (NEXT, Some(1_015.0), 0, None)]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "its answer done, it stops");
    for _ in 0..3 {
        stand.pass(5);
        stand.proxy(&[(NEXT, Some(1_015.0), 0, None)]);
        stand.tick();
    }
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "negative: a group switched off starts nothing, a request or none");
    assert_eq!((stand.lane().phase, stand.lane().holders), (SwapPhase::Steady, Vec::new()));
    assert_eq!(stand.swap().history.back().unwrap()["off"], json!(true), "the journal says why it stopped");
}

#[test]
fn a_group_switched_on_again_before_its_assembly_stopped_keeps_it() {
    let stand = Stand::new("off-on");
    stand.proxy(&[(ON, None, 1, None)]);
    stand.tick();
    stand.switch(false).unwrap();
    stand.pass(1);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Leaving { .. }));
    stand.switch(true).unwrap();
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(
        (stand.lane().phase, stand.hands.done()),
        (SwapPhase::Steady, Vec::<String>::new()),
        "negative: no stop and start again"
    );
    assert_eq!(stand.mark(ON), rules::OnDemandState::Open);
}

/// The owner, 2026-11-30: «чужую сборку караван не трогает … ждёт моей руки». An assembly of no group on the cards of a group switched
/// on, which its machine's report finds on no card — not known to be on the group's, so the operator's to stop (issue #355) —, stops
/// nothing and starts nothing; the requests wait, and hear which assembly holds the cards; once the operator stops it, the group takes
/// the cards.
#[test]
fn an_assembly_of_no_group_on_the_cards_holds_the_group_until_the_operator_stops_it() {
    let stand = Stand::new("held");
    stand.report(&[LONE], 10.0);
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    for _ in 0..3 {
        stand.tick();
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: neither the other stopped nor a start that would meet it");
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "its requests wait: the operator may free the cards");
    assert_eq!(
        cards::said(&stand, &stand.group(), NEXT)["waits"],
        json!({"reason": "held", "heldBy": [{"cellId": LONE, "name": "sierra-c", "cards": [0], "barred": barred_words(&stand),
            "stopping": false}]}),
        "the wait says which assembly holds which card"
    );
    stand.report(&[], 10.0);
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "the cards free, the one that waited goes on them");
}

/// A card an assembly of no group holds beside a resident of the group is shared with nobody meanwhile (issue #333): no other joins them,
/// though there is room for it, and the resident leaves for nobody. Once the operator stopped it the card goes by the ordinary rule.
#[test]
fn a_card_an_assembly_of_no_group_holds_beside_a_resident_is_shared_with_nobody() {
    for (free, then) in [(20_000.0, format!("start {NEXT}")), (1_000.0, format!("stop {ON}"))] {
        let stand = Stand::measured_pair("held-beside-a-resident", free);
        let said = |up: &[&str]| {
            stand.report_with_card(up, 40.0, Some(free));
            for _ in 0..3 {
                stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
                stand.tick();
                stand.pass(1);
            }
        };
        said(&[ON, LONE]);
        stand.pass(60);
        said(&[ON, LONE]);
        assert_eq!(stand.hands.done(), Vec::<String>::new(), "{free} MiB are free, and LONE holds the card");
        said(&[ON]);
        assert_eq!(stand.hands.done(), [then], "negative: {free} MiB are free, and LONE is gone");
    }
}

/// The words of `LONE` on the one card of the stand's group switched on (issue #355).
fn barred_words(stand: &Stand) -> String {
    format!(
        "{LONE} «sierra-c» runs on GPU 0, which the on-demand group {} holds while it is on: it came there past the group's rule — its machine did not hear the controller, or its scout is older than the rule — and takes no requests until it is stopped or the group is switched off",
        stand.group()
    )
}

/// Issue #355, the acceptance for a scout that knows no group — older than the rule, or one that did not hear its controller: it
/// started an assembly of no group on the card of a group switched on. The controller lets no request through to it: the mark of its
/// output says why, to the proxy and on the group's list, and the journal says it once. Its machine's report finds it on no card, so the
/// controller does not stop it (`stopping`: the owner's exception to #333 asks that word): the operator does. Switched off, the group
/// holds no card, and the assembly's requests go as before.
#[test]
fn an_assembly_a_scout_started_past_the_rule_on_a_card_of_a_group_switched_on_takes_no_requests() {
    let stand = Stand::new("barred");
    let model = |name: &str, state: &str| json!({"id": name, "caravan": {"state": state, "copies": []}});
    let heard = |state: &str| {
        let payload = json!({"host": {"id": "hotel", "name": "hotel"}, "agentUrl": "http://127.0.0.1:8092",
            "gpus": [{"index": 0, "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607}],
            "cpu": {"ram": {"usedGb": 10.0, "totalGb": 64}},
            "llamaNodes": [{"id": LONE, "running": true, "phase": "running", "pid": 7}],
            "entryModels": [model("sierra-a", "stopped"), model("sierra-b", "stopped"), model("sierra-c", state)]});
        FleetReads::of(&stand.app).record(&payload, false).unwrap();
    };
    heard("running");
    stand.proxy(&[]);
    for _ in 0..3 {
        stand.tick();
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: found on no card, it is not known to be on the group's");
    let lone = crate::fleet::machine_models::MachineOutputs::output_id("hotel", "sierra-c");
    let marks = OnDemandSwitch::of(&stand.app).marks();
    let mark = OnDemandMark::read(&json!({"onDemand": marks.get(&lone).cloned().unwrap_or(Value::Null)}));
    assert_eq!(
        mark.map(|mark| mark.state),
        Some(rules::OnDemandState::Failed(barred_words(&stand))),
        "a request to it hears why at once, and is not let through to the group's card"
    );
    // The test's hands wrote nothing: the switch's own write the marks to the proxy's settings.
    assert!(stand.app.cells_follow.idle(std::time::Duration::from_secs(10)), "the report's own write ends");
    stand.app.outputs.wrote(BTreeMap::new(), &[], stand.app.now());
    OnDemandSwitch::of(&stand.app).publish();
    let config = crate::proxies::config::ProxiesConfig::of(&stand.app).load().unwrap();
    let outputs: Vec<Value> =
        config["routers"].as_array().unwrap().iter().flat_map(|router| router["outputs"].as_array().unwrap().clone()).collect();
    let written = outputs.iter().find(|out| out["upstreamModel"] == "sierra-c").and_then(|out| out.get("onDemand").cloned());
    assert_eq!(
        written,
        Some(json!({"group": stand.group(), "state": "failed", "why": barred_words(&stand)})),
        "the proxy reads it"
    );
    let listed = OnDemandGroups::of(&stand.app).list("").unwrap();
    assert_eq!(listed["groups"][0]["heldBy"][0]["barred"], json!(barred_words(&stand)), "the operator reads it on the group");

    stand.switch(false).unwrap();
    heard("running");
    assert!(
        !OnDemandSwitch::of(&stand.app).marks().contains_key(&lone),
        "negative: a group switched off holds no card — the assembly held it before, and its requests go as before"
    );
}

/// Issue #355, the owner's exception to #333 of 2026-12-01: «разрешено останавливать чужую сборку только если она находится на
/// видеокарте включённой группы». A scout that did not hear its controller started an assembly of no group on the card of a group
/// switched on, and its machine finds it there: the controller stops it as the board's Stop would — once the answers the proxy let in
/// before its mark end, and once: not again before its machine reports it there anew. The card free, the group takes it.
#[test]
fn an_assembly_its_machine_finds_on_the_card_of_a_group_switched_on_is_stopped_once_its_answers_end() {
    let stand = Stand::new("evict");
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(
        stand.hands.done(),
        Vec::<String>::new(),
        "negative: the proxy's word is from before the mark — a request it let in meanwhile is not in it"
    );
    stand.pass(1);
    stand.proxy(&[(LONE, None, 1, None)]);
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: an answer that runs is never cut");
    stand.pass(1);
    stand.proxy(&[(LONE, None, 0, Some(1_001.5))]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")], "its answer done, the controller stops it");
    for _ in 0..3 {
        stand.pass(20);
        stand.proxy(&[]);
        stand.tick();
    }
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")], "negative: not asked again before its machine reports it anew");
    stand.report(&[], 10.0);
    stand.proxy(&[]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {LONE}"), format!("start {ON}")], "the card free, the group takes it");
}

/// A stop its machine refused is asked again once the machine has reported it there anew, and not within half a minute of the last.
#[test]
fn a_refused_stop_of_an_assembly_past_the_rule_is_asked_again_after_its_machine_s_next_report() {
    let stand = Stand::new("evict-refused");
    stand.hands.0.stops.lock().unwrap().push_back(Err("the scout did not answer".to_string()));
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")]);
    stand.pass(31);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done().len(), 1, "negative: not before its machine reports it there anew");
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {LONE}"), format!("stop {LONE}")], "reported there anew, asked again");
    stand.pass(1);
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done().len(), 2, "negative: a report or none, not within half a minute of the last");
}

/// One that left and came back is stopped as a new one: its mark is new, and the answers the proxy let in before it are waited for again.
#[test]
fn an_assembly_past_the_rule_that_comes_back_is_stopped_anew_after_its_new_mark() {
    let stand = Stand::new("evict-again");
    let stops = || stand.hands.done().into_iter().filter(|done| done.starts_with("stop")).count();
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stops(), 1);
    stand.pass(1);
    stand.found(&[]);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(60);
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stops(), 1, "negative: the proxy's word is from before its new mark");
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stops(), 2, "stopped anew");
}

/// A stop goes by its machine's word heard lately: a machine silent past its reports' life may have stopped the assembly since, or be
/// gone.
#[test]
fn a_stop_of_an_assembly_past_the_rule_waits_for_its_machine_s_word_heard_lately() {
    let stand = Stand::new("evict-silent");
    stand.found(&[LONE]);
    stand.pass(stand.app.paths.host_report_ttl as u64 + 1);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: a silent machine's last word is not known to hold now");
    stand.found(&[LONE]);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")], "heard again, it is stopped");
}

/// The owner's «никогда … для выключенной группы»: a group switched off while the stop waits for the answers to end stops nothing, and
/// the assembly holds its cards against it as before — the operator's to stop (#333).
#[test]
fn a_group_switched_off_stops_no_assembly_of_no_group() {
    let stand = Stand::new("evict-off");
    stand.found(&[LONE]);
    stand.proxy(&[(LONE, None, 1, None)]);
    stand.tick();
    stand.switch(false).unwrap();
    for _ in 0..3 {
        stand.pass(31);
        stand.found(&[LONE]);
        stand.proxy(&[]);
        stand.tick();
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: not stopped, its answers done or not");
    let refused = stand.switch(true).unwrap_err();
    assert!(refused.message.contains("GPU 0: «sierra-c»"), "it holds the cards: {}", refused.message);
}

/// Issue #375: each assembly of the group says where a request that came now would take it, whether one waits or not, by the pass's own
/// rule — a free card, the card it is on, the card the assembly on it gives up first, nowhere for a while after its start failed, nowhere
/// while an assembly of no group holds the card, nowhere while the group is off. Never nothing: a card none is for has its reason.
#[test]
fn each_assembly_says_where_a_request_would_take_it_now() {
    let stand = Stand::new("goes");
    let goes = |cell: &str| cards::said(&stand, &stand.group(), cell)["goes"].clone();
    let at = |card: Option<u32>, reason: &str| json!({"card": card, "reason": reason});
    stand.report(&[], 10.0);
    assert_eq!((goes(ON), goes(NEXT)), (at(Some(0), "free"), at(Some(0), "free")), "nothing runs: the free GPU 0 takes either");
    stand.report(&[ON], 10.0);
    assert_eq!(
        (goes(ON), goes(NEXT)),
        (at(Some(0), "on"), at(Some(0), "busy")),
        "before any pass: its machine names one up on GPU 0, and the other would wait for it — negative: not «free» (the pass would not start it there)"
    );
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    assert_eq!((goes(ON), goes(NEXT)), (at(Some(0), "on"), at(Some(0), "busy")), "the pass's lane says the same");
    stand.report(&[], 10.0);
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(1_000.5), 0, None)]);
    stand.hands.0.starts.lock().unwrap().push_back(Err("the model file is not there".to_string()));
    stand.tick();
    assert_eq!(goes(NEXT), at(Some(0), "on"), "its start on the freed card is under way");
    stand.tick();
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Failed("the model file is not there".to_string()));
    assert_eq!(
        (goes(NEXT), goes(ON)),
        (at(None, "failed"), at(Some(0), "free")),
        "its start failed: nowhere while its failure is said"
    );
    stand.report(&[LONE], 10.0);
    assert_eq!(goes(ON), at(None, "held"), "an assembly of no group holds the only card that takes it");
    stand.switch(false).unwrap();
    assert_eq!((goes(ON), goes(NEXT)), (at(None, "off"), at(None, "off")), "the group off: nothing comes onto its cards");
}

/// Issue #317, the owner's decisions of 2026-11-30, and #454: a machine of two cards, an RTX 3090 (GPU 0, 24 GiB) and an RTX 5090 (GPU 1,
/// 32 GiB), and four assemblies, measured: Basalt, which fills the RTX 5090; a small llama.cpp set on it, which fits the RTX 3090 too; a
/// vLLM set on it, which is not moved; and a llama.cpp set on the RTX 3090, which takes 20 GiB of the machine's memory. A group holds one
/// card since #454: each test makes the groups it needs, a group a card.
mod cards {
    use super::*;

    pub const BIG: &str = "c0a1b2c40";
    pub const SMALL: &str = "c0a1b2c41";
    pub const VLLM: &str = "c0a1b2c42";
    pub const WIDE: &str = "c0a1b2c43";

    /// The machine heard, its four assemblies kept and measured; no group yet.
    pub fn stand(name: &str) -> Stand {
        let folder = TestFolder::new(&format!("switch-cards-{name}"));
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let stand = Stand { _folder: folder, app, clock, hands: TestHands::default() };
        report(&stand, &[], 10.0);
        for (cell, config) in [
            (
                BIG,
                json!({"RUNNER": "basalt", "MODEL_FILE": "sierra/Flash-Basalt", "ENV": "CUDA_VISIBLE_DEVICES=1", "MODEL_NAME": "sierra-big"}),
            ),
            (SMALL, json!({"MODEL_FILE": "proton/small.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-small"})),
            (
                VLLM,
                json!({"RUNNER": "vllm", "VLLM_MODEL": "sierra/Cosmos/", "ENV": "CUDA_VISIBLE_DEVICES=1", "MODEL_NAME": "sierra-cosmos"}),
            ),
            (WIDE, json!({"MODEL_FILE": "proton/wide.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "sierra-wide"})),
        ] {
            ServerCells::of(&stand.app).fixture_slot("hotel", cell, Some(&config), None, None).unwrap();
        }
        for (cell, card, mib, ram) in
            [(BIG, 1, 31_000, 40_960), (SMALL, 1, 9_000, 4_096), (VLLM, 1, 9_000, 4_096), (WIDE, 0, 9_000, 20_480)]
        {
            let ready = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": card, "mib": mib}], "ramMiB": ram});
            let node = json!({"id": cell, "running": true, "phase": "running", "pid": 7, "uptimeSec": 30, "ready": ready});
            FleetReads::of(&stand.app).record(&payload(vec![node], 10.0), false).unwrap();
        }
        report(&stand, &[], 10.0);
        stand
    }

    /// A group on `card` of `cells`, made and switched on by the operator (issue #460: a group is made off): its id.
    pub fn group(stand: &Stand, card: u32, cells: &[&str]) -> String {
        let body = json!({"hostId": "hotel", "cards": [card], "cellIds": cells, "sliceMinutes": 1, "waitSeconds": 10});
        let groups = OnDemandGroups::of(&stand.app);
        let id = groups.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
        groups.switch(&json!({"groupId": id, "on": true})).unwrap();
        id
    }

    pub(super) fn payload(nodes: Vec<Value>, used_gb: f64) -> Value {
        let card = |index: i64, name: &str, mib: i64| json!({"index": index, "uuid": format!("GPU-{index}"), "name": name, "memoryTotalMiB": mib});
        json!({"host": {"id": "hotel", "name": "hotel"}, "cpu": {"ram": {"usedGb": used_gb, "totalGb": 64}}, "llamaNodes": nodes,
            "gpus": [card(0, "NVIDIA GeForce RTX 3090", 24_576), card(1, "NVIDIA GeForce RTX 5090", 32_607)],
            // The fast disk this machine's groups keep their assemblies' files on (issue #303): a scout says its shelves in every report.
            "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}})
    }

    /// The machine reports now: these cells run, so much of its 64 GiB is used.
    pub fn report(stand: &Stand, running: &[&str], used_gb: f64) {
        report_with_card(stand, running, used_gb, None);
    }

    pub fn report_with_card(stand: &Stand, running: &[&str], used_gb: f64, free: Option<(usize, f64)>) {
        let nodes = running.iter().map(|cell| json!({"id": cell, "running": true, "phase": "running", "pid": 7})).collect();
        let mut payload = payload(nodes, used_gb);
        if let Some((index, mib)) = free {
            payload["gpus"][index]["memoryFreeMiB"] = json!(mib);
        }
        FleetReads::of(&stand.app).record(&payload, false).unwrap();
    }

    /// Card `card` of the group `id`.
    pub fn lane(stand: &Stand, id: &str, card: u32) -> Lane {
        stand.app.on_demand.swap_of(id).lanes.get(&card).cloned().unwrap_or_default()
    }

    pub fn placed(stand: &Stand, cell: &str) -> Value {
        stand.app.admin.read(|doc| doc["topology"]["serverSlots"][cell][OnDemandGroups::PLACED].clone())
    }

    /// The row of `cell` in the list of the group `id`.
    pub fn said(stand: &Stand, id: &str, cell: &str) -> Value {
        stand.said_group(id)["cells"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap().clone()
    }
}

/// «если модель поместится на 3090 — почему не на ней не запускаешь?» — the small assembly's group holds the free RTX 3090 and starts it
/// there, moved off the card of its settings, and Basalt keeps the RTX 5090 of its own group: two groups of one machine, a card each
/// (issue #454).
#[test]
fn a_small_assembly_goes_on_the_free_card_of_its_group_while_basalt_keeps_its_own() {
    let stand = cards::stand("small");
    let (big, small) = (cards::group(&stand, 1, &[cards::BIG]), cards::group(&stand, 0, &[cards::SMALL]));
    cards::report(&stand, &[cards::BIG], 45.0);
    stand.proxy(&[(cards::BIG, None, 1, None), (cards::SMALL, Some(995.0), 0, None)]);
    stand.tick();
    assert_eq!(holder_ids(&cards::lane(&stand, &big, 1)), [cards::BIG]);
    assert!(matches!(cards::lane(&stand, &small, 0).phase, SwapPhase::Starting { ref to, .. } if to == cards::SMALL));
    assert_eq!(cards::said(&stand, &small, cards::SMALL)["waits"]["reason"], "starting");
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {}", cards::SMALL)], "negative: Basalt is not stopped for it");
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(0), "the card it goes on is kept with it");
    let slot = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][cards::SMALL].clone());
    let started = OnDemandGroups::of(&stand.app).placed_slot(cards::SMALL, &slot);
    assert_eq!(started["config"]["DEVICE"], "CUDA0", "its start goes on the RTX 3090; its settings still say CUDA1");
    assert_eq!(slot["config"]["DEVICE"], "CUDA1");
    stand.ready();
    stand.pass(1);
    stand.tick();
    assert_eq!(holder_ids(&cards::lane(&stand, &small, 0)), [cards::SMALL]);
    assert_eq!((stand.mark(cards::SMALL), stand.mark(cards::BIG)), (rules::OnDemandState::Open, rules::OnDemandState::Open));
    assert_eq!(cards::said(&stand, &small, cards::SMALL)["card"], json!(0));
    assert_eq!(stand.app.on_demand.swap_of(&small).history.back().unwrap()["card"], json!(0), "the journal names the card");
}

/// The owner's condition of 2026-11-30: the machine's memory is one for every card, whichever group holds it (issue #454). What the small
/// assembly's last start took of it does not fit what Basalt beside it leaves less the 2 GiB of issue #316: the start is refused in
/// words, and Basalt is not touched.
#[test]
fn a_start_the_machine_s_memory_beside_basalt_cannot_hold_is_refused_in_words() {
    let stand = cards::stand("ram");
    let small = cards::group(&stand, 0, &[cards::SMALL]);
    cards::group(&stand, 1, &[cards::BIG]);
    cards::report(&stand, &[cards::BIG], 60.0);
    stand.proxy(&[(cards::BIG, None, 1, None), (cards::SMALL, Some(995.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: neither started nor Basalt stopped");
    let rules::OnDemandState::Failed(words) = stand.mark(cards::SMALL) else { panic!("refused") };
    assert_eq!(
        words,
        format!(
            "{} needs 4.0 GiB of RAM as its last start took, and hotel has 2.0 GiB free once 2.0 GiB is kept for the machine",
            cards::SMALL
        )
    );
    assert_eq!(stand.mark(cards::BIG), rules::OnDemandState::Open, "Basalt serves on");
    assert_eq!(cards::said(&stand, &small, cards::SMALL)["waits"]["reason"], "failed", "its queue says why");
}

/// Issue #454: two groups of one machine do not start at once. The machine's memory is one, and a start is weighed against the start
/// before it: the second group's waits while the first one's is under way, and goes once the first is ready.
#[test]
fn the_groups_of_one_machine_start_one_at_a_time() {
    let stand = cards::stand("one-at-a-time");
    let (big, small) = (cards::group(&stand, 1, &[cards::BIG]), cards::group(&stand, 0, &[cards::SMALL]));
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None), (cards::SMALL, Some(990.0), 0, None)]);
    stand.tick();
    assert!(matches!(cards::lane(&stand, &big, 1).phase, SwapPhase::Starting { ref to, .. } if to == cards::BIG));
    assert_eq!(cards::lane(&stand, &small, 0).phase, SwapPhase::Steady, "negative: the free RTX 3090 waits for the first start");
    stand.tick();
    stand.pass(5);
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None), (cards::SMALL, Some(990.0), 0, None)]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {}", cards::BIG)], "negative: one start at a time on the machine");
    assert_eq!(cards::said(&stand, &small, cards::SMALL)["goes"], json!({"card": 0, "reason": "free"}), "it goes there next");
    stand.ready();
    stand.pass(1);
    stand.proxy(&[(cards::SMALL, Some(990.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(
        stand.hands.done(),
        [format!("start {}", cards::BIG), format!("start {}", cards::SMALL)],
        "the first ready, the second group's start goes"
    );
}

#[test]
fn a_start_on_an_occupied_card_waits_for_its_neighbour_s_start() {
    let stand = cards::stand("one-start-beside");
    let big = cards::group(&stand, 1, &[cards::BIG]);
    let small = cards::group(&stand, 0, &[cards::SMALL, cards::WIDE]);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::SMALL][OnDemandGroups::PLACED] = json!(0));
    cards::report_with_card(&stand, &[cards::SMALL], 0.0, Some((0, 20_000.0)));
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None)]);
    stand.tick();
    assert!(matches!(cards::lane(&stand, &big, 1).phase, SwapPhase::Starting { .. }));
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None), (cards::WIDE, Some(995.0), 0, None)]);
    stand.tick();
    let lane = cards::lane(&stand, &small, 0);
    assert_eq!(lane.phase, SwapPhase::Steady);
    assert_eq!(holder_ids(&lane), [cards::SMALL]);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::BIG)]);
}

#[test]
fn the_list_counts_ram_reserved_by_a_neighbour_s_start() {
    let stand = cards::stand("wait-ram-beside");
    let big = cards::group(&stand, 1, &[cards::BIG]);
    let small = cards::group(&stand, 0, &[cards::SMALL, cards::WIDE]);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::SMALL][OnDemandGroups::PLACED] = json!(0));
    cards::report_with_card(&stand, &[cards::SMALL], 10.0, Some((0, 20_000.0)));
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None)]);
    stand.tick();
    assert!(matches!(cards::lane(&stand, &big, 1).phase, SwapPhase::Starting { .. }));
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None), (cards::WIDE, Some(995.0), 0, None)]);
    stand.tick();
    let lacks = json!([{"of": "ram", "needMiB": 20_480.0, "leftMiB": 16_384.0}]);
    let said = json!({"reason": "no-room", "card": 0, "lacks": lacks, "without": [cards::SMALL]});
    assert_eq!(
        cards::said(&stand, &small, cards::WIDE)["waits"],
        said,
        "54 GiB are free, 36 of them go to BIG, 2 are the machine's"
    );
    assert_eq!(holder_ids(&cards::lane(&stand, &small, 0)), [cards::SMALL]);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::BIG)]);
}

/// A start already in progress after a stop still counts the neighbour's pending RAM. The normal planning gate prevents this
/// overlap, so the test sets up the in-progress replacement explicitly.
#[test]
fn a_start_counts_the_memory_of_the_other_groups_starts() {
    let stand = cards::stand("ram-beside");
    let (big, small) = (cards::group(&stand, 1, &[cards::BIG]), cards::group(&stand, 0, &[cards::SMALL, cards::WIDE]));
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::SMALL][OnDemandGroups::PLACED] = json!(0));
    cards::report(&stand, &[cards::SMALL], 10.0);
    stand.proxy(&[(cards::BIG, Some(990.0), 0, None)]);
    stand.tick();
    assert!(matches!(cards::lane(&stand, &big, 1).phase, SwapPhase::Starting { .. }), "Basalt's group starts it");
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {}", cards::BIG)]);
    stand.pass(1);
    let now = stand.app.now();
    {
        let mut swaps = stand.app.on_demand.swaps();
        let swap = swaps.get_mut(&small).unwrap();
        swap.settled_at = now;
        let lane = swap.lanes.get_mut(&0).unwrap();
        lane.leave(cards::SMALL, now);
        lane.phase = SwapPhase::Starting {
            to: cards::WIDE.to_string(),
            from: vec![cards::SMALL.to_string()],
            since: now,
            tries: 0,
            waiting_vram: false,
            next_try: now + 3.0,
            asked: false,
        };
    }
    stand.pass(3);
    stand.proxy(&[(cards::WIDE, Some(995.0), 0, None)]);
    stand.tick();
    let rules::OnDemandState::Failed(words) = stand.mark(cards::WIDE) else { panic!("refused") };
    assert_eq!(
        words,
        format!(
            "{} needs 20.0 GiB of RAM as its last start took, and hotel has 16.0 GiB free once 2.0 GiB is kept for the machine",
            cards::WIDE
        ),
        "54 GiB free and the small one's 4 back, less Basalt's 40 starting beside it and the 2 kept"
    );
    assert!(!stand.hands.done().contains(&format!("start {}", cards::WIDE)), "negative: not started: {:?}", stand.hands.done());
}

/// An assembly the group's card does not take is never started: its requests hear why.
#[test]
fn an_assembly_no_card_of_its_group_takes_is_refused_in_words() {
    let stand = cards::stand("no-card");
    cards::group(&stand, 0, &[cards::BIG]);
    stand.proxy(&[(cards::BIG, Some(995.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert!(!stand.hands.done().contains(&format!("start {}", cards::BIG)), "negative: never started: {:?}", stand.hands.done());
    let rules::OnDemandState::Failed(words) = stand.mark(cards::BIG) else { panic!("refused") };
    assert_eq!(
        words,
        "sierra-big needs 30.3 GiB of a card as its last run held, and no card of the group takes it: GPU 0 24.0 GiB"
    );
}

/// Issue #375, the issue's own case: the group switched on, GPU 0 (24 GiB) its card, and Basalt, whose last run held more than GPU 0
/// has. No request waits, and its row says why no card takes it, and that a request would take it nowhere; a request that comes hears the
/// very words, and the row says the same after: a refusal is no failure of a moment.
#[test]
fn an_assembly_no_card_takes_says_why_before_any_request_waits() {
    let stand = cards::stand("why-idle");
    let id = cards::group(&stand, 0, &[cards::BIG]);
    stand.proxy(&[]);
    let words =
        "sierra-big needs 30.3 GiB of a card as its last run held, and no card of the group takes it: GPU 0 24.0 GiB".to_string();
    let before = cards::said(&stand, &id, cards::BIG);
    assert_eq!(
        (before["queue"]["waiting"].clone(), before["waits"].clone(), before["mark"].clone(), before["card"].clone()),
        (json!(0), Value::Null, json!("held"), Value::Null),
        "no request waits"
    );
    assert_eq!(
        (before["cardFit"]["takes"].clone(), before["cardFit"]["words"].clone(), before["goes"].clone()),
        (json!([]), json!(words), json!({"card": null, "reason": "none"})),
        "and the reason is said all the same: no card takes it, in its refusal's words; a request would take it nowhere"
    );
    stand.proxy(&[(cards::BIG, Some(995.0), 0, None)]);
    stand.tick();
    assert_eq!(stand.mark(cards::BIG), rules::OnDemandState::Failed(words.clone()), "a request that comes hears the very words");
    let after = cards::said(&stand, &id, cards::BIG);
    assert_eq!((after["waits"]["reason"].clone(), after["waits"]["error"].clone()), (json!("failed"), json!(words)));
    assert_eq!((after["goes"].clone(), after["cardFit"].clone()), (before["goes"].clone(), before["cardFit"].clone()));
}

/// vLLM is not moved (the owner, 2026-11-30): it waits for its own card, which Basalt holds, and the rule of turns gives it.
#[test]
fn an_assembly_that_is_not_moved_waits_for_its_own_card() {
    let stand = cards::stand("vllm");
    let id = cards::group(&stand, 1, &[cards::BIG, cards::VLLM]);
    cards::report_with_card(&stand, &[cards::BIG], 45.0, Some((1, 1_000.0)));
    stand.proxy(&[(cards::BIG, None, 0, Some(999.0)), (cards::VLLM, Some(995.0), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: nothing started, Basalt keeps its minimum stay");
    let said = cards::said(&stand, &id, cards::VLLM);
    let waits = said["waits"].clone();
    assert_eq!((waits["reason"].clone(), waits["card"].clone()), (json!("no-room"), json!(1)));
    assert_eq!(stand.said_group(&id)["switch"]["holders"], json!([{"cellId": cards::BIG, "since": 1_000.0}]));
    assert_eq!(
        (said["goes"].clone(), said["cardFit"]["fixedReason"].clone()),
        (json!({"card": 1, "reason": "busy"}), json!("runner")),
        "where a request takes it is the card its wait names (issue #375); not moved for its runner, by its code"
    );
    stand.pass(60);
    stand.proxy(&[(cards::BIG, None, 0, Some(999.0)), (cards::VLLM, Some(995.0), 0, None)]);
    stand.tick();
    assert!(
        matches!(cards::lane(&stand, &id, 1).phase, SwapPhase::Draining { ref to, .. } if to == cards::VLLM),
        "Basalt is eligible and gives it room on the RTX 5090"
    );
}

/// Issue #454: the group's card changed, the assembly on the card it left stops there once its answers end, and goes on with its work
/// on the new card at once — the same move as an assembly's that ran on another card when it joined.
#[test]
fn the_assembly_of_a_group_whose_card_changed_goes_on_with_its_work_on_the_new_card() {
    let stand = cards::stand("card-changed");
    let id = cards::group(&stand, 0, &[cards::SMALL]);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::SMALL][OnDemandGroups::PLACED] = json!(0));
    cards::report(&stand, &[cards::SMALL], 20.0);
    stand.proxy(&[(cards::SMALL, None, 1, None)]);
    stand.tick();
    assert_eq!(holder_ids(&cards::lane(&stand, &id, 0)), [cards::SMALL], "it runs where it was put");
    OnDemandGroups::of(&stand.app).change(&json!({"groupId": id, "cards": [1]})).unwrap();
    stand.pass(1);
    stand.proxy(&[(cards::SMALL, None, 1, None)]);
    stand.tick();
    assert!(matches!(cards::lane(&stand, &id, 0).phase, SwapPhase::Leaving { .. }));
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Held, "its requests wait in its queue meanwhile");
    let done = |what: &str| stand.hands.done().into_iter().filter(|done| done.starts_with(what)).collect::<Vec<_>>();
    assert_eq!(done("stop"), Vec::<String>::new(), "negative: an answer that runs is never cut");
    stand.pass(2);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(done("stop"), [format!("stop {}", cards::SMALL)]);
    assert!(
        matches!(cards::lane(&stand, &id, 1).phase, SwapPhase::Starting { ref to, .. } if to == cards::SMALL),
        "it goes on the group's new card at once, with no request waiting"
    );
    stand.pass(3);
    stand.tick();
    assert_eq!(done("start"), [format!("start {}", cards::SMALL)]);
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(1));
    stand.tick();
    assert!(!stand.app.on_demand.swap_of(&id).lanes.contains_key(&0), "the card it left is no lane of the group any more");
}

/// An assembly the group moved runs on the card it was put on, whatever its settings say since: a change of them makes its measure stale
/// and its next start go by its settings, but the process the machine names up is where it was started.
#[test]
fn an_assembly_moved_and_changed_since_is_where_its_process_is() {
    let stand = cards::stand("changed");
    let id = cards::group(&stand, 0, &[cards::SMALL]);
    stand.app.admin.saving(|doc| {
        let slot = &mut doc["topology"]["serverSlots"][cards::SMALL];
        slot[OnDemandGroups::PLACED] = json!(0);
        slot["config"]["CTX_SIZE"] = json!("8192");
    });
    cards::report(&stand, &[cards::SMALL], 20.0);
    stand.proxy(&[(cards::SMALL, None, 1, None)]);
    stand.tick();
    assert_eq!(holder_ids(&cards::lane(&stand, &id, 0)), [cards::SMALL], "GPU 0, where it runs");
    assert!(
        !stand.app.on_demand.swap_of(&id).lanes.contains_key(&1),
        "negative: not on the GPU 1 of its settings, which it would be stopped on as a card outside the group"
    );
}

/// Issue #454, the coordinator's decision of 2026-12-02: a running assembly taken into a group from a card outside it goes on with its
/// work on the group's card. It stops on its own card once its answers end, and starts on the group's at once; its requests wait in its
/// queue meanwhile, and the group's card is kept for it — no other assembly of the group comes onto it for nobody. The machine's last
/// report counts the memory it held on its own card, which its stop gave back: 5 GiB free there is 9 GiB for its start.
#[test]
fn a_running_assembly_taken_into_a_group_from_another_card_goes_on_with_its_work_on_the_group_s_card() {
    let stand = cards::stand("moved-in");
    let id = cards::group(&stand, 0, &[cards::WIDE]);
    cards::report(&stand, &[cards::SMALL], 59.0);
    stand.proxy(&[(cards::WIDE, None, 0, None)]);
    OnDemandGroups::of(&stand.app).add(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
    stand.proxy(&[(cards::SMALL, None, 1, None)]);
    stand.tick();
    assert!(matches!(cards::lane(&stand, &id, 1).phase, SwapPhase::Leaving { ref from, .. } if from == cards::SMALL));
    assert_eq!(
        cards::lane(&stand, &id, 0).phase,
        SwapPhase::Steady,
        "negative: the group's free card is kept for it, not given to the other for nobody"
    );
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Held, "its new requests wait in its queue");
    stand.tick();
    assert_eq!(
        stand.hands.done(),
        Vec::<String>::new(),
        "negative: no stop while its answer runs, no start of the other for nobody"
    );
    stand.pass(1);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)]);
    assert!(matches!(cards::lane(&stand, &id, 0).phase, SwapPhase::Starting { ref to, .. } if to == cards::SMALL));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)], "the start waits for the machine's memory to come back");
    stand.pass(3);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL), format!("start {}", cards::SMALL)]);
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(0), "on the group's card, moved off the card of its settings");
    stand.ready();
    stand.pass(1);
    stand.tick();
    assert_eq!(holder_ids(&cards::lane(&stand, &id, 0)), [cards::SMALL]);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
}

/// Issue #454, «взять в группу и включить»: an assembly of no group that holds the card of a group switched off is taken in, and the group
/// switched on, by one request — and keeps running on the card as the group's own. Taken in by itself, the group still off stops it: the
/// two requests the page would send one after another lose it between them.
#[test]
fn an_assembly_taken_in_with_the_group_switched_on_keeps_the_card_and_one_taken_in_alone_stops() {
    for switch_on in [true, false] {
        let stand = Stand::new(if switch_on { "take-on" } else { "take-alone" });
        stand.switch(false).unwrap();
        stand.report(&[LONE], 10.0);
        stand.proxy(&[]);
        stand.tick();
        let taken = OnDemandGroups::of(&stand.app)
            .add(&json!({"groupId": stand.group(), "cellId": LONE, "switchOn": switch_on}))
            .unwrap();
        assert_eq!(taken["group"]["on"], json!(switch_on));
        stand.pass(1);
        stand.proxy(&[(LONE, None, 1, None)]);
        stand.tick();
        stand.pass(5);
        stand.proxy(&[(LONE, None, 0, Some(1_003.0))]);
        stand.tick();
        stand.tick();
        if switch_on {
            assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: neither stopped nor started again");
            assert_eq!(holder_ids(&stand.lane()), [LONE], "the group's own on its card");
            assert_eq!(stand.mark(LONE), rules::OnDemandState::Open, "its requests go to it as before");
        } else {
            assert_eq!(stand.hands.done(), [format!("stop {LONE}")], "the group off stops its own once its answers end");
        }
    }
}

/// One switch for two competing pairs and one single. The group order differs from both primary choices.
fn train_queue(name: &str) -> Stand {
    let stand = cards::stand(name);
    for (id, device) in [(ON, "CUDA1,CUDA0"), (NEXT, "CUDA0,CUDA1")] {
        let config = json!({"MODEL_FILE":format!("p/{id}.gguf"),"DEVICE":device,"MODEL_NAME":format!("pair-{id}")});
        ServerCells::of(&stand.app).fixture_slot("hotel", id, Some(&config), None, None).unwrap();
    }
    let desk = OnDemandGroups::of(&stand.app);
    let group = desk.create(&json!({"hostId":"hotel","cards":[0,1],"cellIds":[ON,NEXT,cards::SMALL]})).unwrap();
    desk.switch(&json!({"groupId":group["group"]["id"],"on":true})).unwrap();
    stand
}

#[test]
fn train_place_pairs_are_reserved_together_and_cancelled_together() {
    let stand = train_queue("pair-cancel");
    stand.proxy(&[(ON, Some(901.), 0, None), (NEXT, Some(902.), 0, None)]);
    stand.tick();
    let view = GroupView::all(&stand.app).remove(0);
    let swap = stand.swap();
    assert!(swap.free_for(&view, None).is_empty());
    assert_eq!(swap.lane_of(ON).unwrap().0, 1);
    assert!(swap.lane_of(NEXT).is_none());
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(902.), 0, None)]);
    stand.tick();
    assert!(stand.hands.done().is_empty());
    assert!(stand.swap().lane_of(ON).is_none());
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    assert_eq!(cards::placed(&stand, NEXT), json!([0, 1]));
    stand.ready();
    stand.tick();
    assert!(stand.swap().free_for(&view, None).is_empty());
    assert_eq!(stand.hands.done().len(), 1);
}

#[test]
fn train_place_waiting_pair_leaves_one_free_and_rechecks_a_retry() {
    let stand = train_queue("pair-busy");
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.proxy(&[(ON, Some(901.), 0, None), (cards::SMALL, None, 1, None)]);
    stand.tick();
    let view = GroupView::all(&stand.app).remove(0);
    assert_eq!(stand.swap().free_for(&view, None), BTreeSet::from([0]));
    assert!(stand.swap().lane_of(ON).is_none());
    stand.pass(2);
    cards::report(&stand, &[], 10.);
    stand.proxy(&[(ON, Some(901.), 0, None)]);
    stand.tick();
    stand.hands.0.starts.lock().unwrap().push_back(Err("VRAM retry".into()));
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    assert_eq!(cards::placed(&stand, ON), json!([1, 0]));
    stand.pass(4);
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.proxy(&[(ON, Some(901.), 0, None), (cards::SMALL, None, 1, None)]);
    stand.tick();
    assert_eq!(stand.hands.done().len(), 1);
    assert!(stand.swap().lane_of(ON).is_none());
}

#[test]
fn train_place_pair_takes_an_idle_resident_s_card_only_after_its_agent_s_pause() {
    // Issue #744: the pair's own path (`release_for_pair`) waits the group's 10 s since the resident's last answer, as a single does.
    let stand = train_queue("pair-pause");
    let draining =
        |stand: &Stand| {
            stand.swap().lanes.values().any(
                |lane| matches!(lane.phase, SwapPhase::Draining { ref from, ref to, .. } if *from == [cards::SMALL] && to == ON),
            )
        };
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.proxy(&[]);
    stand.tick();
    assert!(stand.swap().lane_of(cards::SMALL).is_some(), "the small assembly holds its card");
    stand.pass(60);
    let answered = stand.app.now() - 2.0;
    for (pass, drains, words) in
        [(0, false, "its agent had its answer 2 s ago"), (7, false, "9 s of quiet"), (1, true, "10 s of quiet")]
    {
        stand.pass(pass);
        cards::report(&stand, &[cards::SMALL], 10.);
        stand.proxy(&[(ON, Some(901.), 0, None), (cards::SMALL, None, 0, Some(answered))]);
        stand.tick();
        assert_eq!(draining(&stand), drains, "{words}");
    }
}

#[test]
fn train_place_failure_releases_both_and_start_does_not_rewrite_settings() {
    let stand = train_queue("pair-failure");
    let slot = || stand.app.admin.read(|doc| doc["topology"]["serverSlots"][ON].clone());
    let old = slot();
    stand.proxy(&[(ON, Some(901.), 0, None), (cards::SMALL, Some(902.), 0, None)]);
    stand.hands.0.starts.lock().unwrap().push_back(Err("startup failure".into()));
    stand.tick();
    stand.tick();
    let view = GroupView::all(&stand.app).remove(0);
    assert_eq!(stand.swap().free_for(&view, None), BTreeSet::from([0, 1]));
    assert_eq!(old["config"], slot()["config"]);
    let groups = OnDemandGroups::of(&stand.app);
    assert_eq!(groups.placed_slot(ON, &slot())["config"], old["config"]);
    let refused = groups.lets_start(ON, &slot()).unwrap_err().answer();
    assert_eq!(
        (&refused["key"], &refused["params"]),
        (&json!("onDemandStartUnbooked"), &json!({"cell": format!("pair-{ON}"), "cards": "GPU 0, 1"}))
    );
    stand.pass(45);
    cards::report(&stand, &[], 10.);
    stand.proxy(&[(cards::SMALL, Some(902.), 0, None)]);
    stand.tick();
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}"), format!("start {}", cards::SMALL)]);
}

/// Issue #751, point 5: a pair is tried as before. What it takes of one card is not said, and yet it is no assembly of unknown size: one that
/// failed on its two cards has them given up for it again.
#[test]
fn train_place_failure_of_a_pair_takes_its_cards_again() {
    let stand = train_queue("pair-failed-again");
    let waits = (ON, Some(901.), 0, None);
    stand.proxy(&[waits]);
    stand.hands.0.starts.lock().unwrap().push_back(Err("startup failure".into()));
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Absent);
    stand.tick();
    stand.tick();
    assert_eq!(stand.mark(ON), rules::OnDemandState::Failed("startup failure".to_string()));
    for _ in 0..2 {
        stand.pass(60);
        cards::report(&stand, &[cards::SMALL], 10.);
        stand.proxy(&[waits]);
        stand.tick();
    }
    let leaves =
        |lane: &Lane| matches!(lane.phase, SwapPhase::Draining { ref from, ref to, .. } if *from == [cards::SMALL] && to == ON);
    assert!(stand.swap().lanes.values().any(leaves), "{:?}", stand.swap().lanes);
}

#[test]
fn train_place_concurrent_passes_and_watchdog_obey_the_same_booking() {
    let stand = train_queue("pair-race");
    stand.proxy(&[(ON, Some(901.), 0, None), (NEXT, Some(902.), 0, None)]);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| stand.tick());
        }
    });
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    let groups = OnDemandGroups::of(&stand.app);
    let slot = |cell: &str| stand.app.admin.read(|doc| doc["topology"]["serverSlots"][cell].clone());
    assert!(groups.lets_start(ON, &slot(ON)).is_ok());
    let refused = |cell: &str| groups.lets_start(cell, &slot(cell)).unwrap_err().answer();
    assert_eq!(refused(NEXT)["key"], "onDemandStartUnbooked", "both cards are promised to ON, and nothing runs on them yet");
    assert_eq!(refused(cards::SMALL)["key"], "onDemandStartUnbooked");
    stand.ready();
    stand.tick();
    stand.pass(2);
    cards::report(&stand, &[ON], 10.);
    stand.proxy(&[(cards::SMALL, Some(903.), 0, None)]);
    stand.tick();
    assert_eq!(refused(cards::SMALL)["key"], "onDemandStartUnbooked");
}

#[test]
fn train_place_cancellation_between_start_and_readiness_stops_the_pair() {
    let stand = train_queue("pair-after-start");
    stand.proxy(&[(ON, Some(901.), 0, None)]);
    stand.tick();
    stand.tick();
    stand.pass(2);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    stand.pass(5);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("start {ON}"), format!("stop {ON}")]);
    let view = GroupView::all(&stand.app).remove(0);
    assert_eq!(stand.swap().free_for(&view, None), BTreeSet::from([0, 1]));
}

#[test]
fn train_review_running_pair_before_first_pass_keeps_both_cards_until_stopped() {
    let stand = train_queue("pair-restart");
    let app = &stand.app;
    let groups = OnDemandGroups::of(app);
    groups.place(ON, 1).unwrap();
    let req = json!({"cellId":ON,"values":{},"config":{"MODEL_FILE":format!("p/{ON}.gguf"),"MODEL_NAME":ON,"DEVICE":"CUDA1"}});
    let save = || crate::fleet::cell_ops::CellOps::of(app).save_config(&req, "");
    cards::report(&stand, &[ON], 10.);
    assert!(stand.swap().lane_of(ON).is_none());
    let free = || stand.swap().free_for(&GroupView::all(app).remove(0), None);
    for (up, phase) in [(true, "running"), (false, "loading")] {
        app.admin.saving(|doc| {
            let node = &mut doc["topology"]["hosts"]["hotel"]["llamaNodes"][0];
            node["running"] = json!(up);
            node["phase"] = json!(phase);
        });
        assert!(free().is_empty());
        assert!(save().is_err());
        assert!(free().is_empty());
    }
    stand.pass(1);
    cards::report(&stand, &[], 10.);
    save().unwrap();
    assert_eq!(free(), BTreeSet::from([0, 1]));
}

#[test]
fn train_review_pair_requires_a_fresh_report_each_time_it_asks_for_start() {
    for retry in [true, false] {
        let stand = train_queue(if retry { "pair-stale-retry" } else { "pair-stale-first" });
        let request = || stand.proxy(&[(ON, Some(901.), 0, None)]);
        request();
        stand.tick();
        if retry {
            stand.hands.0.starts.lock().unwrap().push_back(Err("VRAM retry".into()));
            stand.tick();
        }
        assert_eq!(stand.hands.done().len(), usize::from(retry));
        stand.pass(stand.app.paths.host_report_ttl as u64 + 5);
        request();
        stand.tick();
        assert_eq!(stand.hands.done().len(), usize::from(retry));
        cards::report(&stand, &[], 10.);
        stand.tick();
        stand.tick();
        assert_eq!(stand.hands.done().len(), usize::from(retry) + 1);
    }
}

#[test]
fn train_review_watchdog_cannot_bypass_report_expiry_during_pair_retry() {
    let stand = train_queue("pair-watchdog-retry");
    let groups = OnDemandGroups::of(&stand.app);
    stand.proxy(&[(ON, Some(901.), 0, None)]);
    stand.tick();
    stand.hands.0.starts.lock().unwrap().push_back(Err("VRAM retry".into()));
    stand.tick();
    let slot = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][ON].clone());
    groups.lets_start(ON, &slot).unwrap();
    stand.pass(stand.app.paths.host_report_ttl as u64 + 1);
    let refused = groups.lets_start(ON, &slot).unwrap_err().answer();
    assert_eq!(
        (&refused["key"], &refused["params"]),
        (&json!("onDemandStartUnreported"), &json!({"cell": format!("pair-{ON}"), "cards": "GPU 0, 1"}))
    );
    cards::report(&stand, &[], 10.);
    groups.lets_start(ON, &slot).unwrap();
}

#[test]
fn train_repeat_pair_rechecks_new_occupants_before_the_next_tick() {
    let stand = train_queue("pair-new-owner");
    let groups = OnDemandGroups::of(&stand.app);
    stand.proxy(&[(ON, Some(901.), 0, None)]);
    stand.tick();
    let slot = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][ON].clone());
    for other in [cards::SMALL, NEXT] {
        groups.lets_start(ON, &slot).unwrap();
        cards::report(&stand, &[other], 10.);
        let refused = groups.lets_start(ON, &slot).unwrap_err().answer();
        assert_eq!(
            (&refused["key"], &refused["params"]),
            (&json!("onDemandStartPair"), &json!({"cell": format!("pair-{ON}"), "cards": "GPU 0, 1"})),
            "{other}"
        );
        cards::report(&stand, &[ON], 10.);
        groups.lets_start(ON, &slot).unwrap();
        cards::report(&stand, &[], 10.);
    }
}

#[path = "transfer/tests.rs"]
mod transfers;

#[path = "delayed/tests.rs"]
mod delayed;
#[path = "leaving/tests.rs"]
mod leaving;
#[path = "page/tests.rs"]
mod page;

#[path = "reading/tests.rs"]
mod reading;

#[path = "several/tests.rs"]
mod several;

#[path = "check/tests.rs"]
mod check;
#[path = "fallen/tests.rs"]
mod fallen;
#[path = "rare/tests.rs"]
mod rare;
#[path = "silent/tests.rs"]
mod silent;
#[path = "unwritten/tests.rs"]
mod unwritten;

#[test]
fn losing_a_draining_proxys_report_is_not_permission_to_stop_a_resident() {
    let stand = Stand::measured_pair("missing-drain", 1_000.0);
    stand.proxy(&[(NEXT, Some(990.0), 0, None), (ON, None, 1, None)]);
    stand.tick();
    stand.pass(70);
    stand.proxy_state(&json!({"time": stand.clock.epoch(), "missingDrains": [123],
        "agents": {"client-a": {"active": [{"id": "new", "phase": "queued", "routedOutputId": stand.output(NEXT),
            "queue": {"since": 990.0}}]}}}));
    stand.tick();
    assert!(ProxyDemand::of(&stand.app).read().is_none());
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    stand.pass(1);
    stand.proxy(&[(NEXT, Some(990.0), 0, None)]);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { ref from, .. } if *from == [ON]));
}

impl Stand {
    /// Startup and current use can differ in either direction as the conversation cache changes.
    fn resident_usage(name: &str, startup: i64, current: i64, other: i64) -> Self {
        let stand = Self::new(name);
        stand.measure(ON, startup, 20_429);
        stand.measure(NEXT, 31_666, 37_133);
        let usage = json!({"gpuUuid": "GPU-0", "pid": 71, "usedMiB": current});
        let report = json!({"host":{"id":"hotel","name":"hotel"},
            "gpus":[{"index":0, "uuid":"GPU-0", "name":"NVIDIA GeForce RTX 5090",
                     "memoryTotalMiB":32_607, "memoryFreeMiB":7_290, "memoryUsedMiB":24_914}],
            "cpu":{"ram":{"totalGb":60.5,"usedGb":34.0}},
            "llamaNodes":[{"id":ON,"running":true,"phase":"running","pid":70,"pids":[70,71]}],
            "computeApps":[usage,usage,{"gpuUuid":"GPU-0","pid":888,"usedMiB":other}],
            "modelCache":{"keep":1,"work":{"dir":"/nvme/work","chosen":true}}});
        FleetReads::of(&stand.app).record(&report, false).unwrap();
        stand
    }
}

#[test]
fn a_resident_that_grew_can_release_its_current_card_memory() {
    let stand = Stand::resident_usage("resident-growth", 21_342, 24_868, 46);
    let waiting = [(NEXT, Some(995.0), 0, None)];
    stand.proxy(&waiting);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    stand.pass(60);
    stand.proxy(&[(NEXT, Some(995.0), 0, None), (ON, None, 1, None)]);
    stand.tick();
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    stand.proxy(&waiting);
    stand.tick();
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { from, to, .. } if from == [ON] && to == NEXT));
    stand.pass(1);
    stand.proxy(&waiting);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.pass(3);
    stand.report_with_card(&[], 12.0, Some(32_158.0));
    stand.proxy(&waiting);
    stand.tick();
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
}

#[test]
fn a_resident_cannot_release_its_old_peak_a_duplicate_or_another_process() {
    let stand = Stand::resident_usage("resident-shrink", 24_868, 21_342, 3_572);
    for seconds in [0, 60, 1] {
        stand.pass(seconds);
        stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
        stand.tick();
        assert_eq!(stand.lane().phase, SwapPhase::Steady);
    }
    assert!(stand.hands.done().is_empty());
}

#[test]
fn a_pair_draining_a_resident_keeps_the_other_card_free_for_itself() {
    let stand = train_queue("pair-drain");
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.seconds(1, &[]);
    stand.pass(60);
    let waits = [(ON, Some(901.), 0, None)];
    stand.seconds(1, &waits);
    let view = GroupView::all(&stand.app).remove(0);
    let swap = stand.swap();
    assert!(matches!(swap.lanes[&1].phase, SwapPhase::Draining { .. }));
    assert!(swap.free_for(&view, None).is_empty());
    stand.seconds(1, &waits);
    stand.pass(1);
    cards::report(&stand, &[], 10.);
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL), format!("start {ON}")]);
}

#[test]
fn one_missing_card_reading_does_not_refuse_a_measured_model() {
    let stand = cards::stand("card-missing");
    let id = cards::group(&stand, 1, &[cards::SMALL]);
    let waits = [(cards::SMALL, Some(990.), 0, None)];
    let mut payload = cards::payload(Vec::new(), 10.);
    payload["gpus"] = json!([]);
    FleetReads::of(&stand.app).record(&payload, false).unwrap();
    stand.seconds(2, &waits);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Held);
    assert_ne!(cards::said(&stand, &id, cards::SMALL)["waits"]["reason"], "failed");
    assert!(stand.hands.done().is_empty());
    cards::report(&stand, &[], 10.);
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::SMALL)]);
}

#[test]
fn the_output_of_a_renamed_run_stays_with_its_requests() {
    let stand = Stand::new("renamed");
    let output = stand.output(ON);
    stand.app.admin.saving(|doc| {
        doc["topology"]["hosts"]["hotel"]["entryModels"] = json!([{"id":"sierra-a","copies":[{"id":ON}]}]);
        doc["topology"]["serverSlots"][ON]["config"]["MODEL_NAME"] = json!("another-name");
    });
    assert_eq!(stand.output(ON), output);
    stand.proxy(&[(ON, None, 1, None), (NEXT, Some(995.), 0, None)]);
    stand.tick();
    stand.pass(61);
    stand.seconds(3, &[(ON, None, 1, None), (NEXT, Some(995.), 0, None)]);
    assert!(stand.hands.done().is_empty());
    stand.switch(false).unwrap();
    stand.seconds(3, &[(ON, None, 1, None)]);
    assert!(stand.hands.done().is_empty());
}

#[test]
fn both_single_residents_keep_their_own_cards_until_the_pair_takes_them() {
    let stand = train_queue("pair-both-singles");
    let id = stand.group();
    OnDemandGroups::of(&stand.app).add(&json!({"groupId":id,"cellId":cards::WIDE})).unwrap();
    cards::report(&stand, &[cards::WIDE, cards::SMALL], 10.);
    let waits = [(ON, Some(901.), 0, None)];
    stand.seconds(1, &waits);
    stand.pass(61);
    stand.seconds(1, &waits);
    let lanes = &stand.said_group(&id)["switch"]["lanes"];
    assert_eq!(lanes[0]["holders"][0]["cellId"], cards::WIDE);
    assert_eq!(lanes[1]["holders"][0]["cellId"], cards::SMALL);
    stand.seconds(1, &waits);
    stand.pass(1);
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.seconds(2, &waits);
    stand.pass(1);
    cards::report(&stand, &[], 10.);
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::WIDE), format!("stop {}", cards::SMALL), format!("start {ON}")]);
}
