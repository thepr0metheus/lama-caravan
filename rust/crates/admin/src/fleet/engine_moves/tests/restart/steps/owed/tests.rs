//! A build the caravan stopped for a version it did not start on (#772): it is owed a start on the version it is put on next, unless its card is a
//! neighbour's by then.
use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::hands::ScoutHands;

/// The machine of the tests, and each start asked for as the caravan asks for it: the group of a build may refuse it before the machine hears of it.
struct Asked<'a>(&'a App, Machine);

impl turn::RestartHands for Asked<'_> {
    fn start(&self, cell: &str) -> Result<(), AppError> {
        self.1.start(cell)?;
        ScoutHands { app: self.0 }.act(cell, "start")
    }
    fn stop(&self, cell: &str) -> Result<(), AppError> {
        self.1.stop(cell)
    }
    fn readiness(&self, host: &str, cell: &str) -> Readiness {
        self.1.readiness(host, cell)
    }
    fn pull(&self, host: &str) -> bool {
        self.1.pull(host)
    }
    fn prepare(&self, cell: &str) -> Result<(), AppError> {
        self.1.prepare(cell)
    }
}

impl Yard {
    /// `NIGHT` is down: its start on 0.10.0 was refused.
    fn fell(name: &str) -> Self {
        let yard = Yard::to_start(name);
        yard.phase("starting");
        yard.moves().refused("sierra", &yard.job(), AppError::new("bad flag"), false).unwrap();
        assert_eq!(yard.job().phase.word(), "failed", "the condition");
        yard
    }

    /// The restarts on their way: the build, the step and the version.
    fn queue(&self) -> Vec<(String, &'static str, String)> {
        self.moves().jobs().into_iter().map(|(_, job)| (job.cell, job.phase.word(), job.to.version)).collect()
    }

