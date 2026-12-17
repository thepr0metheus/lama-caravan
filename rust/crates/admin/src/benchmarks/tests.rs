//! The benchmarks page's readers, pinned against saved samples of what the sources published on
//! 2026-11-12 (fixtures/). Every parser is also pinned on what it must NOT do: a malformed or
//! empty document is an error or an absence, never a zero; a rating is never scaled as a percent;
//! two versions of one benchmark never become one number.

use super::arena::Arena;
use super::benches::BENCHES;
use super::catalog::BenchCatalog;
use super::coding::CodingAgents;
use super::livebench::LiveBench;
use super::osworld::{OsWorld, Xlsx};
use super::quality::BenchMemory;
use super::sources::{Csv, Values};
use super::swebench::SweBench;
use super::tau::TauBench;
use super::terminal::TerminalBench;
use serde_json::{Value, json};

fn memory() -> BenchMemory {
    BenchMemory::new().unwrap()
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/src/benchmarks/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn fixture_bytes(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/src/benchmarks/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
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
fn arena_elo_is_not_a_percent() {
    let reading = Arena::parse(&[(&Arena::BOARDS[0], arena_rows("lmarena-rows.json"))], &memory()).unwrap();
    assert_eq!(reading.rows.len(), 3);
    assert_eq!(reading.snapshot, "2026-11-09");
    // Best first, and the rating stands as the Elo it is — 1538, never scaled to 100.
    assert_eq!(reading.rows[0].slug, "gemini-4-carbon");
    assert_eq!(value(&reading.rows[0], "arena_elo")["value"], json!(1538.28));
    assert_eq!(reading.rows[2].slug, "claude-opus-5-5");
    assert_eq!(value(&reading.rows[2], "arena_elo")["value"], json!(1513.0));
}

#[test]
fn arena_carries_each_board_under_its_own_key() {
    // Issue #336: the webdev board is a benchmark of its own (the page's one measure of the front end). A model on both
    // boards carries both values, each with its own version and snapshot — never one merged number.
    let boards =
        [(&Arena::BOARDS[0], arena_rows("lmarena-rows.json")), (&Arena::BOARDS[1], arena_rows("lmarena-webdev-rows.json"))];
    let reading = Arena::parse(&boards, &memory()).unwrap();
    assert_eq!(reading.rows.len(), 4);
    assert_eq!(reading.snapshot, "2026-11-23");
    let row = |slug: &str| reading.rows.iter().find(|row| row.slug == slug).unwrap();
    let opus = row("claude-opus-5-5");
    assert_eq!(value(opus, "arena_elo")["value"], json!(1513.0));
    assert_eq!(value(opus, "arena_elo")["version"], json!("text"));
    assert_eq!(value(opus, "arena_webdev")["value"], json!(1820.35));
    assert_eq!(value(opus, "arena_webdev")["version"], json!("webdev"));
    assert_eq!(value(opus, "arena_webdev")["snapshot"], json!("2026-11-23"));
    // A model off a board has no value there — an absence, not a zero.
    assert!(!row("gemini-4-argon").values.contains_key("arena_webdev"));
    // A model only on the webdev board ranks after every model of the text board.
    let last = reading.rows.last().unwrap();
    assert_eq!(last.slug, "qwen3-8-flash-next");
    assert!(!last.values.contains_key("arena_elo"));
    assert_eq!(value(last, "arena_webdev")["value"], json!(1625.84));
    assert_eq!(reading.rows[0].slug, "gemini-4-carbon");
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
        let reading = Arena::parse(&[(&Arena::BOARDS[1], rows(first, second))], &memory()).unwrap();
        assert_eq!(reading.rows.len(), 1);
        assert_eq!(value(&reading.rows[0], "arena_webdev")["value"], json!(1500.0));
    }
}

#[test]
fn arena_refuses_what_is_no_leaderboard() {
    let memory = memory();
    let text = &Arena::BOARDS[0];
    assert!(Arena::parse(&[(text, vec![])], &memory).is_err());
    assert!(Arena::parse(&[(text, vec![json!({"model_name": "x"})])], &memory).is_err());
    assert!(Arena::parse(&[(text, vec![json!({"rating": 1200.0})])], &memory).is_err());
    // One board with no rows fails the whole reading, and names the board: no reading quietly loses a board.
    let said = Arena::parse(&[(text, arena_rows("lmarena-rows.json")), (&Arena::BOARDS[1], vec![])], &memory).err().unwrap();
    assert!(said.contains("webdev"), "{said}");
}

// ---- SWE-bench ---------------------------------------------------------------------------

#[test]
fn swebench_takes_the_best_run_per_model_and_board() {
    let document: Value = serde_json::from_str(&fixture("swebench.json")).unwrap();
    let reading = SweBench::parse(&document, &memory()).unwrap();
    let opus = reading.rows.iter().find(|row| row.slug == "claude-4-5-opus").unwrap();
    assert_eq!(value(opus, "swe_bench_verified")["value"], json!(79.2));
    assert_eq!(value(opus, "swe_bench_verified")["note"], json!("Sonar Foundation Agent"));
    assert_eq!(value(opus, "swe_bench")["value"], json!(52.62));
    // The two 79.2 runs tie: the first keeps its place, the second does not overwrite it.
    assert_eq!(value(opus, "swe_bench_verified")["version"], json!("Verified"));
    // No instance cost stated: no cost key, not a zero.
    assert!(value(opus, "swe_bench_verified").get("cost").is_none());
}

#[test]
fn swebench_document_comes_out_of_the_page() {
    let html =
        format!("<html><script type=\"application/json\" id=\"leaderboard-data\">{}</script></html>", fixture("swebench.json"));
    let document = SweBench::document(&html).unwrap();
    assert!(document.is_array());
    assert!(SweBench::document("<html>nothing</html>").is_err());
    assert!(SweBench::document("<script id=\"leaderboard-data\">{broken</script>").is_err());
}

#[test]
fn swebench_refuses_what_is_no_board() {
    let memory = memory();
    assert!(SweBench::parse(&json!({}), &memory).is_err());
    assert!(SweBench::parse(&json!([{"name": "Verified", "results": []}]), &memory).is_err());
    assert!(SweBench::parse(&json!([{"name": "Lite", "results": [{"resolved": 50.0, "name": "x"}]}]), &memory).is_err());
}

// ---- Terminal-Bench ----------------------------------------------------------------------

#[test]
fn terminal_bench_keeps_the_version_with_the_number() {
    let document: Value = serde_json::from_str(&fixture("tbench.json")).unwrap();
    let reading = TerminalBench::parse(&document, "4.1", &memory()).unwrap();
    assert_eq!(reading.rows.len(), 3);
    let opus = reading.rows.iter().find(|row| row.slug == "opus-5-5").unwrap();
    assert_eq!(value(opus, "terminal_bench")["value"], json!(65.76));
    assert_eq!(value(opus, "terminal_bench")["version"], json!("4.1"));
    assert_eq!(value(opus, "terminal_bench")["note"], json!("Claude Code"));
    // Cost per trial: 4718.65 / 330.
    assert_eq!(value(opus, "terminal_bench")["cost"], json!(14.2989));
    // The same document read as 4.0 carries 4.0 — the number never changes its version silently.
    let as40 = TerminalBench::parse(&document, "4.0", &memory()).unwrap();
    let opus40 = as40.rows.iter().find(|row| row.slug == "opus-5-5").unwrap();
    assert_eq!(value(opus40, "terminal_bench")["version"], json!("4.0"));
}

#[test]
fn terminal_bench_refuses_what_is_no_leaderboard() {
    let memory = memory();
    assert!(TerminalBench::parse(&json!({}), "4.1", &memory).is_err());
    assert!(TerminalBench::parse(&json!({"rows": [{"metrics": {}}]}), "4.1", &memory).is_err());
}

// ---- τ-bench -------------------------------------------------------------------------------

#[test]
fn tau_bench_takes_pass1_of_the_newest_domain() {
    let document: Value = serde_json::from_str(&fixture("tau-submission.json")).unwrap();
    let row = TauBench::parse_submission(&document, &memory()).unwrap();
    assert_eq!(row.slug, "qwen-3-8-max");
    assert_eq!(value(&row, "tau_bench")["value"], json!(55.15));
    assert_eq!(value(&row, "tau_bench")["version"], json!("τ³"));
    assert_eq!(value(&row, "tau_bench")["note"], json!("banking_knowledge"));
    assert_eq!(value(&row, "tau_bench")["snapshot"], json!("2026-08-04"));
}

#[test]
fn tau_bench_newest_per_model_by_the_date() {
    let names = vec![
        "model-a_sierra_2026-01-01".to_string(),
        "model-a_sierra_2026-08-04".to_string(),
        "model-b_other_2026-02-02".to_string(),
        "no-date-here".to_string(),
    ];
    let picked = TauBench::newest_per_model(&names);
    assert_eq!(picked, vec!["model-a_sierra_2026-08-04", "model-b_other_2026-02-02"]);
}

#[test]
fn tau_bench_absent_domains_are_no_number() {
    let memory = memory();
    assert!(TauBench::parse_submission(&json!({"model_name": "x", "results": {"retail": null}}), &memory).is_none());
    assert!(TauBench::parse_submission(&json!({"results": {"retail": {"pass_1": 50.0}}}), &memory).is_none());
    // A domain with no pass_1 is skipped for the next one that has it.
    let row = TauBench::parse_submission(
        &json!({"model_name": "x", "results": {"banking_knowledge": {}, "retail": {"pass_1": 42.0}}}),
        &memory,
    )
    .unwrap();
    assert_eq!(value(&row, "tau_bench")["note"], json!("retail"));
    assert_eq!(value(&row, "tau_bench")["version"], json!("τ"));
}

// ---- AA Coding Agents ----------------------------------------------------------------------

#[test]
fn coding_agents_index_and_components_are_one_runs_numbers() {
    let reading = CodingAgents::parse(&fixture("aa-coding-payload.txt"), &memory()).unwrap();
    assert_eq!(reading.rows.len(), 3);
    let opus = reading.rows.iter().find(|row| row.slug == "claude-opus-5-5").unwrap();
    // The index is a fraction on the page; the catalogue's scale is 0–100.
    assert_eq!(value(opus, "aa_coding_agent")["value"], json!(61.65));
    assert_eq!(value(opus, "aa_coding_agent")["version"], json!("v2.0"));
    assert_eq!(value(opus, "aa_coding_agent")["cost"], json!(11.4227));
    assert_eq!(value(opus, "frontiercode")["value"], json!(55.97));
    assert_eq!(value(opus, "swe_atlas_qna")["value"], json!(65.86));
    assert_eq!(value(opus, "terminal_bench")["value"], json!(63.13));
    assert_eq!(value(opus, "terminal_bench")["version"], json!("4.0 (AA run)"));
    assert!(value(opus, "aa_coding_agent")["note"].as_str().unwrap().contains("Claude Code"));
}

#[test]
fn coding_agents_payload_decodes_out_of_the_html() {
    let payload = fixture("aa-coding-payload.txt");
    // The payload as the page holds it: a JS string literal inside a push, escapes and all.
    let escaped = payload.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    let html = format!("<script>self.__next_f.push([1,\"{escaped}\"])</script>");
    let decoded = CodingAgents::payload(&html).unwrap();
    assert_eq!(decoded, payload);
    assert!(CodingAgents::payload("<html>nothing</html>").is_err());
}

#[test]
fn coding_agents_refuse_what_is_no_row() {
    let memory = memory();
    assert!(CodingAgents::parse("nothing here", &memory).is_err());
    // A row with no model release is a router or a gap: left out, not guessed at.
    assert!(CodingAgents::parse(r#"{"id":"0123456789abcdef0123","isDefault":true,"indexScore":0.5}"#, &memory).is_err());
}

// ---- OSWorld ---------------------------------------------------------------------------------

#[test]
fn osworld_reads_the_xlsx_and_takes_the_best_per_model() {
    let reading = OsWorld::parse(&fixture_bytes("osworld.xlsx"), &memory()).unwrap();
    assert!(reading.rows.len() > 20);
    let cup = reading.rows.iter().find(|row| row.slug == "computer-use-preview").unwrap();
    // Four modalities in the table; the best success rate is the one carried.
    assert_eq!(value(cup, "osworld")["value"], json!(31.4));
    assert_eq!(value(cup, "osworld")["version"], json!("Verified"));
    assert_eq!(value(cup, "osworld")["snapshot"], json!("2025-07-28"));
    // A bracketed context marker is the same model.
    assert!(reading.rows.iter().any(|row| row.slug == "claude-fable-5"));
}

#[test]
fn osworld_excel_dates() {
    assert_eq!(OsWorld::excel_date(45866.0), "2025-07-28");
    assert_eq!(OsWorld::excel_date(46235.0), "2026-08-01");
    assert_eq!(OsWorld::excel_date(1.0), "1900-01-01");
}

#[test]
fn osworld_refuses_what_is_no_xlsx() {
    let memory = memory();
    assert!(OsWorld::parse(b"not a zip", &memory).is_err());
    assert!(OsWorld::parse(&[], &memory).is_err());
    assert!(Xlsx::entry(b"PK\x05\x06broken", "xl/sharedStrings.xml").is_none());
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

// ---- the catalogue ------------------------------------------------------------------------------

#[test]
fn the_catalogue_is_one_table_without_holes() {
    let mut keys: Vec<&str> = Vec::new();
    for bench in BENCHES.iter() {
        assert!(!keys.contains(&bench.key), "{} twice", bench.key);
        keys.push(bench.key);
        assert!(BenchCatalog::GROUPS.iter().any(|group| group.id == bench.group), "{}: no group {}", bench.key, bench.group);
        assert!(
            BenchCatalog::SOURCES.iter().any(|source| source.id == bench.source),
            "{}: no source {}",
            bench.key,
            bench.source
        );
        assert!(!bench.desc_key.is_empty() && !bench.anchors_key.is_empty(), "{}: no words", bench.key);
        assert!(!bench.snapshot.is_empty(), "{}: no snapshot", bench.key);
        assert!(bench.url.starts_with("https://"), "{}: url", bench.key);
        assert!(!bench.unit.is_empty(), "{}: no unit", bench.key);
        // Every benchmark says what work it shows, each kind once, and only kinds the catalogue names.
        assert!(!bench.shows.is_empty(), "{}: shows no kind of work", bench.key);
        for (place, kind) in bench.shows.iter().enumerate() {
            assert!(BenchCatalog::KINDS.iter().any(|known| known.id == *kind), "{}: no kind {kind}", bench.key);
            assert!(!bench.shows[..place].contains(kind), "{}: {kind} twice", bench.key);
        }
    }
    assert_eq!(keys.len(), 30);
    // The kinds are one vocabulary: each key once, and the works the owner asked about all in it.
    let kinds: Vec<&str> = BenchCatalog::KINDS.iter().map(|kind| kind.id).collect();
    for (place, kind) in kinds.iter().enumerate() {
        assert!(!kinds[..place].contains(kind), "kind {kind} twice");
    }
    // And each is shown by a benchmark of the page: the front end by WebDev Arena since issue #336.
    for asked in ["front", "back", "planning", "reasoning", "reliability"] {
        assert!(kinds.contains(&asked), "kind {asked} missing");
        assert!(BENCHES.iter().any(|bench| bench.shows.contains(&asked)), "no benchmark shows {asked}");
    }
    // The issue's keys are all here.
    for key in [
        "aa_coding_agent",
        "frontiercode",
        "terminal_bench",
        "swe_atlas_qna",
        "swe_bench_verified",
        "osworld",
        "tau_bench",
        "arena_elo",
        "livebench_overall",
        "aa_intelligence",
        "open_llm_avg",
    ] {
        assert!(BenchCatalog::of(key).is_some(), "{key} missing");
    }
    assert!(BenchCatalog::of("no_such_bench").is_none());
    // Every group has at least one benchmark; every resource is an https address.
    for group in BenchCatalog::GROUPS {
        assert!(BENCHES.iter().any(|bench| bench.group == group.id), "{} empty", group.id);
    }
    for (_, url) in BenchCatalog::RESOURCES {
        assert!(url.starts_with("https://"));
    }
}

#[test]
fn the_catalogue_json_carries_every_row() {
    let said = BenchCatalog::json();
    assert_eq!(said["benches"].as_array().unwrap().len(), 30);
    assert_eq!(said["groups"].as_array().unwrap().len(), 5);
    assert_eq!(said["kinds"].as_array().unwrap().len(), 10);
    assert_eq!(said["kinds"][0], json!({"id": "front", "labelKey": "benchKindFront", "descKey": "benchKindFrontDesc"}));
    assert_eq!(said["benches"][0]["shows"], json!(["back"]));
    assert_eq!(said["benches"][2]["shows"], json!(["back", "planning"]));
    assert_eq!(said["sources"].as_array().unwrap().len(), 10);
    assert_eq!(said["resources"].as_array().unwrap().len(), 7);
    assert_eq!(said["checked"], json!("2026-11-12"));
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
