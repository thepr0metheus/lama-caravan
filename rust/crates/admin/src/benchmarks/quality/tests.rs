//! The index on the site's list: whose a number is, who reads the list and when, and what a list that does not come costs. The models are
//! made up; the reference ones are the table's own.

use super::super::tests::Stand;
use super::{BenchTables, IndexMap, Listed, QualityIndex};
use crate::app::App;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The list as the site has it: a model run in three ways, others whose names are like its own, two models that are called one thing here, and
/// one the index does not cover.
const LIST: [(&str, &str, Option<f64>); 8] = [
    ("otter-seven", "Otter 7B", Some(38.04)),
    ("otter-seven", "Otter 7B", Some(41.46)),
    ("otter-seven", "Otter 7B", Some(40.0)),
    ("otter-7b-mini", "Otter 7B Mini", Some(50.0)),
    ("heron-9b", "Heron 9B (Reasoning)", Some(60.0)),
    ("heron-9b-instruct", "Heron 9B Instruct", None),
    ("whale-3b", "Whale 3B", None),
    ("crane-1b", "Crane 1B", Some(12.0)),
];

/// The site: its list is what `says` holds now; "" is no answer. A page takes a while.
struct Site {
    says: Arc<Mutex<String>>,
    outside: StandIn,
    clock: Arc<HandClock>,
    app: Arc<App>,
    folder: TestFolder,
}

impl Site {
    fn of(name: &str, list: String) -> Self {
        let says = Arc::new(Mutex::new(list));
        let told = Arc::clone(&says);
        let outside = StandIn::serving_at_once(move |head| {
            std::thread::sleep(Duration::from_millis(100));
            let page = told.lock().unwrap().clone();
            if page.is_empty() || !head.contains("/artificialanalysis.ai/leaderboards/models ") {
                return Stand::nothing(head);
            }
            StandIn::answer("200 OK", "", page.as_bytes())
        });
        let (folder, clock) = (TestFolder::new(&format!("index-{name}")), HandClock::at(1_000_000));
        let app = Self::started(&folder, &outside, &clock);
        Self { says, outside, clock, app, folder }
    }

    fn started(folder: &TestFolder, outside: &StandIn, clock: &Arc<HandClock>) -> Arc<App> {
        let hands: Arc<HandClock> = Arc::clone(clock);
        TestApp::with_clock(&folder.path, &[("CARAVAN_OUTSIDE_URL", outside.address())], hands)
    }

    /// The caravan stopped and started: it knows what its files say.
    fn restart(&mut self) {
        self.app = Self::started(&self.folder, &self.outside, &self.clock);
    }

    fn says(&self, list: String) {
        *self.says.lock().unwrap() = list;
    }

    /// What the caravan answers when it is asked for the scores of `models`.
    fn scores(&self, models: &[&str]) -> Value {
        let models: Vec<String> = models.iter().map(|model| (*model).to_string()).collect();
        QualityIndex::of(&self.app).scores(&models, true)
    }

    /// How many times the site was asked.
    fn asked(&self) -> usize {
        self.outside.targets().len()
    }
}

#[test]
fn a_number_is_a_models_only_under_its_exact_name() {
    let site = Site::of("exact", Stand::index(&LIST));
    let others = ["acme/Otter", "acme/Otter-7", "acme/Otter-Seven", "acme/Otter-7B-Mini-Pro", "acme/Heron-9B", "acme/Whale-3B"];
    let said = site.scores(&[&["acme/Otter-7B", "acme/Otter-7B-Mini"], &others[..]].concat());
    assert_eq!(
        said["scores"],
        json!({"acme/Otter-7B": 41.5, "acme/Otter-7B-Mini": 50.0}),
        "of three ways to run it, the best one"
    );
    assert_eq!(said["misses"], json!(others), "two models are called heron-9b, and the site has no number for the last");
    assert_eq!(QualityIndex::of(&site.app).score_of("acme/Otter-7B"), Some(41.5), "the /hf page has it from the same list");
    assert_eq!(QualityIndex::of(&site.app).score_of("acme/Heron-9B"), None);
}

