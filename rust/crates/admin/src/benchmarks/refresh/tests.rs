//! When a source is read again, over sites of a test's own and a clock in its hand. The models are made up.

use super::super::attempt::Attempt;
use super::super::page::BenchPage;
use super::super::page::tests::Stand;
use super::super::sources::SourceRow;
use super::*;
use crate::tests::{HandClock, StandIn};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const NOW: u64 = 1_000_000;

fn no_hub() -> StandIn {
    StandIn::table(Vec::new())
}

/// The outside with both boards of LMArena and nothing else: every other source fails.
fn arena_alone() -> StandIn {
    Stand::sites(vec![("config=text&", Stand::board("otter-7b", 1400.0)), ("config=webdev&", Stand::board("otter-7b", 1500.0))])
}

/// The sources a page that opens has read. They are looked at when the reading is over: the clock in the test's hand stands still
/// meanwhile, so that what was read bears its time.
fn opened(stand: &Stand) -> Vec<&'static str> {
    BenchPage::of(&stand.app).status();
    stand.quiet();
    let (now, held) = (stand.app.now(), stand.app.bench_page.held());
    let tried = |id: &str| held.states.get(id).map(|state| state.tried);
    let read_now = |id: &&str| matches!(tried(id), Some(Attempt::Came(at) | Attempt::Failed(at)) if at == now);
    BenchRefresh::ids().filter(read_now).collect()
}

/// The sources an answer of the page says are being read.
fn loading(said: &Value) -> Vec<&'static str> {
    BenchRefresh::ids().filter(|id| said["sources"][id]["state"] == json!("loading")).collect()
}

fn state(stand: &Stand, id: &str) -> Value {
    BenchPage::of(&stand.app).answer()["sources"][id].clone()
}

/// The hosts asked, in order; the Open LLM Leaderboard, which has a rule of its own, left out.
fn hosts(stand: &Stand) -> Vec<String> {
    let targets = stand.outside.targets();
    let own = targets.iter().filter(|target| !target.contains("open-llm-leaderboard"));
    own.map(|target| target.trim_start_matches('/').split('/').next().unwrap().to_string()).collect()
}

/// Every source as it is after a read of it at the clock's time, but `failed`, which did not come.
fn read_but(stand: &Stand, failed: &str) {
    let now = stand.app.now();
    let mut held = stand.app.bench_page.held();
    for id in BenchRefresh::ids() {
        let whole = Ok(Reading { rows: Vec::new(), snapshot: String::new() });
        let came = if id == failed { Err("timed out".to_string().into()) } else { whole };
        held.states.entry(id.to_string()).or_default().came(came, now);
    }
}

#[test]
fn a_source_that_failed_is_left_alone_for_ten_minutes_and_then_read_alone() {
    let clock = HandClock::at(NOW);
    let stand = Stand::with_clock("one-failed", &[], no_hub(), arena_alone(), clock.clone());
    read_but(&stand, "lmarena");
    assert_eq!(state(&stand, "lmarena")["state"], json!("error"));
    clock.pass(60);
    assert_eq!(opened(&stand), Vec::<&str>::new(), "a minute later: nothing is read");
    assert_eq!(hosts(&stand), Vec::<String>::new());
    clock.pass(600);
    assert_eq!(opened(&stand), ["lmarena"], "eleven minutes later: the failed one, and none of those that came");
    assert_eq!(hosts(&stand), ["datasets-server.huggingface.co"; 2], "its two boards, and no other site");
    let read = state(&stand, "lmarena");
    assert_eq!((&read["state"], &read["rows"], &read["error"]), (&json!("ready"), &json!(1), &json!("")));
}

