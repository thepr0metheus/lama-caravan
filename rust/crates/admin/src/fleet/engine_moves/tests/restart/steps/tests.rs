//! Drive the saved job with a clock and a machine whose replies are under the test's control.
#[path = "beside/tests.rs"]
mod beside;
#[path = "loaded/tests.rs"]
mod loaded;
#[path = "owed/tests.rs"]
mod owed;
#[path = "priority/tests.rs"]
mod priority;
#[path = "queue/tests.rs"]
mod queue;
#[path = "recovery/tests.rs"]
mod recovery;
#[path = "silent/tests.rs"]
mod silent;

use super::*;
use crate::fleet::on_demand::Readiness;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Machine {
    online: bool,
    pulls: std::cell::RefCell<Vec<String>>,
    start_error: Option<&'static str>,
    stop_error: Option<AppError>,
    prepare_error: Option<AppError>,
    gone_on_check: Option<Arc<App>>,
    at_start: Option<Box<dyn Fn()>>,
    ready: Readiness,
    starts: AtomicUsize,
    stops: AtomicUsize,
}

impl Machine {
    fn new() -> Self {
        Self {
            online: true,
            pulls: std::cell::RefCell::new(Vec::new()),
            start_error: None,
            stop_error: None,
            prepare_error: None,
            gone_on_check: None,
            at_start: None,
            ready: Readiness::NotYet,
            starts: AtomicUsize::new(0),
            stops: AtomicUsize::new(0),
        }
    }

    fn count(&self) -> (usize, usize) {
        (self.stops.load(Ordering::SeqCst), self.starts.load(Ordering::SeqCst))
    }
}

impl turn::RestartHands for Machine {
    fn pull(&self, host: &str) -> bool {
        self.pulls.borrow_mut().push(host.to_string());
        if self.pulls.borrow().len() == 2
            && let Some(app) = &self.gone_on_check
        {
            FleetReads::of(app)
                .record(&json!({"host":{"id":host,"name":"Box"},"llamaNodes":[{"id":NIGHT,"running":false}]}), false)
                .unwrap();
        }
        self.online
    }
    fn prepare(&self, _: &str) -> Result<(), AppError> {
        self.prepare_error.clone().map_or(Ok(()), Err)
    }

    fn start(&self, _: &str) -> Result<(), AppError> {
        if let Some(check) = &self.at_start {
            check();
        }
        self.starts.fetch_add(1, Ordering::SeqCst);
        self.start_error.map_or(Ok(()), |why| Err(AppError::new(why)))
    }
    fn stop(&self, _: &str) -> Result<(), AppError> {
        self.stops.fetch_add(1, Ordering::SeqCst);
        self.stop_error.clone().map_or(Ok(()), Err)
    }
    fn readiness(&self, _: &str, _: &str) -> Readiness {
        self.ready.clone()
    }
}

impl Yard {
    fn step(&self, machine: &Machine, published: &mut BTreeMap<String, f64>) {
        self.moves().step("sierra", &self.job(), published, machine).unwrap();
    }

    fn reboot(&self, machine: &Machine) {
        self.step(machine, &mut BTreeMap::new());
    }

    fn stopped(&self) {
        heard(self, NIGHT, json!({"running":false}));
    }

    fn to_start(name: &str) -> Self {
        let yard = Yard::running(name);
        yard.phase("stopping");
        yard.stopped();
        yard
    }

    fn clear_demand(&self) {
        let path = &self.app.paths.agent_proxy_state_file;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json!({"time":self.app.now()}).to_string()).unwrap();
        self.app.on_demand.demand.forget();
    }
}

#[test]
fn an_unready_first_job_leaves_the_queue_and_the_next_one_gets_its_turn() {
    let yard = Yard::running("turn-two");
    yard.app.admin.saving(|doc| {
        Topology::of(doc).hosts()["box"]["llamaNodes"] =
            json!([{"id":NIGHT,"running":true,"loading":true},{"id":DAY,"running":true}]);
    });
    yard.moved(&[DAY]);
    let mut machine = Machine::new();
    let mut seen = BTreeMap::new();
    yard.step(&machine, &mut seen);
    assert_eq!(yard.job().phase.word(), "draining");
    yard.step(&machine, &mut seen);
    yard.clock.pass(2);
    yard.clear_demand();
    yard.step(&machine, &mut seen);
    assert_eq!(yard.job().phase.word(), "stopping");
    yard.step(&machine, &mut seen);
    assert_eq!(machine.count(), (1, 0));
    assert_eq!(yard.job().phase.word(), "starting");
    yard.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["llamaNodes"][0]["running"] = json!(false));
    yard.clock.pass(4);
    yard.step(&machine, &mut seen);
    assert_eq!(yard.job().phase.word(), "loading");
    machine.ready = Readiness::Ready(Some(1));
    yard.step(&machine, &mut seen);
    assert_eq!(machine.count(), (1, 1));
    assert_eq!(yard.job().cell, DAY);
}