#[test]
fn a_look_reads_one_page_however_many_models_it_is_for() {
    let site = Site::of("one-page", Stand::index(&LIST));
    let many: Vec<String> = (0..30).map(|at| format!("packer-{at}/Crane-{at}B")).collect();
    let said = site.scores(&many.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(said["scores"], json!({"packer-1/Crane-1B": 12.0}));
    assert_eq!(said["misses"].as_array().unwrap().len(), 29, "every other one is a miss: nobody is to ask for it again");
    site.scores(&["acme/Otter-7B", "acme/Heron-9B"]);
    QualityIndex::of(&site.app).reference_models(true);
    assert_eq!(site.asked(), 1, "and the list stands for an hour, whoever asks");
}

#[test]
fn two_windows_that_ask_at_once_have_the_list_read_once() {
    let site = Site::of("two-windows", Stand::index(&LIST));
    let window = || site.scores(&["acme/Otter-7B", "acme/Crane-1B"]);
    let said: Vec<Value> = std::thread::scope(|scope| {
        let windows = [scope.spawn(window), scope.spawn(window)];
        windows.into_iter().map(|window| window.join().unwrap()).collect()
    });
    let whole = json!({"ok": true, "scores": {"acme/Otter-7B": 41.5, "acme/Crane-1B": 12.0}, "misses": []});
    assert_eq!(said, [whole.clone(), whole], "both have both scores");
    assert_eq!(site.asked(), 1);
}

#[test]
fn a_model_the_list_has_no_index_of_is_looked_for_once_a_day() {
    let site = Site::of("miss", Stand::index(&LIST));
    let missed = json!({"ok": true, "scores": {}, "misses": ["acme/Whale-3B"]});
    let index = QualityIndex::of(&site.app);
    let unasked = index.scores(&["acme/Whale-3B".to_string()], false);
    assert_eq!(unasked, json!({"ok": true, "scores": {}, "misses": []}), "not known, and not asked for");
    assert_eq!(site.scores(&["acme/Whale-3B"]), missed);
    site.clock.pass(86_399);
    assert_eq!(site.scores(&["acme/Whale-3B"]), missed);
    assert_eq!(site.asked(), 1, "within the day the list is not read again for it");
    site.clock.pass(2);
    assert_eq!(site.scores(&["acme/Whale-3B"]), missed);
    assert_eq!(site.asked(), 2);
}

#[test]
fn a_list_that_does_not_come_takes_no_number_away_and_is_asked_for_ten_minutes_later() {
    let site = Site::of("failure", Stand::index(&LIST));
    let index = QualityIndex::of(&site.app);
    let otter = json!({"acme/Otter-7B": 41.5});
    assert_eq!((site.scores(&["acme/Otter-7B"])["scores"].clone(), index.held().failure.clone()), (otter.clone(), String::new()));
    let otherwise =
        Stand::app_page(&json!({"models": [{"id": "0149249d", "release": {"slug": "crane-1b", "name": "Crane 1B"}}]}));
    // No answer; a page of another kind; a list whose rows have no index any more.
    for (page, words) in [
        (String::new(), "404"),
        ("<html>We moved</html>".to_string(), "no server payload"),
        (otherwise, "no model has an index on the site's list: the page is written otherwise now"),
    ] {
        site.says(page);
        site.clock.pass(3601);
        let asked = site.asked();
        for _ in 0..2 {
            let said = site.scores(&["acme/Otter-7B", "acme/New-2B"]);
            assert_eq!(
                said,
                json!({"ok": true, "scores": otter, "misses": ["acme/New-2B"]}),
                "{words}: nobody is to ask again at once"
            );
        }
        let failure = index.held().failure.clone();
        assert!(failure.contains(words), "{words}: {failure}");
        assert_eq!(site.asked(), asked + 1, "{words}: the site is left alone for a while");
        site.clock.pass(600);
        site.scores(&["acme/New-2B"]);
        assert_eq!(site.asked(), asked + 2, "{words}: a failure is no word of a model, which is looked for again");
    }
    site.says(Stand::index(&[("new-two", "New 2B", Some(33.0))]));
    site.clock.pass(600);
    assert_eq!(site.scores(&["acme/Otter-7B", "acme/New-2B"])["scores"], json!({"acme/Otter-7B": 41.5, "acme/New-2B": 33.0}));
    assert_eq!(index.held().failure.clone(), "");
}

#[test]
fn what_was_read_is_known_for_a_week_after_a_restart_but_not_the_misses_of_the_models_own_pages() {
    let mut site = Site::of("kept", Stand::index(&LIST));
    let (kept, now) = (site.app.paths.aa_scores_cache.clone(), site.app.now());
    // As the release before #776 wrote it: the numbers of the reference models were its own, and no word of the list.
    let reference = &BenchTables::FRONTIER[0];
    let scores = json!({"old-1b": 5.0, reference.slug: 1.0});
    let before = json!({"cached_at": now, "scores": scores, "neg": {"otter-7b": now, "whale-3b": now}});
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, before.to_string()).unwrap();
    let models = ["acme/Old-1B", "acme/Otter-7B", "acme/Whale-3B"];
    let known = json!({"ok": true, "scores": {"acme/Old-1B": 5.0, "acme/Otter-7B": 41.5}, "misses": ["acme/Whale-3B"]});
    assert_eq!(site.scores(&models), known, "a page without a number was no word of the list");
    assert_eq!(site.scores(&[reference.slug])["scores"], json!({reference.slug: reference.aa}));
    assert!(!QualityIndex::of(&site.app).held().scores.clone().contains_key(reference.slug));
    site.says(String::new());
    site.restart();
    assert_eq!((site.scores(&models), site.asked()), (known.clone(), 1), "all three are known: nobody is asked");
    site.clock.pass(7 * 86_400 - 1);
    site.restart();
    assert_eq!((site.scores(&models), site.asked()), (known, 2), "the miss is a day old, and the site is silent");
    site.clock.pass(1);
    site.restart();
    assert_eq!(site.scores(&models), json!({"ok": true, "scores": {}, "misses": models}), "a week is over");
}

