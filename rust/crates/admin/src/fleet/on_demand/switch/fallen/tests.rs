//! What a machine's watchdog hears as it would bring a fallen assembly of a group back (issue #755, trap 7): what a request of it would find now,
//! the first time and the third. Before, it started the assembly on a card given to another meanwhile, and one of the two had no memory left.

use super::reading::{Run, WAITS};
use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::StandIn;
use crate::web::server::ServedOnce;

const FELL: &str = "CUDA error: out of memory";
const STANDS: Run = Run(ON, 70, 100, Some(90));

impl Stand {
    /// NEXT fell, and its machine is about to start it again: beside `others`, with so much of the card and of the machine's memory taken.
    fn next_fell(&self, others: &[Run], free_mib: i64, used_gb: f64) {
        self.pass(1);
        self.next_said(
            self.said(others, free_mib, 0, used_gb),
            FELL,
            json!({"count": 1, "failedInRow": 1, "retryTry": 2, "reason": FELL}),
        );
        self.pass(1);
    }

    /// The report `said`, with NEXT fallen in it: in these words, and with this note of the fall.
    fn next_said(&self, mut said: Value, words: &str, crash: Value) {
        said["llamaNodes"].as_array_mut().unwrap().push(json!({"id": NEXT, "running": false, "phase": "error", "crashed": true,
            "exitCode": 1, "lastError": words, "crash": crash}));
        FleetReads::of(&self.app).record(&said, false).unwrap();
    }

    /// The refusal its machine hears; none where it may start NEXT.
    fn refused_back(&self) -> Option<Value> {
        let said = CellOps::of(&self.app).start_after_fall("hotel", NEXT);
        (said["refused"] == json!(true)).then(|| json!({"key": said["key"], "params": said["params"]}))
    }

    fn comes(&self) -> bool {
        GroupView::all(&self.app).remove(0).cell(NEXT).unwrap().coming
    }

    /// The refusal of the group: it has no place for NEXT now.
    fn no_place(&self) -> Option<Value> {
        Some(json!({"key": "onDemandStartAfterFall", "params": {"cell": "sierra-b", "group": "GPU 0"}}))
    }
}

/// It stays down, and its machine writes the refusal behind the reason, in English. The page of the group says what it fell of alone (#772).
#[test]
fn one_its_group_keeps_down_is_said_by_what_it_fell_of() {
    let stand = Stand::measured_pair("back-words", 1_000.0);
    stand.next_fell(&[STANDS], 1_000, 40.0);
    let refused = CellOps::of(&stand.app).start_after_fall("hotel", NEXT);
    let down = refused["error"].as_str().unwrap();
    assert!(down.starts_with("the on-demand group GPU 0 has no place for sierra-b now"), "the condition: {down}");
    assert!(!down.contains(NEXT) && !down.contains(&stand.group()), "the codes of the caravan stand on no page: {down}");
    let words = format!("{FELL} — not restarting it: {down}");
    let note = json!({"count": 1, "failedInRow": 1, "gaveUp": true, "reason": FELL, "refused": refused});
    stand.next_said(stand.said(&[STANDS], 1_000, 0, 40.0), &words, note);
    stand.pass(1);
    assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"], json!({"reason": "failed", "error": FELL}));
}

