//! What outlives a start of the controller, over sites of a test's own and a clock in its hand. The names are made up.

use super::super::tests::Stand;
use super::*;
use crate::nominations::Book;
use crate::tests::{HandClock, StandIn};
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const NOW: u64 = 1_000_000;
const DAY: u64 = 86_400;

/// A packed copy, the model it was packed out of, and a model tuned out of that one.
fn hub() -> StandIn {
    StandIn::table(vec![
        Stand::card("packer/Otter-7B-GGUF", &["base_model:quantized:acme/Otter-7B"]),
        Stand::card("acme/Otter-7B", &[]),
        Stand::card("tuner/Heron-9B", &["base_model:finetune:acme/Otter-7B"]),
    ])
}

/// All four sites, each with a number for the model of the packed copy.
fn sites() -> StandIn {
    let row = |model: &str, rating: f64| json!({"row": {"model_name": model, "rating": rating, "leaderboard_publish_date": "2026-12-20"}});
    let arena = json!({"rows": [row("Otter 7B", 1607.05), row("Qwen4-35B-A3B", 1563.57)], "num_rows_total": 2});
    let head: String = ["#", "Model", "F2", "F1", "Precision", "Recall"].map(|name| format!("<th>{name}</th>")).concat();
    let kodus = format!(
        "<table><thead><tr>{head}</tr></thead><tbody><tr><td>1</td><td><a href=\"/model/otter\"><span>Otter 7B</span></a></td>\
         <td>11</td><td>21</td><td>31%</td><td><span>51.2%</span></td></tr></tbody></table>"
    );
    Stand::sites(vec![
        ("table.csv ", "model,coding,reasoning,browser,long_agentic,research\nOtter-7B,81.6,2,3,4,5\n".to_string()),
        ("config=webdev&", arena.to_string()),
        ("codereviewbench.com/leaderboard ", kodus),
        ("artificialanalysis.ai/leaderboards/", Stand::index(&[("otter-7b", "Otter 7B", Some(41.0))])),
    ])
}

/// A hub, or sites, where a question stays until `speaks`.
fn mute(speaks: &Arc<AtomicBool>) -> StandIn {
    Stand::silent("", speaks, Stand::nothing)
}

/// A hub, or sites, that have nothing.
fn refusing() -> StandIn {
    Stand::sites(Vec::new())
}

/// The page as its door answers it, over those of a group's two builds that are in `builds`.
fn page_of(stand: &Stand, builds: &[&str]) -> Value {
    let build = |id: &str, folder: &str| json!({"id": id, "cell": id, "name": folder, "file": format!("{folder}/model-q4.gguf"), "engine": "river", "passes": 0, "auto": true});
    let mut both = json!({"copy": build("copy", "Otter-7B-GGUF/packer"), "tuned": build("tuned", "Heron-9B/tuner")});
    both.as_object_mut().unwrap().retain(|id, _| builds.contains(&id.as_str()));
    let mut page = Book::page(&Book::read(&stand.app.nominations).unwrap(), &both, false);
    super::super::Benchmarks::of(&stand.app).nominations(&mut page);
    page
}

fn page(stand: &Stand) -> Value {
    page_of(stand, &["copy", "tuned"])
}

/// The page when whatever its first answer had read is read.
fn read_page(stand: &Stand) -> Value {
    page(stand);
    stand.quiet();
    page(stand)
}

/// A run that read everything: the page it answered and the file it left.
fn run(name: &str, clock: &Arc<HandClock>) -> (Stand, Value, String) {
    let stand = Stand::with_clock(name, &[], hub(), sites(), clock.clone());
    let page = read_page(&stand);
    let file = std::fs::read_to_string(&stand.app.paths.outside_marks_cache).unwrap();
    (stand, page, file)
}

/// The cards known, in the order of their repositories.
fn cards(stand: &Stand) -> Vec<String> {
    stand.app.bench_page.cards.dated().into_keys().collect()
}