#[test]
fn nominations_have_their_columns_from_a_file_of_any_age_and_the_scores_in_it_stand_a_week() {
    let mut site = Site::of("old-columns", Stand::index(&LIST));
    let models = ["acme/Otter-7B"];
    site.scores(&models);
    let read = site.app.now();
    site.says(String::new());
    site.clock.pass(60 * 86_400);
    site.restart();
    let app = &site.app;
    assert_eq!(QualityIndex::of(app).scores(&models.map(str::to_string), false)["scores"], json!({}));
    app.bench_page.held().reading = true;
    let mut page = json!({"nominations":{"all":{"source":"aa_index"}},
        "participants":{"a":{"file":"Otter-7B/default/blue.gguf","passes":0}}});
    super::Benchmarks::of(app).nominations(&mut page);
    let source = &page["sources"]["aa_index"];
    assert_eq!((&source["numbers"], &source["at"]), (&json!({"a":41.46}), &json!(read)), "with the date they were read");
    assert_eq!(source["loading"], true, "and they are read again");
}

/// The /hf page keeps the number it is given, and the benchmarks page puts the known one over it: the known one is never the older.
#[test]
fn a_list_read_for_one_model_of_the_hf_page_is_known_to_all_and_after_a_restart() {
    let mut site = Site::of("known", Stand::index(&LIST));
    let reference = &BenchTables::FRONTIER[0];
    let known = |site: &Site| {
        let known = QualityIndex::of(&site.app).held().scores.clone();
        [known.get("otter-7b").cloned(), known.get(reference.slug).cloned()]
    };
    site.scores(&["acme/Otter-7B"]);
    assert_eq!(known(&site), [Some(json!(41.5)), None], "a number written here is no word of the list");
    site.says(Stand::index(&[("otter-seven", "Otter 7B", Some(33.0)), (reference.slug, reference.name, Some(70.0))]));
    site.clock.pass(3601);
    assert_eq!(QualityIndex::of(&site.app).score_of("acme/Otter-7B"), Some(33.0));
    let new = [Some(json!(33.0)), Some(json!(70.0))];
    assert_eq!(known(&site), new);
    site.restart();
    assert_eq!((known(&site), site.asked()), (new, 2), "and the list was not read again for it");
}

