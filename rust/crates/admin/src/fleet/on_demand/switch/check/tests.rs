//! What a check of the nominations asks of a group (#778): its model comes by the group's rule with the passes asked, stands on the card alone and answers
//! the check only, gives way to whoever works with the models, and is gone once nobody asks for it.

use super::delayed::finish;
use super::reading::Run;
use super::*;
use rules::OnDemandState;

/// What the proxy says of one output's requests: `(cell, waiting since, running, last answer's end)`.
type Said<'a> = (&'a str, Option<f64>, usize, Option<f64>);

/// What a test does to its stand between two passes.
type Does<'a> = &'a dyn Fn(&Stand);

/// A run by the saved line, and one with the three passes a check asks here.
const SAVED: Option<u32> = None;
const LOOPED: Option<u32> = Some(3);

/// So much of the machine's memory is used, GB, while either model stands on the card that it has no room for the other one's 4 GB.
const TIGHT: f64 = 59.0;

impl Stand {
    fn asks(&self, cell: &str, passes: Option<u32>) -> Result<(), &'static str> {
        Wishes::ask(&self.app, cell, passes.map(|passes| OtherPasses { run: CheckRun::Passes(passes), words: None }))
    }

    pub(super) fn may_ask(&self, cell: &str) -> Result<bool, &'static str> {
        self.app.on_demand.wishes.ready(cell, self.app.now())
    }

    fn ends(&self, cell: &str) {
        self.app.on_demand.wishes.end(cell);
    }

    /// So many seconds later the machine names `running`, the proxy says `said`, and the group has its pass. The card is full while anybody is on it.
    fn after(&self, seconds: u64, running: &[&str], said: &[Said<'_>]) {
        self.after_with(seconds, running, said, if running.is_empty() { 31_000.0 } else { 1_000.0 });
    }

    fn after_with(&self, seconds: u64, running: &[&str], said: &[Said<'_>], free_mib: f64) {
        self.pass(seconds);
        self.report_with_card(running, 40.0, Some(free_mib));
        self.proxy(said);
        self.tick();
    }

    /// What the machine was asked since this was asked last.
    fn news(&self) -> Vec<String> {
        let news = self.hands.done();
        self.hands.0.done.lock().unwrap().clear();
        news
    }

    fn now(&self) -> f64 {
        self.clock.epoch()
    }

    /// The row of `cell` in the group's list and on the board.
    fn told(&self, cell: &str) -> (Value, Value) {
        self.app.admin.saving(|doc| doc["topology"]["hosts"]["hotel"]["ip"] = json!("127.0.0.1"));
        let row = |rows: &Value| rows.as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap().clone();
        let board = crate::topology::server::TopologyServer::of(&self.app).state();
        (row(&self.said_group(&self.group())["cells"]), row(&board["llamaServers"]))
    }

    /// ON stands on the card since 1 000, both assemblies measured.
    fn of_two(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        stand.after(0, &[ON], &[]);
        assert_eq!(stand.news(), [] as [&str; 0]);
        stand
    }

    /// The check's model stands on the card at 1 065: NEXT, that many passes asked for at 1 000.
    fn checked(name: &str, passes: Option<u32>) -> Self {
        let stand = Self::of_two(name);
        stand.asks(NEXT, passes).unwrap();
        stand.after(60, &[ON], &[]);
        stand.after(1, &[ON], &[]);
        stand.after(3, &[], &[]);
        stand.ready();
        stand.after(1, &[NEXT], &[]);
        assert_eq!((stand.now(), stand.may_ask(NEXT)), (1_065.0, Ok(true)));
        stand.news();
        stand
    }

    /// The machine reports as a scout does that says when it read its cards, so much of its memory used.
    fn machine_says(&self, runs: &[Run], free_mib: i64, used_gb: f64) {
        FleetReads::of(&self.app).record(&self.said(runs, free_mib, 0, used_gb), false).unwrap();
    }

    /// The check's model stands on the card of such a machine with three passes, and the memory left is `TIGHT`.
    fn checked_in_tight_memory(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        stand.machine_says(&[Run(ON, 70, 40, Some(10))], 1_000, TIGHT);
        stand.asks(NEXT, LOOPED).unwrap();
        stand.seconds(1, &[]);
        stand.pass(60);
        stand.machine_says(&[Run(ON, 70, 101, Some(71))], 1_000, TIGHT);
        stand.seconds(2, &[]);
        stand.machine_says(&[], 30_000, 40.0);
        stand.seconds(4, &[]);
        assert_eq!(stand.news(), [stops(ON), format!("start {NEXT} x3")]);
        stand.ready();
        stand.machine_says(&[Run(NEXT, 71, 1, Some(0))], 1_000, TIGHT);
        stand.seconds(1, &[]);
        assert_eq!(stand.may_ask(NEXT), Ok(true));
        stand
    }
}

fn stops(cell: &str) -> String {
    format!("stop {cell}")
}

fn starts(cell: &str) -> String {
    format!("start {cell}")
}

/// Points 1 and 4 of the work: the card is given by the group's rule, and nothing of the build is asked but the number of its passes. The resident stays
/// as long as the group's slice, though its agent is waited for 10 s only: who writes to a model thinks between two messages.
#[test]
fn a_check_waits_for_the_card_and_its_model_comes_with_the_passes_it_asked() {
    let stand = Stand::of_two("check-comes");
    assert_eq!(stand.asks(NEXT, LOOPED), Ok(()));
    assert_eq!(stand.may_ask(NEXT), Ok(false));
    stand.after(59, &[ON], &[]);
    assert_eq!((stand.lane().phase, stand.news()), (SwapPhase::Steady, vec![]), "59 s after the resident came");
    stand.after(1, &[ON], &[]);
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { ref to, .. } if to == NEXT));
    stand.after(1, &[ON], &[]);
    stand.after(3, &[], &[]);
    assert_eq!(stand.news(), [stops(ON), format!("start {NEXT} x3")]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.may_ask(NEXT), Ok(false), "it loads");
    stand.ready();
    stand.after(1, &[NEXT], &[]);
    assert_eq!(stand.may_ask(NEXT), Ok(true));
    assert_eq!(stand.mark(NEXT), OnDemandState::Held, "it answers nobody but the check");
    // The next report names the run, and the word is the same by it.
    stand.after(1, &[NEXT], &[]);
    assert_eq!((stand.may_ask(NEXT), stand.mark(NEXT)), (Ok(true), OnDemandState::Held));
    assert_eq!(stand.news(), [] as [&str; 0]);
}

/// Nobody measured what a run with other passes takes: it comes onto a card of its own though there is room by the measure of the build, and nobody is
/// started beside it though the card says there is room.
#[test]
fn a_model_with_a_check_s_passes_has_the_card_to_itself() {
    let stand = Stand::of_two("check-alone");
    stand.asks(NEXT, LOOPED).unwrap();
    for seconds in [1, 58] {
        stand.after_with(seconds, &[ON], &[], 20_000.0);
        assert_eq!((stand.lane().phase, stand.news()), (SwapPhase::Steady, vec![]), "not beside ON");
    }
    let stand = Stand::checked("check-alone-on-it", LOOPED);
    for _ in 0..3 {
        stand.after_with(1, &[NEXT], &[], 20_000.0);
    }
    assert_eq!((stand.news(), stand.may_ask(NEXT)), (vec![], Ok(true)), "nobody is started beside it");
    // The other way about: by its saved line it is an assembly as any, and there is room for both.
    let stand = Stand::checked("check-beside", SAVED);
    stand.after_with(1, &[NEXT], &[], 20_000.0);
    stand.after_with(1, &[NEXT], &[], 20_000.0);
    assert_eq!((stand.news(), stand.may_ask(NEXT)), (vec![starts(ON)], Ok(true)));
}

/// Two checks ask for two models of one card, as those of two nominations may: the second waits until the first is over, however long that is.
#[test]
fn two_checks_of_one_card_go_one_after_the_other() {
    let stand = Stand::checked("check-two", LOOPED);
    stand.asks(ON, LOOPED).unwrap();
    for _ in 0..3 {
        stand.after(60, &[NEXT], &[]);
        assert_eq!((stand.news(), stand.may_ask(NEXT), stand.may_ask(ON)), (vec![], Ok(true), Ok(false)));
    }
    stand.ends(NEXT);
    stand.after(1, &[NEXT], &[]);
    for _ in 0..3 {
        stand.after(1, &[], &[]);
    }
    assert_eq!(stand.news(), [stops(NEXT), format!("start {ON} x3")]);
    stand.after(1, &[ON], &[]);
    assert_eq!((stand.may_ask(NEXT), stand.may_ask(ON)), (Err("over"), Ok(true)));
}