#[test]
fn what_was_never_read_is_read_at_the_first_opening_and_what_came_after_twelve_hours() {
    let clock = HandClock::at(NOW);
    let stand = Stand::with_clock("first-opening", &[], no_hub(), arena_alone(), clock.clone());
    assert_eq!(state(&stand, "lmarena"), json!({"state": "idle", "rows": 0, "snapshot": "", "error": "", "ageHours": null}));
    assert_eq!(opened(&stand), BenchRefresh::ids().collect::<Vec<_>>());
    let of_the_leaderboard = |target: &String| target.contains("open-llm-leaderboard");
    assert!(stand.outside.targets().iter().any(of_the_leaderboard), "the Open LLM Leaderboard is asked for with them");
    read_but(&stand, "none of them");
    clock.pass(12 * 3600);
    assert_eq!(opened(&stand), Vec::<&str>::new());
    clock.pass(1);
    assert_eq!(opened(&stand), BenchRefresh::ids().collect::<Vec<_>>());
}

#[test]
fn the_button_has_all_seven_read_and_two_readings_never_run_at_once() {
    let speaks = Arc::new(AtomicBool::new(false));
    let outside = Stand::silent("lmarena-ai", &speaks, Stand::nothing);
    let stand = Stand::with_clock("button", &[], no_hub(), outside, HandClock::at(NOW));
    read_but(&stand, "tau");
    let page = BenchPage::of(&stand.app);
    let all: Vec<&str> = BenchRefresh::ids().collect();
    assert_eq!(page.refresh(), json!({"ok": true, "started": all}), "those that came a moment ago too");
    Stand::until("LMArena was asked", || stand.outside.targets().iter().any(|target| target.contains("lmarena-ai")));
    assert_eq!(state(&stand, "livebench")["state"], json!("error"), "the source before it is read by now");
    // While it runs: an opening adds nothing, and a press adds what was read already.
    assert_eq!(loading(&page.status()), all[1..], "the first one failed just now, and is left alone");
    assert_eq!(page.refresh(), json!({"ok": true, "started": ["livebench"]}));
    assert_eq!(page.refresh(), json!({"ok": true, "started": []}));
    assert_eq!(Arc::strong_count(&stand.app), 2, "one thread reads");
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    let asked = hosts(&stand);
    let first = asked.first().cloned().unwrap();
    let of = |host: &str| asked.iter().filter(|asked| *asked == host).count();
    assert_eq!(
        asked.iter().take_while(|host| **host == first).count() * 2,
        of(&first),
        "the first source twice, the press's read of it too"
    );
    assert_eq!(of("artificialanalysis.ai"), 1, "and the last one once");
    assert!(BenchRefresh::ids().all(|id| state(&stand, id)["state"] == json!("error")), "none is said to be reading any more");
}