/// A start that came to no process is over as one that fell is, and one with no process yet is waited for (#787).
#[test]
fn a_start_with_no_process_is_waited_for_until_its_machine_says_it_is_over() {
    let yard = Yard::to_start("turn-unmade");
    yard.phase("loading");
    let (mut machine, mut seen) = (Machine::new(), BTreeMap::new());
    machine.ready = Readiness::Coming;
    yard.step(&machine, &mut seen);
    assert_eq!(yard.job().phase.word(), "loading");
    machine.ready = Readiness::Unmade("model file not found".into());
    yard.step(&machine, &mut seen);
    let failed = yard.told()["restarts"][0].clone();
    assert_eq!((&failed["phase"], &failed["why"]["error"]), (&json!("failed"), &json!("model file not found")), "{failed}");
}

#[test]
fn a_refused_start_keeps_the_machine_words() {
    let yard = Yard::to_start("turn-refused");
    yard.phase("starting");
    let mut machine = Machine::new();
    machine.start_error = Some("bad flag");
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "failed");
    assert_eq!(yard.told()["restarts"][0]["why"]["error"], "bad flag");
    assert!(!yard.moves().held(NIGHT));
}

#[test]
fn a_card_still_releasing_memory_is_retried_only_after_the_delay() {
    let yard = Yard::to_start("turn-vram");
    yard.phase("starting");
    let mut machine = Machine::new();
    machine.start_error = Some("VRAM");
    yard.reboot(&machine);
    assert_eq!(yard.job().tries, 1);
    machine.start_error = None;
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 1));
    yard.clock.pass(4);
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 2));
    assert_eq!(yard.job().phase.word(), "loading");
}

#[test]
fn an_explicit_stop_refusal_with_the_old_process_alive_reopens_the_output() {
    let yard = Yard::running("turn-stop");
    yard.phase("stopping");
    let mut machine = Machine::new();
    machine.stop_error = Some(AppError::new("refused"));
    yard.stopping(&machine);
    assert_eq!(yard.job().phase.word(), "stayed");
    assert_eq!(machine.count(), (1, 0));
    assert!(!yard.moves().held(NIGHT));
}

#[test]
fn a_controller_restarted_before_and_after_saving_the_stop_starts_once() {
    let yard = Yard::to_start("turn-reboot");
    let machine = Machine::new();
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "starting");
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 0));
    yard.clock.pass(4);
    yard.reboot(&machine);
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 1));
    assert_eq!(yard.job().phase.word(), "loading");
}

#[test]
fn an_accepted_start_before_the_controller_wrote_loading_is_not_repeated() {
    let yard = Yard::to_start("turn-accepted");
    yard.phase("starting");
    heard(&yard, NIGHT, json!({"running":true,"loading":true,"phase":"running","pid":55}));
    let mut machine = Machine::new();
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "loading");
    machine.ready = Readiness::Ready(None);
    yard.reboot(&machine);
    assert!(yard.told()["restarts"].is_null());
    assert_eq!(machine.count(), (0, 0));
}

#[test]
fn a_hung_load_times_out_and_can_go_back_while_still_running() {
    let yard = Yard::to_start("turn-timeout");
    yard.phase("starting");
    let machine = Machine::new();
    yard.reboot(&machine);
    yard.clock.pass(2700);
    heard(&yard, NIGHT, json!({"running":true,"loading":true,"phase":"running"}));
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "loading");
    yard.clock.pass(1);
    heard(&yard, NIGHT, json!({"running":true,"loading":true,"phase":"running"}));
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "failed");
    assert_eq!(yard.told()["restarts"][0]["why"]["key"], "engineRestartTimeout");
    assert!(!yard.moves().held(NIGHT));
    yard.undo().unwrap();
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "draining");
}