/// Trap 9: a request of the very build the check runs with other passes. The variant leaves at once, the request is answered by the saved line, and the
/// check has the card again only once nobody was answered there for the slice.
#[test]
fn a_request_of_the_same_build_has_its_saved_line_at_once_and_the_check_comes_back_after_the_slice() {
    let stand = Stand::checked("check-own-request", LOOPED);
    let waits = [(NEXT, Some(1_070.0), 0, None)];
    stand.after(5, &[NEXT], &waits);
    assert_eq!((stand.news(), stand.may_ask(NEXT)), (vec![stops(NEXT)], Ok(false)));
    *stand.hands.0.ready.lock().unwrap() = None;
    stand.after(1, &[], &waits);
    stand.after(1, &[], &waits);
    assert_eq!(stand.news(), [starts(NEXT)], "by its saved line");
    stand.ready();
    stand.after(1, &[NEXT], &waits);
    assert_eq!((stand.mark(NEXT), stand.may_ask(NEXT)), (OnDemandState::Open, Ok(false)));
    stand.after(1, &[NEXT], &[(NEXT, None, 1, None)]);
    stand.after(6, &[NEXT], &[(NEXT, None, 0, Some(1_080.0))]);
    assert_eq!(stand.now(), 1_080.0);
    let done = [(NEXT, None, 0, Some(1_080.0))];
    stand.after(59, &[NEXT], &done);
    assert_eq!((stand.news(), stand.mark(NEXT)), (vec![], OnDemandState::Open), "a person thinks before the next message");
    stand.after(1, &[NEXT], &done);
    stand.after(1, &[NEXT], &done);
    assert_eq!(stand.news(), [stops(NEXT)]);
    stand.after(1, &[], &done);
    stand.after(1, &[], &done);
    assert_eq!(stand.news(), [format!("start {NEXT} x3")]);
    stand.after(1, &[NEXT], &done);
    assert_eq!(stand.may_ask(NEXT), Ok(true));
}

/// Point 4 of the issue: a request of another model of the card. What a check brought has no slice, by its saved line neither; one that people used since
/// stays for it as any.
#[test]
fn a_request_of_another_model_of_the_card_waits_for_no_slice_of_a_check() {
    let stand = Stand::checked("check-other-looped", LOOPED);
    stand.after(1, &[NEXT], &[(ON, Some(1_066.0), 0, None)]);
    assert_eq!(
        (stand.news(), stand.may_ask(NEXT)),
        (vec![stops(NEXT)], Ok(false)),
        "with other passes it stops in the same pass"
    );
    let stand = Stand::checked("check-other-saved", SAVED);
    let waits = [(ON, Some(1_075.0), 0, None)];
    stand.after(10, &[NEXT], &waits);
    assert_eq!(stand.may_ask(NEXT), Ok(false));
    stand.after(1, &[NEXT], &waits);
    assert_eq!(stand.news(), [stops(NEXT)], "by its saved line it is held first, as any that leaves");
    stand.after(3, &[], &waits);
    assert_eq!(stand.news(), [starts(ON)]);
    // Somebody was answered by NEXT meanwhile.
    let stand = Stand::checked("check-other-used", SAVED);
    stand.after(1, &[NEXT], &[(NEXT, None, 1, None)]);
    let waits = [(NEXT, None, 0, Some(1_066.0)), (ON, Some(1_077.0), 0, None)];
    stand.after(11, &[NEXT], &waits);
    stand.after(47, &[NEXT], &waits);
    assert_eq!((stand.now(), stand.news()), (1_124.0, vec![]), "it came at 1 065, and its slice is 60 s");
    stand.after(1, &[NEXT], &waits);
    stand.after(1, &[NEXT], &waits);
    assert_eq!(stand.news(), [stops(NEXT)]);
}

/// Trap 2 of #751 for a run with a check's passes. A report made before its stop and heard after it has the memory of that run taken, and names the run
/// no more. Nobody is refused by those figures, whether they waited as it stopped or came later, and no start is planned by them: planned, it would be
/// held up for three seconds more after the machine's word of now, which is asked for at once.
#[test]
fn the_memory_of_before_the_stop_of_a_check_s_run_refuses_nobody() {
    for waited in [true, false] {
        let stand = Stand::checked_in_tight_memory(&format!("check-late-memory-{waited}"));
        let waits = [(ON, Some(stand.now()), 0, None)];
        if !waited {
            stand.ends(NEXT);
        }
        stand.seconds(1, if waited { &waits } else { &[] });
        assert_eq!(stand.news(), [stops(NEXT)]);
        stand.pass(1);
        stand.machine_says(&[Run(NEXT, 71, 4, Some(3))], 1_000, TIGHT);
        let asked = stand.hands.asked();
        for _ in 0..2 {
            stand.seconds(1, &waits);
            assert_eq!(stand.lane().phase, SwapPhase::Steady, "{waited}: no start is planned by those figures");
        }
        assert_eq!((stand.news(), stand.mark(ON)), (vec![], OnDemandState::Held), "{waited}");
        assert!(stand.hands.asked() > asked, "{waited}: the machine is asked for its word");
        stand.machine_says(&[], 30_000, 40.0);
        stand.seconds(2, &waits);
        assert_eq!(stand.news(), [starts(ON)], "{waited}");
    }
}

/// A start made for the check alone gives way too, planned or asked: whoever waits for another model waits for no load of the check's.
#[test]
fn a_start_for_a_check_gives_way_as_its_run_does() {
    for (name, passes) in [("check-loads-looped", LOOPED), ("check-loads-saved", SAVED)] {
        let stand = Stand::of_two(name);
        stand.asks(NEXT, passes).unwrap();
        stand.after(60, &[ON], &[]);
        stand.after(1, &[ON], &[]);
        assert_eq!(stand.news(), [stops(ON)]);
        // Planned: nothing was asked of the machine for it, and nothing need be stopped.
        let waits = [(ON, Some(1_062.0), 0, None)];
        stand.after(1, &[], &waits);
        stand.after(1, &[], &waits);
        assert_eq!(stand.news(), [starts(ON)], "{name}");
        let stand = Stand::of_two(&format!("{name}-asked"));
        stand.asks(NEXT, passes).unwrap();
        stand.after(60, &[ON], &[]);
        stand.after(1, &[ON], &[]);
        stand.after(3, &[], &[]);
        stand.news();
        stand.after(1, &[], &waits);
        stand.after(1, &[], &waits);
        assert_eq!(stand.news(), [stops(NEXT)], "{name}: the machine loads it");
        stand.after(1, &[], &waits);
        stand.after(1, &[], &waits);
        assert_eq!(stand.news(), [starts(ON)], "{name}");
    }
}

/// An ordinary participant: its model stands by its saved line and serves everybody. A request of it stops nobody and holds the check back only while it
/// waits or is answered, and for 5 s after the answer; the same goes for one of a model beside it, for they share the card.
#[test]
fn an_ordinary_participant_is_not_asked_while_a_live_request_is_served() {
    let stand = Stand::checked("check-ordinary", SAVED);
    assert_eq!(stand.mark(NEXT), OnDemandState::Open);
    for (said, may) in [
        ((NEXT, Some(1_066.0), 0, None), false),
        ((NEXT, None, 1, None), false),
        ((NEXT, None, 0, Some(1_063.0)), true),
        ((ON, None, 1, None), false),
        ((ON, None, 0, Some(1_065.0)), true),
    ] {
        stand.after(1, &[NEXT], &[said]);
        assert_eq!((stand.may_ask(NEXT), stand.mark(NEXT)), (Ok(may), OnDemandState::Open), "{said:?}");
    }
    stand.after(200, &[NEXT], &[]);
    assert_eq!((stand.news(), stand.may_ask(NEXT)), (vec![], Ok(true)), "nobody stopped it");
}

/// A request that comes and is answered between two passes is there at neither of them. The check hears of it all the same, for as long as it takes to ask
/// once more after its own answer: it shared the card with that one, which took longer than it does. So it is with a request of the other model there.
#[test]
fn a_request_that_came_and_went_between_two_passes_is_heard_of() {
    for asked in [NEXT, ON] {
        let stand = Stand::checked(&format!("check-short-{asked}"), SAVED);
        stand.after(10, &[NEXT], &[(asked, None, 0, Some(1_070.0))]);
        assert_eq!((stand.now(), stand.may_ask(NEXT)), (1_075.0, Ok(true)), "{asked}: 5 s after an answer");
        let done = [(asked, None, 0, Some(1_075.3))];
        for second in 1..=5 {
            stand.after(1, &[NEXT], &done);
            assert_eq!(stand.may_ask(NEXT), Ok(false), "{asked}, {second}");
        }
        stand.after(1, &[NEXT], &done);
        assert_eq!((stand.may_ask(NEXT), stand.news()), (Ok(true), vec![]), "{asked}: and the check goes on");
    }
}

