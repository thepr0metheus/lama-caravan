//! The counters over a folder of the test's own, with a clock in its hand: what a sample of the proxy leaves behind, what a chat with a
//! cell leaves behind, and what a period answers with.

use super::TokenCounters;
use crate::app::App;
use crate::tests::{HandClock, TestApp, TestFolder};
use os::LocalTime;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A moment in the test's hand, and a day to step back by.
const NOW: i64 = 1_795_060_800;
const DAY: i64 = 86_400;

/// A folder with a controller over it, restarted as often as a test asks — the counters live in a file, not in the controller.
struct Fleet {
    folder: TestFolder,
    clock: Arc<HandClock>,
}

impl Fleet {
    fn new(name: &str) -> Self {
        Self { folder: TestFolder::new(name), clock: HandClock::at(NOW as u64) }
    }

    /// A controller over this folder: two of these is one controller started again over the state the first left.
    fn app(&self) -> Arc<App> {
        TestApp::with_clock(&self.folder.path, &[], self.clock.clone())
    }
}

/// No machine on the board is known by a word of its own.
fn no_names() -> BTreeMap<String, String> {
    BTreeMap::new()
}

/// A board's sample of the proxies, holding these finished requests.
fn proxy_sample(items: Value) -> Value {
    json!({"agentProxies": {"agents": {"client-ow": {"recent": items}}}})
}

/// A finished request that went to a machine's cell, with the token words the proxy writes for an answer that stated them.
fn machine_row(id: &str, model: &str, host: &str, at: i64, prompt: i64, written: i64) -> Value {
    json!({"id": id, "model": model, "upstreamType": "machine", "upstream": "grp", "upstreamHost": host, "upstreamPort": 8080,
           "finishedAt": at, "usage": {"prompt": prompt, "completion": written},
           "timings": {"prompt_n": prompt, "predicted_n": written}})
}

/// A finished request that went to a cloud provider.
fn cloud_row(id: &str, provider: &str, model: &str, at: i64, written: i64) -> Value {
    json!({"id": id, "cloudModel": model, "providerId": provider, "cloudPoolId": provider, "upstreamType": "cloud",
           "upstreamHost": Value::Null, "finishedAt": at, "usage": {"prompt": 30, "completion": written}})
}

/// A figure of a sum: `None` is the counters saying they were never given one, which is not the same as a nought.
fn figure(sum: &Value, word: &str) -> Option<i64> {
    sum.get(word).and_then(Value::as_i64)
}

#[test]
fn one_finished_request_is_counted_once_however_many_samples_carry_it() {
    let fleet = Fleet::new("once");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    let sample = proxy_sample(json!([machine_row("r1", "M-GGUF/mrfakename/Q8_0/m.gguf", "10.0.0.20", NOW, 12, 40)]));
    counters.record_proxy(&sample);
    counters.record_proxy(&sample);
    let first = counters.report("all", &no_names());
    assert_eq!(first["totals"]["requests"], json!(1), "the proxy holds a finished request across its samples");
    assert_eq!(first["totals"]["generated"], json!(40), "and its tokens are added once");

    let started_again = fleet.app();
    let again = TokenCounters::of(&started_again);
    again.record_proxy(&sample);
    let second = again.report("all", &no_names());
    assert_eq!(second["totals"]["requests"], json!(1), "a controller started again re-reads them and counts none again");
    assert_eq!(second["totals"]["generated"], json!(40), "the file, not the memory, is what remembers what was counted");
}

#[test]
fn every_quant_of_one_model_adds_into_one_row() {
    let fleet = Fleet::new("quants");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    counters.record_proxy(&proxy_sample(json!([
        machine_row("r1", "DeepSeek-GGUF/mrfakename/Q8_0/m-00001-of-00002.gguf", "10.0.0.20", NOW, 12, 40),
        machine_row("r2", "DeepSeek-GGUF/mrfakename/Q4_K_M/m.gguf", "10.0.0.20", NOW, 8, 30),
    ])));
    let models = counters.report("all", &no_names())["providers"][0]["models"].as_array().unwrap().clone();
    assert_eq!(models.len(), 1, "the same model in two quant folders is one row");
    assert_eq!(models[0]["repository"], json!("mrfakename/DeepSeek-GGUF"), "named as the hub names it");
    assert_eq!(models[0]["lifetime"]["requests"], json!(2));
    assert_eq!(models[0]["lifetime"]["generated"], json!(70), "and the two quants' tokens are one sum");
}