/// The site took another look at a model that has no other number: /benchmarks shows the new index, and the answer kept for /hf says no other one.
#[test]
fn an_answer_kept_for_the_hf_page_has_the_index_as_the_list_has_it_now() {
    let site = Site::of("kept-index", Stand::index(&LIST));
    site.scores(&["acme/Otter-7B"]);
    let folder = site.app.paths.bench_cache_dir.clone();
    std::fs::create_dir_all(&folder).unwrap();
    for (stem, model, scores) in [
        ("acme_Otter-7B-GGUF", "acme/Otter-7B", json!({"aa_intelligence": 41.5})),
        ("acme_Heron-9B-GGUF", "acme/Heron-9B", json!({"aa_intelligence": 12.0})),
        ("acme_Otter-7B-Card", "acme/Otter-7B", json!({"mmlu": 70.0})),
    ] {
        let kept = json!({"cached_at": site.app.now(), "data": {"ok": true, "data_from": model, "scores": scores}});
        std::fs::write(folder.join(format!("{stem}.json")), kept.to_string()).unwrap();
    }
    let said = |site: &Site| {
        let bench = super::Benchmarks::of(&site.app);
        let many = bench.search_many(&["otter-7b-gguf".to_string()]);
        [&bench.get("acme/Otter-7B-GGUF", false), &bench.search("otter-7b-gguf"), &many["found"]["otter-7b-gguf"]]
            .map(|answer| answer["scores"].clone())
    };
    assert_eq!(
        said(&site),
        [json!({"aa_intelligence": 41.5}), json!({"aa_intelligence": 41.5}), json!({"aa_intelligence": 41.5})]
    );
    site.says(Stand::index(&[("otter-seven", "Otter 7B", Some(33.0))]));
    site.clock.pass(3601);
    assert_eq!(QualityIndex::of(&site.app).score_of("acme/Otter-7B"), Some(33.0), "it was asked about for another page");
    assert_eq!(
        said(&site),
        [json!({"aa_intelligence": 33.0}), json!({"aa_intelligence": 33.0}), json!({"aa_intelligence": 33.0})]
    );
    let others = ["acme/Heron-9B-GGUF", "acme/Otter-7B-Card"]
        .map(|repo| super::Benchmarks::of(&site.app).get(repo, false)["scores"].clone());
    assert_eq!(
        others,
        [json!({"aa_intelligence": 12.0}), json!({"mmlu": 70.0})],
        "one the list knows nothing of, and one with numbers of its own"
    );
}

/// The clock ran three days ahead as the list was read, and somebody put it right since.
#[test]
fn what_is_dated_later_than_now_is_read_again_at_once() {
    let mut site = Site::of("clock-put-back", Stand::index(&LIST));
    let reference = |site: &Site| QualityIndex::of(&site.app).reference_models(false)["source"].clone();
    site.scores(&["acme/Otter-7B", "acme/Whale-3B"]);
    QualityIndex::of(&site.app).reference_models(true);
    assert_eq!((site.asked(), reference(&site)), (1, json!("cache")));
    site.clock.put(-3 * 86_400);
    assert_eq!(reference(&site), json!("default"), "nobody can say how old the kept ones are");
    assert!(QualityIndex::of(&site.app).columns_due(), "the columns of the nominations");
    site.scores(&["acme/Whale-3B"]);
    assert_eq!(site.asked(), 2, "a model the list had no index of");
    site.clock.put(-3 * 86_400);
    site.restart();
    assert!(QualityIndex::of(&site.app).columns_due(), "a file of the days to come");
    assert_eq!(site.scores(&["acme/Otter-7B"])["scores"], json!({"acme/Otter-7B": 41.5}));
    assert_eq!(site.asked(), 3, "a score in that file");
}

#[test]
fn a_failure_of_the_list_is_one_line_of_the_log_until_the_list_comes_again() {
    let mut held = IndexMap::default();
    let fails = |words: &str| -> Result<Vec<Listed>, String> { Err(words.to_string()) };
    let line = |words: &str| Some(format!("benchmarks: the index of Artificial Analysis was not read: {words}"));
    assert_eq!(held.came(&fails("timed out"), 0.0), line("timed out"));
    assert_eq!(held.came(&fails("timed out"), 600.0), None, "it is said already");
    assert_eq!(held.came(&fails("no index"), 1200.0), line("no index"), "another failure is news");
    assert_eq!(held.came(&Ok(Vec::new()), 1800.0), None);
    assert_eq!(held.came(&fails("no index"), 2400.0), line("no index"), "and so is the same one after the list came");
}