/// The build runs by its saved line already, brought by people: the check asks it as it stands, and one with other passes waits until they are gone.
#[test]
fn a_check_of_the_build_that_stands_there_already_starts_nothing() {
    let stand = Stand::of_two("check-stands");
    stand.asks(ON, SAVED).unwrap();
    stand.after(1, &[ON], &[]);
    assert_eq!((stand.news(), stand.may_ask(ON)), (vec![], Ok(true)));
    stand.ends(ON);
    stand.asks(ON, LOOPED).unwrap();
    let done = [(ON, None, 0, Some(1_050.0))];
    stand.after(108, &[ON], &done);
    assert_eq!((stand.now(), stand.news(), stand.may_ask(ON)), (1_109.0, vec![], Ok(false)));
    stand.after(1, &[ON], &done);
    stand.after(1, &[ON], &done);
    stand.after(1, &[], &done);
    stand.after(1, &[], &done);
    assert_eq!(stand.news(), [stops(ON), format!("start {ON} x3")]);
}

/// The build answers somebody for longer than the group's slice as a check asks for it with other passes: the answer is heard to its end, and the slice is
/// counted from there.
#[test]
fn a_check_of_a_build_that_answers_waits_for_the_end_of_that_answer() {
    let stand = Stand::of_two("check-long-answer");
    stand.asks(ON, LOOPED).unwrap();
    for _ in 0..4 {
        stand.after(50, &[ON], &[(ON, None, 1, Some(1_000.0))]);
        assert_eq!((stand.lane().phase, stand.mark(ON)), (SwapPhase::Steady, OnDemandState::Open));
    }
    let done = [(ON, None, 0, Some(1_200.0))];
    stand.after(59, &[ON], &done);
    assert_eq!((stand.lane().phase, stand.news(), stand.may_ask(ON)), (SwapPhase::Steady, vec![], Ok(false)));
    for running in [&[ON] as &[&str], &[ON], &[], &[]] {
        stand.after(1, running, &done);
    }
    assert_eq!(stand.news(), [stops(ON), format!("start {ON} x3")]);
}

/// A check asks for the very build that stands on the card by its saved line. A report sampled before that run was stopped comes late, before the machine
/// named the check's run or after it (#781). The output stays held: whoever asks for the build in that second is answered by its saved line, and the run
/// with other passes goes with its check as any.
#[test]
fn a_late_report_of_the_build_s_own_run_opens_its_output_to_nobody() {
    let late = |stand: &Stand, pid: i64| {
        let node = json!({"id": ON, "running": true, "phase": "running", "pid": pid});
        stand.report_nodes(vec![node], 40.0, Some(1_000.0));
    };
    let looped = |name: &str| {
        let stand = Stand::of_two(name);
        let own = stand.hands.pid(ON);
        stand.asks(ON, LOOPED).unwrap();
        stand.after(60, &[ON], &[]);
        for running in [&[ON] as &[&str], &[], &[]] {
            stand.after(1, running, &[]);
        }
        assert_eq!(stand.news(), [stops(ON), format!("start {ON} x3")]);
        (stand, own)
    };
    let named = |name: &str| {
        let (stand, own) = looped(name);
        stand.ready();
        stand.after(1, &[ON], &[]);
        assert_eq!((stand.may_ask(ON), stand.mark(ON)), (Ok(true), OnDemandState::Held));
        stand.pass(1);
        late(&stand, own);
        assert_eq!(stand.mark(ON), OnDemandState::Held, "as the late one is heard");
        stand
    };
    let (stand, own) = looped("check-late-early");
    stand.pass(1);
    late(&stand, own);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(
        (stand.may_ask(ON), stand.mark(ON)),
        (Ok(false), OnDemandState::Held),
        "that run is no more, and the next one loads"
    );
    stand.ready();
    stand.after(1, &[ON], &[]);
    assert_eq!((stand.may_ask(ON), stand.news()), (Ok(true), vec![]));

    let stand = named("check-late-goes-on");
    for _ in 0..3 {
        stand.after(50, &[ON], &[]);
        assert_eq!((stand.may_ask(ON), stand.mark(ON), stand.news()), (Ok(true), OnDemandState::Held, vec![]));
    }

    let stand = named("check-late-ends");
    stand.ends(ON);
    stand.after(1, &[ON], &[]);
    assert_eq!(stand.news(), [stops(ON)]);

    let stand = named("check-late-asked");
    let waits = [(ON, Some(stand.now()), 0, None)];
    stand.after(1, &[ON], &waits);
    assert_eq!((stand.news(), stand.may_ask(ON)), (vec![stops(ON)], Ok(false)));
    stand.after(1, &[], &waits);
    stand.after(1, &[], &waits);
    assert_eq!(stand.news(), [starts(ON)], "by its saved line");
    stand.after(1, &[ON], &waits);
    assert_eq!((stand.mark(ON), stand.may_ask(ON)), (OnDemandState::Open, Ok(false)));
}

impl Stand {
    /// The machine was asked for NEXT with the three passes of a check, and names no run of it yet.
    fn asked_for_a_check(name: &str) -> Self {
        let stand = Self::of_two(name);
        stand.asks(NEXT, LOOPED).unwrap();
        for (seconds, running) in [(60, &[ON] as &[&str]), (1, &[ON]), (3, &[])] {
            stand.after(seconds, running, &[]);
        }
        assert_eq!(stand.news(), [stops(ON), format!("start {NEXT} x3")]);
        stand
    }

    /// A second later the machine names process `pid` of NEXT. Its output takes no request from that word on.
    fn names(&self, pid: i64) {
        self.pass(1);
        let node = json!({"id": NEXT, "running": true, "phase": "running", "pid": pid});
        self.report_nodes(vec![node], 40.0, Some(1_000.0));
        assert_eq!(self.mark(NEXT), OnDemandState::Held, "as process {pid} is heard");
    }

