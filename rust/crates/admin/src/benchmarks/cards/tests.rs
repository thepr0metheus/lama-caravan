//! The cards behind the page: which are asked for and when, and what a hub that does not answer costs. The names are made up.

use super::super::kept::KeptReadings;
use super::super::naming::Naming;
use super::super::ours::OurModel;
use super::super::tests::Stand;
use super::{CardPass, Pace};
use crate::models::hf::CardBase;
use crate::tests::{HandClock, StandIn};
use os::clock::SystemClock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A card that names no base.
const PLAIN: &[u8] = br#"{"tags": []}"#;
/// Ample: a test that waits for it has failed.
const LONG: Duration = Duration::from_secs(20);

fn no_sites() -> StandIn {
    Stand::sites(Vec::new())
}

fn ours(stand: &Stand) -> Vec<OurModel> {
    stand.files.iter().map(|file| OurModel::participant(file)).collect()
}

/// Reads the cards and waits for the last of them.
fn pass(stand: &Stand) {
    CardPass { app: &stand.app, pace: Pace { question: LONG, pass: LONG } }.read(&ours(stand));
}

/// The repositories the hub was asked for since the first `past` questions, in the order of their names.
fn asked(stand: &Stand, past: usize) -> Vec<String> {
    let targets = stand.hub.targets();
    let repo = |target: &String| target.trim_start_matches("/api/models/").split('?').next().unwrap().to_string();
    let mut repos: Vec<String> = targets[past..].iter().map(repo).collect();
    repos.sort();
    repos
}

/// The name each folder's scores are looked up by, as the cards that came have it.
fn slugs(stand: &Stand) -> Vec<Option<String>> {
    let cards = stand.app.bench_page.cards.said();
    let naming = Naming { memory: &stand.app.bench, cards: &cards };
    ours(stand).iter().map(|model| model.way(&naming).name.slug().map(str::to_string)).collect()
}

#[test]
fn the_folders_cards_come_first_then_those_of_the_bases_and_each_is_asked_for_once_in_twelve_hours() {
    let clock = HandClock::at(100_000);
    let quantized = |base: &str| format!("base_model:quantized:{base}");
    let hub = StandIn::table(vec![
        Stand::card("first/Otter-7B-GGUF", &[&quantized("acme/Otter-7B")]),
        Stand::card("second/Otter-7B-i1-GGUF", &[&quantized("first/Otter-7B-GGUF")]),
        Stand::card("third/Otter-7B-GGUF-Q4", &[&quantized("acme/Otter-7B")]),
        Stand::card("acme/Otter-7B", &[]),
    ]);
    let library = ["Otter-7B-GGUF/first", "Otter-7B-GGUF-Q4/third", "Otter-7B-i1-GGUF/second"];
    let stand = Stand::with_clock("cards-waves", &library, hub, no_sites(), clock.clone());
    pass(&stand);
    let all = ["acme/Otter-7B", "first/Otter-7B-GGUF", "second/Otter-7B-i1-GGUF", "third/Otter-7B-GGUF-Q4"];
    assert_eq!(asked(&stand, 0), all, "each once, whoever leads to it");
    assert!(stand.hub.targets()[3].starts_with("/api/models/acme/Otter-7B?"), "the base after the folders that name it");
    assert_eq!(slugs(&stand), vec![Some("otter-7b".to_string()); 3]);
    clock.pass(12 * 3600);
    pass(&stand);
    assert_eq!(stand.hub.targets().len(), 4, "what came stands twelve hours");
    clock.pass(1);
    pass(&stand);
    assert_eq!(asked(&stand, 4), all, "and is asked for again after that");
}