#[test]
fn the_reference_models_have_the_lists_number_or_the_one_written_here() {
    let [first, second, ..] = &BenchTables::FRONTIER;
    let site = Site::of("reference", String::new());
    let index = QualityIndex::of(&site.app);
    let of = |said: &Value, at: usize| (said["models"][at]["slug"].clone(), said["models"][at]["aa"].clone());
    let written = index.reference_models(false);
    assert_eq!(index.reference_models(true), written, "the list did not come: what is written here, and it says so");
    assert_eq!(written["source"], json!("default"));
    site.says(Stand::index(&[(first.slug, first.name, Some(70.04)), (second.slug, second.name, None)]));
    site.clock.pass(600);
    let said = index.reference_models(true);
    assert_eq!((of(&said, 0), &said["source"]), ((json!(first.slug), json!(70.0)), &json!("aa")));
    assert_eq!(of(&said, 1), (json!(second.slug), json!(second.aa)), "the list has no index of it");
}

#[test]
fn nominations_publish_only_dated_scores_of_the_plain_model() {
    let html = Stand::app_page(&json!({"models":[{"id":"id","release":{"name":"Lake","slug":"lake"},"intelligenceIndex":34,
        "scores":{"terminalbench-4-1":0.26}}]}));
    let site = Site::of("nominations", html);
    site.scores(&["Lake"]);
    let mut page = json!({"nominations":{"back":{"source":"terminal41"}},"participants":{
        "a":{"file":"Lake/default/blue.gguf","passes":0},
        "b":{"file":"Lake/default/blue.gguf","passes":2},
        "c":{"file":"Lake-Uncensored/default/model","passes":0}
    }});
    let app = &site.app;
    app.bench_page.held().reading = true;
    super::Benchmarks::of(app).nominations(&mut page);
    let source = &page["sources"]["terminal41"];
    assert_eq!(source["numbers"], json!({"a":26.0}));
    assert_eq!(source["at"], 1000000.0);
    assert_eq!(site.asked(), 1);
    site.says(String::new());
    site.clock.pass(4000);
    site.scores(&["Another"]);
    super::Benchmarks::of(app).nominations(&mut page);
    let source = &page["sources"]["terminal41"];
    assert_eq!(source["numbers"], json!({"a":26.0}));
    assert_eq!(source["at"], 1000000.0);
    assert_eq!(source["error"], "read_failed");
}

#[test]
fn nominations_need_the_reference_rating_from_the_same_board() {
    use crate::benchmarks::sources::{Reading, SourceRow, Values};
    let site = Site::of("front", String::new());
    let app = &site.app;
    let bench = super::Benchmarks::of(app);
    let mut page = json!({"nominations":{"front":{"source":"arena_webdev"}},"participants":{"a":{"file":"Blue/default/blue.gguf","passes":0}}});
    let row = |name: &str, value| SourceRow {
        name: name.to_owned(),
        slug: name.to_owned(),
        values: [("arena_webdev".to_owned(), Values::of(value, "", "", None, ""))].into_iter().collect(),
    };
    let publish = |rows| {
        let mut held = app.bench_page.held();
        held.reading = true;
        held.states.entry("lmarena".into()).or_default().came(Ok(Reading { rows, snapshot: String::new() }), 100.);
    };
    publish(vec![row("blue", 1607.05)]);
    bench.nominations(&mut page);
    assert_eq!(page["sources"]["arena_webdev"]["error"], "missing_baseline");
    assert_eq!(page["sources"]["arena_webdev"]["numbers"], json!({}));
    publish(vec![row("blue", 1607.05), row("qwen4-35b-a3b", 1563.57)]);
    bench.nominations(&mut page);
    assert_eq!(page["sources"]["arena_webdev"]["numbers"]["a"], 56.2);
    assert_eq!(page["sources"]["arena_webdev"]["ratings"]["a"], 1607.05);
}