#[test]
fn a_machine_is_named_by_where_it_answered_and_the_board_gives_it_a_word() {
    let fleet = Fleet::new("owners");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    counters.record_proxy(&proxy_sample(json!([
        machine_row("r1", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW, 12, 40),
        cloud_row("r2", "openai", "gpt-4o-mini", NOW, 7),
    ])));
    let names = BTreeMap::from([("10.0.0.20".to_string(), "gpu-box".to_string())]);
    let providers = counters.report("all", &names)["providers"].as_array().unwrap().clone();
    assert_eq!(providers.len(), 2, "whose machines and whose providers answered are named apart");
    assert_eq!(
        (&providers[0]["kind"], &providers[0]["id"], &providers[0]["name"]),
        (&json!("machine"), &json!("10.0.0.20"), &json!("gpu-box"))
    );
    assert_eq!(
        (&providers[1]["kind"], &providers[1]["id"], &providers[1]["name"]),
        (&json!("cloud"), &json!("openai"), &json!("openai"))
    );

    let nameless = counters.report("all", &no_names())["providers"].as_array().unwrap().clone();
    assert_eq!(
        nameless[0]["name"],
        json!("10.0.0.20"),
        "the board has no word for that address: the page shows the address itself"
    );
}

#[test]
fn a_day_ten_days_back_is_out_of_the_week_in_the_month_and_always_in_all() {
    let fleet = Fleet::new("periods");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    counters.record_proxy(&proxy_sample(json!([
        machine_row("r-now", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW, 5, 8),
        machine_row("r-then", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW - 10 * DAY, 3, 30),
    ])));
    for period in ["day", "week"] {
        let totals = counters.report(period, &no_names())["totals"].clone();
        assert_eq!((&totals["requests"], figure(&totals, "generated")), (&json!(1), Some(8)), "{period} counts today only");
    }
    for period in ["month", "all"] {
        let totals = counters.report(period, &no_names())["totals"].clone();
        assert_eq!(
            (&totals["requests"], figure(&totals, "generated")),
            (&json!(2), Some(38)),
            "{period} reaches the day ten days back"
        );
    }

    // A quiet period does not hide a model that has generated: the totals and the model's own row both say what the period saw and what
    // all the file holds.
    let week = counters.report("week", &no_names());
    assert_eq!(week["totals"]["generated"], json!(8), "this week");
    assert_eq!(week["lifetime"]["generated"], json!(38), "and за всё время, in the same answer");
    let week = week["providers"][0]["models"].as_array().unwrap().clone();
    assert_eq!(week[0]["period"]["requests"], json!(1), "this week saw one request");
    assert_eq!(week[0]["lifetime"]["generated"], json!(38), "за всё время this model wrote 38 tokens");
}

#[test]
fn the_answer_says_the_days_of_the_window_and_the_same_window_one_period_back() {
    // Issue #273: «Суммы по дням видны на странице» and «Видно, как окно изменилось относительно такого же прошлого окна». The
    // counters keep each day's own sums; the answer hands them over in day order, and adds the same span ending the day before
    // the window began. `all` spans no window, so it has no window before it either — the key is then not there at all.
    let fleet = Fleet::new("days-and-previous");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    counters.record_proxy(&proxy_sample(json!([
        machine_row("d-now", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW, 5, 8),
        machine_row("d-2", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW - 2 * DAY, 3, 20),
        machine_row("d-8", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW - 8 * DAY, 1, 10),
    ])));

    let week = counters.report("week", &no_names());
    let days: Vec<&Value> = week["days"].as_array().unwrap().iter().collect();
    assert_eq!(days.len(), 2, "the week holds the days that have rows: today and two days back");
    assert!(days[0]["day"].as_str().unwrap() < days[1]["day"].as_str().unwrap(), "days are said in day order");
    assert_eq!((&days[0]["generated"], &days[0]["requests"]), (&json!(20), &json!(1)), "the older kept day comes first");
    assert_eq!((&days[1]["generated"], &days[1]["requests"]), (&json!(8), &json!(1)), "and today is the last day of the line");
    assert_eq!(week["previous"]["generated"], json!(10), "the seven days before the week hold the day eight days back");
    assert_ne!(
        week["previous"]["generated"], week["totals"]["generated"],
        "negative: the previous window is the window back, not this one's sums"
    );

    let month = counters.report("month", &no_names());
    assert_eq!(month["days"].as_array().unwrap().len(), 3, "the month reaches all three days");
    assert_eq!(
        month["previous"],
        json!({"requests": 0}),
        "the month before holds nothing the counters were asked about — a true nought"
    );

    let all = counters.report("all", &no_names());
    assert_eq!(all["days"].as_array().unwrap().len(), 3, "за всё время the line is every day the file holds");
    assert!(all.get("previous").is_none(), "negative: all time has no window before it; the answer says so by not answering");
}