type Waits = (&'static str, Option<f64>, usize, Option<f64>);
const LONE_WAITS: Waits = (LONE, Some(999.0), 0, None);

#[test]
fn a_fallen_one_comes_back_by_itself_where_a_request_would_put_it() {
    let later = (NEXT, Some(1_000.0), 0, None);
    for (name, others, free, used_gb, waits, may) in [
        ("free", vec![], 30_000, 40.0, vec![], true),
        ("beside", vec![STANDS], 20_000, 40.0, vec![], true),
        ("no-room", vec![STANDS], 1_000, 40.0, vec![], false),
        ("no-ram", vec![], 30_000, 60.0, vec![], false),
        ("another-waits", vec![], 30_000, 40.0, vec![LONE_WAITS], false),
        ("waits-longer", vec![], 30_000, 40.0, vec![WAITS[0], LONE_WAITS], true),
        ("waits-less", vec![], 30_000, 40.0, vec![later, LONE_WAITS], false),
        ("its-own-waits", vec![STANDS], 1_000, 40.0, vec![WAITS[0]], false),
    ] {
        let stand = Stand::measured_pair(&format!("back-{name}"), 1_000.0).with_lone();
        stand.next_fell(&others, free, used_gb);
        stand.proxy(&waits);
        assert_eq!(stand.refused_back(), if may { None } else { stand.no_place() }, "{name}");
        assert_eq!(stand.comes(), may, "{name}: on its way from the answer on, before any report names it");
        assert!(stand.hands.done().is_empty(), "{name}: the group itself starts and stops nobody for it");
        assert!(stand.swap().history.is_empty() && stand.lane().phase == SwapPhase::Steady, "{name}: a question changes nothing");
    }
}

/// The proxy that does not say what its requests do: nobody is known to wait, nor known not to. The group decides nothing then, for its machine neither.
#[test]
fn it_stays_down_while_the_proxy_says_nothing() {
    let stand = Stand::measured_pair("back-proxy-silent", 1_000.0);
    stand.proxy(&[]);
    stand.pass(60);
    stand.next_fell(&[], 30_000, 40.0);
    assert_eq!(stand.refused_back(), stand.no_place());
    stand.proxy(&[]);
    assert_eq!(stand.refused_back(), None, "negative: it says that nobody waits");
}

/// The group waits for this very start: its card is kept for it, whoever else waits there. And that the group gave up on it is no reason: on a free
/// card nobody waits for, a third try costs nothing.
#[test]
fn it_comes_back_where_the_group_waits_for_it_and_where_the_group_gave_up() {
    let stand = Stand::measured_pair("back-awaited", 1_000.0).with_lone();
    stand.says(&[], 10_000, 0);
    stand.seconds(3, &[WAITS[0], LONE_WAITS]);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    stand.next_fell(&[], 10_000, 40.0);
    assert_eq!(stand.refused_back(), None, "awaited");
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::FellAgain(FELL.to_string()));
    stand.seconds(1, &[WAITS[0]]);
    assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(_)));
    stand.next_fell(&[], 10_000, 40.0);
    stand.proxy(&[]);
    assert_eq!(stand.refused_back(), None, "given up");
    stand.proxy(&[LONE_WAITS]);
    assert_eq!(stand.refused_back(), stand.no_place(), "negative: another waits for the card");
}

/// Another start is under way: the memory of the machine is one, and a request would wait for its end.
#[test]
fn it_stays_down_while_another_of_the_group_starts() {
    let stand = Stand::measured_pair("back-another-starts", 1_000.0).with_lone();
    stand.says(&[], 30_000, 0);
    stand.seconds(3, &[LONE_WAITS]);
    assert_eq!(stand.hands.done(), [format!("start {LONE}")]);
    stand.next_fell(&[], 30_000, 40.0);
    stand.proxy(&[]);
    assert_eq!(stand.refused_back(), stand.no_place());
}

/// What it takes of the card is unknown: the group would take everybody off for it, so it comes back by itself to a card with nobody on it.
#[test]
fn one_of_unknown_size_comes_back_to_an_empty_card_alone() {
    for (name, others, may) in [("beside", vec![STANDS], false), ("alone", vec![], true)] {
        let stand = Stand::measured_pair(&format!("back-unknown-{name}"), 1_000.0);
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"]["CTX_SIZE"] = json!("8192"));
        stand.next_fell(&others, 20_000, 40.0);
        stand.proxy(&[]);
        assert_eq!(stand.refused_back(), if may { None } else { stand.no_place() }, "{name}");
    }
}