#[test]
fn nominations_choose_all_columns_from_the_highest_index_only() {
    let html = Stand::app_page(&json!({"models":[{
        "id":"a","release":{"slug":"blue","name":"Blue"},"intelligenceIndex":33,
        "omniscience":-2.5,"scores":{"omniscience-non-hallucination":0.73,"terminalbench-4-1":0.34,"critpt-v2-hard":0.27,"automationbench-aa":0.45}
    }, {"id":"b","release":{"slug":"blue","name":"Blue"},"intelligenceIndex":32,"scores":{"critpt-v2-hard":0.81}},
    {"id":"c","release":{"slug":"blue","name":"Blue"},"scores":{"critpt-v2-hard":0.99}}]}));
    let site = Site::of("multiple-indexed", html);
    site.scores(&["Blue", "Green"]);
    let numbers = json!(QualityIndex::of(&site.app).columns().0);
    assert_eq!(numbers["terminal41"]["numbers"]["blue"], 34.0);
    assert_eq!(numbers["critpt"]["numbers"]["blue"], 27.0);
    assert_eq!(numbers["automation"]["numbers"]["blue"], 45.0);
    assert_eq!(numbers["omniscience"]["numbers"]["blue"], 73.0);
}

#[test]
fn nominations_keep_scores_of_a_single_variant_without_an_index() {
    let html = Stand::app_page(&json!({"models":[
        {"id":"a","release":{"slug":"blue","name":"Blue"},"intelligenceIndex":7},
        {"id":"b","release":{"slug":"green","name":"Green"},"intelligenceIndex":null,"scores":{"critpt-v2-hard":0.66}}]}));
    let site = Site::of("single-no-index", html);
    site.scores(&["Blue", "Green"]);
    let numbers = json!(QualityIndex::of(&site.app).columns().0);
    assert_eq!(numbers["critpt"]["numbers"]["green"], 66.0);
    assert!(numbers["aa_index"]["numbers"]["green"].is_null());
}

#[test]
fn nominations_leave_multiple_unindexed_variants_empty() {
    let html = Stand::app_page(&json!({"models":[
        {"id":"a","release":{"slug":"blue","name":"Blue"},"intelligenceIndex":7},
        {"id":"b","release":{"slug":"green","name":"Green"},"scores":{"critpt-v2-hard":0.66}},
        {"id":"c","release":{"slug":"green","name":"Green"},"scores":{"critpt-v2-hard":0.81}}]}));
    let site = Site::of("several-no-index", html);
    site.scores(&["Blue", "Green"]);
    let numbers = json!(QualityIndex::of(&site.app).columns().0);
    assert!(numbers["critpt"]["numbers"]["green"].is_null());
    assert_eq!(numbers["aa_index"]["numbers"]["blue"], 7.0);
}

#[test]
fn nominations_recheck_missing_columns_even_when_every_index_is_known() {
    let html = Stand::app_page(&json!({"models":[{"id":"one","release":{"name":"Lake","slug":"lake"},"intelligenceIndex":25,
        "scores":{"terminalbench-4-1":0.47}}]}));
    let site = Site::of("migration", html);
    let app = &site.app;
    let file = &app.paths.aa_scores_cache;
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, json!({"cached_at":app.now(),"scores":{"lake":25}}).to_string()).unwrap();
    assert_eq!(QualityIndex::of(app).held().score("lake"), Some(json!(25)));
    let get = || {
        let book = crate::nominations::Book::read(&app.nominations).unwrap();
        let builds = json!({"a":{"id":"a","file":"Lake/default/blue.gguf","passes":0,"auto":true}});
        let mut page = crate::nominations::Book::page(&book, &builds, false);
        super::Benchmarks::of(app).nominations(&mut page);
        page["sources"].clone()
    };
    let reads = || site.outside.targets().iter().filter(|p| p.contains("artificialanalysis.ai/leaderboards/models")).count();
    let first = get();
    assert_eq!(first.as_object().unwrap().len(), 12);
    assert!(first.as_object().unwrap().values().all(|v| v["loading"] == true), "{first}");
    let ready = || Stand::until("all nomination sources", || get().as_object().unwrap().values().all(|s| s["loading"] == false));
    ready();
    assert_eq!(get()["terminal41"]["numbers"]["a"], 47.0);
    assert_eq!(reads(), 1);
    site.clock.pass(43_201);
    assert_eq!(get()["terminal41"]["loading"], true);
    ready();
    assert_eq!(reads(), 2);
    site.says(String::new());
    site.clock.pass(43_201);
    ready();
    let failed = get();
    assert_eq!(failed["terminal41"]["error"], "read_failed");
    assert_eq!(failed["terminal41"]["numbers"]["a"], 47.0);
    site.clock.pass(599);
    assert_eq!(get()["terminal41"]["loading"], false);
    assert_eq!(reads(), 3);
    site.clock.pass(1);
    ready();
    assert_eq!(reads(), 4);
}
#[test]
fn nominations_use_verified_files_unique_names_and_persisted_columns() {
    let html = Stand::app_page(&json!({"models":[
        {"id":"one","release":{"name":"Lake","slug":"lake"},"intelligenceIndex":25,"scores":{"terminalbench-4-1":0.47}},
        {"id":"two","release":{"name":"Blue","slug":"blue-one"},"intelligenceIndex":23,"scores":{"terminalbench-4-1":0.56}},
        {"id":"three","release":{"name":"Blue","slug":"blue-two"},"intelligenceIndex":34,"scores":{"terminalbench-4-1":0.67}}]}));
    let mut site = Site::of("saved-columns", html);
    site.scores(&["Lake"]);
    site.restart();
    let app = &site.app;
    app.bench_page.held().reading = true;
    let mut page = json!({"nominations":{"back":{"source":"terminal41"},"count":{"source":"critpt"}},"participants":{
        "a":{"file":"Lake/default/weight.gguf","passes":0},
        "b":{"file":"Lake/default/weight.gguf","passes":0,"hidden":true},
        "c":{"file":"Lake/default/lake-uncensored.gguf","passes":0},
        "d":{"file":"Lake/default/lake-Abliterated.gguf","passes":0},
        "e":{"file":"Lake/default/heretic.gguf","passes":0},
        "f":{"file":"Blue/default/weight.gguf","passes":0}
    }});
    super::Benchmarks::of(app).nominations(&mut page);
    assert_eq!(page["sources"]["terminal41"]["numbers"], json!({"a":47.0}));
    assert_eq!(page["sources"]["critpt"]["error"], "missing_column");
    assert_eq!(site.asked(), 1);
}