    /// The group has its pass while the proxy says `said`: what the check hears then, and what the machine was asked. NEXT answers nobody.
    fn one_pass(&self, said: &[Said<'_>]) -> (Result<bool, &'static str>, Vec<String>) {
        self.proxy(said);
        self.tick();
        assert_eq!(self.mark(NEXT), OnDemandState::Held);
        (self.may_ask(NEXT), self.news())
    }

    /// The model of a check stands on the card as process 42 and may be asked. Then its machine names 977.
    fn unsure(name: &str) -> Self {
        let stand = Self::asked_for_a_check(name);
        stand.ready();
        stand.names(42);
        assert_eq!(stand.one_pass(&[]), (Ok(true), vec![]));
        stand.names(977);
        stand
    }
}

/// Another process comes in the place of the one the machine named as the check's: a run nobody had named was said late, or the machine rebooted and
/// brought the build up by its saved line. Nothing tells one from the other, and nobody can say with how many passes it runs. It serves nobody, its check
/// asks it nothing, and the group stops it and starts it anew. A late word of either after that is of a run that is no more, and stops nothing.
#[test]
fn a_run_of_which_nobody_can_say_the_passes_is_stopped_and_started_anew() {
    let looped = format!("start {NEXT} x3");
    for (name, named, loads) in
        [("late-first", [41, 42, 42], true), ("boot", [42, 977, 977], false), ("late-amid", [42, 41, 42], false)]
    {
        let stand = Stand::asked_for_a_check(&format!("check-unsure-{name}"));
        if !loads {
            stand.ready();
        }
        stand.names(named[0]);
        assert_eq!(stand.one_pass(&[]), (Ok(!loads), vec![]), "{name}: nobody knows better");
        stand.names(named[1]);
        stand.names(named[2]);
        assert_eq!(stand.one_pass(&[]), (Ok(false), vec![stops(NEXT)]), "{name}");
        *stand.hands.0.ready.lock().unwrap() = None;
        for asked in [vec![], vec![looped.clone()]] {
            stand.pass(1);
            stand.report_with_card(&[], 40.0, Some(31_000.0));
            assert_eq!(stand.one_pass(&[]), (Ok(false), asked), "{name}");
        }
        stand.ready();
        for pid in [43, named[0], 43, named[1], 43] {
            stand.names(pid);
            assert_eq!(stand.one_pass(&[]), (Ok(true), vec![]), "{name}, process {pid}: the run asked for last stands");
        }
        stand.pass(90);
        stand.names(43);
        assert_eq!(stand.one_pass(&[]), (Ok(true), vec![]), "{name}");
    }
}

/// Issue #787: the machine booted after a check asked it for a start, and before it named that one. Whether the build stands by its saved line then, fell by it or came to
/// no process, that is no run and no fall of the check: it is asked nothing and hears of no failure, the group stops that run and starts the one asked for. Of a
/// machine that booted before the asking the one is the check's run, and the others its fall: the check is over, and the model from before it has its card back.
#[test]
fn a_boot_after_the_asking_leaves_a_check_no_run_and_no_fall() {
    let stands = json!({"id": NEXT, "running": true, "phase": "running", "pid": 977});
    let fell = json!({"id": NEXT, "running": false, "phase": "error", "crashed": true, "lastError": "no memory"});
    let unmade = json!({"id": NEXT, "running": false, "phase": "error", "lastError": "no file"});
    let goes = |name: &str, node: &Value, word: &Readiness, up_for: i64| {
        let stand = Stand::asked_for_a_check(&format!("check-boot-{name}-{up_for}"));
        *stand.hands.0.ready.lock().unwrap() = Some(word.clone());
        stand.pass(2);
        let free_mib = if node["running"] == true { 1_000.0 } else { 31_000.0 };
        let mut said = Stand::payload(vec![node.clone()], 40.0, Some(free_mib));
        said["uptimeSec"] = json!(up_for);
        FleetReads::of(&stand.app).record(&said, false).unwrap();
        let (mut may, mut asked) = (BTreeSet::new(), Vec::new());
        for _ in 0..5 {
            let (word, news) = stand.one_pass(&[]);
            may.insert(word);
            stand.pass(1);
            // It does as it is told, and names nobody until its next start is up.
            if !news.is_empty() {
                *stand.hands.0.ready.lock().unwrap() = None;
                stand.report_with_card(&[], 40.0, Some(31_000.0));
            }
            asked.extend(news);
        }
        // Its lane stops one that fell, and so does the sweep, for its machine names it still. The start waits for both.
        asked.dedup();
        (may, asked)
    };
    let (anew, back) = (vec![stops(NEXT), format!("start {NEXT} x3")], vec![stops(NEXT), format!("start {ON}")]);
    assert_eq!(goes("stands", &stands, &Readiness::Ready(None), 1), (BTreeSet::from([Ok(false)]), anew.clone()));
    assert_eq!(goes("stands", &stands, &Readiness::Ready(None), 900), (BTreeSet::from([Ok(true)]), vec![]));
    let ends = [
        ("fell", &fell, Readiness::Failed("no memory".to_string())),
        ("unmade", &unmade, Readiness::Unmade("no file".to_string())),
    ];
    for (name, node, word) in ends {
        assert_eq!(goes(name, node, &word, 1), (BTreeSet::from([Ok(false)]), anew.clone()), "{name}");
        assert_eq!(goes(name, node, &word, 900), (BTreeSet::from([Err("load")]), back.clone()), "{name}");
    }
}

/// Issue #787: nobody can say with how many passes such a run goes, and no page names a number: neither the one the check asked for, nor none, which is what a run by
/// the saved settings says, one that answers everybody.
#[test]
fn a_run_of_which_nobody_can_say_the_passes_is_shown_without_a_number() {
    let shown = |stand: &Stand| {
        let (listed, board) = stand.told(NEXT);
        (listed["check"].clone(), board["check"].clone())
    };
    let stand = Stand::asked_for_a_check("check-unsure-shown");
    stand.ready();
    stand.names(42);
    assert_eq!(stand.one_pass(&[]), (Ok(true), vec![]));
    assert_eq!(shown(&stand), (json!({"passes": 3}), json!({"passes": 3})));
    stand.names(977);
    let unsure = json!({"passes": null, "unsure": true});
    assert_eq!(shown(&stand), (unsure.clone(), unsure));
}

/// The machine takes 20 s over the stop of such a run, and names it all the while. It is asked once. Until it answered the run is held, its check asks it
/// nothing, and nobody is started in its place.
#[test]
fn a_run_of_which_nobody_can_say_the_passes_is_asked_to_stop_once() {
    let stand = Stand::unsure("check-unsure-slow-stop");
    let reply = stand.next_stop_waits();
    assert_eq!(stand.one_pass(&[]), (Ok(false), vec![stops(NEXT)]));
    for second in 1..=20 {
        stand.names(977);
        assert_eq!(stand.one_pass(&[]), (Ok(false), vec![]), "{second} s later");
    }
    stand.let_go_of(NEXT);
    finish(reply, Ok(()));
    *stand.hands.0.ready.lock().unwrap() = None;
    for asked in [vec![], vec![], vec![format!("start {NEXT} x3")]] {
        stand.after(1, &[], &[]);
        assert_eq!(stand.news(), asked);
    }
}

/// The same run once its check is over: it stops, nobody starts it again, and a late word of either process is not one of the build's own. And once a
/// person asks for the build: it stops, and the request is answered by the saved line.
#[test]
fn a_run_of_which_nobody_can_say_the_passes_goes_with_its_check_and_for_a_request() {
    let stand = Stand::unsure("check-unsure-ends");
    stand.ends(NEXT);
    assert_eq!(stand.one_pass(&[]), (Err("over"), vec![stops(NEXT)]));
    let kept = stand.app.admin.read(|doc| VariantRun::kept(&doc["topology"]["serverSlots"][NEXT]));
    assert_eq!(kept, None);
    for pid in [42, 977] {
        stand.names(pid);
        assert_eq!(stand.one_pass(&[]), (Err("over"), vec![]), "process {pid} is no more");
    }

    let stand = Stand::unsure("check-unsure-asked");
    let waits = [(NEXT, Some(stand.now()), 0, None)];
    assert_eq!(stand.one_pass(&waits), (Ok(false), vec![stops(NEXT)]));
    stand.after(1, &[], &waits);
    stand.after(1, &[], &waits);
    assert_eq!(stand.news(), [starts(NEXT)], "by its saved line");
    stand.after(1, &[NEXT], &waits);
    assert_eq!((stand.mark(NEXT), stand.may_ask(NEXT)), (OnDemandState::Open, Ok(false)));
}

/// A check goes on for five minutes, its model falls, and the watchdog of its machine puts another process there. 20 s later a report comes that names the
/// one that fell. The run is the check's as before: it answers nobody else and goes with its check. Once it is stopped, such a report is no word on the
/// build either: its output stays held, and nothing is written of it.
#[test]
fn a_late_report_of_the_process_that_fell_leaves_the_run_with_its_check() {
    for ended in [false, true] {
        let stand = Stand::checked(&format!("check-late-fall-{ended}"), LOOPED);
        let first = stand.hands.pid(NEXT);
        let up = |pid: i64, seconds: i64| {
            let crash = (pid != first).then(|| json!({"count": 1, "failedInRow": 1, "reason": "it died"}));
            json!({"id": NEXT, "running": true, "phase": "running", "pid": pid, "uptimeSec": seconds, "crash": crash})
        };
        let hears = |seconds: u64, node: Value| {
            stand.pass(seconds);
            stand.report_nodes(vec![node], 40.0, Some(1_000.0));
            assert_eq!(stand.mark(NEXT), OnDemandState::Held, "as it is heard");
            stand.one_pass(&[])
        };
        let figures = || {
            stand.app.admin.read(|doc| {
                let slot = &doc["topology"]["serverSlots"][NEXT];
                ["lastRun", "peak", "runs"].map(|key| slot[key].clone())
            })
        };
        assert_eq!(hears(1, up(first, 2)), (Ok(true), vec![]));
        assert_eq!(hears(300, up(first, 302)), (Ok(true), vec![]));
        assert_eq!(hears(5, up(first + 1, 1)), (Ok(true), vec![]), "its watchdog runs the same line");
        if ended {
            stand.ends(NEXT);
            assert_eq!(hears(1, up(first + 1, 2)), (Err("over"), vec![stops(NEXT)]));
            let is = figures();
            assert_eq!((hears(20, up(first, 306)), figures()), ((Err("over"), vec![]), is));
        } else {
            assert_eq!(hears(20, up(first, 306)), (Ok(true), vec![]), "the late one");
            assert_eq!(hears(1, up(first + 1, 22)), (Ok(true), vec![]));
        }
    }
}

/// The controller starts again as the machine has named the other process, and a check asks for the same build with the same passes at once. The doubt is
/// in the record, and the run is not taken for the one asked for.
#[test]
fn a_controller_that_starts_again_is_as_unsure_of_a_run_as_it_was() {
    let Stand { _folder: folder, app, clock, hands } = Stand::unsure("check-unsure-restart");
    app.admin.save().unwrap();
    drop(app);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let stand = Stand { _folder: folder, app, clock, hands };
    stand.asks(NEXT, LOOPED).unwrap();
    let mut news = Vec::new();
    for _ in 0..3 {
        if news.is_empty() {
            stand.names(977);
        } else {
            stand.pass(1);
            stand.report_with_card(&[], 40.0, Some(31_000.0));
        }
        let (ready, asked) = stand.one_pass(&[]);
        assert_eq!(ready, Ok(false), "{news:?}, {asked:?}");
        news.extend(asked);
    }
    assert_eq!(news.first(), Some(&stops(NEXT)));
}

/// `end`: a model with other passes stops, one by its saved line stays, for the card is put back by whoever wants another there. A second `end` does nothing.
#[test]
fn the_end_of_a_check_stops_only_the_run_that_is_not_the_build_s_own() {
    let stand = Stand::checked("check-ends", LOOPED);
    stand.ends(NEXT);
    stand.ends(NEXT);
    assert_eq!(stand.may_ask(NEXT), Err("over"));
    stand.after(1, &[NEXT], &[]);
    assert_eq!(stand.news(), [stops(NEXT)]);
    stand.after(1, &[], &[(NEXT, Some(1_067.0), 0, None)]);
    stand.after(1, &[], &[(NEXT, Some(1_067.0), 0, None)]);
    assert_eq!(stand.news(), [starts(NEXT)], "the next start goes by the saved line");
    let stand = Stand::checked("check-ends-saved", SAVED);
    stand.ends(NEXT);
    for _ in 0..3 {
        stand.after(30, &[NEXT], &[]);
    }
    assert_eq!((stand.news(), stand.mark(NEXT)), (vec![], OnDemandState::Open));
    // Asked for before the last one ends, the model that was there before comes next, and nobody else in between.
    let stand = Stand::checked("check-puts-back", LOOPED);
    stand.asks(ON, SAVED).unwrap();
    stand.after(1, &[NEXT], &[]);
    assert_eq!((stand.news(), stand.may_ask(NEXT)), (vec![], Ok(true)), "one that is asked for stays");
    stand.ends(NEXT);
    stand.after(1, &[NEXT], &[]);
    stand.after(1, &[], &[]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.news(), [stops(NEXT), starts(ON)]);
    stand.after(1, &[ON], &[]);
    assert_eq!(stand.may_ask(ON), Ok(true));
    // The one checked last and the one that was there before are one build: it is asked for anew once its check is over, and no sooner.
    let stand = Stand::checked("check-puts-itself-back", LOOPED);
    assert_eq!(stand.asks(NEXT, SAVED), Err("busy"));
    stand.ends(NEXT);
    assert_eq!((stand.asks(NEXT, SAVED), stand.may_ask(NEXT)), (Ok(()), Ok(false)));
    stand.after(1, &[NEXT], &[]);
    assert_eq!((stand.news(), stand.may_ask(NEXT)), (vec![stops(NEXT)], Ok(false)));
    stand.after(1, &[], &[]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.news(), [starts(NEXT)], "by its saved line");
    stand.after(1, &[NEXT], &[]);
    assert_eq!((stand.may_ask(NEXT), stand.mark(NEXT)), (Ok(true), OnDemandState::Open));
}

/// A check that is over before its model came: a start planned is not asked, one the machine loads is stopped where nobody else wants it so.
#[test]
fn the_end_of_a_check_lets_go_of_the_start_made_for_it() {
    let stand = Stand::of_two("check-ends-early");
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(60, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    stand.ends(NEXT);
    stand.after(3, &[], &[]);
    stand.after(1, &[], &[]);
    assert!(!stand.hands.done().iter().any(|said| said.contains("x3")), "{:?}", stand.hands.done());
    let stand = Stand::of_two("check-ends-loading");
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(60, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    stand.after(3, &[], &[]);
    stand.ends(NEXT);
    stand.news();
    stand.after(1, &[], &[]);
    assert_eq!(stand.news(), [stops(NEXT)]);
}

/// Trap 4: a start with other passes that came to nothing is a word for the check, and none on the build: its requests are served as ever.
#[test]
fn a_failed_start_with_other_passes_is_no_failure_of_the_build() {
    let refused = |stand: &Stand| stand.hands.0.starts.lock().unwrap().push_back(Err("no such file".to_string()));
    let fails = |stand: &Stand| *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed("no memory".to_string()));
    let tries: [(&str, Does<'_>); 2] = [("refused", &refused), ("fell", &fails)];
    for (name, how) in tries {
        for (kind, passes) in [("looped", LOOPED), ("saved", SAVED)] {
            let stand = Stand::of_two(&format!("check-fails-{name}-{kind}"));
            stand.asks(NEXT, passes).unwrap();
            stand.after(60, &[ON], &[]);
            stand.after(1, &[ON], &[]);
            how(&stand);
            stand.after(3, &[], &[]);
            stand.after(1, &[], &[]);
            assert_eq!(stand.may_ask(NEXT), Err("load"), "{name}, {kind}");
            let own = passes.is_none();
            assert_eq!(
                stand.swap().failed.contains_key(NEXT),
                own,
                "{name}, {kind}: only the saved line's failure is the build's"
            );
            assert_eq!(matches!(stand.mark(NEXT), OnDemandState::Failed(_)), own, "{name}, {kind}");
        }
    }
    let stand = Stand::of_two("check-fails-served");
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(60, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    refused(&stand);
    stand.after(3, &[], &[]);
    stand.news();
    let waits = [(NEXT, Some(1_064.0), 0, None)];
    stand.after(1, &[], &waits);
    stand.after(1, &[], &waits);
    assert_eq!(stand.news(), [starts(NEXT)], "a request is served by the saved line, and hears no refusal");
}

/// A build whose saved line does not start is given up on: the check of it does not wait for a card it would do nothing with.
#[test]
fn a_check_by_the_saved_line_of_a_build_that_does_not_start_hears_it_at_once() {
    let stand = Stand::of_two("check-gives-up");
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::FellAgain("no such tensor".to_string()));
    stand.asks(NEXT, SAVED).unwrap();
    stand.after(60, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    stand.after(3, &[], &[]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.may_ask(NEXT), Err("load"));
    stand.asks(NEXT, SAVED).unwrap();
    assert_eq!(stand.may_ask(NEXT), Ok(false));
    stand.news();
    stand.after(1, &[], &[]);
    assert_eq!(stand.may_ask(NEXT), Err("load"), "its requests are refused for longer than a moment");
    assert!(!stand.hands.done().contains(&starts(NEXT)));
    // With other passes it may start yet.
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(1, &[], &[]);
    assert_eq!(stand.may_ask(NEXT), Ok(false));
}

/// What the check hears of its build besides the card: a word for each end, and the first word stays.
#[test]
fn each_end_of_a_check_has_its_word() {
    use crate::domain::build_fields::Field;
    let stand = Stand::checked("check-words", LOOPED);
    assert_eq!(stand.asks("c0a1b2c99", LOOPED), Err("gone"));
    assert_eq!(stand.asks(LONE, LOOPED), Err("group"), "in no group");
    assert_eq!(stand.asks(NEXT, SAVED), Err("busy"));
    assert_eq!(stand.asks(NEXT, LOOPED), Ok(()), "the same asked again");
    assert_eq!(stand.may_ask(NEXT), Ok(true), "and is the same wish");
    let saves = |key: &str, value: Value| {
        stand.app.admin.saving(|doc| {
            let mut topology = crate::store::topology::Topology::of(doc);
            topology.find_slot(NEXT).unwrap()["config"][key] = value.clone();
        });
    };
    saves(Field::EXTRA_ARGS.name(), json!("--seed 7"));
    stand.after(1, &[NEXT], &[]);
    assert_eq!(stand.may_ask(NEXT), Err("changed"));
    assert_eq!(stand.news(), [stops(NEXT)], "a run of settings that are no more is nobody's");
    stand.switch(false).unwrap();
    stand.after(1, &[], &[]);
    assert_eq!(stand.may_ask(NEXT), Err("changed"), "the first word stays");
    stand.app.on_demand.wishes.over(NEXT, "hand");
    assert_eq!(stand.may_ask(NEXT), Err("changed"), "a person's press after it is no other word");
    assert_eq!(stand.asks(NEXT, LOOPED), Err("group"), "the group is switched off");
    stand.switch(true).unwrap();
    // The check is over and asks anew as a pass still works by what it asked before: what comes of that is no word on the new one.
    stand.asks(NEXT, LOOPED).unwrap();
    let before = Wishes::live(&stand.app)[NEXT].number;
    stand.ends(NEXT);
    stand.asks(NEXT, LOOPED).unwrap();
    stand.app.on_demand.wishes.close(NEXT, before, "load");
    assert_eq!(stand.may_ask(NEXT), Ok(false));
    let ends: [(&str, Does<'_>); 5] = [
        ("hand", &|stand| stand.app.on_demand.wishes.over(NEXT, "hand")),
        ("moved", &|stand| {
            let line = json!({"command": "{home}/run --port {port} --model {model}", "health": "/health"});
            let on = json!({"engine": "example", "version": {"kind": "exact", "value": "v2"}, "launch": line});
            stand.app.admin.saving(|doc| {
                let id = crate::domain::engine_ids::EngineIds::put(doc, &stand.app.runners, &on).unwrap()["engineId"].clone();
                crate::store::topology::Topology::of(doc).find_slot(NEXT).unwrap()["engineId"] = id["number"].clone();
            });
        }),
        ("off", &|stand| drop(stand.switch(false).unwrap())),
        ("left", &|stand| {
            let group = stand.group();
            stand.app.admin.saving(|doc| doc["topology"]["onDemandGroups"][&group]["cellIds"] = json!([ON]));
        }),
        ("gone", &|stand| {
            stand.app.admin.saving(|doc| drop(crate::store::topology::Topology::of(doc).slots().shift_remove(NEXT)));
        }),
    ];
    for (word, end) in ends {
        let stand = Stand::checked(&format!("check-word-{word}"), LOOPED);
        end(&stand);
        stand.pass(1);
        stand.tick();
        assert_eq!(stand.may_ask(NEXT), Err(word));
    }
}

/// A controller that starts again knows of no check: the run with other passes that still stands there leaves, and the build is served by its saved line.
#[test]
fn a_controller_that_starts_again_lets_go_of_a_check_s_run_and_of_no_other() {
    for (name, passes, asked) in [("looped", LOOPED, vec![stops(NEXT)]), ("saved", SAVED, vec![])] {
        let Stand { _folder: folder, app, clock, hands } = Stand::checked(&format!("check-restart-{name}"), passes);
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let stand = Stand { _folder: folder, app, clock, hands };
        assert_eq!(stand.mark(NEXT), if passes.is_some() { OnDemandState::Held } else { OnDemandState::Open });
        for _ in 0..3 {
            stand.after(1, &[NEXT], &[]);
        }
        assert_eq!(stand.news(), asked, "{name}");
        assert_eq!(stand.may_ask(NEXT), Err("over"));
    }
}

/// Builds in no group any more: a group deleted leaves its models running, and nobody lets go of one with a check's passes but the sweep. Until it stops
/// its output takes no request. A machine nobody hears is asked nothing, and one that did not stop it is asked again half a minute later.
#[test]
fn a_check_s_run_of_a_build_in_no_group_is_held_and_stopped() {
    let stand = Stand::checked("check-group-deleted", LOOPED);
    stand.after(1, &[NEXT], &[]);
    let output = stand.output(NEXT);
    let marks = |stand: &Stand| OnDemandSwitch::of(&stand.app).marks();
    let group = stand.group();
    stand.app.admin.saving(|doc| drop(doc["topology"]["onDemandGroups"].as_object_mut().unwrap().shift_remove(&group)));
    assert_eq!(marks(&stand)[&output]["state"], "held");
    stand.pass(400);
    stand.tick();
    assert_eq!(stand.news(), [] as [&str; 0], "nobody knows what runs there");
    stand.hands.0.stops.lock().unwrap().push_back(Err("the machine is busy".to_string()));
    let passes = |seconds: u64| {
        stand.pass(seconds);
        stand.report_with_card(&[NEXT], 40.0, Some(1_000.0));
        stand.tick();
    };
    passes(1);
    assert_eq!(stand.news(), [stops(NEXT)]);
    passes(29);
    assert_eq!(stand.news(), [] as [&str; 0]);
    passes(1);
    assert_eq!(stand.news(), [stops(NEXT)]);
    stand.pass(1);
    stand.report_with_card(&[], 40.0, Some(31_000.0));
    stand.tick();
    assert_eq!((marks(&stand).get(&output), stand.news()), (None, vec![]), "its next run is its own");
}

/// The machine takes 38 s over the stop of a sweep, and says no. It is asked once meanwhile, and again half a minute after its answer, though the pass
/// read that answer 5 s late.
#[test]
fn a_sweep_asks_for_a_stop_once_however_long_the_machine_takes() {
    let stand = Stand::checked("check-sweep", LOOPED);
    let group = stand.group();
    stand.app.admin.saving(|doc| drop(doc["topology"]["onDemandGroups"].as_object_mut().unwrap().shift_remove(&group)));
    let asked_after = |seconds: u64| {
        stand.pass(seconds);
        stand.report_with_card(&[NEXT], 40.0, Some(1_000.0));
        stand.tick();
        stand.news()
    };
    let reply = stand.next_stop_waits();
    assert_eq!(asked_after(1), [stops(NEXT)]);
    for seconds in [1, 30, 7] {
        assert_eq!(asked_after(seconds), [] as [&str; 0]);
    }
    finish(reply, Err(rules::AppError::new("still up")));
    for seconds in [5, 24] {
        assert_eq!(asked_after(seconds), [] as [&str; 0]);
    }
    assert_eq!(asked_after(1), [stops(NEXT)]);
}

/// A check's model fell, and its machine takes a few seconds to let go of it. The check asks for the same again at once. Nothing is started while that stop
/// is under way, for it might end the new run. Then the model comes anew: it answers nobody else, and goes once its check is over.
#[test]
fn a_build_is_not_started_while_the_stop_of_its_fallen_run_is_under_way() {
    let stand = Stand::checked("check-falls-slow-stop", LOOPED);
    // Neither build of the group comes up for nobody: such a start of each failed before.
    let refused = [ON, NEXT].map(str::to_string);
    stand.app.on_demand.swaps().get_mut(&stand.group()).unwrap().idle_refused.extend(refused);
    let fallen = json!({"id": NEXT, "running": false, "phase": "error", "crashed": true, "lastError": "no memory"});
    let passes = |fallen: Option<&Value>| {
        stand.pass(1);
        stand.report_nodes(fallen.into_iter().cloned().collect(), 40.0, Some(31_000.0));
        stand.proxy(&[]);
        stand.tick();
        stand.news()
    };
    let reply = stand.next_stop_waits();
    assert_eq!((passes(Some(&fallen)), stand.may_ask(NEXT)), (vec![stops(NEXT)], Err("load")));
    stand.asks(NEXT, LOOPED).unwrap();
    for second in 1..=5 {
        assert_eq!(passes(Some(&fallen)), [] as [&str; 0], "{second} s later");
    }
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { ref to, asked: false, .. } if to == NEXT));
    stand.let_go_of(NEXT);
    finish(reply, Ok(()));
    let news = [passes(None), passes(None)].concat();
    assert_eq!((news, stand.mark(NEXT)), (vec![format!("start {NEXT} x3")], OnDemandState::Held));
    stand.ready();
    stand.names(43);
    assert_eq!(stand.one_pass(&[]), (Ok(true), vec![]));
    stand.ends(NEXT);
    assert_eq!(stand.one_pass(&[]), (Err("over"), vec![stops(NEXT)]));
}

/// The machine keeps a run that fell as a failed cell and says why. For one with a check's passes that is no word on the build: nothing of it is said of
/// the build, no request is refused, and the machine is asked to let go of it.
#[test]
fn a_check_s_run_that_fell_is_no_fall_of_the_build() {
    for (name, passes) in [("looped", LOOPED), ("saved", SAVED)] {
        let stand = Stand::checked(&format!("check-falls-{name}"), passes);
        stand.after(1, &[NEXT], &[]);
        stand.ends(NEXT);
        stand.pass(1);
        let crash = json!({"count": 2, "at": 1_066, "failedInRow": 2, "gaveUp": true, "reason": "no memory"});
        let fallen =
            json!({"id": NEXT, "running": false, "phase": "error", "crashed": true, "lastError": "no memory", "crash": crash});
        stand.report_nodes(vec![fallen], 40.0, Some(31_000.0));
        let view = GroupView::all(&stand.app).remove(0);
        let cell = view.cell(NEXT).unwrap();
        let own = passes.is_none();
        assert_eq!((cell.error.is_some(), cell.falls > 0, cell.other_run.is_none()), (own, own, own), "{name}");
        let (listed, shown) = stand.told(NEXT);
        assert_eq!((&shown["phase"], shown.get("check")), (&json!(if own { "error" } else { "stopped" }), None), "{name}");
        assert_eq!((shown["crash"].is_object(), shown["lastError"] == "no memory"), (own, own), "{name}: {shown}");
        assert_eq!(listed.get("check"), None, "{name}");
        stand.proxy(&[]);
        stand.tick();
        assert_eq!(
            stand.hands.done().contains(&stops(NEXT)),
            !own,
            "{name}: a cell that fell is the build's, and stays to be read"
        );
        assert!(own || stand.mark(NEXT) == OnDemandState::Held, "{name}: a request brings it up");
    }
}

/// The model of a check falls at work: the check hears so, and nobody brings that run up for it again. The machine still names that run as the next check
/// asks for the same: one that was asked for before the check is no fall of its own. Of one that falls as it loads the machine is asked itself, and the
/// journal of the group says why.
#[test]
fn a_check_hears_that_its_model_fell() {
    let falls = |stand: &Stand| {
        stand.pass(1);
        let fallen = json!({"id": NEXT, "running": false, "phase": "error", "crashed": true, "lastError": "no memory"});
        stand.report_nodes(vec![fallen], 40.0, Some(31_000.0));
        stand.proxy(&[]);
        stand.tick();
    };
    let looped = format!("start {NEXT} x3");
    let stand = Stand::checked("check-falls-at-work", LOOPED);
    stand.hands.0.stops.lock().unwrap().push_back(Err("the machine is busy".to_string()));
    falls(&stand);
    assert_eq!(stand.may_ask(NEXT), Err("load"));
    let news = stand.news();
    assert!(news.contains(&stops(NEXT)) && !news.contains(&looped), "{news:?}");
    stand.asks(NEXT, LOOPED).unwrap();
    falls(&stand);
    assert_eq!(stand.may_ask(NEXT), Ok(false));

    let stand = Stand::of_two("check-falls-as-it-loads");
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(60, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    stand.after(3, &[], &[]);
    assert_eq!(stand.news(), [stops(ON), looped]);
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed("no memory".to_string()));
    falls(&stand);
    assert_eq!(stand.may_ask(NEXT), Err("load"));
    let last = stand.swap().history.back().unwrap().clone();
    assert_eq!((&last["to"], &last["error"]), (&json!(NEXT), &json!("no memory")), "{last}");
}

/// The model of a check fell at work, and its machine brought it back. The last start by the saved line had failed, and while requests hear of that the
/// group takes no load for a start it waits for: the model has its place on the card as it loads. It is asked nothing until it runs.
#[test]
fn a_model_its_machine_still_loads_is_asked_nothing() {
    let stand = Stand::checked("check-loads", LOOPED);
    let failed = "no memory".to_string();
    stand.app.on_demand.swaps().get_mut(&stand.group()).unwrap().record_failure(NEXT, failed, stand.now());
    let crash = json!({"count": 1, "failedInRow": 1, "retryTry": 2, "reason": "it died"});
    for loading in [true, true, false] {
        stand.pass(1);
        let node = json!({"id": NEXT, "running": true, "phase": "running", "loading": loading, "pid": 9, "crash": crash});
        stand.report_nodes(vec![node], 40.0, Some(1_000.0));
        stand.proxy(&[]);
        stand.tick();
        assert_eq!((stand.lane().phase, stand.swap().holds(NEXT).is_some()), (SwapPhase::Steady, true), "it has its place");
        assert_eq!((stand.may_ask(NEXT), stand.news()), (Ok(!loading), vec![]), "loading: {loading}");
    }
}

/// Settings saved since the start of the model that stands there: a check by the saved line is a check of those, and not of what runs.
#[test]
fn a_check_by_the_saved_line_waits_for_a_run_of_the_settings_saved_now() {
    let stand = Stand::of_two("check-older");
    let ready = json!({"at": 1_001, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": 8_192}], "ramMiB": 4_096});
    let hears = |seconds: u64| {
        stand.pass(seconds);
        let up = stand.now() - 970.0;
        let node = json!({"id": ON, "running": true, "phase": "running", "pid": 8, "uptimeSec": up, "ready": ready});
        stand.report_nodes(vec![node], 40.0, Some(1_000.0));
        stand.proxy(&[]);
        stand.tick();
    };
    hears(1);
    stand.app.admin.saving(|doc| {
        crate::store::topology::Topology::of(doc).find_slot(ON).unwrap()["config"]["CTX_SIZE"] = json!("4096");
    });
    stand.asks(ON, SAVED).unwrap();
    hears(1);
    assert_eq!((stand.may_ask(ON), stand.news()), (Ok(false), vec![]));
    hears(59);
    hears(1);
    assert_eq!(stand.news(), [stops(ON)]);
    stand.after(1, &[], &[]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.news(), [starts(ON)]);
    stand.ready();
    stand.after(1, &[ON], &[]);
    assert_eq!(stand.may_ask(ON), Ok(true));
}

/// Point 3 of the work: the pages are told whose run stands on the card, in the group's list and on the board alike. One with a check's passes says so until
/// it stops, and a request has its card at once; one by the saved line serves everybody, and is a run as any once the check is over.
#[test]
fn the_pages_are_told_whose_run_it_is() {
    for (name, passes, goes) in [("looped", LOOPED, "free"), ("saved", SAVED, "on")] {
        let stand = Stand::checked(&format!("check-told-{name}"), passes);
        stand.after(1, &[NEXT], &[]);
        let check = json!({"passes": passes});
        let (listed, shown) = stand.told(NEXT);
        assert_eq!((&listed["check"], &shown["check"], &shown["phase"]), (&check, &check, &json!("running")), "{name}");
        assert_eq!(listed["goes"], json!({"card": 0, "reason": goes}), "{name}");
        let (listed, shown) = stand.told(ON);
        assert_eq!((listed.get("check"), shown.get("check")), (None, None), "{name}: the other of the group");
        stand.ends(NEXT);
        let (listed, shown) = stand.told(NEXT);
        let still = passes.map(|_| &check);
        assert_eq!((listed.get("check"), shown.get("check")), (still, still), "{name}: the check is over");
    }
    // The machine was asked for the run, and its report does not name one yet.
    let stand = Stand::of_two("check-told-asked");
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(60, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    stand.after(3, &[], &[]);
    let (listed, shown) = stand.told(NEXT);
    assert_eq!((&listed["check"], &listed["goes"]["reason"]), (&json!({"passes": 3}), &json!("free")));
    assert_eq!((shown.get("check"), &shown["phase"]), (None, &json!("stopped")));
    // One that a check only waits for is as it was: nobody has it on a card.
    let stand = Stand::of_two("check-told-waits");
    stand.asks(NEXT, SAVED).unwrap();
    stand.after(1, &[ON], &[]);
    assert_eq!(stand.told(NEXT).0.get("check"), None);
}

/// A pass comes once a second. The word of one that was more than 3 s ago is none on who waits now, and the next pass says it again.
#[test]
fn a_check_goes_by_no_word_older_than_three_seconds() {
    let stand = Stand::checked("check-old-word", LOOPED);
    stand.pass(3);
    assert_eq!(stand.may_ask(NEXT), Ok(true));
    stand.pass(1);
    assert_eq!(stand.may_ask(NEXT), Ok(false));
    stand.after(0, &[NEXT], &[]);
    assert_eq!((stand.may_ask(NEXT), stand.news()), (Ok(true), vec![]));
    // Why a check is over is so whenever it is asked.
    let fallen = json!({"id": NEXT, "running": false, "phase": "error", "crashed": true, "lastError": "no memory"});
    stand.report_nodes(vec![fallen], 40.0, Some(31_000.0));
    stand.tick();
    stand.pass(60);
    assert_eq!(stand.may_ask(NEXT), Err("load"));
}

/// A person switches on the group of the other card, and the machine takes 8 s over the start of its model. No group has its pass meanwhile, the check's
/// neither. In the middle of it somebody is answered by the model of the check, in less than a second: that is old news as the next pass looks, and the
/// check hears of it by the word it does not get.
#[test]
fn a_check_hears_no_old_word_while_a_pass_waits_for_the_start_of_another_group() {
    let stand = cards::stand("check-other-group");
    cards::group(&stand, 0, &[cards::WIDE]);
    let after = |seconds: u64, said: &[Said<'_>]| {
        stand.pass(seconds);
        cards::report_with_card(&stand, &[cards::WIDE], 40.0, Some((1, 31_000.0)));
        stand.proxy(said);
        stand.tick();
    };
    after(1, &[]);
    stand.asks(cards::WIDE, SAVED).unwrap();
    after(60, &[]);
    assert_eq!((stand.may_ask(cards::WIDE), stand.news()), (Ok(true), vec![]));
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (app, clock, hears) = (Arc::clone(&stand.app), Arc::clone(&stand.clock), Arc::clone(&heard));
    *stand.hands.0.amid_start.lock().unwrap() = Some(Box::new(move || {
        for _ in 0..8 {
            clock.pass(1);
            hears.lock().unwrap().push(app.on_demand.wishes.ready(cards::WIDE, app.now()));
        }
    }));
    cards::group(&stand, 1, &[cards::SMALL]);
    for asked in [vec![], vec![starts(cards::SMALL)]] {
        after(1, &[]);
        assert_eq!(stand.news(), asked);
    }
    let said = [[Ok(true); 2].as_slice(), &[Ok(false); 6]].concat();
    assert_eq!(*heard.lock().unwrap(), said, "the last word is of the pass a second before");
    assert_eq!(stand.may_ask(cards::WIDE), Ok(false), "the pass is over, and what it read is 8 s old");
    let answered = stand.now() - 5.0;
    after(1, &[(cards::WIDE, None, 0, Some(answered))]);
    assert_eq!(stand.may_ask(cards::WIDE), Ok(true), "the next pass knows of no answer that is news");
}

/// A resident is still answered as it gives its card to a check. The group is switched off for a moment, which ends the check, and on again: nobody asks
/// for the card any more, and the resident keeps it.
#[test]
fn a_resident_that_left_for_a_check_stays_once_the_group_is_on_again() {
    let stand = Stand::of_two("check-off-amid-drain");
    let answered = [(ON, None, 1, None)];
    stand.asks(NEXT, LOOPED).unwrap();
    stand.after(60, &[ON], &[]);
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { .. }));
    stand.switch(false).unwrap();
    stand.after(1, &[ON], &answered);
    assert!(matches!(stand.lane().phase, SwapPhase::Leaving { .. }));
    stand.switch(true).unwrap();
    for said in [&answered[..], &[], &[]] {
        stand.after(1, &[ON], said);
    }
    assert_eq!((stand.lane().phase, stand.news(), stand.may_ask(NEXT)), (SwapPhase::Steady, vec![], Err("off")));
}

/// A check brought its model by the saved line, and the model is still answered as its group is switched off for a moment and on again. The start made for
/// the check is long over: the model keeps the card as any other resident does.
#[test]
fn a_model_a_check_brought_by_its_saved_line_stays_once_the_group_is_on_again() {
    let stand = Stand::checked("check-off-and-on", SAVED);
    let answered = [(NEXT, None, 1, None)];
    stand.switch(false).unwrap();
    stand.after(1, &[NEXT], &answered);
    assert!(matches!(stand.lane().phase, SwapPhase::Leaving { .. }));
    stand.switch(true).unwrap();
    for said in [&answered[..], &[], &[]] {
        stand.after(1, &[NEXT], said);
    }
    assert_eq!((stand.lane().phase, stand.news()), (SwapPhase::Steady, vec![]));
}

/// The journal of the group says why a model left its card: for a check, or with the group's switch.
#[test]
fn the_journal_says_whether_a_model_left_for_a_check_or_with_the_switch() {
    for (name, word, other, leaves) in [
        ("check-journal", "check", "off", &(|stand: &Stand| stand.ends(NEXT)) as Does),
        ("check-journal-off", "off", "check", &|stand| drop(stand.switch(false).unwrap())),
    ] {
        let stand = Stand::checked(name, if word == "check" { LOOPED } else { SAVED });
        leaves(&stand);
        for running in [&[NEXT][..], &[NEXT], &[]] {
            stand.after(1, running, &[]);
        }
        assert!(stand.news().contains(&stops(NEXT)), "{name}");
        let last = stand.swap().history.back().unwrap().clone();
        assert_eq!((&last["from"], last.get(word), last.get(other)), (&json!(NEXT), Some(&json!(true)), None), "{last}");
    }
}

/// What nobody can say now is no leave to ask: a silent machine, a proxy that does not say its requests, a group an engine's move has.
#[test]
fn a_check_asks_nothing_while_nobody_can_say_who_waits() {
    let stand = Stand::checked("check-silent-proxy", SAVED);
    stand.pass(16);
    stand.report_with_card(&[NEXT], 40.0, Some(1_000.0));
    stand.tick();
    assert_eq!(stand.may_ask(NEXT), Ok(false), "the proxy's word is 16 s old");
    stand.after(1, &[NEXT], &[]);
    assert_eq!(stand.may_ask(NEXT), Ok(true));
    let stand = Stand::checked("check-silent-machine", SAVED);
    stand.pass(400);
    stand.proxy(&[]);
    stand.tick();
    assert!(matches!(stand.mark(NEXT), OnDemandState::Silent(_)));
    assert_eq!((stand.may_ask(NEXT), stand.news()), (Ok(false), vec![]));
    let stand = Stand::checked("check-busy-group", SAVED);
    let group = stand.group();
    stand.app.admin.saving(|doc| {
        let to = json!({"number": "E1", "rowId": "r-0000000000000001", "version": "v1"});
        let job = json!({"cellId": ON, "hostId": "hotel", "output": "old", "name": "Reading", "place": {"group": {"id": group}}, "to": to,
            "tries": 0, "after": null, "phase": "starting", "silent": false});
        doc.insert("engineMoves".into(), json!({"sample": {"restarts": [job]}}));
    });
    stand.after(1, &[NEXT], &[]);
    assert_eq!(stand.may_ask(NEXT), Ok(false));
}

#[test]
fn quiet_checks_replace_a_resident_even_when_the_number_is_unchanged() {
    let stand = Stand::of_two("quiet-resident");
    let other = OtherPasses { run: CheckRun::Quiet(None), words: None };
    Wishes::ask(&stand.app, ON, Some(other)).unwrap();
    stand.after(60, &[ON], &[]);
    assert_eq!(stand.may_ask(ON), Ok(false));
    stand.after(1, &[ON], &[]);
    stand.after(1, &[], &[]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.news(), [stops(ON), format!("start {ON} quiet")]);
    stand.ready();
    stand.after(1, &[ON], &[]);
    stand.after(1, &[ON], &[]);
    assert_eq!(stand.may_ask(ON), Ok(true));
    assert_eq!(stand.mark(ON), OnDemandState::Held);
    stand.ends(ON);
    stand.asks(ON, SAVED).unwrap();
    stand.after(1, &[ON], &[]);
    stand.after(1, &[], &[]);
    stand.after(1, &[], &[]);
    assert_eq!(stand.news(), [stops(ON), starts(ON)]);
}

#[test]
fn merge_check_a_start_uses_both_figures_of_the_previous_version() {
    for passes in [SAVED, LOOPED] {
        let stand = Stand::measured_on_b10(if passes.is_some() { "check-other-room" } else { "check-former-room" });
        stand.names_version("b11");
        stand.asks(NEXT, passes).unwrap();
        let view = GroupView::all(&stand.app).remove(0);
        let demand = Demand::default();
        let (wished, _) =
            OnDemandSwitch::of(&stand.app).with_wishes((&view, &demand), &mut stand.swap(), &Wishes::live(&stand.app));
        let cell = wished.cell(NEXT).unwrap();
        assert!(cell.for_check());
        let need = cell.start_need();
        assert_eq!((need.card, need.ram), (Some(8_192.), Some(4_096.)));
        assert_eq!(cell.waiting().ram_mib, need.ram);
    }
}

#[test]
fn merge_check_d_the_running_build_measured_on_the_former_version_can_answer_now() {
    let stand = Stand::measured_on_b10("check-former-running");
    stand.names_version("b11");
    stand.measure(NEXT, 8_192, 4_096);
    let view = GroupView::all(&stand.app).remove(0);
    let run = &view.cell(NEXT).unwrap().last_run;
    assert_eq!(run["state"], "measured");
    assert_eq!(run["formerVersion"], "b10");
    stand.asks(NEXT, SAVED).unwrap();
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(stand.may_ask(NEXT), Ok(true));
    assert!(stand.news().is_empty());
}

#[test]
fn merge_check_e_a_failed_check_start_does_not_bar_the_unmeasured_build() {
    for immediate in [true, false] {
        let stand = Stand::new(if immediate { "check-start-error" } else { "check-load-error" });
        if immediate {
            stand.hands.0.starts.lock().unwrap().push_back(Err("not installed".into()));
        }
        *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed("load failed".into()));
        stand.asks(NEXT, SAVED).unwrap();
        stand.after(1, &[], &[]);
        stand.after(1, &[], &[]);
        if !immediate {
            stand.after(1, &[], &[]);
        }
        assert_eq!(stand.may_ask(NEXT), Err("load"));
        let view = GroupView::all(&stand.app).remove(0);
        assert!(stand.swap().failed.contains_key(NEXT));
        assert!(stand.swap().unfit(view.cell(NEXT).unwrap(), stand.now()).is_none(), "start refused immediately: {immediate}");
    }
}

/// Issue #787: the check hears at once that its model cannot come, and ON keeps the card. The requests of the build hear so too where the line refused is its own, and only
/// for half a minute.
#[test]
fn a_check_takes_nobody_off_the_card_for_a_start_that_would_be_refused() {
    for passes in [SAVED, LOOPED] {
        let stand = Stand::of_two(&format!("check-refused-ahead-{}", passes.is_some()));
        stand.loses(NEXT, true);
        stand.asks(NEXT, passes).unwrap();
        stand.after(60, &[ON], &[]);
        assert_eq!(
            (stand.may_ask(NEXT), stand.news(), stand.lane().phase),
            (Err("load"), vec![], SwapPhase::Steady),
            "{passes:?}"
        );
        assert_eq!(stand.mark(ON), OnDemandState::Open);
        assert_eq!(stand.swap().failed.contains_key(NEXT), passes == SAVED, "{passes:?}");
        let view = GroupView::all(&stand.app).remove(0);
        assert!(stand.swap().unfit(view.cell(NEXT).unwrap(), stand.now()).is_none(), "{passes:?}");
    }
}
