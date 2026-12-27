//! When a source is read again, over sites of a test's own and a clock in its hand. The models are made up.

use super::super::attempt::Attempt;
use super::super::sources::SourceRow;
use super::super::tests::Stand;
use super::*;
use crate::tests::{HandClock, StandIn};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const NOW: u64 = 1_000_000;

fn no_hub() -> StandIn {
    StandIn::table(Vec::new())
}

/// The outside with WebDev Arena and nothing else: every other source fails.
fn arena_alone() -> StandIn {
    Stand::sites(vec![("config=webdev&", Stand::board("otter-7b", 1500.0))])
}

/// The sources a page that opens has read. They are looked at when the reading is over: the clock in the test's hand stands still
/// meanwhile, so that what was read bears its time.
fn opened(stand: &Stand) -> Vec<&'static str> {
    let models = stand.files.iter().map(|file| OurModel::participant(file)).collect();
    BenchRefresh::of(&stand.app).nominations(models);
    stand.quiet();
    let (now, held) = (stand.app.now(), stand.app.bench_page.held());
    let tried = |id: &str| held.states.get(id).map(|state| state.tried);
    let read_now = |id: &&str| matches!(tried(id), Some(Attempt::Came(at) | Attempt::Failed(at)) if at == now);
    BenchRefresh::ids().filter(read_now).collect()
}

fn loading(stand: &Stand) -> Vec<&'static str> {
    let held = stand.app.bench_page.held();
    BenchRefresh::ids().filter(|id| held.states.get(*id).is_some_and(|state| state.loading)).collect()
}

fn state(stand: &Stand, id: &str) -> Value {
    let held = stand.app.bench_page.held();
    let idle = super::super::sources::SourceState::default();
    let s = held.states.get(id).unwrap_or(&idle);
    json!({"state":s.word(),"rows":s.reading.as_ref().map_or(0,|r|r.rows.len()),"error":s.error,"at":s.loaded_at})
}

/// The board hosts asked, in order. The shared index list follows its own clock.
fn hosts(stand: &Stand) -> Vec<String> {
    let targets = stand.outside.targets();
    let own = targets.iter().filter(|target| !target.contains("artificialanalysis.ai"));
    own.map(|target| target.trim_start_matches('/').split('/').next().unwrap().to_string()).collect()
}