/// From the machine's «yes» until a report names the run the card is its: a request that comes in that minute waits for it to be ready.
#[test]
fn its_card_is_given_to_nobody_as_it_comes_back() {
    let stand = Stand::measured_pair("back-and-kept", 1_000.0).with_lone();
    stand.next_fell(&[], 10_000, 40.0);
    stand.proxy(&[]);
    assert_eq!(stand.refused_back(), None);
    stand.seconds(5, &[LONE_WAITS]);
    assert!(stand.hands.done().is_empty(), "{:?}", stand.hands.done());
    assert_eq!(cards::said(&stand, &stand.group(), LONE)["waits"], json!({"reason": "behind", "card": 0, "first": NEXT}));
}

/// A refusal of another kind stands before it, in its own words, whatever stands on the card, and a start its machine is refused is on its way nowhere.
#[test]
fn a_group_switched_off_refuses_it_as_ever() {
    for (name, others, free) in [("free", vec![], 30_000), ("taken", vec![STANDS], 1_000)] {
        let stand = Stand::measured_pair(&format!("back-off-{name}"), 1_000.0);
        stand.switch(false).unwrap();
        stand.next_fell(&others, free, 40.0);
        stand.proxy(&[]);
        assert_eq!(stand.refused_back().unwrap()["key"], "onDemandStartGroupOff", "{name}");
        assert!(!stand.comes(), "{name}");
    }
}

/// The report kept may be a minute old, and of before another came onto the card past the switch: the machine is heard before it is answered.
#[test]
fn the_machine_is_heard_before_it_is_answered() {
    for (name, others, free, may) in [("taken-since", vec![STANDS], 1_000, false), ("free-still", vec![], 30_000, true)] {
        let stand = Stand::measured_pair(&format!("back-heard-{name}"), 1_000.0);
        stand.next_fell(&[], 30_000, 40.0);
        stand.proxy(&[]);
        let mut state = stand.said(&others, free, 0, 40.0);
        state["controllerUrl"] = json!("http://controller.test");
        let row = ("/api/state".to_string(), "200 OK".to_string(), String::new(), state.to_string().into_bytes());
        let scout = StandIn::table(vec![row]);
        stand.app.admin.change(|doc| Topology::of(doc).hosts()["hotel"]["agentUrl"] = json!(scout.address()));
        assert_eq!(stand.refused_back(), if may { None } else { stand.no_place() }, "{name}");
    }
}

/// What a page wrote to it keeps its place in the line: the question is of one request more, and makes none younger.
#[test]
fn a_message_of_a_page_that_waits_longer_brings_it_back() {
    let stand = Stand::measured_pair("back-page", 1_000.0).with_lone();
    stand.app.on_demand.pages.keep(NEXT, json!({}), 990.0).unwrap();
    stand.next_fell(&[], 10_000, 40.0);
    stand.proxy(&[LONE_WAITS]);
    assert_eq!(stand.refused_back(), None);
}

/// The door its machine asks at. One that does not say why it asks is a boot, or a program of before: it hears what it heard.
#[test]
fn a_machine_says_that_it_fell_at_the_door() {
    let stand = Stand::measured_pair("back-door", 1_000.0);
    stand.next_fell(&[STANDS], 1_000, 40.0);
    stand.proxy(&[]);
    let token = stand.app.auth.fleet_token_ensure().unwrap();
    let ask = |more: &str| {
        let head = format!(
            "GET /api/fleet/cell-start?hostId=hotel&cell={NEXT}{more} HTTP/1.1\r\nHost: localhost\r\nX-Caravan-Token: {token}\r\nConnection: close\r\n\r\n"
        );
        let response = ServedOnce::answer(&stand.app, &AllRoutes::table().unwrap(), &head).unwrap();
        let answer: Value = serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        json!({"refused": answer["refused"], "key": answer["key"], "params": answer["params"]})
    };
    let no_place = stand.no_place().unwrap();
    assert_eq!(ask("&fell=1"), json!({"refused": true, "key": no_place["key"], "params": no_place["params"]}));
    for more in ["", "&fell=0"] {
        assert_eq!(ask(more), json!({"refused": null, "key": null, "params": null}), "«{more}»");
    }
}

