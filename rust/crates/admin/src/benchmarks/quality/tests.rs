//! The index on the site's list: whose a number is, who reads the list and when, and what a list that does not come costs. The models are
//! made up; the reference ones are the table's own.

use super::super::page::tests::Stand;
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
    assert_eq!((site.scores(&["acme/Otter-7B"])["scores"].clone(), index.failure()), (otter.clone(), String::new()));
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
        assert!(index.failure().contains(words), "{words}: {}", index.failure());
        assert_eq!(site.asked(), asked + 1, "{words}: the site is left alone for a while");
        site.clock.pass(600);
        site.scores(&["acme/New-2B"]);
        assert_eq!(site.asked(), asked + 2, "{words}: a failure is no word of a model, which is looked for again");
    }
    site.says(Stand::index(&[("new-two", "New 2B", Some(33.0))]));
    site.clock.pass(600);
    assert_eq!(site.scores(&["acme/Otter-7B", "acme/New-2B"])["scores"], json!({"acme/Otter-7B": 41.5, "acme/New-2B": 33.0}));
    assert_eq!(index.failure(), "");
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
    assert!(!QualityIndex::of(&site.app).known().contains_key(reference.slug));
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

/// The /hf page keeps the number it is given, and the benchmarks page puts the known one over it: the known one is never the older.
#[test]
fn a_list_read_for_one_model_of_the_hf_page_is_known_to_all_and_after_a_restart() {
    let mut site = Site::of("known", Stand::index(&LIST));
    let reference = &BenchTables::FRONTIER[0];
    let known = |site: &Site| {
        let known = QualityIndex::of(&site.app).known();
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
