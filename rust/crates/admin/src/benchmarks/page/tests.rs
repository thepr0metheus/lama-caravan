//! The page over a library of a test's own: a hub that says what each model is made of, and outside sites that say the scores (#776). The
//! names are made up. What is read behind the page is tested over the same `Stand`.

use super::super::naming::Naming;
use super::super::sources::{Reading, SourceRow, SourceState};
use super::super::tables::BenchTables;
use super::BenchPage;
use crate::app::App;
use crate::models::hub::tests::{Row, TestHub};
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use os::clock::{Clock, SystemClock};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// A controller whose library holds a file for each `folder/author`, the hub it asks and the sites it reads.
pub(in crate::benchmarks) struct Stand {
    pub app: Arc<App>,
    pub hub: StandIn,
    pub outside: StandIn,
    _folder: TestFolder,
}

impl Stand {
    /// With the machine's clock.
    pub fn of(name: &str, library: &[&str], hub: StandIn, outside: StandIn) -> Self {
        Self::with_clock(name, library, hub, outside, Arc::new(SystemClock::new()))
    }

    /// With a clock of the test's.
    pub fn with_clock(name: &str, library: &[&str], hub: StandIn, outside: StandIn, clock: Arc<dyn Clock>) -> Self {
        let folder = TestFolder::new(&format!("bench-page-{name}"));
        let vars = [("CARAVAN_HUB_URL", hub.address()), ("CARAVAN_OUTSIDE_URL", outside.address())];
        let app = TestApp::with_clock(&folder.path, &vars, clock);
        for place in library {
            let file = app.models_dir().join(place).join("model-q4.gguf");
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"x").unwrap();
        }
        Self { app, hub, outside, _folder: folder }
    }

    /// Outside sites: each a word of its address and what it says. A space marks where the address ends.
    pub fn sites(said: Vec<(&'static str, String)>) -> StandIn {
        StandIn::serving_at_once(move |head| {
            let target = format!("{} ", head.split_whitespace().nth(1).unwrap_or_default());
            match said.iter().find(|(word, _)| target.contains(word)) {
                Some((_, body)) => StandIn::answer("200 OK", "", body.as_bytes()),
                None => Self::nothing(head),
            }
        })
    }

    /// How long a silent site holds a question at the most: more than any test allows for an answer, so that a wait for it is seen.
    const SILENCE: Duration = Duration::from_secs(9);

    /// A site that holds every question with `word` in it until `speaks`, and says then what `says` makes of the question.
    pub fn silent(word: &str, speaks: &Arc<AtomicBool>, says: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> StandIn {
        let (word, told) = (word.to_string(), Arc::clone(speaks));
        StandIn::serving_at_once(move |head| {
            let last = Instant::now() + Self::SILENCE;
            while head.contains(&word) && !told.load(Ordering::SeqCst) && Instant::now() < last {
                std::thread::sleep(Duration::from_millis(5));
            }
            says(head)
        })
    }

    /// The answer of a site that has nothing.
    pub fn nothing(_: &str) -> Vec<u8> {
        StandIn::answer("404 Not Found", "", b"nothing here")
    }

    /// A repository's card as the hub gives it: what its labels say it is made of.
    pub fn card(repo: &str, labels: &[&str]) -> Row {
        let of_base = labels.iter().filter_map(|label| label.strip_prefix("base_model:"));
        let bases: Vec<&str> = of_base.filter_map(|label| label.rsplit(':').next()).collect();
        let tags = [&["gguf"][..], labels].concat();
        let said = json!({"id": repo, "tags": tags, "cardData": {"base_model": bases}});
        TestHub::json(&format!("/api/models/{repo}?"), &said)
    }

    /// One board of LMArena with one model on it.
    pub fn board(model: &str, rating: f64) -> String {
        let row = json!({"model_name": model, "rating": rating, "leaderboard_publish_date": "2026-12-20"});
        json!({"rows": [{"row": row}], "num_rows_total": 1}).to_string()
    }

    /// The list of Artificial Analysis as its page carries it (cut from the page of 2026-12-25): the site's word for each model, its name there
    /// and its index, for each way the model was run.
    pub fn index(models: &[(&str, &str, Option<f64>)]) -> String {
        let row = |(slug, name, index): &(&str, &str, Option<f64>)| {
            json!({"id": "0149249d-beff-42ff-86b7-0282a10d3560", "release": {"slug": slug, "name": name}, "name": format!("{name} (High)"),
                   "suffix": "High", "deprecated": false, "parameters": null, "contextWindowTokens": 1_048_576, "intelligenceIndex": index,
                   "scores": {"hle-diamond": 0.276}, "intelligenceIndexCostPerTask": 0.066})
        };
        Self::app_page(&json!({"models": models.iter().map(row).collect::<Vec<_>>()}))
    }

    /// A page of a Next.js app: what its server said, in a script.
    pub fn app_page(said: &Value) -> String {
        format!("<html><script>self.__next_f.push([1,{}])</script></html>", json!(said.to_string()))
    }

    /// The scores the /hf page kept of a repository it showed, read from `data_from`.
    pub fn keep(&self, repo: &str, data_from: &str, scores: Value) {
        let folder = &self.app.paths.bench_cache_dir;
        std::fs::create_dir_all(folder).unwrap();
        let data = json!({"ok": true, "repo": repo, "data_from": data_from, "scores": scores});
        let said = json!({"cached_at": self.app.now(), "data": data});
        std::fs::write(folder.join(format!("{}.json", repo.replace('/', "_"))), said.to_string()).unwrap();
    }

    /// Waits until `seen` holds, which `what` names.
    pub fn until(what: &str, seen: impl Fn() -> bool) {
        let last = Instant::now() + Duration::from_secs(20);
        while !seen() {
            assert!(Instant::now() < last, "it did not come to be: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Whether no thread of the controller works any more: each holds it while it does.
    fn is_quiet(&self) -> bool {
        Arc::strong_count(&self.app) == 1
    }

    /// Waits until what is read behind the page is read.
    pub fn quiet(&self) {
        Self::until("no thread of the controller works", || self.is_quiet());
    }
}

impl Drop for Stand {
    /// A thread that still writes would find its folder gone. A test that failed is not held up for long.
    fn drop(&mut self) {
        let last = Instant::now() + Duration::from_secs(10);
        while !self.is_quiet() && Instant::now() < last {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The page once all that is read behind it is read.
fn read(stand: &Stand) -> Value {
    BenchPage::of(&stand.app).refresh();
    stand.quiet();
    BenchPage::of(&stand.app).answer()
}

/// The page's row of a folder.
fn model<'page>(page: &'page Value, folder: &str) -> &'page Value {
    page["models"].as_array().unwrap().iter().find(|model| model["name"] == json!(folder)).unwrap()
}

/// What the outside says of `otter-7b`, and of no other model.
fn otter() -> StandIn {
    Stand::sites(vec![
        ("config=text&", Stand::board("otter-7b", 1400.0)),
        ("config=webdev&", Stand::board("otter-7b", 1500.0)),
        ("artificialanalysis.ai/leaderboards/models ", Stand::index(&[("otter-seven", "Otter 7B", Some(41.5))])),
    ])
}

/// A library of two folders of one author's model: a packed copy of it, and a model somebody tuned out of it that bears its very name.
fn packed_and_changed(name: &str) -> Stand {
    let hub = StandIn::table(vec![
        Stand::card("packer/Otter-7B-i1-GGUF", &["base_model:acme/Otter-7B", "base_model:quantized:acme/Otter-7B"]),
        Stand::card("tuner/Otter-7B-GGUF", &["base_model:acme/Otter-7B", "base_model:adapter:acme/Otter-7B"]),
        Stand::card("acme/Otter-7B", &[]),
    ]);
    let stand = Stand::of(name, &["Otter-7B-i1-GGUF/packer", "Otter-7B-GGUF/tuner"], hub, otter());
    // Both were looked at on the /hf page, and both readings are the base's.
    stand.keep("packer/Otter-7B-i1-GGUF", "acme/Otter-7B", json!({"mmlu_pro": 61.0}));
    stand.keep("tuner/Otter-7B-GGUF", "acme/Otter-7B", json!({"mmlu_pro": 61.0}));
    stand
}

/// What a model of the page bears from each of the four places its name is looked up in.
fn from_the_four_places(model: &Value) -> [Value; 5] {
    let value = |key: &str| model["values"][key]["value"].clone();
    [model["slug"].clone(), value("arena_elo"), value("aa_intelligence"), value("mmlu_pro"), model["links"]["aa"].clone()]
}

/// The name, a source the page reads itself, the index of Artificial Analysis, what the /hf page kept, and the link to a source.
fn otters() -> [Value; 5] {
    [json!("otter-7b"), json!(1400.0), json!(41.5), json!(61.0), json!("https://artificialanalysis.ai/models/otter-7b")]
}

#[test]
fn a_packed_copy_bears_its_bases_scores_from_each_of_the_four_places() {
    let page = read(&packed_and_changed("packed"));
    assert_eq!(from_the_four_places(model(&page, "Otter-7B-i1-GGUF")), otters());
}

#[test]
fn a_model_changed_out_of_a_base_bears_its_scores_from_none_of_the_four_places() {
    let page = read(&packed_and_changed("changed"));
    let changed = model(&page, "Otter-7B-GGUF");
    assert_eq!(changed["values"], json!({}), "it is called what its base is called, and nobody measured it");
    assert_eq!(changed["slug"], Value::Null, "no row of a source is this model's");
    assert_eq!(changed["links"], json!({}), "no source has a page of it");
    let packed = from_the_four_places(model(&page, "Otter-7B-i1-GGUF"));
    assert_eq!(packed, otters(), "negative: the scores are there to be taken, and the packed copy bears them");
}

#[test]
fn a_copy_of_a_copy_bears_the_bases_scores_and_a_copy_of_an_excepted_one_bears_none() {
    let (excepted, _) = Naming::EXCEPTIONS.into_iter().find(|(_, name)| name.is_none()).unwrap();
    let quantized = |base: &str| format!("base_model:quantized:{base}");
    let hub = StandIn::table(vec![
        Stand::card("second/Otter-7B-i1-GGUF", &[&quantized("first/Otter-7B-GGUF")]),
        Stand::card("first/Otter-7B-GGUF", &[&quantized("acme/Otter-7B")]),
        Stand::card("copier/Otter-7B", &[&quantized(excepted)]),
        Stand::card(excepted, &[&quantized("acme/Otter-7B")]),
        Stand::card("acme/Otter-7B", &[]),
    ]);
    let stand = Stand::of("chain", &["Otter-7B-i1-GGUF/second", "Otter-7B/copier"], hub, otter());
    stand.keep("first/Otter-7B-GGUF", "acme/Otter-7B", json!({"mmlu_pro": 61.0}));
    let page = read(&stand);
    assert_eq!(from_the_four_places(model(&page, "Otter-7B-i1-GGUF")), otters());
    let copy = model(&page, "Otter-7B");
    assert_eq!((&copy["slug"], &copy["values"], &copy["links"]), (&Value::Null, &json!({}), &json!({})), "a copy of {excepted}");
}

/// Four folders lead to one measured model by what their cards call packed. Of three of them a card on the way says a part was taken out: the
/// folder's own, its base's, its base's base's.
#[test]
fn a_model_a_part_was_taken_out_of_bears_no_scores_wherever_on_the_way_a_card_says_so() {
    let quantized = |base: &str| format!("base_model:quantized:{base}");
    let hub = StandIn::table(vec![
        Stand::card("one/Otter-7B-GGUF", &[&quantized("acme/Otter-7B"), "expert-pruning"]),
        Stand::card("two/Otter-7B-GGUF-Q4", &[&quantized("cutter/Otter-7B")]),
        Stand::card("cutter/Otter-7B", &[&quantized("acme/Otter-7B"), "Pruning"]),
        Stand::card("three/Otter-7B-i1-GGUF", &[&quantized("packer/Otter-7B-GGUF")]),
        Stand::card("packer/Otter-7B-GGUF", &[&quantized("carver/Otter-7B")]),
        Stand::card("carver/Otter-7B", &[&quantized("acme/Otter-7B"), "pruning"]),
        Stand::card("four/Otter-7B-GGUF-Q8", &[&quantized("acme/Otter-7B"), "structured-pruning-notes"]),
        Stand::card("acme/Otter-7B", &[]),
    ]);
    let library = ["Otter-7B-GGUF/one", "Otter-7B-GGUF-Q4/two", "Otter-7B-i1-GGUF/three", "Otter-7B-GGUF-Q8/four"];
    let stand = Stand::of("pruned", &library, hub, otter());
    for folder in ["one/Otter-7B-GGUF", "four/Otter-7B-GGUF-Q8"] {
        stand.keep(folder, "acme/Otter-7B", json!({"mmlu_pro": 61.0}));
    }
    let page = read(&stand);
    for folder in ["Otter-7B-GGUF", "Otter-7B-GGUF-Q4", "Otter-7B-i1-GGUF"] {
        let cut = model(&page, folder);
        assert_eq!((&cut["slug"], &cut["values"], &cut["links"]), (&Value::Null, &json!({}), &json!({})), "{folder}");
    }
    assert_eq!(from_the_four_places(model(&page, "Otter-7B-GGUF-Q8")), otters(), "negative: another label with the word in it");
}

/// The sources give a model's numbers under its name alone, and a model somebody made out of another may go by the very name of it. The author's
/// own finished model goes by its base's name too, and the numbers are its own.
#[test]
fn a_copy_of_a_changed_model_bears_no_scores_of_the_model_whose_name_it_goes_by() {
    let quantized = |base: &str| format!("base_model:quantized:{base}");
    for how in ["adapter", "finetune", "merge"] {
        let made = format!("base_model:{how}:acme/Otter-7B");
        let hub = StandIn::table(vec![
            Stand::card("packer/Otter-7B-GGUF", &[&quantized("tuner/Otter-7B")]),
            Stand::card("second/Otter-7B-i1-GGUF", &[&quantized("packer/Otter-7B-GGUF")]),
            Stand::card("tuner/Otter-7B", &[&made]),
            Stand::card("packer/Otter-7B-it-GGUF", &[&quantized("acme/Otter-7B-it")]),
            Stand::card("acme/Otter-7B-it", &[&made]),
        ]);
        let library = ["Otter-7B-GGUF/packer", "Otter-7B-i1-GGUF/second", "Otter-7B-it-GGUF/packer"];
        let stand = Stand::of(&format!("borrowed-{how}"), &library, hub, otter());
        stand.keep("packer/Otter-7B-it-GGUF", "acme/Otter-7B-it", json!({"mmlu_pro": 61.0}));
        let page = read(&stand);
        for folder in ["Otter-7B-GGUF", "Otter-7B-i1-GGUF"] {
            let copy = model(&page, folder);
            assert_eq!(
                (&copy["slug"], &copy["values"], &copy["links"]),
                (&Value::Null, &json!({}), &json!({})),
                "{how}: {folder}"
            );
        }
        assert_eq!(from_the_four_places(model(&page, "Otter-7B-it-GGUF")), otters(), "negative: {how} by the author of both");
    }
}

/// The site writes its list otherwise one day, as it did once: the page says so, and the numbers it had stay.
#[test]
fn an_index_that_is_read_no_more_is_said_beside_its_source_and_takes_no_number_away() {
    let good = Stand::index(&[("otter-seven", "Otter 7B", Some(41.5))]);
    let otherwise = Stand::app_page(
        &json!({"models": [{"id": "0149249d", "release": {"slug": "otter-seven", "name": "Otter 7B"}, "iq": 41.5}]}),
    );
    let written = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&written);
    let outside = StandIn::serving_at_once(move |head| {
        if !head.contains("artificialanalysis.ai/leaderboards/") {
            return Stand::nothing(head);
        }
        let page = if told.load(Ordering::SeqCst) { &otherwise } else { &good };
        StandIn::answer("200 OK", "", page.as_bytes())
    });
    let clock = HandClock::at(1_000_000);
    let library = ["Otter-7B-GGUF/acme", "Ghost-1B-GGUF/acme"];
    let stand = Stand::with_clock("index-otherwise", &library, StandIn::table(Vec::new()), outside, clock.clone());
    let index = |page: &Value| {
        let source = &page["sources"]["aa"];
        (
            source["state"].clone(),
            source["error"].clone(),
            model(page, "Otter-7B-GGUF")["values"]["aa_intelligence"]["value"].clone(),
        )
    };
    assert_eq!(index(&read(&stand)), (json!("cache"), json!(""), json!(41.5)));
    written.store(true, Ordering::SeqCst);
    // The other folder is on no list, and is looked for there again a day later.
    clock.pass(86_401);
    let words = json!("no model has an index on the site's list: the page is written otherwise now");
    assert_eq!(index(&read(&stand)), (json!("cache"), words, json!(41.5)));
    written.store(false, Ordering::SeqCst);
    clock.pass(601);
    assert_eq!(index(&read(&stand)), (json!("cache"), json!(""), json!(41.5)));
}

/// The page has one row for a folder, whoever's files are in it.
#[test]
fn a_folder_of_two_authors_bears_scores_only_when_both_packed_one_model() {
    let quantized = |base: &str| format!("base_model:quantized:{base}");
    let hub = StandIn::table(vec![
        Stand::card("jo/Otter-GGUF", &[&quantized("acme/Otter-7B")]),
        Stand::card("packer/Otter-GGUF", &[&quantized("acme/Otter-7B")]),
        Stand::card("jo/Heron-GGUF", &[&quantized("acme/Heron-9B")]),
        Stand::card("packer/Heron-GGUF", &[&quantized("acme/Otter-7B")]),
        Stand::card("jo/Otter-Q4-GGUF", &[&quantized("acme/Otter-7B")]),
        Stand::card("packer/Otter-Q4-GGUF", &[&quantized("tuner/Otter-7B")]),
        Stand::card("acme/Otter-7B", &[]),
        Stand::card("acme/Heron-9B", &[]),
        Stand::card("tuner/Otter-7B", &[]),
    ]);
    let folders = ["Otter-GGUF", "Heron-GGUF", "Otter-Q4-GGUF"];
    let library: Vec<String> = folders.iter().flat_map(|folder| [format!("{folder}/jo"), format!("{folder}/packer")]).collect();
    let page = read(&Stand::of("two-authors", &library.iter().map(String::as_str).collect::<Vec<_>>(), hub, otter()));
    assert_eq!(page["models"].as_array().unwrap().len(), 3);
    assert_eq!(model(&page, "Otter-GGUF")["values"]["arena_elo"]["value"], json!(1400.0));
    for (folder, why) in [("Heron-GGUF", "two models in it"), ("Otter-Q4-GGUF", "two repositories of one name are two models")] {
        let mixed = model(&page, folder);
        assert_eq!((&mixed["slug"], &mixed["values"], &mixed["links"]), (&Value::Null, &json!({}), &json!({})), "{why}");
    }
}

/// The /hf page keeps a reading under the repository it was shown, and says in it which model the scores are of.
#[test]
fn a_kept_reading_is_a_models_only_when_it_was_read_from_that_very_model() {
    let hub = StandIn::table(vec![
        Stand::card("packer/Otter-7B-i1-GGUF", &["base_model:quantized:acme/Otter-7B"]),
        Stand::card("acme/Otter-7B", &[]),
        Stand::card("acme/Heron-9B-GGUF", &[]),
    ]);
    let clock = HandClock::at(1_000_000);
    let library = ["Otter-7B-i1-GGUF/packer", "Heron-9B-GGUF/acme"];
    let stand = Stand::with_clock("kept", &library, hub, Stand::sites(Vec::new()), clock.clone());
    let kept = |page: &Value, folder: &str| model(page, folder)["values"]["mmlu_pro"].clone();
    // Another author's model bears the base's very name.
    stand.keep("tuner/Otter-7B-GGUF", "tuner/Otter-7B", json!({"mmlu_pro": 99.0}));
    stand.keep("other/Heron-9B-Q8-GGUF", "acme/Heron-9B", json!({"mmlu_pro": 55.0}));
    let page = read(&stand);
    assert_eq!(kept(&page, "Otter-7B-i1-GGUF"), Value::Null);
    let heron = json!({"value": 55.0, "note": "acme/Heron-9B", "source": "hf-cache"});
    assert_eq!(kept(&page, "Heron-9B-GGUF"), heron, "a folder whose card names no base goes by its own name, as before");
    // Of two readings of the base the later one speaks, whatever their files are called; an owner's capitals are the hub's affair.
    stand.keep("a/Otter-7B-GGUF", "acme/Otter-7B", json!({"mmlu_pro": 60.0}));
    clock.pass(10);
    stand.keep("z/Otter-7B-GGUF", "ACME/Otter-7B", json!({"mmlu_pro": 61.0}));
    clock.pass(10);
    stand.keep("b/Otter-7B-GGUF", "tuner/Otter-7B", json!({"mmlu_pro": 98.0}));
    let page = BenchPage::of(&stand.app).answer();
    assert_eq!(kept(&page, "Otter-7B-i1-GGUF"), json!({"value": 61.0, "note": "ACME/Otter-7B", "source": "hf-cache"}));
}

/// The /hf page asks for the scores of every row of a search and keeps them, the index of that day among them. A reading is found by the model
/// it was read from: one kept for another author's copy is as good as one kept for the folder itself.
#[test]
fn the_index_the_list_says_now_stands_over_one_the_hf_page_kept() {
    let reference = &BenchTables::FRONTIER[0];
    let (named, silent) = (format!("{}-GGUF/acme", reference.slug), "Heron-9B-GGUF/packer");
    let library = ["Otter-7B-GGUF/packer", silent, named.as_str()];
    let index = |page: &Value, folder: &str| {
        let said = &model(page, folder)["values"]["aa_intelligence"];
        (said["value"].clone(), said["source"].clone())
    };
    let written = named.split('/').next().unwrap();
    for kept_for in ["packer/Otter-7B-GGUF", "third/Otter-7B-i1-GGUF"] {
        let hub = StandIn::table(vec![
            Stand::card("packer/Otter-7B-GGUF", &["base_model:quantized:acme/Otter-7B"]),
            Stand::card("packer/Heron-9B-GGUF", &["base_model:quantized:acme/Heron-9B"]),
        ]);
        let stand = Stand::of(&format!("index-{}", kept_for.replace('/', "-")), &library, hub, otter());
        stand.keep(kept_for, "acme/Otter-7B", json!({"aa_intelligence": 20.0, "mmlu_pro": 61.0}));
        stand.keep("third/Heron-9B-i1-GGUF", "acme/Heron-9B", json!({"aa_intelligence": 12.0}));
        let page = read(&stand);
        assert_eq!(from_the_four_places(model(&page, "Otter-7B-GGUF")), otters(), "kept for {kept_for}");
        assert_eq!(index(&page, "Otter-7B-GGUF"), (json!(41.5), json!("aa")), "kept for {kept_for}");
        assert_eq!(index(&page, "Heron-9B-GGUF"), (json!(12.0), json!("hf-cache")), "the list has no word of it");
        assert_eq!(index(&page, written), (json!(reference.aa), json!("aa")), "nor of the reference model");
        stand.keep("third/Reference", &format!("acme/{}", reference.slug), json!({"aa_intelligence": 13.0}));
        let page = BenchPage::of(&stand.app).answer();
        assert_eq!(index(&page, written), (json!(13.0), json!("hf-cache")), "a kept number is newer than one written here");
    }
}

/// A reading may end at any moment of an answer. The answer says then that the source is still being read, and the page looks again: one that
/// called it read and lacked its numbers would be the page's last. The moments are spread over as long as the answer before took.
#[test]
fn an_answer_that_calls_a_source_read_has_its_numbers_whenever_it_was_read() {
    const MOMENTS: u32 = 60;
    let library: Vec<String> = (10..40).map(|size| format!("Otter-{size}B-GGUF/acme")).collect();
    let library: Vec<&str> = library.iter().map(String::as_str).collect();
    let stand = Stand::of("states-first", &library, StandIn::table(Vec::new()), Stand::sites(Vec::new()));
    let answered = || {
        let began = Instant::now();
        (BenchPage::of(&stand.app).answer(), began.elapsed())
    };
    let arena = |state: SourceState| drop(stand.app.bench_page.held().states.insert("lmarena".to_string(), state));
    let slug = answered().0["models"][0]["slug"].as_str().unwrap().to_string();
    let mut whole = answered().1;
    for moment in 0..MOMENTS {
        arena(SourceState { loading: true, ..SourceState::default() });
        let mut read = SourceState::default();
        let values = json!({"arena_elo": {"value": 1400.0}}).as_object().unwrap().clone();
        read.came(
            Ok(Reading { rows: vec![SourceRow { name: slug.clone(), slug: slug.clone(), values }], snapshot: String::new() }),
            1.0,
        );
        let (said, took) = std::thread::scope(|threads| {
            let (answer, began) = (threads.spawn(answered), Instant::now());
            while began.elapsed() < whole * moment / MOMENTS {
                std::hint::spin_loop();
            }
            arena(read);
            answer.join().unwrap()
        });
        whole = took;
        let numbers = !said["models"][0]["values"]["arena_elo"].is_null();
        assert!(numbers || said["sources"]["lmarena"]["state"] == json!("loading"), "read to its end at moment {moment}");
    }
}

/// A site that takes a question and gives no answer until the test says so. The page is asked for as soon as the question came.
fn page_beside_a_silent(site: &str, stand: impl FnOnce(StandIn) -> Stand, asked: impl Fn(&Stand) -> Vec<String>) {
    let speaks = Arc::new(AtomicBool::new(false));
    let stand = stand(Stand::silent(site, &speaks, Stand::nothing));
    BenchPage::of(&stand.app).refresh();
    Stand::until("the silent site was asked", || asked(&stand).iter().any(|target| target.contains(site)));
    let began = Instant::now();
    let page = BenchPage::of(&stand.app).answer();
    let waited = began.elapsed();
    speaks.store(true, Ordering::SeqCst);
    assert_eq!(page["models"][0]["name"], json!("Otter-7B-GGUF"));
    assert!(waited < Duration::from_secs(3), "the answer waited {waited:?} for {site}");
}

#[test]
fn the_page_answers_at_once_while_a_page_of_the_index_is_silent() {
    let no_hub = || StandIn::table(Vec::new());
    let stand = |outside| Stand::of("silent-index", &["Otter-7B-GGUF/acme"], no_hub(), outside);
    page_beside_a_silent("artificialanalysis.ai/leaderboards/", stand, |stand| stand.outside.targets());
}

#[test]
fn the_page_answers_at_once_while_the_hub_is_silent() {
    let stand = |hub| Stand::of("silent-hub", &["Otter-7B-GGUF/acme"], hub, otter());
    page_beside_a_silent("/api/models/acme/", stand, |stand| stand.hub.targets());
}