#[test]
fn an_answer_that_said_nothing_of_tokens_counts_a_request_and_no_figures() {
    let fleet = Fleet::new("unmeasured");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    // The proxy writes `usage` always, and noughts when the answer said nothing: a whisper or a TTS request is a request with no tokens measured.
    let quiet = json!({"id": "v1", "model": "whisper", "upstreamType": "machine", "upstreamHost": "10.0.0.20",
                       "finishedAt": NOW, "usage": {"prompt": 0, "completion": 0}});
    counters.record_proxy(&proxy_sample(json!([quiet])));
    let totals = counters.report("all", &no_names())["totals"].clone();
    assert_eq!(totals["requests"], json!(1), "the request is counted");
    assert_eq!(
        figure(&totals, "generated"),
        None,
        "and no figure is said of it, which the page turns into words, not into a nought"
    );
    let rows = counters.report("all", &no_names())["providers"][0]["models"].as_array().unwrap().clone();
    assert_eq!(rows[0]["repository"], json!("whisper"), "a model no library path describes is named by its own word");

    counters.record_proxy(&proxy_sample(json!([machine_row("r2", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW, 12, 40)])));
    let totals = counters.report("all", &no_names())["totals"].clone();
    assert_eq!(
        (&totals["requests"], figure(&totals, "generated")),
        (&json!(2), Some(40)),
        "the measured answer brings the figures"
    );
}

#[test]
fn a_chat_with_a_cell_is_counted_though_it_passes_no_proxy() {
    let fleet = Fleet::new("chat");
    let app = fleet.app();
    let counters = TokenCounters::of(&app);
    // The board's own window says its numbers and passes no proxy, so nothing else would count them. The controller says each answer
    // once, so these are not deduped — two answers of the same figures are two answers.
    counters.record_chat("10.0.0.20", "M-GGUF/unsloth/Q8_0/m.gguf", Some(&json!({"read": 20, "written": 5})));
    counters.record_chat("10.0.0.20", "M-GGUF/unsloth/Q8_0/m.gguf", Some(&json!({"read": 20, "written": 5})));
    counters.record_chat("10.0.0.20", "whisper", None);
    let report = counters.report("all", &no_names());
    let providers = report["providers"].as_array().unwrap().clone();
    assert_eq!((&providers[0]["kind"], &providers[0]["id"]), (&json!("machine"), &json!("10.0.0.20")));
    assert_eq!(report["totals"]["requests"], json!(3));
    assert_eq!(figure(&report["totals"], "generated"), Some(10), "both of the window's answers");
    assert_eq!(figure(&report["totals"], "prompt"), Some(40));
    let models = providers[0]["models"].as_array().unwrap().clone();
    assert_eq!(models.len(), 2, "the drafted model and the cell that said no figures stand apart");
    assert_eq!((&models[0]["repository"], &models[0]["lifetime"]["requests"]), (&json!("unsloth/M-GGUF"), &json!(2)));
    assert_eq!(figure(&models[1]["lifetime"], "generated"), None, "and the one that said nothing has no figure");
}

#[test]
fn a_file_that_is_no_document_reads_as_no_counters_yet() {
    let fleet = Fleet::new("foreign");
    let app = fleet.app();
    std::fs::create_dir_all(app.paths.token_counters_file.parent().unwrap()).unwrap();
    std::fs::write(&app.paths.token_counters_file, b"a person wrote words here").unwrap();
    let counters = TokenCounters::of(&app);
    let empty = counters.report("all", &no_names());
    assert_eq!(empty["totals"]["requests"], json!(0), "what cannot be read is no sums, and is not read as noughts");
    assert!(empty["providers"].as_array().unwrap().is_empty());

    counters.record_proxy(&proxy_sample(json!([machine_row("r1", "M-GGUF/unsloth/Q8_0/m.gguf", "10.0.0.20", NOW, 12, 40)])));
    let file: Value = serde_json::from_slice(&std::fs::read(&app.paths.token_counters_file).unwrap()).unwrap();
    let day = LocalTime::of(NOW).map_or_else(String::new, |moment| moment.date());
    assert_eq!(
        file["days"][&day]["machine"]["10.0.0.20"]["unsloth/M-GGUF"]["generated"],
        json!(40),
        "and the first sum makes the file a document again"
    );
}