    /// `cells` in one group on `card`, made after the start failed: the restart knows nothing of it.
    fn grouped(&self, id: &str, cells: &[&str], card: u32, on: bool) {
        self.app.admin.saving(|doc| {
            let group = json!({"id":id,"hostId":"box","cellIds":cells,"cards":[card],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":on});
            Topology::of(doc).named(OnDemandGroups::SECTION).insert(id.into(), group);
        });
    }

    /// `NIGHT` stopped on the page of its machine.
    fn stopped_by_hand(&self) -> Value {
        self.stop_of(NIGHT, true, |stop| CellOps::of(&self.app).action(stop))
    }

    /// Nobody holds the card of the group.
    fn both_down(&self) {
        let down = json!([{"id": NIGHT, "running": false}, {"id": DAY, "running": false}]);
        self.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["llamaNodes"] = down);
    }

    /// `NIGHT` moved on to 0.6.0: whether the window promised its start before the press, and what is on its way after it.
    fn moved_on(&self) -> (bool, Vec<(String, &'static str, String)>) {
        let to = Yard::seen("E3", "0.6.0");
        let plan = self.moves().preview(&json!({"engine": "sierra", "to": to})).unwrap();
        let row = plan["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == NIGHT).unwrap();
        let promised = row["starts"].as_bool().unwrap();
        self.moves().go(&self.request_to(to, &[NIGHT])).unwrap();
        (promised, self.queue())
    }

    /// The restarts on their way take their steps: how many starts were asked for, and what the strip says of `NIGHT` then.
    fn turns(&self) -> (usize, String) {
        let hands = Asked(&self.app, Machine::new());
        for (engine, job) in self.moves().jobs() {
            self.moves().step(&engine, &job, &mut BTreeMap::new(), &hands).unwrap();
        }
        let told = self.told();
        let ended = told["restarts"].as_array().and_then(|jobs| jobs.last()).map(|job| Coerce::text(job.get("phase")));
        (hands.1.count().1, ended.unwrap_or_else(|| Coerce::text(told["last"]["builds"][0].get("state"))))
    }
}

/// The new version does not start here, and the build is moved on to one that does.
#[test]
fn the_next_move_starts_it_on_its_version() {
    let yard = Yard::fell("owed-next");
    let to = Yard::seen("E3", "0.6.0");
    let plan = yard.moves().preview(&json!({"engine": "sierra", "to": to})).unwrap();
    let starts: Vec<(&str, bool)> =
        plan["builds"].as_array().unwrap().iter().map(|row| (row["cellId"].as_str().unwrap(), row["starts"] == true)).collect();
    assert_eq!(starts, [(NIGHT, true), (DAY, false), (NEW, false)], "the window says it before the press");
    yard.moves().go(&yard.request_to(to, &[NIGHT, DAY])).unwrap();
    assert_eq!(
        yard.queue(),
        [(NIGHT.to_string(), "starting", "0.6.0".to_string())],
        "negative: Day shift was down before the first move, and the caravan owes it nothing"
    );
    let machine = Machine::new();
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 1));
}

/// A person started it by hand meanwhile and stopped it again: what the caravan owed it is settled.
#[test]
fn a_build_that_got_ready_since_is_owed_nothing() {
    let yard = Yard::fell("owed-settled");
    heard(&yard, NIGHT, ready(42, 105));
    yard.stopped();
    let to = Yard::seen("E3", "0.6.0");
    let plan = yard.moves().preview(&json!({"engine": "sierra", "to": to})).unwrap();
    assert!(plan["builds"].as_array().unwrap().iter().all(|row| row["starts"] == false), "{plan}");
    yard.moves().go(&yard.request_to(to, &[NIGHT])).unwrap();
    assert!(yard.queue().is_empty(), "{:?}", yard.queue());
}

/// What a person said since is the last word: stopped by hand, or put off with its group, the build is moved and put back, and starts by itself no more.
#[test]
fn a_persons_word_settles_what_it_was_owed() {
    let mut left = Vec::new();
    for word in ["stop", "remove", "switch", "delete", "stop for another group"] {
        let after = |name: &str| {
            let yard = Yard::fell(&format!("owed-{word}-{name}"));
            let groups = OnDemandGroups::of(&yard.app);
            let body = json!({"groupId": "g1", "on": false, "cellId": NIGHT});
            if word == "stop for another group" {
                yard.grouped("g2", &[NEW], 2, false);
                heard(&yard, NIGHT, json!({"running": true, "phase": "loading", "loading": true, "pid": 56}));
            } else {
                yard.grouped("g1", &[NIGHT, DAY], 1, true);
            }
            let said = match word {
                "stop" => Ok(yard.stopped_by_hand()),
                "remove" => groups.remove(&body),
                "switch" => groups.switch(&body),
                "delete" => groups.delete(&body),
                _ => Ok(yard.stop_of(NIGHT, true, |_| groups.switch(&json!({"groupId": "g2", "on": true, "stopCellId": NIGHT})))),
            };
            assert_eq!(said.unwrap()["ok"], true, "the condition: {word}");
            yard.both_down();
            yard
        };
        let yard = after("moved");
        if !yard.told()["restarts"].is_null() {
            left.push(format!("{word}: the strip warns of it"));
        }
        let (promised, starts) = yard.moved_on();
        assert_eq!(yard.slot(NIGHT)["engineId"], "E3", "{word}: it is moved as it stands");
        if promised {
            left.push(format!("{word}: the window promises its start"));
        }
        if !starts.is_empty() {
            left.push(format!("{word}: the next move starts it"));
        }
        // Its group, switched off or gone from it, may refuse that start: no process comes, and the strip says that the build did not start.
        let (asked, strip) = yard.turns();
        if (asked, strip.as_str()) != (0, "waits") {
            left.push(format!("{word}: {asked} starts are asked for, and the strip says «{strip}»"));
        }
        let yard = after("back");
        assert_eq!(yard.told()["last"]["builds"][0]["back"], true, "{word}: it goes back with the others all the same");
        yard.undo().unwrap();
        assert_eq!(yard.slot(NIGHT)["engineId"], "E1", "{word}");
        if !yard.queue().is_empty() {
            left.push(format!("{word}: the return starts it"));
        }
    }
    assert!(left.is_empty(), "{left:#?}");
}

/// The machine forgets a fall with the stop of the build, and the strip tells the move as it went: one build of one did not start, and there is a way back.
#[test]
fn a_stop_by_hand_takes_the_warning_off_the_strip() {
    let yard = Yard::to_start("owed-strip");
    yard.phase("starting");
    heard(&yard, NIGHT, json!({"running": true, "phase": "loading", "loading": true, "pid": 55}));
    yard.phase("loading");
    heard(
        &yard,
        NIGHT,
        json!({"running": false, "phase": "error", "lastError": "bad flag", "crash": {"count": 1, "at": "t1", "reason": "x"}}),
    );
    yard.moves().refused("sierra", &yard.job(), AppError::new("bad flag"), false).unwrap();
    let strip = || {
        let told = yard.told();
        let build = &told["last"]["builds"][0];
        [&told["restarts"][0]["phase"], &build["state"], &build["why"]["error"], &build["back"]].map(Value::clone)
    };
    assert_eq!(strip(), [json!("failed"), json!("failed"), json!("bad flag"), json!(true)]);
    yard.stopped_by_hand();
    assert_eq!(strip(), [Value::Null, json!("waits"), Value::Null, json!(true)]);
}

/// Nobody said a word of this build: the caravan stopped it itself, the machine did not stop it, or the word was of another build or of another group.
#[test]
fn a_word_of_something_else_leaves_it_owed() {
    for word in [
        "the caravan's own stop",
        "a stop refused",
        "a neighbour stopped",
        "a neighbour taken out",
        "another group off",
        "another group deleted",
    ] {
        let yard = Yard::fell(&format!("owed-still-{word}"));
        yard.grouped("g1", &[NIGHT, DAY], 1, true);
        yard.grouped("g2", &[NEW], 2, true);
        let (cells, groups) = (CellOps::of(&yard.app), OnDemandGroups::of(&yard.app));
        let said = match word {
            "the caravan's own stop" => Ok(yard.stop_of(NIGHT, true, |stop| cells.act(stop, false))),
            "a stop refused" => Ok(yard.stop_of(NIGHT, false, |stop| cells.action(stop))),
            "a neighbour stopped" => Ok(yard.stop_of(DAY, true, |stop| cells.action(stop))),
            "a neighbour taken out" => groups.remove(&json!({"groupId": "g1", "cellId": DAY})),
            "another group off" => groups.switch(&json!({"groupId": "g2", "on": false})),
            _ => groups.delete(&json!({"groupId": "g2"})),
        };
        assert_eq!(said.unwrap()["ok"], word != "a stop refused", "the condition: {word}");
        yard.both_down();
        assert_eq!(yard.moved_on(), (true, vec![(NIGHT.to_string(), "starting", "0.6.0".to_string())]), "{word}");
    }
}

/// Its group gave the card to another assembly while it was down. A start past the group finds no memory there; the group brings it back at its next request.
#[test]
fn a_neighbour_on_its_card_is_left_there() {
    for (at, (why, card, up, changes, starts)) in [
        ("its neighbour runs on its card", json!(1), true, false, false),
        ("its neighbour runs, and nobody knows on which card", Value::Null, true, false, false),
        ("the group brings its neighbour to a card now", json!(1), false, true, false),
        ("its neighbour runs on the other card", json!(2), true, false, true),
        ("nobody runs on its card", json!(1), false, false, true),
    ]
    .into_iter()
    .enumerate()
    {
        let yard = Yard::fell(&format!("owed-card-{at}"));
        yard.app.admin.saving(|doc| {
            let group = json!({"id":"g1","hostId":"box","cellIds":[NIGHT, DAY],"cards":[1, 2],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true});
            Topology::of(doc).named(OnDemandGroups::SECTION).insert("g1".into(), group);
            Topology::of(doc).hosts()["box"]["llamaNodes"] = json!([{"id": NIGHT, "running": false}, {"id": DAY, "running": up}]);
        });
        yard.change(NIGHT, |slot| Coerce::put(slot, OnDemandGroups::PLACED, json!(1)));
        yard.change(DAY, |slot| Coerce::put(slot, OnDemandGroups::PLACED, card));
        if changes {
            yard.app.on_demand.fixture_leaving("g1", 1, DAY, 4_999.);
        }
        yard.undo().unwrap();
        assert_eq!(yard.slot(NIGHT)["engineId"], "E1", "{why}: it is put back all the same");
        assert_eq!(yard.queue().len(), usize::from(starts), "{why}");
    }
}