/// Every source as it is after a read of it at the clock's time, but `failed`, which did not come.
fn read_but(stand: &Stand, failed: &str) {
    let now = stand.app.now();
    let mut held = stand.app.bench_page.held();
    for id in BenchRefresh::ids() {
        let whole = Ok(Reading { rows: Vec::new(), snapshot: String::new() });
        let came = if id == failed { Err("timed out".to_string()) } else { whole };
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
    assert_eq!(hosts(&stand), ["datasets-server.huggingface.co"], "the WebDev board and no other site");
    let read = state(&stand, "lmarena");
    assert_eq!((&read["state"], &read["rows"], &read["error"]), (&json!("ready"), &json!(1), &json!("")));
}

#[test]
fn what_was_never_read_is_read_at_the_first_opening_and_what_came_after_twelve_hours() {
    let clock = HandClock::at(NOW);
    let stand = Stand::with_clock("first-opening", &[], no_hub(), arena_alone(), clock.clone());
    assert_eq!(state(&stand, "lmarena"), json!({"state": "idle", "rows": 0, "error": "", "at": null}));
    assert_eq!(opened(&stand), BenchRefresh::ids().collect::<Vec<_>>());
    read_but(&stand, "none of them");
    clock.pass(12 * 3600);
    assert_eq!(opened(&stand), Vec::<&str>::new());
    clock.pass(1);
    assert_eq!(opened(&stand), BenchRefresh::ids().collect::<Vec<_>>());
}

/// The clock ran ahead as the page was opened, and somebody put it right since.
#[test]
fn what_is_dated_later_than_now_is_asked_of_the_sites_again_and_not_of_the_memory() {
    let clock = HandClock::at(NOW);
    let stand = Stand::with_clock("clock-put-back", &[], no_hub(), arena_alone(), clock.clone());
    let all: Vec<_> = BenchRefresh::ids().collect();
    let board = || hosts(&stand).iter().filter(|host| *host == "datasets-server.huggingface.co").count();
    assert_eq!((opened(&stand), board()), (all.clone(), 1));
    clock.put(-3 * 86_400);
    assert_eq!((opened(&stand), board()), (all, 2), "the site itself, and not the page it gave by the other clock");
    assert_eq!(state(&stand, "lmarena")["at"], json!(stand.app.now()));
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
    let page = || {
        let mut page = json!({"nominations":{"front":{"source":"arena_webdev"}},"participants":{
            "p":{"file":"Otter-7B-i1-GGUF/packer/model-q4.gguf","passes":0}}});
        super::super::Benchmarks::of(&stand.app).nominations(&mut page);
        page["sources"]["arena_webdev"].clone()
    };
    assert_eq!(page()["loading"], true);
    speaks.store(true, Ordering::SeqCst);
    Stand::until("the model card and source", || page()["loading"] == false);
    assert_eq!(page()["ratings"]["p"], 1500.0);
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
        let models = stand.files.iter().map(|file| OurModel::participant(file)).collect();
        BenchRefresh { app: &stand.app, pace }.nominations(models);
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
    assert_eq!(opened(&stand).len(), 3);
    read_but(&stand, "none of them");
    let asked = stand.hub.targets().len();
    up.store(true, Ordering::SeqCst);
    clock.pass(60);
    assert_eq!(opened(&stand), Vec::<&str>::new());
    assert_eq!(stand.hub.targets().len(), asked, "a minute later it is left alone");
    clock.pass(600);
    let models = stand.files.iter().map(|file| OurModel::participant(file)).collect();
    BenchRefresh::of(&stand.app).nominations(models);
    assert_eq!(loading(&stand), Vec::<&str>::new(), "no source is said to be reading for a card's sake");
    stand.quiet();
    assert!(stand.hub.targets().len() > asked);
    assert!(!stand.app.bench_page.cards.said().is_empty());
}

#[test]
fn an_index_that_did_not_come_is_asked_for_by_an_opening_though_no_source_is_due() {
    let clock = HandClock::at(NOW);
    let hub = StandIn::table(vec![Stand::card("acme/Otter-7B-GGUF", &[])]);
    let stand = Stand::with_clock("index-due", &["Otter-7B-GGUF/acme"], hub, arena_alone(), clock.clone());
    let asked = || stand.outside.targets().iter().filter(|target| target.contains("artificialanalysis.ai/leaderboards/")).count();
    assert_eq!(opened(&stand).len(), 3);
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
    assert!(!refresh.mark(BenchRefresh::ids().chain([QualityIndex::ID])));
    assert!(refresh.mark(BenchRefresh::ids()), "while it runs a second one is not started");
    drop(Turn { app: &stand.app, over: false });
    assert!(!stand.app.bench_page.held().states[QualityIndex::ID].loading);
    assert_eq!(state(&stand, "livebench")["state"], json!("idle"), "as it was before");
    assert!(!stand.app.bench_page.held().reading, "and the next question has it read");
}

#[test]
fn a_reading_that_ended_takes_no_marks_from_the_next_one() {
    let stand = Stand::of("ended", &[], no_hub(), arena_alone());
    let mut first = Turn { app: &stand.app, over: false };
    assert!(first.next().is_none(), "no source waits: the first one is over");
    assert!(!BenchRefresh::of(&stand.app).mark(BenchRefresh::ids()), "and the next one begins");
    drop(first);
    assert_eq!(loading(&stand).len(), 3, "the first one's thread ends later");
    assert!(stand.app.bench_page.held().reading);
}

#[test]
fn a_failure_keeps_the_previous_reading_and_its_date() {
    let clock = HandClock::at(NOW);
    let stand = Stand::with_clock("last-good", &[], no_hub(), arena_alone(), clock.clone());
    let reading = |name: &str| {
        let values = json!({"arena_webdev": {"value": 1400.0}}).as_object().unwrap().clone();
        Reading { rows: vec![SourceRow { name: name.to_string(), slug: name.to_string(), values }], snapshot: String::new() }
    };
    let put = |came: Result<Reading, String>| {
        stand.app.bench_page.held().states.entry("lmarena".to_string()).or_default().came(came, stand.app.now());
        let name = stand.app.bench_page.held().states["lmarena"].reading.as_ref().unwrap().rows[0].name.clone();
        (state(&stand, "lmarena"), json!(name))
    };
    put(Ok(reading("otter-7b")));
    clock.pass(3600);
    let said = json!({"state": "error", "rows": 1, "error": "timed out", "at": NOW as f64});
    assert_eq!(put(Err("timed out".to_string())), (said, json!("otter-7b")));
}

#[test]
fn nominations_date_and_failure_are_webdevs_own() {
    for webdev in [false, true] {
        let clock = HandClock::at(NOW);
        let config = if webdev { "config=webdev&" } else { "config=text&" };
        let sites = Stand::sites(vec![(config, Stand::board("otter-7b", 1500.))]);
        let stand = Stand::with_clock("webdev-only", &[], no_hub(), sites, clock);
        let get = || {
            let mut page = json!({"nominations":{"front":{"source":"arena_webdev"}},
                "participants":{"p":{"file":"Otter-7B/default/blue.gguf","passes":0}}});
            super::super::Benchmarks::of(&stand.app).nominations(&mut page);
            page["sources"]["arena_webdev"].clone()
        };
        get();
        stand.quiet();
        let source = get();
        if webdev {
            assert_eq!(source["error"], "missing_baseline");
            assert_eq!(source["at"], NOW as f64);
            assert_eq!(source["ratings"]["p"], 1500.);
        } else {
            assert_eq!(source["error"], "read_failed");
            assert!(source["at"].is_null());
        }
    }
}