#[test]
fn nominations_apply_the_site_dictionary_to_each_reader() {
    use crate::benchmarks::naming::Naming;
    use crate::benchmarks::sources::{Reading, SourceRow, Values};
    let pair = |site: &str| Naming::SITE_NAMES.iter().find(|row| row.0 == site).copied().unwrap();
    let (_, ours, there) = pair("aa");
    let (_, plain, webdev) = pair("lmarena");
    let html = Stand::app_page(&json!({"models":[{"id":"one","release":{"name":there,"slug":there},"intelligenceIndex":29}]}));
    let site = Site::of("site-dictionary", html);
    let api = QualityIndex::of(&site.app);
    assert_eq!(api.score_of(ours), Some(29.0));
    site.scores(&[ours]);
    assert_eq!(api.held().score(ours), Some(json!(29.0)));
    let mut page = json!({"nominations":{"all":{"source":"aa_index"},"front":{"source":"arena_webdev"}},"participants":{
        "a":{"file":format!("{ours}/default/blue.gguf"),"passes":0},
        "b":{"file":format!("{plain}/default/green.gguf"),"passes":0}
    }});
    let value = Values::of(1376., "", "", None, "");
    let row = SourceRow {
        name: webdev.into(),
        slug: webdev.into(),
        values: [("arena_webdev".to_owned(), value)].into_iter().collect(),
    };
    {
        let mut held = site.app.bench_page.held();
        held.reading = true;
        held.states
            .entry("lmarena".into())
            .or_default()
            .came(Ok(Reading { rows: vec![row], snapshot: String::new() }), site.app.now());
    }
    super::Benchmarks::of(&site.app).nominations(&mut page);
    assert_eq!(page["sources"]["aa_index"]["numbers"]["a"], 29.0);
    assert_eq!(page["sources"]["arena_webdev"]["ratings"]["b"], 1376.);
}

#[test]
fn nominations_share_model_numbers_across_builds_and_reads() {
    let site = Site::of("model-numbers", String::new());
    site.app.bench_page.held().reading = true;
    let mut page = json!({"nominations":{}, "participants":{
        "c":{"file":"Lake/default/other.gguf","passes":0},
        "b":{"file":"Blue/default/weight.gguf","passes":0},
        "a":{"file":"Lake/default/weight.gguf","passes":0}
    }});
    for _ in 0..2 {
        super::Benchmarks::of(&site.app).nominations(&mut page);
        assert_eq!(page["models"], json!({"a":1,"b":2,"c":1}));
    }
}
