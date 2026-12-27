//! The benchmarks page's readers, pinned against saved samples of what the sources published on
//! 2026-11-12 (fixtures/). Every parser is also pinned on what it must NOT do: a malformed or
//! empty document is an error or an absence, never a zero; a rating is never scaled as a percent;
//! two versions of one benchmark never become one number.

use super::arena::Arena;
use super::livebench::LiveBench;
use super::quality::BenchMemory;
use super::sources::{Csv, Values};
use serde_json::{Value, json};

fn memory() -> BenchMemory {
    BenchMemory::new().unwrap()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/src/benchmarks/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn value(row: &super::sources::SourceRow, key: &str) -> Value {
    row.values.get(key).cloned().unwrap_or(Value::Null)
}

// ---- LiveBench ---------------------------------------------------------------------------

#[test]
fn livebench_scores_and_the_weighted_overall() {
    let categories: Value = serde_json::from_str(&fixture("livebench-categories.json")).unwrap();
    let reading = LiveBench::parse(
        &fixture("livebench-table.csv"),
        &categories,
        Some(&fixture("livebench-cost.csv")),
        "20261106",
        &memory(),
    )
    .unwrap();
    assert_eq!(reading.rows.len(), 2);
    assert_eq!(reading.snapshot, "2026-11-06");
    let fable = reading.rows.iter().find(|row| row.slug == "claude-fable-5-1").unwrap();
    assert_eq!(value(fable, "livebench_agentic")["value"], json!(74.2));
    assert_eq!(value(fable, "livebench_coding")["value"], json!(89.7));
    assert_eq!(value(fable, "livebench_browser")["value"], json!(89.8));
    assert_eq!(value(fable, "livebench_reasoning")["value"], json!(91.7));
    assert_eq!(value(fable, "livebench_research")["value"], json!(88.5));
    // The overall is the categories file's weighted mean: (74.2*2 + 89.7*1.5 + 81.6*1.5 + 91.7 + 89.8 + 80.3 + 88.5) / 9.
    assert_eq!(value(fable, "livebench_overall")["value"], json!(83.96));
    assert_eq!(value(fable, "livebench_overall")["cost"], json!(7.0221));
    assert_eq!(value(fable, "livebench_overall")["version"], json!("2.0"));
    assert_eq!(value(fable, "livebench_overall")["snapshot"], json!("20261106"));
    let haiku = reading.rows.iter().find(|row| row.slug == "claude-haiku-5-5").unwrap();
    assert_eq!(value(haiku, "livebench_overall")["value"], json!(68.94));
    assert_eq!(value(haiku, "livebench_overall")["cost"], json!(0.8716));
}

#[test]
fn livebench_without_weights_counts_each_category_once() {
    let reading = LiveBench::parse(&fixture("livebench-table.csv"), &Value::Null, None, "20261106", &memory()).unwrap();
    let fable = reading.rows.iter().find(|row| row.slug == "claude-fable-5-1").unwrap();
    // (74.2 + 91.7 + 89.7 + 89.8 + 80.3 + 88.5 + 81.6) / 7 = 85.11
    assert_eq!(value(fable, "livebench_overall")["value"], json!(85.11));
    // No cost file: the value carries no cost — an absence, not a zero.
    assert!(value(fable, "livebench_overall").get("cost").is_none());
}

#[test]
fn livebench_refuses_what_is_no_table() {
    let memory = memory();
    assert!(LiveBench::parse("", &Value::Null, None, "20261106", &memory).is_err());
    assert!(LiveBench::parse("a,b\n1,2\n", &Value::Null, None, "20261106", &memory).is_err());
    assert!(LiveBench::parse("model,coding\n", &Value::Null, None, "20261106", &memory).is_err());
    assert!(LiveBench::parse(&fixture("livebench-table.csv"), &Value::Null, None, "not-a-date", &memory).is_err());
}

// ---- LMArena -----------------------------------------------------------------------------

fn arena_rows(name: &str) -> Vec<Value> {
    serde_json::from_str(&fixture(name)).unwrap()
}

#[test]
fn webdev_preserves_the_rating_and_snapshot() {
    let reading = Arena::parse(&arena_rows("lmarena-webdev-rows.json"), &memory()).unwrap();
    assert_eq!(reading.snapshot, "2026-11-23");
    let row = |slug: &str| reading.rows.iter().find(|row| row.slug == slug).unwrap();
    let opus = row("claude-opus-5-5");
    assert_eq!(value(opus, "arena_webdev")["value"], json!(1820.35));
    assert_eq!(value(opus, "arena_webdev")["version"], json!("webdev"));
    assert_eq!(value(opus, "arena_webdev")["snapshot"], json!("2026-11-23"));
}

#[test]
fn arena_keeps_a_models_best_variant_on_a_board() {
    // The page's slug drops the effort tail: two variants are one model, and the board's better one speaks for it,
    // whichever the dataset lists first.
    let rows = |first: f64, second: f64| {
        vec![
            json!({"model_name": "Model X (High)", "rating": first, "leaderboard_publish_date": "2026-11-23"}),
            json!({"model_name": "Model X (Low)", "rating": second, "leaderboard_publish_date": "2026-11-23"}),
        ]
    };
    for (first, second) in [(1500.0, 1400.0), (1400.0, 1500.0)] {
        let reading = Arena::parse(&rows(first, second), &memory()).unwrap();
        assert_eq!(reading.rows.len(), 1);
        assert_eq!(value(&reading.rows[0], "arena_webdev")["value"], json!(1500.0));
    }
}

#[test]
fn arena_refuses_what_is_no_leaderboard() {
    for rows in [vec![], vec![json!({"model_name":"Empty"})]] {
        assert!(Arena::parse(&rows, &memory()).is_err());
    }
}

// ---- the shared rules -------------------------------------------------------------------------

#[test]
fn csv_quotes_keep_a_comma_whole() {
    let rows = Csv::rows("model,note\n\"x,y\",\"say \"\"hi\"\"\"\nplain,ok\n");
    assert_eq!(rows[1], vec!["x,y", "say \"hi\""]);
    assert_eq!(Csv::field(&rows[0], &rows[1], "note"), Some("say \"hi\""));
    assert_eq!(Csv::field(&rows[0], &rows[1], "nope"), None);
}

#[test]
fn a_value_names_its_absences_by_leaving_them_out() {
    let bare = Values::of(50.0, "", "", None, "");
    assert_eq!(bare, json!({"value": 50.0}));
    let full = Values::of(50.0, "4.1", "2026-11-06", Some(1.25), "agent");
    assert_eq!(full["version"], json!("4.1"));
    assert_eq!(full["cost"], json!(1.25));
    assert_eq!(Values::number(None), None);
    assert_eq!(Values::number(Some(&json!("no"))), None);
    assert_eq!(Values::number(Some(&json!("72.5"))), Some(72.5));
}

#[test]
fn page_slug_drops_the_variant_not_the_model() {
    let memory = memory();
    assert_eq!(memory.page_slug("Claude Opus 5.5 (High)"), "claude-opus-5-5");
    assert_eq!(memory.page_slug("claude-fable-5[1m]"), "claude-fable-5");
    assert_eq!(memory.page_slug("Qwen3-Coder-30B-A3B-Instruct-GGUF"), "qwen3-coder-30b-a3b");
    assert_eq!(memory.page_slug("GPT-6.1 Terra (Xhigh)"), "gpt-6-1-terra");
}

// ---- The cached readings, looked up by a model's name (issue #94) ------------------------------------------------------

/// A controller over a folder of a test's own, with `readings` cached as the benchmarks lookup writes them: `(file stem, data)`.
fn shelf_app(name: &str, readings: &[(&str, Value)]) -> (crate::tests::TestFolder, std::sync::Arc<crate::app::App>) {
    let folder = crate::tests::TestFolder::new(name);
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let dir = app.paths.bench_cache_dir.clone();
    drop(std::fs::remove_dir_all(&dir));
    if !readings.is_empty() {
        std::fs::create_dir_all(&dir).unwrap();
    }
    for (stem, data) in readings {
        std::fs::write(dir.join(format!("{stem}.json")), json!({"cached_at": 1, "data": data}).to_string()).unwrap();
    }
    (folder, app)
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn many_names_over_one_listing_each_found_as_the_single_search_finds_it() {
    let (_folder, app) = shelf_app(
        "bench-shelf-many",
        &[
            ("Qwen_Qwen3-8B", json!({"scores": {"aa_intelligence": 41}, "repo": "Qwen/Qwen3-8B"})),
            // A reading with no scores is not a hit: the model has no cached scores, not a score of nothing.
            ("meta-llama_Llama-3.1-8B", json!({"scores": {}, "repo": "meta-llama/Llama-3.1-8B"})),
        ],
    );
    let bench = super::Benchmarks::of(&app);
    let many = bench.search_many(&names(&["qwen3-8b", "llama-3.1-8b", "qw", "qwen3-8b", " qwen3_8b ", "gemma-3-4b"]));
    assert_eq!(many["ok"], json!(true));
    let found = many["found"].as_object().unwrap();
    // A name asked twice is one key, and the spaces round a name are not part of it.
    assert_eq!(found.keys().cloned().collect::<Vec<_>>(), names(&["qwen3-8b", "llama-3.1-8b", "qw", "qwen3_8b", "gemma-3-4b"]));
    // Found: what the single door answers for the same name, word for word; dashes and underscores match either way.
    assert_eq!(found["qwen3-8b"], bench.search("qwen3-8b"));
    assert_eq!(found["qwen3-8b"], json!({"ok": true, "scores": {"aa_intelligence": 41}, "repo": "Qwen/Qwen3-8B"}));
    assert_eq!(found["qwen3_8b"], found["qwen3-8b"]);
    // Not found, no scores and too short are each null: none of them is a score.
    assert_eq!(found["llama-3.1-8b"], Value::Null);
    assert_eq!(found["gemma-3-4b"], Value::Null);
    assert_eq!(found["qw"], Value::Null);
    assert_eq!(bench.search("llama-3.1-8b"), json!({"ok": false}));
    assert_eq!(bench.search("qw"), json!({"ok": false, "error": "query too short"}));
}

#[test]
fn past_the_most_names_none_is_looked_up_and_none_is_said_to_have_no_scores() {
    let (_folder, app) = shelf_app("bench-shelf-most", &[("model-150", json!({"scores": {"aa_intelligence": 7}}))]);
    let asked: Vec<String> = (0..150).map(|n| format!("model-{n:03}")).collect();
    let many = super::Benchmarks::of(&app).search_many(&asked);
    let found = many["found"].as_object().unwrap();
    assert_eq!(found.len(), super::shelf::BenchShelf::MOST);
    assert!(found.contains_key("model-099"));
    // A name past the most is left out, so the page asks for it again: it is not drawn as a model with no scores.
    assert!(!found.contains_key("model-100"));
    assert!(!found.contains_key("model-149"));
    // The same name within the most is found.
    let first = super::Benchmarks::of(&app).search_many(&names(&["model-150"]));
    assert_eq!(first["found"]["model-150"]["scores"]["aa_intelligence"], json!(7));
}

#[test]
fn with_no_folder_every_name_is_null_and_nothing_is_made_up() {
    let (_folder, app) = shelf_app("bench-shelf-none", &[]);
    let bench = super::Benchmarks::of(&app);
    assert_eq!(bench.search_many(&names(&["qwen3-8b", "ab"])), json!({"ok": true, "found": {"qwen3-8b": null, "ab": null}}));
    assert_eq!(bench.search_many(&[]), json!({"ok": true, "found": {}}));
    assert_eq!(bench.search("qwen3-8b"), json!({"ok": false}));
}

#[test]
fn nominations_review_reads_recall_only() {
    let names = memory();
    let board = r#"<table><thead><tr><th>#</th><th>Model</th><th>F2</th><th>F1</th><th>Precision</th><th>Recall</th></tr></thead>
    <tbody><tr><td>1</td><td><a href="/model/blue"><span>Blue</span><span>Ignore this</span></a></td>
    <td>11</td><td>21</td><td>31%</td><td><span>51.2%</span></td></tr></tbody></table>"#;
    let rows = super::kodus::Kodus::parse(board, &names).unwrap().rows;
    assert_eq!(rows[0].name, "Blue");
    assert_eq!(rows[0].values["kodus"]["value"], 51.2);
    assert!(super::kodus::Kodus::parse(&board.replace("Recall", "Extra"), &names).is_err());
}

#[test]
fn nominations_livebench_requires_at_least_one_known_column() {
    let incomplete = "model,coding,reasoning,browser,long_agentic\nblue,1,2,3,4\n";
    let rows = LiveBench::parse(incomplete, &Value::Null, None, "20260101", &memory()).unwrap().rows;
    assert_eq!(rows[0].values["livebench_coding"]["value"], 1.0);
    assert!(LiveBench::parse("model,other\nblue,1\n", &Value::Null, None, "20260101", &memory()).is_err());
}

// Shared fixtures for source and model card tests.
use crate::app::App;
use crate::models::hub::tests::{Row, TestHub};
use crate::tests::{StandIn, TestApp, TestFolder};
use os::clock::{Clock, SystemClock};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// A controller whose library holds a file for each `folder/author`, the hub it asks and the sites it reads.
pub(in crate::benchmarks) struct Stand {
    pub app: Arc<App>,
    pub files: Vec<String>,
    pub hub: StandIn,
    pub outside: StandIn,
    folder: TestFolder,
}

impl Stand {
    /// With the machine's clock.
    pub fn of(name: &str, library: &[&str], hub: StandIn, outside: StandIn) -> Self {
        Self::with_clock(name, library, hub, outside, Arc::new(SystemClock::new()))
    }

    /// With a clock of the test's.
    pub fn with_clock(name: &str, library: &[&str], hub: StandIn, outside: StandIn, clock: Arc<dyn Clock>) -> Self {
        let folder = TestFolder::new(&format!("bench-page-{name}"));
        let app = Self::started(&folder, &hub, &outside, clock);
        for place in library {
            let file = app.models_dir().join(place).join("model-q4.gguf");
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"x").unwrap();
        }
        let files = library.iter().map(|place| format!("{place}/model-q4.gguf")).collect();
        Self { app, files, hub, outside, folder }
    }

    fn started(folder: &TestFolder, hub: &StandIn, outside: &StandIn, clock: Arc<dyn Clock>) -> Arc<App> {
        let vars = [("CARAVAN_HUB_URL", hub.address()), ("CARAVAN_OUTSIDE_URL", outside.address())];
        TestApp::with_clock(&folder.path, &vars, clock)
    }

    /// The controller stopped and started over the same files, the sites as they are now: of what it read it knows what its files say.
    pub fn restart(&mut self, hub: StandIn, outside: StandIn, clock: Arc<dyn Clock>) {
        self.quiet();
        self.app = Self::started(&self.folder, &hub, &outside, clock);
        (self.hub, self.outside) = (hub, outside);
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

    /// The answer of a site that is out of order.
    pub fn broken(_: &str) -> Vec<u8> {
        StandIn::answer("503 Service Unavailable", "", b"come back later")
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