#[test]
fn a_start_answers_at_once_what_the_run_before_it_read_though_every_site_is_silent() {
    let clock = HandClock::at(NOW);
    let (mut stand, first, _) = run("kept-two-starts", &clock);
    let numbers = |source: &str| first["sources"][source]["numbers"]["copy"].clone();
    let read = ["aa_index", "livebench_coding", "kodus", "arena_webdev"].map(numbers);
    assert_eq!(read, [json!(41.0), json!(81.6), json!(51.2), json!(56.2)], "all four sites were read: {}", first["sources"]);
    assert_eq!(first["models"], json!({"copy": 1}), "a tuned model has nobody's numbers");
    clock.pass(3600);
    let speaks = Arc::new(AtomicBool::new(false));
    stand.restart(mute(&speaks), mute(&speaks), clock);
    let began = Instant::now();
    let second = page(&stand);
    let took = began.elapsed();
    speaks.store(true, Ordering::SeqCst);
    assert_eq!(second, first, "the marks, their dates and whose they are");
    // Less than a silent site holds a question for.
    assert!(took < Duration::from_secs(6), "the page waited {took:?}");
    stand.quiet();
    assert_eq!((stand.hub.targets(), stand.outside.targets()), (Vec::new(), Vec::new()), "an hour later nothing is due");
}

#[test]
fn what_was_read_long_before_the_start_is_shown_and_read_again_and_a_refusal_takes_none_of_it_away() {
    let clock = HandClock::at(NOW);
    let (mut stand, first, _) = run("kept-old", &clock);
    clock.pass(DAY / 2 + 1);
    let speaks = Arc::new(AtomicBool::new(false));
    stand.restart(mute(&speaks), mute(&speaks), clock);
    let marks = |page: &Value| {
        let of = |source: &Value| [source["numbers"].clone(), source["ratings"].clone(), source["at"].clone()];
        page["sources"].as_object().unwrap().iter().map(|(name, source)| (name.clone(), of(source))).collect::<Vec<_>>()
    };
    let during = page(&stand);
    assert_eq!(marks(&during), marks(&first), "they stand while they are read again");
    assert!(during["sources"].as_object().unwrap().values().all(|source| source["loading"] == true), "{}", during["sources"]);
    speaks.store(true, Ordering::SeqCst);
    stand.quiet();
    let asked = stand.hub.targets();
    assert!(["packer/Otter-7B-GGUF", "tuner/Heron-9B"].iter().all(|repo| asked.iter().any(|at| at.contains(repo))), "{asked:?}");
    let after = page(&stand);
    assert_eq!((marks(&after), &after["models"]), (marks(&first), &first["models"]), "nobody answered, and they stand");
    assert_eq!(after["sources"]["livebench_coding"]["error"], "read_failed");
}

#[test]
fn a_file_that_does_not_read_says_why_and_everything_is_read_anew() {
    let clock = HandClock::at(NOW);
    let (mut stand, first, whole) = run("kept-unreadable", &clock);
    let path = stand.app.paths.outside_marks_cache.clone();
    for (file, words) in [
        (None, "No such file"),
        (Some(String::new()), "EOF"),
        (Some(whole[..whole.len() / 2].to_string()), "EOF"),
        (Some("[]".to_string()), "another kind"),
        (Some(whole.replacen("\"kind\":1", "\"kind\":2", 1)), "another kind"),
    ] {
        match &file {
            Some(text) => std::fs::write(&path, text).unwrap(),
            None => std::fs::remove_file(&path).unwrap(),
        }
        stand.restart(hub(), sites(), clock.clone());
        let said = KeptReadings::of(&stand.app).load().unwrap_err();
        assert!(said.contains(words), "{file:?}: {said}");
        let nothing = cards(&stand).is_empty() && stand.app.bench_page.held().states.is_empty();
        assert!(nothing, "{file:?}: no word of it is taken");
        assert_eq!(read_page(&stand), first, "{file:?}: the page has its marks again");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), whole, "{file:?}: and so has the file");
    }
}