#[test]
fn a_card_that_did_not_come_is_no_card_without_a_label() {
    let clock = HandClock::at(100_000);
    let says: Arc<Mutex<(&str, String)>> = Arc::new(Mutex::new(("503 Service Unavailable", String::new())));
    let told = Arc::clone(&says);
    let hub = StandIn::serving_at_once(move |head| {
        let (status, body) = told.lock().unwrap().clone();
        let body = if head.contains("/acme/") { String::from(r#"{"tags": []}"#) } else { body };
        StandIn::answer(status, "", body.as_bytes())
    });
    let stand = Stand::with_clock("cards-silence", &["Otter-GGUF/packer"], hub, no_sites(), clock.clone());
    let packed = CardBase::Packed("acme/Otter-7B".to_string());
    let of_packer = |stand: &Stand| stand.app.bench_page.cards.said().get("packer/Otter-GGUF").cloned();
    // Neither a refusal nor an answer that is no card is the card's word.
    for (status, body) in [("503 Service Unavailable", ""), ("200 OK", "<html>"), ("200 OK", r#"{"error": "later"}"#)] {
        *says.lock().unwrap() = (status, body.to_string());
        let before = stand.hub.targets().len();
        pass(&stand);
        assert_eq!(asked(&stand, before), ["packer/Otter-GGUF"], "{status} {body}: asked for again, and once");
        assert_eq!(of_packer(&stand), None, "{status} {body}");
        clock.pass(600);
        assert_eq!(slugs(&stand), [Some("otter".to_string())], "{status} {body}: the folder keeps the name it had");
    }
    *says.lock().unwrap() = ("200 OK", r#"{"tags": ["base_model:quantized:acme/Otter-7B"]}"#.to_string());
    pass(&stand);
    assert_eq!(of_packer(&stand), Some(packed.clone()));
    assert_eq!(slugs(&stand), [Some("otter-7b".to_string())]);
    // What it said once is not taken away by a silence later.
    *says.lock().unwrap() = ("503 Service Unavailable", String::new());
    clock.pass(12 * 3600 + 1);
    let before = stand.hub.targets().len();
    pass(&stand);
    assert_eq!(asked(&stand, before), ["acme/Otter-7B", "packer/Otter-GGUF"]);
    assert_eq!(of_packer(&stand), Some(packed));
}

/// The page was closed after its card had come once: what the card said stays, and the hub's answer stands twelve hours. An answer to a question of the token
/// before is nobody's: the page may be open to the one that came since (#787).
#[test]
fn a_page_closed_since_keeps_its_card_and_a_late_refusal_is_of_no_other_token() {
    let clock = HandClock::at(100_000);
    let (closed, speaks) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(true)));
    let shut = Arc::clone(&closed);
    let hub = Stand::silent("", &speaks, move |_| {
        if shut.load(Ordering::SeqCst) {
            StandIn::answer("403 Forbidden", "", b"{}")
        } else {
            StandIn::answer("200 OK", "", PLAIN)
        }
    });
    let stand = Stand::with_clock("cards-closed", &["Otter/packer", "Heron/packer"], hub, no_sites(), clock.clone());
    let models = ours(&stand);
    let (kept, late) = (&models[..1], &models[1..]);
    let read = |those: &[OurModel]| CardPass { app: &stand.app, pace: Pace::OWN }.read(those);
    read(kept);
    closed.store(true, Ordering::SeqCst);
    clock.pass(12 * 3600 + 1);
    read(kept);
    clock.pass(12 * 3600);
    read(kept);
    assert_eq!(stand.hub.targets().len(), 2, "the refusal stands as long as a card");
    assert_eq!(stand.app.bench_page.cards.said().len(), 1, "and takes nothing away");
    speaks.store(false, Ordering::SeqCst);
    std::thread::scope(|scope| {
        scope.spawn(|| read(late));
        Stand::until("the question is out", || stand.hub.targets().len() == 3);
        stand.app.bench_page.cards.forget();
        speaks.store(true, Ordering::SeqCst);
    });
    assert!(CardPass::due(&stand.app, late, stand.app.now()), "it is asked for with the token there is now");
}

#[test]
fn a_silent_hub_holds_a_pass_up_no_longer_than_its_time_however_many_models_wait() {
    let speaks = Arc::new(AtomicBool::new(false));
    let hub = Stand::silent("", &speaks, |_| StandIn::answer("200 OK", "", PLAIN));
    let library: Vec<String> = (0..30).map(|at| format!("Otter-{at}B-GGUF/packer")).collect();
    let library: Vec<&str> = library.iter().map(String::as_str).collect();
    let stand = Stand::of("cards-silent-hub", &library, hub, no_sites());
    let models = ours(&stand);
    assert_eq!(models.len(), 30);
    let began = Instant::now();
    CardPass { app: &stand.app, pace: Pace { question: LONG, pass: Duration::from_secs(1) } }.read(&models);
    let took = began.elapsed();
    assert!(took < Duration::from_secs(5), "one pass's time for all of them, and it took {took:?}");
    Stand::until("eight questions came to the hub", || stand.hub.targets().len() >= CardPass::AT_ONCE);
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    assert_eq!(stand.hub.targets().len(), CardPass::AT_ONCE, "eight at once, and none after the time was over");
}

/// Each answer sends the question on, and each time is a wait of its own for the client: the whole, nine seconds of them, lasts longer than
/// the pass, though none of them does.
#[test]
fn a_card_that_comes_after_the_pass_is_kept_and_nobody_waited_for_it() {
    let speaks = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&speaks);
    let hub = StandIn::serving_at_once(move |_| {
        std::thread::sleep(Duration::from_millis(900));
        if told.load(Ordering::SeqCst) {
            return StandIn::answer("200 OK", "", br#"{"tags": ["base_model:quantized:acme/Otter-7B"]}"#);
        }
        StandIn::answer("307 Temporary Redirect", "Location: /api/models/packer/Otter-GGUF\r\n", b"")
    });
    let mut stand = Stand::of("cards-late", &["Otter-GGUF/packer"], hub, no_sites());
    let began = Instant::now();
    CardPass { app: &stand.app, pace: Pace { question: LONG, pass: Duration::from_secs(2) } }.read(&ours(&stand));
    let took = began.elapsed();
    assert!(stand.app.bench_page.cards.said().is_empty(), "the pass ended with no answer");
    speaks.store(true, Ordering::SeqCst);
    assert!(took < Duration::from_secs(6), "the pass waited {took:?} for an answer that was on its way");
    stand.quiet();
    assert_eq!(slugs(&stand), [Some("otter-7b".to_string())], "what came late is there for the next answer of the page");
    stand.restart(no_sites(), no_sites(), Arc::new(SystemClock::new()));
    KeptReadings::of(&stand.app).recall();
    assert_eq!(slugs(&stand), [Some("otter-7b".to_string())], "and for the controller that starts after this one");
}

#[test]
fn nominations_wait_for_every_card_even_after_the_file_left_the_library() {
    use serde_json::json;
    let clock = HandClock::at(100_000);
    let awake = Arc::new(AtomicBool::new(false));
    let hub = Stand::silent("", &awake, |head| {
        let tag = if head.contains("tuner/") {
            "base_model:finetune:acme/Otter"
        } else if head.contains("packer/") {
            "base_model:quantized:acme/Otter"
        } else if head.contains("lost/") {
            return Stand::broken(head);
        } else {
            return StandIn::answer("200 OK", "", PLAIN);
        };
        let data = json!({"tags":[tag],"cardData":{"base_model":["acme/Otter"]}});
        StandIn::answer("200 OK", "", data.to_string().as_bytes())
    });
    let csv = "model,coding,reasoning,browser,long_agentic\nOtter,1,2,3,4\n";
    let sites = Stand::sites(vec![("table.csv ", csv.to_string())]);
    let stand = Stand::with_clock("nomination-cards", &[], hub, sites, clock.clone());
    let app = &stand.app;
    let mut page = json!({"nominations":{
        "code":{"source":"livebench_coding"},"logic":{"source":"livebench_reasoning"},
        "computer":{"source":"livebench_browser"},"finish":{"source":"livebench_agentic"},
        "research":{"source":"livebench_research"}},"participants":{}});
    let get = |page: &mut serde_json::Value| super::super::Benchmarks::of(app).nominations(page);
    get(&mut page);
    stand.quiet();
    page["participants"] = json!({"copy":{"file":"Green/packer/file.gguf","passes":0},
        "changed":{"file":"Otter/tuner/file.gguf","passes":0},"gone":{"file":"Otter/lost/file.gguf","passes":0,"buildGone":true}});
    get(&mut page);
    awake.store(true, Ordering::SeqCst);
    for s in page["sources"].as_object().unwrap().values() {
        assert_eq!(s["loading"], true);
        assert_eq!(s["numbers"], json!({}));
    }
    stand.quiet();
    get(&mut page);
    let sources = &page["sources"];
    for (column, value) in [("coding", 1.), ("reasoning", 2.), ("browser", 3.), ("agentic", 4.)] {
        let source = &sources[format!("livebench_{column}")];
        assert_eq!(source["numbers"], json!({"copy":value}), "{sources}");
        assert_eq!(source["loading"], false);
    }
    assert_eq!(sources["livebench_research"]["error"], "missing_column");
    assert_eq!(asked(&stand, 0), ["acme/Otter", "lost/Otter", "packer/Green", "tuner/Otter"]);
    let live = || stand.outside.targets().iter().filter(|p| p.ends_with("table.csv")).count();
    assert_eq!(live(), 1);
    clock.pass(601);
    get(&mut page);
    stand.quiet();
    assert_eq!(live(), 1);
    assert_eq!(asked(&stand, 4), ["lost/Otter"]);
    clock.pass(42600);
    get(&mut page);
    stand.quiet();
    assert_eq!(live(), 2);
}

#[test]
fn nominations_keep_the_last_card_during_a_refresh_and_after_failure() {
    use serde_json::json;
    let clock = HandClock::at(100_000);
    let awake = Arc::new(AtomicBool::new(true));
    let first = AtomicBool::new(true);
    let hub = Stand::silent("", &awake, move |head| {
        if head.contains("acme/") && first.swap(false, Ordering::SeqCst) {
            StandIn::answer("200 OK", "", PLAIN)
        } else {
            Stand::broken(head)
        }
    });
    let sites = Stand::sites(vec![("table.csv ", "model,coding\nOtter,8\n".to_string())]);
    let stand = Stand::with_clock("nomination-reread", &[], hub, sites, clock.clone());
    let get = || {
        let mut page = json!({"nominations":{"code":{"source":"livebench_coding"}},"participants":{
            "known":{"file":"Otter/acme/file.gguf","passes":0},
            "unknown":{"file":"Otter/lost/file.gguf","passes":0}}});
        super::super::Benchmarks::of(&stand.app).nominations(&mut page);
        page["sources"]["livebench_coding"].take()
    };
    get();
    stand.quiet();
    let numbers = json!({"known":8.0});
    assert_eq!(get()["numbers"], numbers);
    awake.store(false, Ordering::SeqCst);
    clock.pass(43_201);
    get();
    Stand::until("both cards asked twice", || stand.hub.targets().len() == 4);
    let during = get();
    awake.store(true, Ordering::SeqCst);
    stand.quiet();
    assert_eq!(during["loading"], true);
    assert_eq!(during["numbers"], numbers);
    let after = get();
    assert_eq!(after["loading"], false);
    assert_eq!(after["numbers"], numbers);
    clock.pass(599);
    get();
    stand.quiet();
    assert!(asked(&stand, 4).is_empty());
    clock.pass(1);
    get();
    stand.quiet();
    assert_eq!(asked(&stand, 4), ["acme/Otter", "lost/Otter"]);
}

#[test]
fn opening_nominations_twice_reads_only_the_two_participants_and_their_bases() {
    use serde_json::json;
    let library = ["Green/packer", "Blue/packer", "White/spare", "Orange/spare", "Red/spare"];
    let hub = StandIn::table(vec![
        Stand::card("packer/Green", &["base_model:quantized:acme/Otter"]),
        Stand::card("packer/Blue", &["base_model:quantized:acme/Finch"]),
        Stand::card("acme/Otter", &[]),
        Stand::card("acme/Finch", &[]),
    ]);
    let stand = Stand::of("two-of-five", &library, hub, no_sites());
    let mut page = json!({"nominations":{"code":{"source":"livebench_coding"}},"participants":{
        "first":{"file":"Green/packer/model-q4.gguf","passes":0},"second":{"file":"Blue/packer/model-q4.gguf","passes":0}}});
    let get = |page: &mut serde_json::Value| super::super::Benchmarks::of(&stand.app).nominations(page);
    get(&mut page);
    stand.quiet();
    let outside = stand.outside.targets();
    assert!(outside.iter().all(|site| !site.contains("open-llm-leaderboard")));
    get(&mut page);
    let held = stand.app.bench_page.held();
    assert!(!held.reading && !held.cards_loading && held.pending_cards.is_none());
    drop(held);
    assert_eq!(page["sources"]["livebench_coding"]["loading"], false);
    stand.quiet();
    assert_eq!(stand.outside.targets(), outside);
    assert_eq!(asked(&stand, 0), ["acme/Finch", "acme/Otter", "packer/Blue", "packer/Green"]);
}
