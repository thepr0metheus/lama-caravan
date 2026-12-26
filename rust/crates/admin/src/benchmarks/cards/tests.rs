//! The cards behind the page: which are asked for and when, and what a hub that does not answer costs. The names are made up.

use super::super::naming::Naming;
use super::super::ours::{OurModel, OurModels};
use super::super::page::tests::Stand;
use super::{CardPass, Pace};
use crate::models::hf::CardBase;
use crate::tests::{HandClock, StandIn};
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
    OurModels::of(&stand.app).list()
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
    ours(stand).iter().map(|model| model.bench_name(&naming).slug().map(str::to_string)).collect()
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
    let stand = Stand::of("cards-late", &["Otter-GGUF/packer"], hub, no_sites());
    let began = Instant::now();
    CardPass { app: &stand.app, pace: Pace { question: LONG, pass: Duration::from_secs(2) } }.read(&ours(&stand));
    let took = began.elapsed();
    assert!(stand.app.bench_page.cards.said().is_empty(), "the pass ended with no answer");
    speaks.store(true, Ordering::SeqCst);
    assert!(took < Duration::from_secs(6), "the pass waited {took:?} for an answer that was on its way");
    stand.quiet();
    assert_eq!(slugs(&stand), [Some("otter-7b".to_string())], "what came late is there for the next answer of the page");
}