#[test]
fn the_file_is_looked_at_once_a_run() {
    let clock = HandClock::at(NOW);
    let (mut stand, _, whole) = run("kept-once", &clock);
    let path = stand.app.paths.outside_marks_cache.clone();
    std::fs::remove_file(&path).unwrap();
    stand.restart(hub(), sites(), clock);
    read_page(&stand);
    let known = cards(&stand);
    std::fs::write(&path, whole.replacen("tuner/Heron-9B", "tuner/Crane-1B", 1)).unwrap();
    page(&stand);
    assert_eq!(cards(&stand), known, "a file that is not there is not looked for, and told of, at every opening of the page");
}

#[test]
fn a_record_that_does_not_read_is_left_out_and_takes_no_other_with_it() {
    let stand = Stand::with_clock("kept-records", &[], hub(), sites(), HandClock::at(NOW));
    let card = |says: &str, of: Value| json!({"at": 900_000.0, "asked": 10.0, "says": says, "of": of});
    let row = json!({"name": "Otter 7B (High)", "values": {"kodus": {"value": 51.2}}});
    let table = |rows: Value| json!({"at": 900_000.0, "snapshot": "", "rows": rows});
    let file = json!({
        "kind": 1,
        "cards": {
            "acme/Otter-7B": card("unsaid", json!([])),
            "new/Word": card("distilled", json!(["acme/Otter-7B"])),
            "two/Bases": card("packed", json!(["acme/Otter-7B", "acme/Heron-9B"])),
            "odd/Base": card("changed", json!(["acme/otter-7b", 7])),
            "no/Time": {"asked": 10.0, "says": "unsaid", "of": []},
            "no/Record": 5,
        },
        "sources": {
            "livebench": table(json!([row, {"name": "Heron 9B"}])),
            "lmarena": table(json!([])),
            "kodus": table(json!([row])),
            "newboard": table(json!([row])),
        },
    });
    AtomicFile::write(&stand.app.paths.outside_marks_cache, file.to_string().as_bytes()).unwrap();
    KeptReadings::of(&stand.app).load().unwrap();
    assert_eq!(cards(&stand), ["acme/Otter-7B"]);
    let held = stand.app.bench_page.held();
    assert_eq!(held.states.keys().collect::<Vec<_>>(), ["kodus"], "a table cut short ranks its models wrongly");
    let [row] = &held.states["kodus"].reading.as_ref().unwrap().rows[..] else { panic!("one row") };
    assert_eq!(
        (row.name.as_str(), row.slug.as_str()),
        ("Otter 7B (High)", "otter-7b"),
        "found by its name as the readers write it"
    );
}

#[test]
fn every_word_of_a_card_has_a_word_of_the_file_and_comes_back_from_it() {
    let bases = ["acme/otter-7b", "acme/heron-9b"].map(str::to_string).into();
    for (base, says, of) in [
        (CardBase::Unsaid, "unsaid", json!([])),
        (CardBase::Packed("acme/Otter-7B".to_string()), "packed", json!(["acme/Otter-7B"])),
        (CardBase::Several, "several", json!([])),
        (CardBase::Changed(bases), "changed", json!(["acme/heron-9b", "acme/otter-7b"])),
        (CardBase::Pruned, "pruned", json!([])),
    ] {
        let (said, record) =
            (Said { base, at: 999_000.5, asked: 11.0 }, json!({"at": 999_000.5, "asked": 11.0, "says": says, "of": of}));
        assert_eq!(KeptReadings::card_record(&said), record);
        assert_eq!(KeptReadings::card(&record, NOW as f64), Some(said));
    }
}

#[test]
fn what_was_read_by_a_clock_that_ran_ahead_counts_as_read_now() {
    let clock = HandClock::at(NOW);
    let (mut stand, first, _) = run("kept-future", &clock);
    let (right, clock) = (NOW - 5 * DAY, HandClock::at(NOW - 5 * DAY));
    stand.restart(hub(), sites(), clock.clone());
    let now = page(&stand);
    for source in ["livebench_coding", "kodus", "arena_webdev"] {
        let (now, first) = (&now["sources"][source], &first["sources"][source]);
        assert_eq!((&now["numbers"], &now["at"]), (&first["numbers"], &json!(right as f64)), "{source}");
    }
    let said = stand.app.bench_page.cards.dated()["acme/Otter-7B"].clone();
    assert_eq!((said.at, said.asked), (right as f64, Said::day(right as f64)));
    stand.quiet();
    assert_eq!(stand.hub.targets(), Vec::<String>::new());
    clock.pass(DAY / 2 + 1);
    read_page(&stand);
    assert_eq!(stand.hub.targets().len(), 3, "and it is read again twelve hours from now, not from that day");
}