#[test]
fn silence_is_the_report_deadline_and_a_return_needs_a_fresh_drain() {
    for phase in ["draining", "starting", "loading"] {
        let yard = Yard::running(&format!("turn-silence-{phase}"));
        yard.phase(phase);
        let mut machine = Machine::new();
        machine.online = false;
        let mut seen = BTreeMap::from([(NIGHT.to_string(), 4998.)]);
        yard.clear_demand();
        yard.step(&machine, &mut seen);
        assert!(!yard.job().silent, "{phase}");
        assert!(yard.moves().held(NIGHT));
        yard.clock.pass(yard.app.paths.host_report_ttl as u64 + 1);
        yard.step(&machine, &mut seen);
        assert!(yard.job().silent, "{phase}");
        let mut marks = BTreeMap::from([(yard.job().output, json!({"state":"silent"}))]);
        yard.moves().marks(&mut marks);
        assert_eq!(marks[&yard.job().output], json!({"state":"silent"}));
        marks.clear();
        yard.moves().marks(&mut marks);
        assert_eq!(marks[&yard.job().output]["state"], "silent");
        assert!(marks[&yard.job().output]["why"].as_str().unwrap().contains("Box"));
        assert!(!yard.moves().held(NIGHT));
        machine.online = true;
        heard(&yard, NIGHT, ready(41, 95));
        yard.clear_demand();
        yard.step(&machine, &mut seen);
        assert!(yard.moves().held(NIGHT));
        if phase == "draining" {
            yard.step(&machine, &mut seen);
            assert_eq!(yard.job().phase.word(), "draining");
            yard.clock.pass(2);
            yard.clear_demand();
            yard.step(&machine, &mut seen);
            assert_eq!(yard.job().phase.word(), "stopping");
        }
    }
}

/// The proxy goes by the clients' file: while the restart's hold is not in it the requests still come, and the model they go to is not stopped, whether
/// the file broke before the hold or after it (issue #769).
#[test]
fn a_restart_stops_nobody_until_its_hold_is_in_the_clients_file() {
    use crate::topology::RouterOutputs;
    for held_before in [false, true] {
        let yard = Yard::running(&format!("turn-unwritten-{held_before}"));
        let (machine, mut seen) = (Machine::new(), BTreeMap::new());
        let file = yard.app.proxies.path();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, r#"{"routes": []}"#).unwrap();
        let mut second = || {
            yard.clear_demand();
            yard.step(&machine, &mut seen);
            yard.job().phase.word()
        };
        assert_eq!(second(), "draining", "its turn came");
        if held_before {
            assert_eq!(second(), "draining", "its hold is in the file, and the proxy has a second to see it");
        }
        std::fs::write(file, r#"{"routes": [],}"#).unwrap();
        for _ in 0..30 {
            yard.clock.pass(1);
            assert_eq!(second(), "draining");
        }
        std::fs::write(file, r#"{"routes": []}"#).unwrap();
        RouterOutputs::make_good(&yard.app);
        assert_eq!(second(), "draining", "the hold is in the file since this second");
        yard.clock.pass(1);
        assert_eq!((second(), machine.count()), ("stopping", (0, 0)), "nobody was stopped meanwhile");
        second();
        assert_eq!(machine.count(), (1, 0), "negative: once the proxy saw the hold the restart goes on");
    }
}

/// A model at work that says nothing of itself leaves the outputs without what it takes, and each tick of the watch assembles them anew. The file is whole
/// all the same, the restart's hold in it: the restart goes on (issue #769).
#[test]
fn a_restart_goes_on_while_its_model_says_nothing_of_itself() {
    use crate::tests::StandIn;
    use crate::topology::watch::BoardWatch;
    let silent = StandIn::serving_at_once(|_| Vec::new());
    let yard = Yard::running("turn-unsaid");
    yard.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let machine = &mut topology.hosts()["box"];
        machine["agentUrl"] = json!(silent.address());
        machine["ip"] = json!("127.0.0.1");
    });
    let (machine, mut seen) = (Machine::new(), BTreeMap::new());
    let mut second = || {
        yard.clear_demand();
        BoardWatch::pass(&yard.app);
        yard.step(&machine, &mut seen);
        yard.job().phase.word()
    };
    assert_eq!([second(), second()], ["draining"; 2], "its hold is in the file, and the proxy has a second to see it");
    assert!(yard.app.outputs.unsaid(f64::MAX), "the condition of this test: the model was asked, and said nothing");
    yard.clock.pass(1);
    assert_eq!((second(), machine.count()), ("stopping", (0, 0)));
    second();
    assert_eq!(machine.count(), (1, 0));
}