#[test]
fn numbers_of_a_packed_copy_come_to_the_page_that_opened_on_an_empty_memory() {
    // The hub is slower than the sources: were the names read after them, the page would look for the last time too early.
    let speaks = Arc::new(AtomicBool::new(false));
    let hub = Stand::silent("", &speaks, |head| {
        std::thread::sleep(Duration::from_millis(400));
        let base = if head.contains("/packer/") { r#""base_model:quantized:acme/Otter-7B""# } else { "" };
        StandIn::answer("200 OK", "", format!(r#"{{"tags": [{base}]}}"#).as_bytes())
    });
    let stand = Stand::of("empty-memory", &["Otter-7B-i1-GGUF/packer"], hub, arena_alone());
    let page = BenchPage::of(&stand.app);
    assert_eq!(page.answer()["models"][0]["values"], json!({}), "nothing is known yet");
    assert_eq!(loading(&page.status()).len(), 7, "the very answer that starts the reading says so");
    speaks.store(true, Ordering::SeqCst);
    // As the page does it: it looks again while a source is being read, and no longer.
    let mut said = page.answer();
    while said["sources"].as_object().unwrap().values().any(|source| source["state"] == json!("loading")) {
        std::thread::sleep(Duration::from_millis(5));
        said = page.answer();
    }
    assert_eq!(said["models"][0]["slug"], json!("otter-7b"));
    assert_eq!(said["models"][0]["values"]["arena_elo"]["value"], json!(1400.0));
}

#[test]
fn a_silent_hub_holds_the_sources_up_no_longer_than_the_cards_time() {
    let (short, long) = (Duration::from_secs(1), Duration::from_secs(20));
    // Of twenty cards eight are asked for at once: what ends such a reading is the time of them all. Of five it is the time of a question.
    for (folders, pace) in [(20, Pace { question: long, pass: short }), (5, Pace { question: short, pass: long })] {
        let speaks = Arc::new(AtomicBool::new(false));
        let hub =
            Stand::silent("", &speaks, |_| StandIn::answer("200 OK", "", br#"{"tags": ["base_model:quantized:acme/Otter-7B"]}"#));
        let library: Vec<String> = (0..folders).map(|at| format!("Otter-7B-pack{at}-GGUF/packer")).collect();
        let library: Vec<&str> = library.iter().map(String::as_str).collect();
        let stand = Stand::of(&format!("hub-silent-{folders}"), &library, hub, arena_alone());
        let began = Instant::now();
        assert_eq!(BenchRefresh { app: &stand.app, pace }.all().map(|started| started.len()), Ok(7));
        Stand::until("the sources were read", || !stand.app.bench_page.held().reading);
        let took = began.elapsed();
        assert_eq!(state(&stand, "lmarena")["state"], json!("ready"), "the sources are read all the same");
        assert!(took < Duration::from_secs(6), "one second for {folders} cards, and the sources waited {took:?}");
        speaks.store(true, Ordering::SeqCst);
    }
    let own = BenchRefresh::of(&Stand::of("own-pace", &[], no_hub(), arena_alone()).app).pace;
    assert_eq!((own.question, own.pass), (Duration::from_secs(12), Duration::from_secs(30)), "what the page itself waits");
}

#[test]
fn a_silent_page_of_the_index_holds_no_reading_up() {
    let speaks = Arc::new(AtomicBool::new(false));
    let outside = Stand::silent("artificialanalysis.ai/leaderboards/", &speaks, Stand::nothing);
    let stand = Stand::of("index-silent-next", &["Otter-7B-GGUF/acme"], no_hub(), outside);
    let page = BenchPage::of(&stand.app);
    let asked = |stand: &Stand, word: &str| stand.outside.targets().iter().filter(|target| target.contains(word)).count();
    page.refresh();
    Stand::until("the index was asked", || asked(&stand, "artificialanalysis.ai/leaderboards/") > 0);
    assert_eq!(page.refresh()["started"].as_array().unwrap().len(), 7, "the first reading is over for the page");
    Stand::until("the last source was read again", || asked(&stand, "artificialanalysis.ai/agents/") == 2);
    Stand::until("the second reading ended", || state(&stand, "aa-coding")["state"] == json!("error"));
    assert_eq!(asked(&stand, "artificialanalysis.ai/leaderboards/"), 1, "and the index was silent all the while");
    speaks.store(true, Ordering::SeqCst);
}

#[test]
fn a_card_that_did_not_come_is_asked_for_by_an_opening_though_no_source_is_due() {
    let clock = HandClock::at(NOW);
    let up = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&up);
    let hub = StandIn::serving_at_once(move |_| {
        if told.load(Ordering::SeqCst) {
            return StandIn::answer("200 OK", "", br#"{"tags": ["base_model:quantized:acme/Otter-7B"]}"#);
        }
        StandIn::answer("503 Service Unavailable", "", b"later")
    });
    // The index has a number for the folder's own name: nothing but the card is due.
    let index = Stand::sites(vec![("artificialanalysis.ai/leaderboards/", Stand::index(&[("otter", "Otter", Some(12.0))]))]);
    let stand = Stand::with_clock("card-due", &["Otter-GGUF/packer"], hub, index, clock.clone());
    assert_eq!(opened(&stand).len(), 7);
    read_but(&stand, "none of them");
    let asked = stand.hub.targets().len();
    up.store(true, Ordering::SeqCst);
    clock.pass(60);
    assert_eq!(opened(&stand), Vec::<&str>::new());
    assert_eq!(stand.hub.targets().len(), asked, "a minute later it is left alone");
    clock.pass(600);
    let said = BenchPage::of(&stand.app).status();
    assert_eq!(loading(&said), Vec::<&str>::new(), "no source is said to be reading for a card's sake");
    stand.quiet();
    assert!(stand.hub.targets().len() > asked);
    assert_eq!(BenchPage::of(&stand.app).answer()["models"][0]["slug"], json!("otter-7b"));
}

#[test]
fn an_index_that_did_not_come_is_asked_for_by_an_opening_though_no_source_is_due() {
    let clock = HandClock::at(NOW);
    let hub = StandIn::table(vec![Stand::card("acme/Otter-7B-GGUF", &[])]);
    let stand = Stand::with_clock("index-due", &["Otter-7B-GGUF/acme"], hub, arena_alone(), clock.clone());
    let asked = || stand.outside.targets().iter().filter(|target| target.contains("artificialanalysis.ai/leaderboards/")).count();
    assert_eq!(opened(&stand).len(), 7);
    read_but(&stand, "none of them");
    assert_eq!(asked(), 1);
    clock.pass(60);
    assert_eq!((opened(&stand), asked()), (Vec::new(), 1), "a minute later the site is left alone");
    clock.pass(600);
    assert_eq!(
        (opened(&stand), asked()),
        (Vec::new(), 2),
        "eleven minutes later it is asked, and no source is read for its sake"
    );
}

#[test]
fn a_reading_that_breaks_off_leaves_no_source_reading_for_good() {
    let stand = Stand::of("broken-off", &[], no_hub(), arena_alone());
    let refresh = BenchRefresh::of(&stand.app);
    assert!(!refresh.mark(BenchRefresh::ids()).1);
    assert!(refresh.mark(BenchRefresh::ids()).1, "while it runs a second one is not started");
    drop(Turn { app: &stand.app, over: false });
    assert_eq!(state(&stand, "tau")["state"], json!("idle"), "as it was before");
    assert!(!stand.app.bench_page.held().reading, "and the next question has it read");
}

#[test]
fn a_reading_that_ended_takes_no_marks_from_the_next_one() {
    let stand = Stand::of("ended", &[], no_hub(), arena_alone());
    let mut first = Turn { app: &stand.app, over: false };
    assert!(first.next().is_none(), "no source waits: the first one is over");
    assert!(!BenchRefresh::of(&stand.app).mark(BenchRefresh::ids()).1, "and the next one begins");
    drop(first);
    assert_eq!(loading(&BenchPage::of(&stand.app).answer()).len(), 7, "the first one's thread ends later");
    assert!(stand.app.bench_page.held().reading);
}

#[test]
fn a_part_of_a_reading_is_shown_with_what_is_missing_named() {
    let clock = HandClock::at(NOW);
    let stand = Stand::with_clock("shortfall", &[], no_hub(), arena_alone(), clock.clone());
    let reading = |name: &str| {
        let values = json!({"arena_elo": {"value": 1400.0}}).as_object().unwrap().clone();
        Reading { rows: vec![SourceRow { name: name.to_string(), slug: name.to_string(), values }], snapshot: String::new() }
    };
    let put = |came: Result<Reading, Shortfall>| {
        stand.app.bench_page.held().states.entry("lmarena".to_string()).or_default().came(came, stand.app.now());
        let page = BenchPage::of(&stand.app).answer();
        (page["sources"]["lmarena"].clone(), page["readings"]["lmarena"]["rows"][0]["name"].clone())
    };
    put(Ok(reading("otter-7b")));
    clock.pass(3600);
    // A part is no reading: the age is that of the last whole one.
    let said = json!({"state": "error", "rows": 1, "snapshot": "", "error": "webdev board: timed out", "ageHours": 1.0});
    let part = Shortfall { words: "webdev board: timed out".to_string(), rest: Some(reading("heron-9b")) };
    assert_eq!(put(Err(part)), (said.clone(), json!("heron-9b")), "the part that came takes the place of the last good reading");
    let mut none = said;
    none["error"] = json!("timed out");
    assert_eq!(
        put(Err("timed out".to_string().into())),
        (none, json!("heron-9b")),
        "with no part at all the numbers stay as they are"
    );
}