#[test]
fn a_place_that_takes_no_file_costs_the_page_nothing_and_is_told_of_once() {
    let stand = Stand::with_clock("kept-nowhere", &[], hub(), sites(), HandClock::at(NOW));
    let (path, kept) = (&stand.app.paths.outside_marks_cache, KeptReadings::of(&stand.app));
    // A folder of that name: nobody writes a file over it, not even root.
    std::fs::create_dir_all(path).unwrap();
    assert_eq!(read_page(&stand)["sources"]["livebench_coding"]["numbers"], json!({"copy": 81.6}));
    assert_eq!(kept.write(), None, "whoever read the cards told of it already");
    std::fs::remove_dir(path).unwrap();
    assert_eq!((kept.write(), path.is_file()), (None, true), "the place takes files again");
    std::fs::remove_file(path).unwrap();
    std::fs::create_dir(path).unwrap();
    let line = kept.write().unwrap();
    assert!(
        line.starts_with("benchmarks page: the outside scores are not kept in ") && line.contains("outside-marks-cache.json: ")
    );
}

#[test]
fn what_brings_nothing_new_writes_nothing() {
    // The first second of a day: twelve hours later it is the same day.
    let clock = HandClock::at(11 * DAY);
    let (mut stand, _, _) = run("kept-same", &clock);
    let path = stand.app.paths.outside_marks_cache.clone();
    let written = || std::fs::metadata(&path).unwrap().ino();
    let before = written();
    KeptReadings::of(&stand.app).save();
    assert_eq!(written(), before, "the file says it already");
    clock.pass(DAY / 2 + 1);
    stand.restart(refusing(), refusing(), clock);
    read_page(&stand);
    assert!(!stand.hub.targets().is_empty() && !stand.outside.targets().is_empty());
    assert_eq!(written(), before, "a refusal is not written");
}

#[test]
fn the_card_of_a_model_that_joins_while_the_tables_stand_is_in_the_file() {
    let stand = Stand::with_clock("kept-joined", &[], hub(), sites(), HandClock::at(NOW));
    for builds in [&["copy"][..], &["copy", "tuned"]] {
        page_of(&stand, builds);
        stand.quiet();
    }
    let file = std::fs::read_to_string(&stand.app.paths.outside_marks_cache).unwrap();
    assert!(file.contains("tuner/Heron-9B"), "no table is read after it, and it is written all the same: {file}");
}

#[test]
fn a_run_that_got_nothing_leaves_no_file() {
    let stand = Stand::with_clock("kept-nothing", &[], refusing(), refusing(), HandClock::at(NOW));
    read_page(&stand);
    assert!(!stand.hub.targets().is_empty() && !stand.outside.targets().is_empty());
    assert!(!stand.app.paths.outside_marks_cache.exists());
}

#[test]
fn a_card_leaves_the_file_when_nobody_asked_for_it_in_ninety_days() {
    let clock = HandClock::at(NOW);
    let (mut stand, _, _) = run("kept-ninety", &clock);
    let mut known_after = |days: u64, read: &[&str]| {
        clock.pass(days * DAY);
        stand.restart(refusing(), refusing(), clock.clone());
        page_of(&stand, read);
        stand.quiet();
        cards(&stand)
    };
    let copy = ["acme/Otter-7B", "packer/Otter-7B-GGUF"];
    assert_eq!(known_after(60, &["copy"]), [copy[0], copy[1], "tuner/Heron-9B"]);
    assert_eq!(known_after(30, &[]), [copy[0], copy[1], "tuner/Heron-9B"], "the ninetieth day");
    assert_eq!(known_after(1, &[]), copy, "the others were asked for a month ago, though the hub did not answer");
    assert_eq!(known_after(59, &[]), copy);
    assert_eq!(known_after(1, &[]), Vec::<String>::new());
}