/// The coordinator's condition: a boot asks by the same door, and is no fall. This controller still keeps the report of before the reboot, and by it
/// the other one stands on the card: neither start is refused, and the card stays empty for nobody.
#[test]
fn a_boot_is_no_fall() {
    let stand = Stand::measured_pair("back-boot", 1_000.0);
    stand.says(&[Run(ON, 70, 100, Some(90)), Run(NEXT, 71, 100, Some(90))], 1_000, 0);
    stand.proxy(&[]);
    let ops = CellOps::of(&stand.app);
    for cell in [ON, NEXT] {
        assert!(ops.start_request("hotel", cell)["refused"].is_null(), "{cell}");
    }
    stand.next_fell(&[STANDS], 1_000, 40.0);
    assert_eq!(stand.refused_back(), stand.no_place(), "negative: a fall");
}

/// The card its group put it on is another's by now, and the other of the two is free: a request would go there, and so does it.
#[test]
fn it_comes_back_on_the_card_a_request_would_find() {
    let stand = cards::stand("back-elsewhere");
    let desk = OnDemandGroups::of(&stand.app);
    let body =
        json!({"hostId": "hotel", "cards": [0, 1], "cellIds": [cards::SMALL, cards::WIDE], "sliceMinutes": 1, "waitSeconds": 10});
    let id = desk.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
    desk.switch(&json!({"groupId": id, "on": true})).unwrap();
    desk.place(cards::SMALL, 0).unwrap();
    desk.place(cards::WIDE, 0).unwrap();
    stand.pass(1);
    let fell = json!({"id": cards::SMALL, "running": false, "phase": "error", "crashed": true, "lastError": FELL});
    let stands = json!({"id": cards::WIDE, "running": true, "phase": "running", "pid": 7, "ready": {"at": 990}});
    let mut said = cards::payload(vec![stands, fell], 10.0);
    said["installedEngines"] = crate::tests::PinsHeld::list(&stand.app.runners);
    FleetReads::of(&stand.app).record(&said, false).unwrap();
    stand.pass(1);
    stand.proxy(&[]);
    let said = CellOps::of(&stand.app).start_after_fall("hotel", cards::SMALL);
    assert!(said["refused"].is_null(), "{said}");
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(1));
}

#[test]
fn the_restart_of_a_fallen_run_takes_precedence_over_the_old_error() {
    let stand = Stand::measured_pair("fall-then-restart", 1_000.0);
    stand.next_fell(&[], 30_000, 10.);
    stand.proxy(&WAITS);
    assert_eq!(stand.refused_back(), None);
    stand.tick();
    let said = cards::said(&stand, &stand.group(), NEXT);
    assert_eq!(said["waits"]["reason"], "starting", "{}", said["waits"]);
}

#[test]
fn a_second_fall_ends_the_start_the_machine_took() {
    let stand = Stand::measured_pair("another-fall", 1_000.0);
    stand.next_fell(&[], 30_000, 10.);
    stand.by_hand(NEXT).taken(stand.app.now());
    stand.next_fell(&[], 30_000, 10.);
    assert!(stand.comes(), "a repeat of the old failure");
    let mut said = stand.said(&[], 30_000, 0, 10.);
    said["llamaNodes"] = json!([{"id":NEXT,"running":false,"phase":"error","crashed":true,
        "exitCode":1,"lastError":FELL,"crash":{"count":2,"failedInRow":2,"reason":FELL}}]);
    FleetReads::of(&stand.app).record(&said, false).unwrap();
    assert!(!stand.comes());
}
