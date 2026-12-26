//! A machine that fell silent in the middle of a restart (#772). Nobody can ask it how far the restart came and it may never say, so it holds neither the return
//! of its build nor the group; what is owed to the build waits for its machine.
use super::*;

impl Yard {
    /// The machine says nothing for longer than a report of it speaks.
    fn grow_silent(&self) {
        self.clock.pass(self.app.paths.host_report_ttl as u64 + 1);
        self.reboot(&Machine::new());
        assert!(self.job().silent, "the condition");
    }

    /// The same steps a restart takes, each after the wait it asks for, till nothing is left to do: the stops and the starts ordered.
    pub(super) fn to_the_end(&self, machine: &mut Machine) -> (usize, usize) {
        machine.ready = Readiness::Ready(None);
        for _ in 0..8 {
            if self.moves().jobs().is_empty() {
                break;
            }
            self.clock.pass(4);
            self.clear_demand();
            let mut seen = BTreeMap::from([(NIGHT.to_string(), self.app.now() - 2.)]);
            let (stops, _) = machine.count();
            self.step(machine, &mut seen);
            if machine.count().0 > stops {
                self.stopped();
            }
        }
        assert!(self.moves().jobs().is_empty(), "it came to its end: {:?}", self.moves().jobs());
        machine.count()
    }

    fn in_group(&self) {
        self.app.admin.saving(|doc| {
            let group = json!({"id":"g1","hostId":"box","cellIds":[NIGHT],"cards":[1],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true});
            Topology::of(doc).named(OnDemandGroups::SECTION).insert("g1".into(), group);
            doc["engineMoves"]["sierra"]["restarts"][0]["place"]["group"] = OnDemandGroups::restart_place(doc, NIGHT);
        });
    }
}

/// The strip offers the return of a build whose machine fell silent, and the press writes it: the machine takes it once it answers.
#[test]
fn a_silent_machine_does_not_hold_the_return_of_its_build() {
    for phase in ["stopping", "starting", "loading"] {
        let yard = Yard::running(&format!("silent-back-{phase}"));
        yard.phase(phase);
        assert_eq!(
            Yard::refusal(yard.undo()).1,
            "engineRestartBusy",
            "negative: {phase}, a machine that answers finishes what it began"
        );
        yard.grow_silent();
        yard.undo().unwrap();
        assert_eq!(yard.slot(NIGHT)["engineId"], "E1", "{phase}");
        let job = yard.job();
        assert_eq!((job.phase.word(), job.silent, job.to.version.as_str()), ("stopping", true, "0.8.0"), "{phase}");
        let machine = Machine::new();
        yard.reboot(&machine);
        assert_eq!((yard.job(), machine.count()), (job, (0, 0)), "{phase}: nothing is asked of a machine that says nothing");
    }
}

/// What the machine said last, what it says first once it answers, and the stops and starts ordered of it then.
#[test]
fn a_build_put_back_meanwhile_is_left_alone_or_started_by_what_its_machine_runs() {
    let down = || json!({"running": false});
    let loads = || json!({"running": true, "phase": "running", "loading": true, "pid": 55});
    for (at, (why, phase, last, first, ordered)) in [
        ("the stop never came to it: the process of before answers on", "stopping", ready(41, 95), ready(41, 95), (0, 0)),
        ("it is down", "starting", down(), down(), (0, 1)),
        ("a start on the new version was sent, and no reply of it came", "starting", down(), loads(), (1, 1)),
        ("it did not get ready on the new version", "loading", loads(), down(), (0, 1)),
        ("it got ready on the new version", "loading", loads(), ready(55, 110), (1, 1)),
    ]
    .into_iter()
    .enumerate()
    {
        let yard = Yard::running(&format!("silent-then-{at}"));
        yard.phase(phase);
        heard(&yard, NIGHT, last);
        yard.grow_silent();
        yard.undo().unwrap();
        yard.clock.pass(60);
        heard(&yard, NIGHT, first);
        assert_eq!(yard.to_the_end(&mut Machine::new()), ordered, "{why}");
        assert_eq!(yard.slot(NIGHT)["engineId"], "E1", "{why}");
        assert!(yard.told()["restarts"].is_null(), "{why}");
    }
}

/// A restart that waits for its machine keeps the place of the build, and a person may still take the build off it: the word is the person's.
#[test]
fn a_person_switches_off_or_takes_from_the_group_of_a_silent_machine() {
    let body = json!({"groupId": "g1", "on": false, "cellId": NIGHT});
    for (why, left) in [("switch", 0), ("remove", 0), ("delete", 1)] {
        let yard = Yard::running(&format!("silent-group-{why}"));
        yard.in_group();
        yard.phase("starting");
        yard.stopped();
        let groups = OnDemandGroups::of(&yard.app);
        let press = || match why {
            "switch" => groups.switch(&body),
            "remove" => groups.remove(&body),
            _ => groups.delete(&body),
        };
        assert_eq!(Yard::refusal(press()).1, "engineRestartBusy", "negative: {why}, while the machine answers");
        yard.grow_silent();
        assert_eq!(
            Yard::refusal(groups.switch(&json!({"groupId": "g1", "on": true}))).1,
            "engineRestartBusy",
            "{why}: it takes nothing new"
        );
        press().unwrap();
        assert_eq!(yard.moves().jobs().len(), left, "{why}");
        yard.clock.pass(60);
        yard.stopped();
        assert_eq!(
            yard.to_the_end(&mut Machine::new()),
            (0, left),
            "{why}: what was switched off or taken out does not start by itself"
        );
    }
}
