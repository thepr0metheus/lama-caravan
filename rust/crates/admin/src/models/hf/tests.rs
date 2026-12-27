//! What /hf reads of the hub and of the disk, over a hub that stands in and a folder of the test's own, by the values each rule was once caught on.

use super::super::hub::tests::{RouteCall, Row, TestHub};
use super::*;
use crate::routes::hf::HfRoutes;
use crate::tests::{StandIn, TestApp, TestFolder};
use rules::WeightFormats;
use std::sync::Arc;
use std::time::SystemTime;

const TOKEN: &str = "hf_test_not_a_real_token";

fn sha(number: u32) -> String {
    format!("{number:x}").repeat(64)
}

fn git(number: u32) -> String {
    format!("{number:x}").repeat(40)
}

/// A controller over its own folder whose hub is a table.
fn stand(name: &str, rows: Vec<Row>) -> (TestFolder, StandIn, Arc<App>) {
    let folder = TestFolder::new(&format!("hf-{name}"));
    let hub = StandIn::table(rows);
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    (folder, hub, app)
}

fn save_token(app: &App) {
    app.admin.saving(|doc| doc.insert("hfToken".to_string(), json!(TOKEN)));
}

/// A listing's rows by their path.
fn by_path(rows: Option<&Value>) -> BTreeMap<String, Value> {
    rows.and_then(Value::as_array).into_iter().flatten().map(|row| (Coerce::text(row.get("path")), row.clone())).collect()
}

fn names(rows: &BTreeMap<String, Value>) -> Vec<&str> {
    rows.keys().map(String::as_str).collect()
}

/// The one row of the table that lists the repository, under the answer's `table` (#437).
fn table_row(got: &Value) -> &Value {
    let rows = got["table"].as_array().unwrap_or_else(|| panic!("no table lists it: {got}"));
    assert_eq!(rows.len(), 1, "one table lists it once: {got}");
    &rows[0]
}

/// What the hub says of a file's bytes, as a listing's row carries it.
fn digest(row: &Value) -> (String, String, bool) {
    (Coerce::text(row.get("oid")), Coerce::text(row.get("gitOid")), row.get("hashHidden") == Some(&json!(true)))
}

fn robot_tree() -> Vec<Value> {
    vec![
        TestHub::folder("experiment_cfg"),
        TestHub::plain(".gitattributes", 1578, &git(1)),
        TestHub::plain("README.md", 13111, &git(2)),
        TestHub::plain("LICENSE", 4063, &git(3)),
        TestHub::lfs("model-architecture.png", 3_184_280, &sha(1)),
        TestHub::plain("config.json", 2071, &git(4)),
        TestHub::plain("SUCCESS", 0, &git(5)),
        TestHub::plain("experiment_cfg/conf.yaml", 31159, &git(6)),
        TestHub::lfs("experiment_cfg/initial_actions.npz", 1_564_431, &sha(2)),
        TestHub::lfs("model-00001-of-00002.safetensors", 4_990_519_232, &sha(3)),
        TestHub::plain("model.safetensors.index.json", 104_985, &git(7)),
        TestHub::lfs("scheduler.pt", 1263, &sha(4)),
        TestHub::lfs("training_args.bin", 8259, &sha(5)),
    ]
}

/// The listing of the robot's repository, its config saying the type of its weights.
fn robot_listing(name: &str) -> Value {
    let rows = vec![TestHub::tree("org/Robot-3B", robot_tree()), TestHub::config("org/Robot-3B", &json!({"dtype": "bfloat16"}))];
    let (_folder, _hub, app) = stand(name, rows);
    HubBrowser::of(&app).list_files("org/Robot-3B")
}

/// Issue #722, on the page of downloads: `strata-engine/Hy4-Flash-Strata`, whose weights are `.strata` files no package declares. While
/// no word stands they lie in the grey list, the hub's sizes with them. An ending the operator adds is the same third source of the one
/// rule here as in the library: the three files come back as models of their own, and the repository's README stays where it was.
#[test]
fn an_ending_the_operator_added_turns_a_repository_of_strata_files_out_of_the_grey() {
    let tree = vec![
        TestHub::lfs("Hy4-Flash-SQ-64.strata", 62_030_467_072, &sha(1)),
        TestHub::lfs("Hy4-Flash-Engram-Q8.strata", 67_584_905_216, &sha(2)),
        TestHub::lfs("Hy4-Flash-Vision.strata", 934_092_800, &sha(3)),
        TestHub::plain("README.md", 1_000, &git(1)),
    ];
    let (_folder, _hub, app) = stand("strata-repository", vec![TestHub::tree("strata-engine/Hy4-Flash-Strata", tree)]);
    let repo = "strata-engine/Hy4-Flash-Strata";
    let grey = by_path(HubBrowser::of(&app).list_files(repo).get("otherFiles"));
    assert_eq!(
        names(&grey),
        ["Hy4-Flash-Engram-Q8.strata", "Hy4-Flash-SQ-64.strata", "Hy4-Flash-Vision.strata", "README.md"],
        "negative: no word yet, and the files are grey, the model's own README among them"
    );
    app.runners.spoken(vec!["strata".to_string()]);
    let got = HubBrowser::of(&app).list_files(repo);
    let files = by_path(got.get("files"));
    for (name, size) in [
        ("Hy4-Flash-SQ-64.strata", 62_030_467_072_i64),
        ("Hy4-Flash-Engram-Q8.strata", 67_584_905_216),
        ("Hy4-Flash-Vision.strata", 934_092_800),
    ] {
        assert_eq!((&files[name]["kind"], &files[name]["size"]), (&json!("model"), &json!(size)), "{name}: the hub's own size");
    }
    assert_eq!(
        names(&by_path(got.get("otherFiles"))),
        ["README.md"],
        "the word moves the weights out of the grey, and no paper with them"
    );
    assert!(got.get("otherWeights").is_none(), "negative: they are no longer weights of a format the caravan does not read");
}

/// Issue #719 step 4: an extension declared on an engine ID turns files of that extension from grey `otherFiles` into downloadable
/// `files` on `/hf`, and clearing or removing the engine ID puts them back in the grey list.
#[test]
fn an_engine_id_weight_format_moves_hf_files_between_grey_and_downloadable() {
    let tree = vec![TestHub::lfs("Hy4-Flash-Q4.myext", 122_000_000_000, &sha(11)), TestHub::plain("README.md", 4_200, &git(11))];
    let (_folder, _hub, app) = stand("engine-id-hf-format", vec![TestHub::tree("simplexai-labs/Hy4-Flash-PolyStrata", tree)]);
    let repo = "simplexai-labs/Hy4-Flash-PolyStrata";

    // Before declaration: `.myext` sits in the grey list without a checkbox.
    let before = HubBrowser::of(&app).list_files(repo);
    assert!(by_path(before.get("files")).is_empty());
    assert_eq!(names(&by_path(before.get("otherFiles"))), ["Hy4-Flash-Q4.myext", "README.md"]);

    // Engine ID declares `.myext` via EngineIds::put -> immediately downloadable.
    let created = app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::put(
            doc,
            &app.runners,
            &json!({
                "engine": "polystrata",
                "version": {"kind": "exact", "value": "v0.2.20-poly.15"},
                "launch": {"command": "{home}/polystrata --model {model} --port {port}"},
                "weightFormats": [".myext"]
            }),
        )
        .unwrap()
    });
    let num = created["engineId"]["number"].as_str().unwrap().to_string();
    let after = HubBrowser::of(&app).list_files(repo);
    let files = by_path(after.get("files"));
    assert_eq!(
        (&files["Hy4-Flash-Q4.myext"]["kind"], &files["Hy4-Flash-Q4.myext"]["size"]),
        (&json!("model"), &json!(122_000_000_000_i64))
    );
    assert_eq!(names(&by_path(after.get("otherFiles"))), ["README.md"]);

    // Clearing weightFormats returns `.myext` to the grey list.
    app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::put(doc, &app.runners, &json!({"number": num, "weightFormats": []})).unwrap();
    });
    let cleared = HubBrowser::of(&app).list_files(repo);
    assert!(by_path(cleared.get("files")).is_empty());
    assert_eq!(names(&by_path(cleared.get("otherFiles"))), ["Hy4-Flash-Q4.myext", "README.md"]);

    // Re-declaring and then removing the engine ID also returns `.myext` to the grey list.
    app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::put(doc, &app.runners, &json!({"number": num, "weightFormats": ["myext"]}))
            .unwrap();
    });
    assert!(by_path(HubBrowser::of(&app).list_files(repo).get("files")).contains_key("Hy4-Flash-Q4.myext"));
    app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::remove(doc, &app.runners, &json!({"number": num})).unwrap();
    });
    let removed = HubBrowser::of(&app).list_files(repo);
    assert!(by_path(removed.get("files")).is_empty());
    assert_eq!(names(&by_path(removed.get("otherFiles"))), ["Hy4-Flash-Q4.myext", "README.md"]);
}

/// Issue #719 step 4: input with a leading dot (`.myext`) and bare input (`myext`) normalize identically via `WeightEndings::word`
/// (no double dot `..myext` in `WeightFormats::endings()`), making `weights.myext` downloadable on `/hf` and listed in `/models`.
#[test]
fn leading_dot_and_bare_weight_format_normalize_identically_for_hf_and_models() {
    let tree = vec![TestHub::lfs("weights.myext", 4_096, &sha(12)), TestHub::plain("README.md", 128, &git(12))];
    let (_folder, _hub, app) = stand("engine-id-dot-vs-bare", vec![TestHub::tree("org/demo-weights", tree)]);
    let repo = "org/demo-weights";
    let local_rel = "demo-weights/org/Q4/weights.myext";
    let local_path = app.models_dir().join(local_rel);
    std::fs::create_dir_all(local_path.parent().unwrap()).unwrap();
    std::fs::write(&local_path, b"non-basalt weights bytes").unwrap();

    let created = app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::put(
            doc,
            &app.runners,
            &json!({
                "engine": "demo-eng",
                "version": {"kind": "exact", "value": "v1.0"},
                "launch": {"command": "{home}/serve --model {model} --port {port}"},
                "weightFormats": [".myext"]
            }),
        )
        .unwrap()
    });
    let num = created["engineId"]["number"].as_str().unwrap().to_string();
    assert_eq!(created["engineId"]["weightFormats"], json!(["myext"]));
    let dotted_endings = app.runners.weight_formats().endings();
    assert!(dotted_endings.contains(&".myext".to_string()));
    assert!(!dotted_endings.iter().any(|e| e.starts_with("..")), "never produce double-dotted ending: {dotted_endings:?}");

    let dotted_hf = HubBrowser::of(&app).list_files(repo);
    let dotted_models = crate::models::listing::ModelListing::of(&app)
        .rows(&crate::domain::build_fields::BuildFields::new(), &crate::models::locator::Locations::new(&[], "/h"));
    assert_eq!(by_path(dotted_hf.get("files"))["weights.myext"]["kind"], json!("model"));
    assert!(
        dotted_models
            .iter()
            .any(|r| r["path"] == json!(local_rel) && r["kind"] == json!("model") && r["format"] == json!("myext"))
    );

    // Now write bare `"myext"` (without leading dot) and verify identical storage, endings, /hf, and /models results.
    let updated = app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::put(doc, &app.runners, &json!({"number": num, "weightFormats": ["myext"]})).unwrap()
    });
    assert_eq!(updated["engineId"]["weightFormats"], json!(["myext"]));
    assert_eq!(app.runners.weight_formats().endings(), dotted_endings);
    let bare_hf = HubBrowser::of(&app).list_files(repo);
    let bare_models = crate::models::listing::ModelListing::of(&app)
        .rows(&crate::domain::build_fields::BuildFields::new(), &crate::models::locator::Locations::new(&[], "/h"));
    assert_eq!(by_path(bare_hf.get("files"))["weights.myext"]["kind"], json!("model"));
    assert!(
        bare_models.iter().any(|r| r["path"] == json!(local_rel) && r["kind"] == json!("model") && r["format"] == json!("myext"))
    );
}

#[test]
fn the_plan_holds_the_weights_the_configs_and_a_folder_of_the_repository_by_their_path() {
    let got = robot_listing("plan");
    assert_eq!(got["ok"], json!(true));
    let plan = by_path(got["safetensors"].get("files"));
    assert_eq!(
        names(&plan),
        [
            "SUCCESS",
            "config.json",
            "experiment_cfg/conf.yaml",
            "experiment_cfg/initial_actions.npz",
            "model-00001-of-00002.safetensors",
            "model.safetensors.index.json"
        ]
    );
    assert_eq!(
        plan["experiment_cfg/conf.yaml"]["name"],
        json!("conf.yaml"),
        "a file of a folder has its name and its path apart"
    );
    assert_eq!(plan["SUCCESS"]["size"], json!(0), "an empty file is in the plan, as an empty file");
}

#[test]
fn what_is_not_downloaded_by_design_is_grey_and_a_folder_is_neither() {
    let got = robot_listing("grey");
    let (plan, other) = (by_path(got["safetensors"].get("files")), by_path(got.get("otherFiles")));
    assert_eq!(
        names(&other),
        [".gitattributes", "LICENSE", "README.md", "model-architecture.png", "scheduler.pt", "training_args.bin"]
    );
    assert!(plan.keys().all(|path| !other.contains_key(path)), "a file is in the plan or out of it, never both");
    assert!(
        !plan.contains_key("experiment_cfg") && !other.contains_key("experiment_cfg"),
        "a folder's entry is no file of either"
    );
    assert!(
        got.get("otherWeights").is_none(),
        "#483: beside safetensors weights a .pt and a .bin are copies of them, grey — no weight of another format is offered"
    );
}

#[test]
fn the_grey_list_goes_by_the_name_in_any_case_and_in_its_order() {
    let tree = vec![
        TestHub::plain("zeta.PDF", 1, &git(1)),
        TestHub::plain("Readme.MD", 2, &git(2)),
        TestHub::plain("docs/NOTICE.txt", 3, &git(3)),
        TestHub::plain("alpha.SVG", 4, &git(4)),
        TestHub::lfs("model.SAFETENSORS", 5, &sha(1)),
        TestHub::lfs("weights.h5", 6, &sha(2)),
        TestHub::lfs("weights.msgpack", 7, &sha(3)),
        TestHub::lfs("weights.onnx", 8, &sha(4)),
        TestHub::lfs("weights.ckpt", 9, &sha(5)),
        TestHub::lfs("weights.tflite", 10, &sha(6)),
        TestHub::lfs("weights.pth", 11, &sha(7)),
        TestHub::plain("generation_config.json", 12, &git(5)),
    ];
    let (_folder, _hub, app) = stand("grey-case", vec![TestHub::tree("o/m", tree)]);
    let got = HubBrowser::of(&app).list_files("o/m");
    let order: Vec<String> = got["otherFiles"].as_array().unwrap().iter().map(|row| Coerce::text(row.get("name"))).collect();
    assert_eq!(
        order,
        [
            "alpha.SVG",
            "NOTICE.txt",
            "Readme.MD",
            "weights.ckpt",
            "weights.h5",
            "weights.msgpack",
            "weights.onnx",
            "weights.pth",
            "weights.tflite",
            "zeta.PDF"
        ],
        "sorted by the name's lower case, a folder's file by its own name"
    );
    assert_eq!(names(&by_path(got["safetensors"].get("files"))), ["generation_config.json", "model.SAFETENSORS"]);
    assert!(got.get("otherWeights").is_none(), "#483: the copies of the weights stay grey beside a checkpoint");
}

#[test]
fn the_plans_size_is_the_sum_of_the_plans_files() {
    let got = robot_listing("total");
    assert_eq!(got["safetensors"]["totalSize"], json!(4_990_519_232_i64 + 1_564_431 + 104_985 + 31159 + 2071));
}

#[test]
fn whisper_bundle_contains_only_complete_model_files_and_names_the_actual_owner() {
    let repo = "mobiuslabsgmbh/faster-whisper-large-v3-turbo";
    let mut tree = vec![
        TestHub::lfs("model.bin", 100, &sha(1)),
        TestHub::plain("config.json", 10, &git(1)),
        TestHub::plain("tokenizer.json", 20, &git(2)),
        TestHub::plain("vocabulary.txt", 30, &git(3)),
        TestHub::plain("preprocessor_config.json", 40, &git(4)),
        TestHub::plain("README.md", 50, &git(5)),
    ];
    let (_folder, _hub, app) = stand("whisper-bundle", vec![TestHub::tree(repo, tree.clone())]);
    let got = HubBrowser::of(&app).list_files(repo);
    let checkpoint = table_row(&got);
    assert_eq!(checkpoint["folder"], "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default");
    assert_eq!(checkpoint["totalSize"], 200);
    assert_eq!(
        names(&by_path(checkpoint.get("files"))),
        ["config.json", "model.bin", "preprocessor_config.json", "tokenizer.json", "vocabulary.txt"]
    );
    assert!(got.get("otherWeights").is_none(), "#483: its model.bin is the bundle's, never offered alone");
    tree.retain(|row| row["path"] != "tokenizer.json");
    tree.push(TestHub::plain("extra/tokenizer.json", 8, &git(6)));
    let (_folder, _hub, app) = stand("whisper-incomplete", vec![TestHub::tree(repo, tree)]);
    let got = HubBrowser::of(&app).list_files(repo);
    assert!(table_row(&got).get("error").is_some());
    assert!(table_row(&got).get("files").is_none());
    assert!(
        got.get("otherWeights").is_none(),
        "#483: nor when the bundle is incomplete — alone in the folder the library reads as whisper's, it would be half a model"
    );
}

/// The files of an NLLB-200 repository as the hub lists them (issue #228): the weights are PyTorch's, no safetensors.
fn nllb_tree(weights: Vec<Value>) -> Vec<Value> {
    let mut tree = vec![
        TestHub::plain(".gitattributes", 1_477, &git(1)),
        TestHub::plain("README.md", 21_000, &git(2)),
        TestHub::plain("config.json", 846, &git(3)),
        TestHub::plain("generation_config.json", 189, &git(4)),
        TestHub::lfs("sentencepiece.bpe.model", 4_852_054, &sha(1)),
        TestHub::plain("special_tokens_map.json", 3_548, &git(5)),
        TestHub::lfs("tokenizer.json", 17_331_176, &sha(2)),
        TestHub::plain("tokenizer_config.json", 564, &git(6)),
    ];
    tree.extend(weights);
    tree
}

#[test]
fn an_nllb_checkpoint_is_one_folder_of_the_files_it_reads_and_names_its_owner() {
    let repo = "facebook/nllb-200-distilled-600M";
    let tree = nllb_tree(vec![TestHub::lfs("pytorch_model.bin", 2_460_457_927, &sha(3))]);
    let (_folder, _hub, app) = stand("nllb-600m", vec![TestHub::tree(repo, tree.clone())]);
    let got = HubBrowser::of(&app).list_files(repo);
    let checkpoint = table_row(&got);
    assert_eq!(
        (checkpoint["folder"].as_str(), checkpoint["format"].as_str()),
        (Some("nllb-200-distilled-600M/facebook/default"), Some("PyTorch"))
    );
    let files = by_path(checkpoint.get("files"));
    assert_eq!(
        names(&files),
        [
            "config.json",
            "generation_config.json",
            "pytorch_model.bin",
            "sentencepiece.bpe.model",
            "special_tokens_map.json",
            "tokenizer.json",
            "tokenizer_config.json"
        ],
        "every file it reads, and not the docs"
    );
    let total: i64 = files.values().map(|row| Coerce::whole(row.get("size"))).sum();
    assert_eq!(checkpoint["totalSize"], json!(total));
    assert!(got.get("safetensors").is_none(), "no weights of vLLM's: no other checkpoint beside it");
    assert!(got.get("otherWeights").is_none(), "#483: its pytorch_model.bin is the bundle's, never offered alone");
    let mut short = tree;
    short.retain(|row| row["path"] != "tokenizer_config.json");
    let (_folder, _hub, app) = stand("nllb-short", vec![TestHub::tree(repo, short)]);
    let got = HubBrowser::of(&app).list_files(repo);
    assert_eq!(table_row(&got)["error"], "Not one whole NLLB checkpoint: missing tokenizer_config.json");
    assert_eq!(table_row(&got)["folder"], "nllb-200-distilled-600M/facebook/default", "the folder it would have gone to");
    assert!(table_row(&got).get("files").is_none(), "negative: nothing to download");
    assert!(
        got.get("otherWeights").is_none(),
        "#483: nor alone: in that folder the library would take half a checkpoint for the translator's model"
    );
    let (_folder, _hub, app) = stand("nllb-other", vec![TestHub::tree("someone/nllb-finetune", nllb_tree(vec![]))]);
    assert!(HubBrowser::of(&app).list_files("someone/nllb-finetune").get("table").is_none(), "negative: a repository not listed");
}

/// #437: a repository a package's table of models lists stands under `table`, a row for each place a table gives it, with the runner
/// and the word of its model field — and only there (#438): until then the row stood again, without the two, under a key of the table's
/// rule (`ctranslate2`, `translate`). A repository no table lists has no `table`.
#[test]
fn a_repository_a_table_lists_stands_under_table_with_its_runner_and_word() {
    let (whisper, nllb, other) = ("Systran/faster-whisper-small", "facebook/nllb-200-distilled-600M", "someone/nllb-finetune");
    let small = vec![
        TestHub::lfs("model.bin", 100, &sha(1)),
        TestHub::plain("config.json", 10, &git(1)),
        TestHub::plain("tokenizer.json", 20, &git(2)),
        TestHub::plain("vocabulary.txt", 30, &git(3)),
    ];
    let checkpoint = nllb_tree(vec![TestHub::lfs("pytorch_model.bin", 2_460_457_927, &sha(3))]);
    let trees = vec![TestHub::tree(whisper, small), TestHub::tree(nllb, checkpoint), TestHub::tree(other, nllb_tree(vec![]))];
    let (_folder, _hub, app) = stand("table-rows", trees);
    for (repo, runner, word) in [(whisper, "whisper", "small"), (nllb, "translate", nllb)] {
        let mut got = HubBrowser::of(&app).list_files(repo);
        let row = table_row(&got).clone();
        assert_eq!((&row["runner"], &row["word"]), (&json!(runner), &json!(word)), "{repo}");
        assert!(row["files"].as_array().is_some_and(|files| !files.is_empty()), "{repo}: a whole model, its files: {got}");
        let folder = row["folder"].as_str().unwrap().to_string();
        got.as_object_mut().unwrap().remove("table");
        assert!(!got.to_string().contains(&folder), "{repo}: no other key of the answer names its folder {folder}: {got}");
    }
    assert!(HubBrowser::of(&app).list_files(other).get("table").is_none(), "negative: a repository no table lists");
}

/// The tree of the Qwen4-35B-A3B builds' repository as the hub lists it, its builds' files by the numbers of the table Strata's runner
/// carries — in Git LFS where the table says SHA-256 —, beside the files no build of the table reads; the Loop file of `loop_bytes`.
fn qwen4_tree(loop_bytes: i64) -> Vec<Value> {
    let table = crate::tests::PackageTable::weights("strata");
    let mut tree = vec![TestHub::folder("tokenizer"), TestHub::plain("README.md", 9897, &git(1))];
    let mut listed: Vec<String> = Vec::new();
    for file in table["rows"].as_array().unwrap().iter().flat_map(|row| row["files"].as_array().unwrap()) {
        let name = file["name"].as_str().unwrap();
        if listed.iter().any(|seen| seen == name) {
            continue;
        }
        listed.push(name.to_string());
        let bytes = if name.ends_with("-Loop.safetensors") { loop_bytes } else { file["bytes"].as_i64().unwrap() };
        let sum = file["checksum"]["value"].as_str().unwrap();
        let sha256 = file["checksum"]["algorithm"] == "sha256";
        tree.push(if sha256 { TestHub::lfs(name, bytes, sum) } else { TestHub::plain(name, bytes, sum) });
    }
    for (at, (name, bytes)) in [
        ("Qwen4-35B-A3B-Ultra.strata", 28_078_309_376),
        ("Qwen4-35B-A3B-MTP.strata", 375_226_368),
        ("Qwen4-35B-A3B-Vision.strata", 893_190_144),
        ("Qwen4-35B-A3B-PLE-Q8_0.gguf", 21_760_423_792),
        ("tokenizer/tiktoken.model", 4_827_458),
    ]
    .into_iter()
    .enumerate()
    {
        tree.push(TestHub::lfs(name, bytes, &sha(20 + u32::try_from(at).unwrap())));
    }
    tree
}

/// Issue #529: the repository of the Qwen4-35B-A3B builds stands under `table` as the two builds of the table Strata's runner carries
/// (`engines/strata/qwen4_files.json`), each with its runner, its word and its folder, and the seven files it downloads there: the
/// build's `.strata`, the PLE table, the Loop file and four files of the tokenizer. Ultra, the MTP draft, the picture encoder, the
/// other PLE and the tokenizer's tiktoken stay out of both, grey; there is no plan of a checkpoint, and no GGUF offered alone — the
/// other PLE is no quant of a model, though its name reads like one. A Loop file of another size is no build's.
#[test]
fn the_qwen4_repository_stands_under_table_as_strata_s_two_builds() {
    let repo = "strata-engine/Qwen4-35B-A3B-Strata";
    let (_folder, _hub, app) = stand("qwen4-builds", vec![TestHub::tree(repo, qwen4_tree(147_355_424))]);
    let got = HubBrowser::of(&app).list_files(repo);
    let rows = got["table"].as_array().unwrap();
    let said: Vec<(&Value, &Value, &Value)> = rows.iter().map(|row| (&row["runner"], &row["word"], &row["folder"])).collect();
    let builds = [
        (json!("strata"), json!("compact"), json!("Qwen4-35B-A3B-Strata/strata-engine/compact")),
        (json!("strata"), json!("balanced"), json!("Qwen4-35B-A3B-Strata/strata-engine/balanced")),
    ];
    assert_eq!(said, builds.iter().map(|(runner, word, folder)| (runner, word, folder)).collect::<Vec<_>>(), "{got}");
    for (row, build) in rows.iter().zip(["Qwen4-35B-A3B-Compact.strata", "Qwen4-35B-A3B-Balanced.strata"]) {
        let mut wanted = vec![
            build,
            "Qwen4-35B-A3B-PLE-Q4.gguf",
            "Qwen4-35B-A3B-Loop.safetensors",
            "tokenizer/tokenizer.json",
            "tokenizer/tokenizer_config.json",
            "tokenizer/chat_template.jinja",
            "tokenizer/generation_config.json",
        ];
        wanted.sort_unstable();
        assert_eq!(names(&by_path(row.get("files"))), wanted, "{build}: its seven files, and no other");
    }
    assert!(
        got.get("safetensors").is_none(),
        "no plan of a checkpoint: the Loop file is the builds', not a checkpoint's weights"
    );
    assert_eq!(
        names(&by_path(got.get("otherFiles"))),
        [
            "Qwen4-35B-A3B-MTP.strata",
            "Qwen4-35B-A3B-PLE-Q8_0.gguf",
            "Qwen4-35B-A3B-Ultra.strata",
            "Qwen4-35B-A3B-Vision.strata",
            "README.md",
            "tokenizer/tiktoken.model"
        ],
        "grey: what no build downloads, and no file of a build (#507)"
    );
    assert_eq!(
        by_path(got.get("files")),
        BTreeMap::new(),
        "no GGUF offered one by one: the builds' PLE table stands in their rows (#507), the other is grey (#483)"
    );
    let (_other, _hub, app) = stand("qwen4-loop-short", vec![TestHub::tree(repo, qwen4_tree(147_355_000))]);
    let got = HubBrowser::of(&app).list_files(repo);
    assert_eq!(
        got["table"][0]["error"],
        "Not the files Qwen4-35B-A3B lists for its folder: Qwen4-35B-A3B-Loop.safetensors must be a file of 147355424 bytes",
        "negative: {got}"
    );
    assert!(
        got.get("safetensors").is_none(),
        "negative: no build whole, and still no plan, which would lay every build and the Loop file into one checkpoint folder"
    );
    let grey = by_path(got.get("otherFiles"));
    assert!(
        by_path(got.get("files")).is_empty() && grey.contains_key("Qwen4-35B-A3B-PLE-Q4.gguf"),
        "negative: a row that names no file takes no GGUF out of the grey list, nor offers one alone: {got}"
    );
}

/// The 3.3B is sharded: its index names the shards, and /hf reads the index off the hub to know them — the same reading the cell's
/// server and the controller's start make of the index once it is on the disk.
#[test]
fn a_sharded_nllb_checkpoint_downloads_the_shards_its_index_names() {
    let repo = "facebook/nllb-200-3.3B";
    let shard = |at: u32| format!("pytorch_model-0000{at}-of-00003.bin");
    let weights: Vec<Value> = (1..=3)
        .map(|at| TestHub::lfs(&shard(at), 6_000_000_000, &sha(10 + at)))
        .chain([TestHub::plain("pytorch_model.bin.index.json", 90_000, &git(9))])
        .collect();
    let index = |count: u32| json!({"metadata": {}, "weight_map": (1..=count).map(|at| (format!("w{at}"), json!(shard(at)))).collect::<Map<String, Value>>()});
    let listing = |count: u32| {
        let rows = vec![
            TestHub::tree(repo, nllb_tree(weights.clone())),
            TestHub::json(&format!("/{repo}/resolve/main/pytorch_model.bin.index.json"), &index(count)),
        ];
        let (_folder, _hub, app) = stand(&format!("nllb-shards-{count}"), rows);
        HubBrowser::of(&app).list_files(repo)
    };
    let got = listing(3);
    let files = by_path(table_row(&got).get("files"));
    assert!(files.contains_key("pytorch_model.bin.index.json"), "{got}");
    assert!((1..=3).all(|at| files.contains_key(&shard(at))), "{got}");
    let got = listing(4);
    assert_eq!(
        table_row(&got)["error"],
        "Not one whole NLLB checkpoint: missing pytorch_model-00004-of-00003.bin",
        "negative: an index that names a shard the repository has not"
    );
}

/// Issue #507: in a repository a bundle's table lists, a file stands in one place of the card — in the bundle's row when the row
/// downloads it into its engine's folder, in the grey list when the caravan does not download it. The grey list used to repeat the
/// row's files, and the card said of the same files both "these go to the folder" and "these are not downloaded". A file the row does
/// not take stays grey, never offered alone (#483): a file of the same name in another folder, and every file of a repository that is
/// no whole checkpoint, whose row names none.
#[test]
fn a_bundles_row_and_the_grey_list_never_name_the_same_file() {
    let listing = |name: &str, repo: &str, tree: Vec<Value>| {
        let (_folder, _hub, app) = stand(name, vec![TestHub::tree(repo, tree)]);
        HubBrowser::of(&app).list_files(repo)
    };
    let twice = |got: &Value| -> Vec<String> {
        let grey = by_path(got.get("otherFiles"));
        by_path(table_row(got).get("files")).into_keys().filter(|path| grey.contains_key(path)).collect()
    };
    let whisper = "mobiuslabsgmbh/faster-whisper-large-v3-turbo";
    let tree = vec![
        TestHub::plain(".gitattributes", 1_519, &git(1)),
        TestHub::plain("README.md", 1_957, &git(2)),
        TestHub::plain("config.json", 2_394, &git(3)),
        TestHub::lfs("model.bin", 1_617_824_864, &sha(1)),
        TestHub::plain("preprocessor_config.json", 340, &git(4)),
        TestHub::plain("tokenizer.json", 2_480_617, &git(5)),
        TestHub::plain("vocabulary.json", 1_068_114, &git(6)),
        TestHub::plain("extra/tokenizer.json", 8, &git(7)),
    ];
    let got = listing("whisper-once", whisper, tree.clone());
    let both = twice(&got);
    assert!(both.is_empty(), "{} files stand both in the row and in `otherFiles`: {both:?}", both.len());
    assert_eq!(by_path(table_row(&got).get("files")).len(), 5, "{got}");
    assert_eq!(
        names(&by_path(got.get("otherFiles"))),
        [".gitattributes", "README.md", "extra/tokenizer.json"],
        "grey: what the caravan does not download, a file of the row's name in another folder among it"
    );
    assert!(got.get("otherWeights").is_none(), "#483: no file of a bundle's repository is offered alone");

    let nllb = "facebook/nllb-200-distilled-600M";
    let got = listing("nllb-once", nllb, nllb_tree(vec![TestHub::lfs("pytorch_model.bin", 2_460_457_927, &sha(3))]));
    let both = twice(&got);
    assert!(both.is_empty(), "{} files stand both in the row and in `otherFiles`: {both:?}", both.len());
    assert_eq!(by_path(table_row(&got).get("files")).len(), 7, "{got}");
    assert_eq!(names(&by_path(got.get("otherFiles"))), [".gitattributes", "README.md"]);

    let mut short = tree;
    short.retain(|row| row["path"] != "tokenizer.json");
    let got = listing("whisper-short", whisper, short);
    assert!(table_row(&got).get("files").is_none(), "negative: no whole checkpoint, no file in the row");
    assert_eq!(
        names(&by_path(got.get("otherFiles"))),
        [
            ".gitattributes",
            "README.md",
            "config.json",
            "extra/tokenizer.json",
            "model.bin",
            "preprocessor_config.json",
            "vocabulary.json"
        ],
        "negative: a row that names no file takes none out of the grey list"
    );
    assert!(
        got.get("otherWeights").is_none(),
        "#483: nor alone — half a checkpoint in the folder the library reads as whisper's"
    );
}

#[test]
fn a_size_is_the_lfs_records_and_else_the_entrys_and_a_file_with_neither_weighs_nothing() {
    let mut told = TestHub::lfs("model.safetensors", 5, &sha(1));
    told["size"] = json!(7);
    let mut bare = TestHub::plain("config.json", 0, &git(1));
    bare.as_object_mut().unwrap().remove("size");
    let (_folder, _hub, app) = stand("sizes", vec![TestHub::tree("o/m", vec![told, bare])]);
    let got = HubBrowser::of(&app).list_files("o/m");
    let plan = by_path(got["safetensors"].get("files"));
    assert_eq!((&plan["model.safetensors"]["size"], &plan["config.json"]["size"]), (&json!(5), &json!(0)));
    assert_eq!(got["safetensors"]["totalSize"], json!(5));
}

#[test]
fn an_lfs_file_says_its_sha256_and_an_ordinary_file_its_git_id_in_and_out_of_the_plan() {
    let got = robot_listing("digests");
    let (plan, other) = (by_path(got["safetensors"].get("files")), by_path(got.get("otherFiles")));
    assert_eq!(digest(&plan["model-00001-of-00002.safetensors"]), (sha(3), String::new(), false));
    assert_eq!(digest(&plan["config.json"]), (String::new(), git(4), false));
    assert_eq!(digest(&plan["SUCCESS"]), (String::new(), git(5), false), "an empty ordinary file has a git id too");
    assert_eq!(
        digest(&plan["experiment_cfg/initial_actions.npz"]),
        (sha(2), String::new(), false),
        "a small LFS file is an LFS file"
    );
    assert_eq!(digest(&other["scheduler.pt"]), (sha(4), String::new(), false));
    assert_eq!(digest(&other["README.md"]), (String::new(), git(2), false));
}

#[test]
fn a_gated_repositorys_mask_reaches_the_answer_as_hidden_and_its_sizes_stay_true() {
    let mask = TestHub::mask();
    let tree = vec![
        TestHub::plain("config.json", 1505, &git(1)),
        TestHub::plain("tokenizer.json", 7_032_403, &git(2)),
        TestHub::lfs("model.safetensors", 4_877_470_304, &mask),
        TestHub::lfs("chart.png", 473_585, &mask),
    ];
    let (_folder, _hub, app) = stand("gated", vec![TestHub::tree("nvidia/Gated-2B", tree)]);
    let got = HubBrowser::of(&app).list_files("nvidia/Gated-2B");
    let plan = by_path(got["safetensors"].get("files"));
    assert_eq!(digest(&plan["model.safetensors"]), (String::new(), String::new(), true), "`oid` is empty, never 64 asterisks");
    assert_eq!(plan["model.safetensors"]["size"], json!(4_877_470_304_i64), "the size is what the check compares");
    assert_eq!(digest(&plan["config.json"]), (String::new(), git(1), false), "the mask hides only the LFS hashes");
    assert_eq!(digest(&by_path(got.get("otherFiles"))["chart.png"]), (String::new(), String::new(), true));
    assert!(!got.to_string().contains("***"), "no asterisk reaches the answer: {got}");
}

#[test]
fn a_gguf_file_keeps_its_hash_its_kind_and_its_quant() {
    let tree = vec![
        TestHub::lfs("Model-Q4_K_M.gguf", 4000, &sha(1)),
        TestHub::lfs("mmproj-Model-f16.gguf", 900, &TestHub::mask()),
        TestHub::lfs("Model-Q8_0.gguf", 8000, ""),
        TestHub::plain("README.md", 5, &git(1)),
    ];
    let (_folder, hub, app) = stand("gguf", vec![TestHub::tree("acme/Model-GGUF", tree)]);
    let got = HubBrowser::of(&app).list_files("acme/Model-GGUF");
    let files = by_path(got.get("files"));
    assert_eq!(digest(&files["Model-Q4_K_M.gguf"]), (sha(1), String::new(), false));
    assert_eq!((&files["Model-Q4_K_M.gguf"]["kind"], &files["Model-Q4_K_M.gguf"]["quant"]), (&json!("model"), &json!("Q4_K_M")));
    assert_eq!(
        digest(&files["mmproj-Model-f16.gguf"]),
        (String::new(), String::new(), true),
        "it used to read as a different file"
    );
    assert_eq!(
        (&files["mmproj-Model-f16.gguf"]["kind"], &files["mmproj-Model-f16.gguf"]["quant"]),
        (&json!("mmproj"), &json!(""))
    );
    assert_eq!(digest(&files["Model-Q8_0.gguf"]), (String::new(), String::new(), false), "no hash given is not called hidden");
    assert!(got.get("safetensors").is_none(), "a GGUF-only repository has no plan");
    assert_eq!(by_path(got.get("otherFiles")).len(), 1);
    assert!(got.get("otherWeights").is_none(), "#483: a README is no weight, and nothing else is left");
    assert!(hub.targets().iter().all(|target| !target.contains("config.json")), "and no config to read");
}

/// A repository may keep two files of one name in two folders (issue #772): each says the folder it lands in, `variant`, whatever its format, and a
/// file whose name is its own says none, so it lands where it always did.
#[test]
fn a_file_whose_name_the_repository_has_twice_says_its_folder_in_the_listing() {
    let tree = vec![
        TestHub::lfs("full/unet.gguf", 4000, &sha(1)),
        TestHub::lfs("small/unet.gguf", 900, &sha(2)),
        TestHub::lfs("full/Model-Q4_K_M.gguf", 8000, &sha(3)),
        TestHub::lfs("Q8_0/Model-Q8_0.gguf", 7000, &sha(6)),
        TestHub::lfs("Q8_0-fixed/Model-Q8_0.gguf", 7000, &sha(7)),
        TestHub::lfs("full/vae.onnx", 10, &sha(4)),
        TestHub::lfs("vae.onnx", 20, &sha(5)),
    ];
    let (_folder, _hub, app) = stand("namesakes", vec![TestHub::tree("acme/Model-GGUF", tree)]);
    let got = HubBrowser::of(&app).list_files("acme/Model-GGUF");
    let said = |key: &str| -> Vec<Value> {
        by_path(got.get(key)).into_iter().map(|(path, row)| json!([path, row.get("variant")])).collect()
    };
    assert_eq!(
        said("files"),
        [
            json!(["Q8_0-fixed/Model-Q8_0.gguf", "Q8_0-fixed"]),
            json!(["Q8_0/Model-Q8_0.gguf", ""]),
            json!(["full/Model-Q4_K_M.gguf", null]),
            json!(["full/unet.gguf", "full"]),
            json!(["small/unet.gguf", "small"])
        ],
        "a folder called by the quant of the name is where every file of the name landed before: it is nobody's own"
    );
    assert_eq!(
        said("otherWeights"),
        [json!(["full/vae.onnx", "full"]), json!(["vae.onnx", ""])],
        "the root has no folder's name"
    );
}

#[test]
fn the_kinds_of_a_gguf_go_by_the_libraries_rule_in_any_case() {
    // #169: this page used to carry a copy of the rule, reading names alone, and it had drifted from the library's. Now it asks the same
    // `ModelListing::gguf_kind` (whose own table is `listing/tests.rs`), in the words the page draws: a draft head is the board's ⚡ mtp.
    for (path, kind) in [
        ("MMPROJ-x.gguf", "mmproj"),
        ("a-mm-proj.gguf", "mmproj"),
        ("x-Projector-f16.gguf", "mmproj"),
        ("mtp-x.gguf", "mtp"),
        ("gemma-4-31B-it-GGUF/unsloth/mtp/mtp-head.gguf", "mtp"),
        ("ggml-vocab-x.gguf", "vocab"),
        ("vocabs/gemma-4-x.gguf", "vocab"),
        // The file the issue names: here it stood as a model with a Q8_0 badge, in the library it has been hidden since #146.
        ("tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf", "tokenizer"),
        ("vocoder-LFM2.5-Audio-1.5B-Q8_0.gguf", "vocoder"),
        // Issue #272: the n-gram table Strata reads beside a set — its own word here too, never a quant of the model.
        ("DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", "engram"),
        ("x-Q4_K_M.gguf", "model"),
        // A word inside a name is not the first word: the rule the library reads that way, and this page reads it the same now. Unsloth's
        // MTP repository's OWN model file (the case `contract/draft_file.json` keeps) used to stand here as a draft companion, its quant
        // hidden; the head beside it is the one named `mtp-…`.
        ("Qwen3.6-27B-MTP-GGUF/unsloth/Q4_K_M/Qwen3.6-27B-MTP-Q4_K_M.gguf", "model"),
    ] {
        assert_eq!(HubBrowser::classify_gguf(path), kind, "{path}");
    }
}

#[test]
fn a_tokenizer_and_a_vocoder_are_companions_and_never_a_quant_of_the_model() {
    // Issue #169, the file the operator met: LFM2.5-Audio's tokenizer carries Q8_0 in its name, and /hf put a Q8_0 badge on it as a second
    // model of the repository to pick. It and the vocoder are the model's companions: no quant of theirs is ever said.
    let tree = vec![
        TestHub::lfs("LFM2.5-Audio-1.5B-Q8_0.gguf", 4000, &sha(1)),
        TestHub::lfs("tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf", 300, &sha(2)),
        TestHub::lfs("vocoder-LFM2.5-Audio-1.5B-Q8_0.gguf", 400, &sha(3)),
    ];
    let (_folder, _hub, app) = stand("besides", vec![TestHub::tree("LiquidAI/LFM2.5-Audio-1.5B-GGUF", tree)]);
    let files = by_path(HubBrowser::of(&app).list_files("LiquidAI/LFM2.5-Audio-1.5B-GGUF").get("files"));
    for (name, kind, quant) in [
        ("LFM2.5-Audio-1.5B-Q8_0.gguf", "model", "Q8_0"),
        ("tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf", "tokenizer", ""),
        ("vocoder-LFM2.5-Audio-1.5B-Q8_0.gguf", "vocoder", ""),
    ] {
        assert_eq!((&files[name]["kind"], &files[name]["quant"]), (&json!(kind), &json!(quant)), "{name}");
    }
}

#[test]
fn the_engram_is_a_companion_and_never_a_quant_of_the_model() {
    // Issue #272, the file the operator met: the Engram carries IQ4_NL in its name, and /hf called it a model with an IQ4_NL badge — the
    // quant carousel then offered IQ4_NL for download while the file lay on the disk. It is the n-gram table every set of the model reads
    // beside its own parts: a companion, no quant of its own ever said. A model named Engram itself stays a model with its quant.
    let tree = vec![
        TestHub::lfs("DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-00001-of-00006.gguf", 5000, &sha(1)),
        TestHub::lfs("DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", 6000, &sha(2)),
        TestHub::lfs("Engram-7B-Q4_K_M.gguf", 700, &sha(3)),
    ];
    let (_folder, _hub, app) = stand("engram", vec![TestHub::tree("ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF", tree)]);
    let files = by_path(HubBrowser::of(&app).list_files("ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF").get("files"));
    for (name, kind, quant) in [
        ("DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-00001-of-00006.gguf", "model", "IQ2_XS"),
        ("DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", "engram", ""),
        ("Engram-7B-Q4_K_M.gguf", "model", "Q4_K_M"),
    ] {
        assert_eq!((&files[name]["kind"], &files[name]["quant"]), (&json!(kind), &json!(quant)), "{name}");
    }
}

#[test]
fn every_part_of_a_split_model_reads_the_quant_of_the_model_and_keeps_its_own_hash() {
    let parts = [
        "Split-Q8_0-00001-of-00003.gguf",
        "Split-Q8_0-00002-of-00003.gguf",
        "Split-Q8_0-00003-of-00003.gguf",
        "Split-UD-Q4_K_XL-00001-of-00002.gguf",
        "Split-UD-Q4_K_XL-00002-of-00002.gguf",
        "Split-BF16-00001-of-00002.gguf",
        "Split-BF16-00002-of-00002.gguf",
        "Split-Q4_K_M.gguf",
    ];
    let tree: Vec<Value> =
        parts.iter().zip(1_u32..).map(|(name, at)| TestHub::lfs(name, i64::from(at) * 10_000, &sha(at))).collect();
    let (_folder, _hub, app) = stand("split", vec![TestHub::tree("acme/Split-GGUF", tree)]);
    let files = by_path(HubBrowser::of(&app).list_files("acme/Split-GGUF").get("files"));
    let mut quants: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (name, row) in &files {
        quants.entry(Coerce::text(row.get("quant"))).or_default().push(name);
    }
    assert_eq!(
        quants.keys().map(String::as_str).collect::<Vec<_>>(),
        ["BF16", "Q4_K_M", "Q8_0", "UD-Q4_K_XL"],
        "four quants, not one per part; the UD- variant is a label of its own (issue #217), not the plain scheme's"
    );
    assert_eq!(quants["Q8_0"], parts[..3], "the parts of a model share one row and one folder");
    assert_eq!(quants["UD-Q4_K_XL"], parts[3..5], "the UD- parts share their own row, apart from any plain Q4_K_XL");
    for (name, at) in parts.iter().zip(1_u32..) {
        assert_eq!(digest(&files[*name]).0, sha(at), "{name}: the verify compares every part against the hub");
    }
}

#[test]
fn a_ud_quant_and_its_plain_scheme_are_two_labels_and_an_unknown_one_is_absent() {
    // Issue #217, the folders measured on the library: `…/unsloth/Q4_K_XL` and `…/unsloth/UD-Q4_K_XL` (and the IQ4_XS pair)
    // are different quants until a hash proves otherwise (#178, the owner: «Всегда сравнивай хэши»). The pattern knew no UD-,
    // and both folders' files read as one label — the operator could not tell them apart. The dictionary is the rule now.
    let memory = HubMemory::new().unwrap();
    for (name, quant) in [
        ("Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf", "UD-Q4_K_XL"),
        ("Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf", "Q4_K_XL"),
        ("Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf", "UD-IQ4_XS"),
        ("Qwen3.8-Flash-Next-IQ4_XS-00001-of-00004.gguf", "IQ4_XS"),
        ("Qwen3.6-35B-A3B-UD-Q5_K_XL.gguf", "UD-Q5_K_XL"),
        // A form the dictionary does not know is an absence, not an invention — with a known prefix or without one.
        ("m-Q9_K_XL.gguf", ""),
        ("m-UD-Q9_K_XL.gguf", ""),
        // An unknown prefix does not erase the known base the name carries.
        ("m-XX-Q4_K_XL.gguf", "Q4_K_XL"),
    ] {
        assert_eq!(memory.quant_of(name), quant, "{name}");
    }
    assert_ne!(
        memory.quant_of("Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf"),
        memory.quant_of("Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf"),
        "the two folders of the measurement are two labels"
    );
    assert_ne!(
        memory.quant_of("Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf"),
        memory.quant_of("Qwen3.8-Flash-Next-IQ4_XS-00001-of-00004.gguf"),
        "the IQ4_XS pair too"
    );
    assert!(
        !memory.quant_of("Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf").contains("00001"),
        "the parts' tail is no part of the quant"
    );
}

#[test]
fn a_repository_with_both_kinds_has_one_listing_and_no_file_in_both() {
    let tree = vec![
        TestHub::lfs("Both-7B-Q4_K_M.gguf", 4000, &sha(1)),
        TestHub::lfs("model-00001-of-00001.safetensors", 14000, &sha(2)),
        TestHub::plain("config.json", 600, &git(1)),
    ];
    let rows = vec![TestHub::tree("acme/Both-7B", tree), TestHub::config("acme/Both-7B", &json!({"torch_dtype": "float16"}))];
    let (_folder, _hub, app) = stand("both", rows);
    let got = HubBrowser::of(&app).list_files("acme/Both-7B");
    assert_eq!(names(&by_path(got.get("files"))), ["Both-7B-Q4_K_M.gguf"]);
    assert_eq!(names(&by_path(got["safetensors"].get("files"))), ["config.json", "model-00001-of-00001.safetensors"]);
    assert_eq!(got["safetensors"]["format"], json!("FP16"));
}

/// Issue #483 turned this rule over: a repository with no safetensors weights put every file that was no GGUF in the grey list, its
/// weights among them, and the page offered no way to download them. Its weights of another format stand apart now; its config is grey.
#[test]
fn without_safetensors_weights_the_weights_of_another_format_stand_apart_the_rest_is_grey_and_there_is_no_plan() {
    let tree = vec![TestHub::lfs("model.onnx", 100, &sha(1)), TestHub::plain("config.json", 5, &git(1))];
    let (_folder, hub, app) = stand("onnx", vec![TestHub::tree("acme/Onnx-Only", tree)]);
    let got = HubBrowser::of(&app).list_files("acme/Onnx-Only");
    assert!(got.get("safetensors").is_none());
    assert_eq!(names(&by_path(got.get("otherWeights"))), ["model.onnx"]);
    assert_eq!(names(&by_path(got.get("otherFiles"))), ["config.json"]);
    assert_eq!(hub.targets().len(), 1, "nothing to label, so no config is asked for");
}

#[test]
fn the_last_change_is_the_newest_commit_a_file_names() {
    let (mut old, mut new) = (TestHub::plain("a.gguf", 1, &git(1)), TestHub::plain("b.gguf", 1, &git(2)));
    old["lastCommit"]["date"] = json!("2026-09-01T00:00:00.000Z");
    new["lastCommit"]["date"] = json!("2026-10-01T00:00:00.000Z");
    let mut none = TestHub::plain("c.gguf", 1, &git(3));
    none.as_object_mut().unwrap().remove("lastCommit");
    let (_folder, _hub, app) = stand("modified", vec![TestHub::tree("o/m", vec![new, old, none])]);
    let got = HubBrowser::of(&app).list_files("o/m");
    assert_eq!(got["lastModified"], json!("2026-10-01T00:00:00.000Z"));
    assert_eq!(by_path(got.get("files"))["c.gguf"]["date"], json!(""), "a file with no commit says no date, and no made-up one");
}

#[test]
fn an_invalid_id_is_a_refusal_with_no_request() {
    let (_folder, hub, app) = stand("bad-id", Vec::new());
    for bad in ["bad id", "no-slash", "a/b/c", "/", "a/", "/b", "a b/c", "", "a/..", "../b", "./b", "a/."] {
        assert_eq!(HubBrowser::of(&app).list_files(bad), json!({"ok": false, "error": "invalid repo id"}), "{bad:?}");
    }
    assert_eq!(hub.targets(), Vec::<String>::new());
}

#[test]
fn spaces_and_slashes_around_an_id_are_no_part_of_it() {
    let (_folder, _hub, app) = stand("id-edges", vec![TestHub::tree("o/m", vec![TestHub::plain("a.gguf", 1, &git(1))])]);
    assert_eq!(HubBrowser::of(&app).list_files("  /o/m/ ")["repo"], json!("o/m"));
}

#[test]
fn an_unreachable_hub_is_a_refusal_with_its_reason_and_no_empty_list() {
    let (_folder, _hub, app) = stand("refused", vec![TestHub::refused("/api/models/o/m/tree/main", "401 Unauthorized")]);
    assert_eq!(HubBrowser::of(&app).list_files("o/m"), json!({"ok": false, "error": "HTTP Error 401: Unauthorized"}));
    let body = TestHub::json("/api/models/o/said/tree/main", &json!({"error": "Repository not found"}));
    let odd = TestHub::json("/api/models/o/odd/tree/main", &json!({"tree": "?"}));
    let (_folder, _hub, app) = stand("refused-words", vec![body, odd]);
    assert_eq!(HubBrowser::of(&app).list_files("o/said"), json!({"ok": false, "error": "Repository not found"}));
    assert_eq!(HubBrowser::of(&app).list_files("o/odd"), json!({"ok": false, "error": "unexpected response"}));
}

#[test]
fn a_badge_comes_from_the_name_then_the_config_then_the_type_of_the_weights() {
    for (repo, config, want) in [
        ("nvidia/GR00T-N1.7-3B", Some(json!({"dtype": "bfloat16"})), "BF16"),
        ("org/model", Some(json!({"torch_dtype": "float16"})), "FP16"),
        ("org/model", Some(json!({"dtype": "float32"})), "FP32"),
        ("org/model", Some(json!({"torch_dtype": "float32", "dtype": "bfloat16"})), "FP32"),
        ("org/model", Some(json!({"torch_dtype": "", "dtype": "bfloat16"})), "BF16"),
        ("org/model", Some(json!({"torch_dtype": "BFloat16"})), "BF16"),
        ("org/model-AWQ", Some(json!({"dtype": "bfloat16"})), "AWQ"),
        ("org/model-awq-x", None, "AWQ"),
        ("org/model", Some(json!({"quantization_config": {"quant_method": "fp8"}, "dtype": "bfloat16"})), "FP8"),
        ("org/model-GPTQ", Some(json!({"quantization_config": {"quant_method": "fp8"}})), "GPTQ"),
        ("org/model", Some(json!({"quantization_config": {"quant_method": "modelopt"}})), "NVFP4"),
        ("org/model", Some(json!({"quantization_config": {"quant_method": "bitsandbytes"}})), "BNB"),
        ("org/model", Some(json!({"quantization_config": {"quant_method": "AutoRound"}})), "AUTOROUND"),
        ("org/model", Some(json!({"quantization_config": {"quant_method": "other-way"}})), "OTHER-WAY"),
        ("org/model", Some(json!({"quantization_config": {"quant_method": ""}, "dtype": "float16"})), "FP16"),
    ] {
        assert_eq!(HubBrowser::safetensors_format(repo, config.as_ref()), want, "{repo} {config:?}");
    }
}

#[test]
fn a_type_not_in_the_table_or_a_config_not_read_is_safetensors_and_never_a_guess() {
    for config in [
        Some(json!({"dtype": "int8"})),
        None,
        Some(json!({})),
        Some(json!({"ok": false, "error": "HTTP Error 401: Unauthorized"})),
        Some(json!([])),
    ] {
        assert_eq!(HubBrowser::safetensors_format("org/model", config.as_ref()), "SAFETENSORS", "{config:?}");
    }
}

/// The label of a repository of one weights file, over these rows of the hub.
fn label_over(name: &str, repo: &str, mut rows: Vec<Row>) -> (String, StandIn) {
    rows.push(TestHub::tree(
        repo,
        vec![TestHub::lfs("model.safetensors", 9, &sha(1)), TestHub::plain("config.json", 5, &git(1))],
    ));
    let (_folder, hub, app) = stand(name, rows);
    let got = HubBrowser::of(&app).list_files(repo);
    (Coerce::text(got["safetensors"].get("format")), hub)
}

#[test]
fn a_config_behind_a_relative_redirect_gives_the_right_label() {
    let cached = "/api/resolve-cache/models/nvidia/GR00T/abc/config.json?x=1";
    let rows = vec![
        TestHub::moved("/nvidia/GR00T/resolve/main/config.json", cached),
        TestHub::json("/api/resolve-cache/models/nvidia/GR00T/", &json!({"dtype": "bfloat16"})),
    ];
    let (label, hub) = label_over("config-redirect", "nvidia/GR00T", rows);
    assert_eq!(label, "BF16", "the owner's defect of 2026-11-02: SAFETENSORS, and a folder of that name");
    assert!(hub.targets().iter().any(|target| target == cached), "{:?}", hub.targets());
}

#[test]
fn a_config_refused_or_no_json_leaves_the_label_safetensors() {
    let refused = vec![TestHub::refused("/o/m/resolve/main/config.json", "401 Unauthorized")];
    assert_eq!(label_over("config-refused", "o/m", refused).0, "SAFETENSORS");
    let broken = vec![("/o/m/resolve/main/config.json".to_string(), "200 OK".to_string(), String::new(), b"<html>".to_vec())];
    assert_eq!(label_over("config-broken", "o/m", broken).0, "SAFETENSORS");
    let nowhere = vec![(
        "/o/m/resolve/main/config.json".to_string(),
        "302 Found".to_string(),
        String::new(),
        b"{\"dtype\": \"bfloat16\"}".to_vec(),
    )];
    assert_eq!(
        label_over("config-nowhere", "o/m", nowhere).0,
        "SAFETENSORS",
        "a redirect with nowhere to go has no config in its body"
    );
}

/// A hub whose gated repository lists to anyone and gives its config.json to a bearer of a token alone.
fn gated_hub() -> StandIn {
    StandIn::serving(|head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        if target.contains("/tree/") {
            let tree = json!([TestHub::plain("config.json", 1505, &git(1)), TestHub::lfs("model.safetensors", 9, &sha(1))]);
            return StandIn::answer("200 OK", "", tree.to_string().as_bytes());
        }
        if head.contains("Authorization: Bearer ") {
            return StandIn::answer("200 OK", "", b"{\"dtype\": \"bfloat16\"}");
        }
        StandIn::answer("401 Unauthorized", "", b"{\"error\": \"gated\"}")
    })
}

#[test]
fn a_gated_config_is_read_with_the_token_and_refused_without_it() {
    let folder = TestFolder::new("hf-gated-config");
    let hub = gated_hub();
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    let label = |app: &App| Coerce::text(HubBrowser::of(app).list_files("nvidia/Gated-2B")["safetensors"].get("format"));
    assert_eq!(label(&app), "SAFETENSORS", "no token: nothing to read the type of the weights from");
    save_token(&app);
    assert_eq!(label(&app), "BF16", "a token with the terms: like a repository that is not gated");
}

#[test]
fn every_read_of_the_hub_says_who_asks_and_carries_the_token_when_there_is_one() {
    let tree = |repo: &str| TestHub::tree(repo, vec![TestHub::lfs("model.safetensors", 9, &sha(1))]);
    let (_folder, hub, app) =
        stand("fields", vec![tree("a/b"), tree("c/d"), TestHub::config("a/b", &json!({})), TestHub::config("c/d", &json!({}))]);
    HubBrowser::of(&app).list_files("a/b");
    assert!(
        hub.asked().iter().all(|head| head.contains("User-Agent: lama-caravan/1.0\r\n") && !head.contains("Authorization")),
        "{:?}",
        hub.asked()
    );
    save_token(&app);
    HubBrowser::of(&app).list_files("c/d");
    let asked = hub.asked();
    assert_eq!(asked.len(), 4, "the tree and the config, twice");
    let bearer = format!("Authorization: Bearer {TOKEN}\r\n");
    assert!(
        asked[2..].iter().all(|head| head.contains("User-Agent: lama-caravan/1.0\r\n") && head.contains(&bearer)),
        "{asked:?}"
    );
}

/// A hub whose tree answers by whether it sees a token, and counts.
fn two_faced_hub() -> StandIn {
    StandIn::serving(|head| {
        let said: &[u8] = if head.contains("Authorization") { b"[\"with\"]" } else { b"[\"without\"]" };
        StandIn::answer("200 OK", "", said)
    })
}

#[test]
fn an_answer_read_without_a_token_is_not_handed_to_a_request_with_one() {
    let folder = TestFolder::new("hf-two-faces");
    let hub = two_faced_hub();
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    let browser = HubBrowser::of(&app);
    assert_eq!(browser.request("models/gated/tree/main", false), json!(["without"]));
    save_token(&app);
    assert_eq!(browser.request("models/gated/tree/main", false), json!(["with"]), "the second read asks again");
    assert_eq!(browser.request("models/gated/tree/main", false), json!(["with"]), "and the third is the second's");
    assert_eq!(hub.targets().len(), 2);
}

#[test]
fn a_whole_list_is_kept_but_a_read_of_one_page_is_not_served_it() {
    let next = "/api/models/o/m/tree/main?limit=100&cursor=2";
    let hub = StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        if target.contains("cursor") {
            return StandIn::answer("200 OK", "", b"[\"c\"]");
        }
        // The address of the next page is the one this stand-in was told at its first request: it is the same host.
        let host = head.lines().find_map(|line| line.strip_prefix("Host: ")).unwrap_or_default();
        StandIn::answer("200 OK", &format!("Link: <http://{host}{next}>; rel=\"next\"\r\n"), b"[\"a\", \"b\"]")
    });
    let folder = TestFolder::new("hf-page-memory");
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    let browser = HubBrowser::of(&app);
    assert_eq!(browser.request("models/o/m/tree/main", true), json!(["a", "b", "c"]), "read to its end");
    assert_eq!(browser.request("models/o/m/tree/main", true), json!(["a", "b", "c"]));
    assert_eq!(hub.targets().len(), 2, "the second read asks nobody");
    assert_eq!(browser.request("models/o/m/tree/main", false), json!(["a", "b"]), "the read of one page is one page");
}

/// A hub of two pages: fifty extras, then the weights.
fn two_page_hub(second: fn(&str) -> Vec<u8>) -> StandIn {
    StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        if target.contains("cursor") {
            return second(target);
        }
        if target.contains("config.json") {
            return StandIn::answer("200 OK", "", b"{\"dtype\": \"bfloat16\"}");
        }
        let extras: Vec<Value> = (0..50).map(|at| TestHub::plain(&format!("assets/s{at:02}.wav"), 10, &git(1))).collect();
        let host = head.lines().find_map(|line| line.strip_prefix("Host: ")).unwrap_or_default();
        let link = format!("Link: <http://{host}/api/models/org/Repo/tree/main?limit=100&cursor=2>; rel=\"next\"\r\n");
        StandIn::answer("200 OK", &link, Value::Array(extras).to_string().as_bytes())
    })
}

#[test]
fn the_weights_that_sit_after_fifty_extras_are_in_the_plan() {
    let hub = two_page_hub(|_| {
        let weights = json!([
            TestHub::plain("config.json", 100, &git(1)),
            TestHub::lfs("model-00001-of-00002.safetensors", 5000, &sha(1)),
            TestHub::lfs("model-00002-of-00002.safetensors", 3000, &sha(2)),
        ]);
        StandIn::answer("200 OK", "", weights.to_string().as_bytes())
    });
    let folder = TestFolder::new("hf-after-extras");
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    save_token(&app);
    let got = HubBrowser::of(&app).list_files("org/Repo");
    let plan = by_path(got["safetensors"].get("files"));
    assert!(plan.contains_key("model-00001-of-00002.safetensors") && plan.contains_key("model-00002-of-00002.safetensors"));
    assert_eq!(got["safetensors"]["totalSize"], json!(50 * 10 + 100 + 5000 + 3000));
    let bearer = format!("Authorization: Bearer {TOKEN}\r\n");
    assert!(hub.asked().iter().all(|head| head.contains(&bearer)), "every page goes with the same fields as the first");
}

#[test]
fn a_second_page_that_fails_is_a_refusal_and_not_the_first_pages_files() {
    let hub = two_page_hub(|_| StandIn::answer("500 Internal Server Error", "", b"no"));
    let folder = TestFolder::new("hf-second-page");
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    assert_eq!(
        HubBrowser::of(&app).list_files("org/Repo"),
        json!({"ok": false, "error": "HTTP Error 500: Internal Server Error"})
    );
}

#[test]
fn a_renamed_repository_is_listed_at_its_new_name_under_the_name_it_was_asked_by() {
    let rows = vec![
        TestHub::moved("/api/models/old-org/m/tree/main", "/api/models/new-org/m/tree/main?recursive=true&expand=true&limit=100"),
        TestHub::tree(
            "new-org/m",
            vec![TestHub::lfs("model.safetensors", 9, &sha(1)), TestHub::plain("config.json", 5, &git(1))],
        ),
        TestHub::moved("/old-org/m/resolve/main/config.json", "/new-org/m/resolve/main/config.json"),
        TestHub::config("new-org/m", &json!({"dtype": "bfloat16"})),
    ];
    let (_folder, _hub, app) = stand("renamed", rows);
    let got = HubBrowser::of(&app).list_files("old-org/m");
    assert_eq!(got["ok"], json!(true), "{got}");
    assert_eq!(got["repo"], json!("old-org/m"));
    assert_eq!(got["safetensors"]["format"], json!("BF16"));
    assert_eq!(names(&by_path(got["safetensors"].get("files"))), ["config.json", "model.safetensors"]);
}

#[test]
fn a_renamed_repository_is_found_by_a_search_with_its_counts_under_its_new_name() {
    let record = json!({"id": "new-org/m", "downloads": 283, "likes": 1829, "createdAt": "2024-04-03T13:27:04.000Z", "pipeline_tag": "text-generation", "tags": ["gguf"]});
    let rows =
        vec![TestHub::moved("/api/models/old-org/m", "/api/models/new-org/m"), TestHub::json("/api/models/new-org/m", &record)];
    let (_folder, _hub, app) = stand("renamed-search", rows);
    assert_eq!(
        HubBrowser::of(&app).search("old-org/m", 20),
        json!({"ok": true, "repos": [{"id": "new-org/m", "downloads": 283, "likes": 1829, "createdAt": "2024-04-03T13:27:04.000Z", "pipelineTag": "text-generation", "tags": ["gguf"]}]})
    );
}

#[test]
fn a_redirect_that_goes_on_for_ever_is_an_error_and_no_list() {
    let (_folder, _hub, app) =
        stand("endless", vec![TestHub::moved("/api/models/o/m/tree/main", "/api/models/o/m/tree/main?again=1")]);
    let got = HubBrowser::of(&app).list_files("o/m");
    assert_eq!(got["ok"], json!(false), "{got}");
}

fn model_page() -> Value {
    let mut tags = vec![json!("gguf"), json!("vision"), json!(7)];
    tags.extend((0..50).map(|at| json!(format!("t{at}"))));
    json!({"id": "bartowski/gemma-4-12B-it-GGUF", "downloads": 33831, "likes": 47, "createdAt": "2026-06-03T18:37:35.000Z",
           "pipeline_tag": "image-text-to-text", "tags": tags, "siblings": [{"rfilename": "a.gguf"}]})
}

#[test]
fn an_exact_id_opens_that_repositorys_page_with_its_real_counts() {
    let (_folder, hub, app) = stand("search-id", vec![TestHub::json("/api/models/bartowski/gemma-4-12B-it-GGUF", &model_page())]);
    let got = HubBrowser::of(&app).search("  /bartowski/gemma-4-12B-it-GGUF/ ", 20);
    assert_eq!(
        hub.targets(),
        ["/api/models/bartowski/gemma-4-12B-it-GGUF"],
        "the model's page and no search; spaces and slashes cut"
    );
    let repos = got["repos"].as_array().unwrap();
    assert_eq!(repos.len(), 1);
    let record = &repos[0];
    assert_eq!(
        (&record["id"], &record["downloads"], &record["likes"]),
        (&json!("bartowski/gemma-4-12B-it-GGUF"), &json!(33831), &json!(47))
    );
    assert_eq!(
        (&record["createdAt"], &record["pipelineTag"]),
        (&json!("2026-06-03T18:37:35.000Z"), &json!("image-text-to-text"))
    );
    let tags = record["tags"].as_array().unwrap();
    assert_eq!(tags.len(), 40, "no more than forty");
    assert!(tags.iter().all(Value::is_string), "and only words");
    assert!(record.get("siblings").is_none(), "the page's other fields do not come along");
}

#[test]
fn an_id_that_cannot_be_read_is_the_id_alone_with_no_counts_of_zero() {
    let rows = vec![
        TestHub::refused("/api/models/nobody/typo-GGUF", "404 Not Found"),
        TestHub::json("/api/models/nobody/no-id", &json!({"downloads": 5})),
    ];
    let (_folder, _hub, app) = stand("search-typo", rows);
    assert_eq!(HubBrowser::of(&app).search("nobody/typo-GGUF", 20), json!({"ok": true, "repos": [{"id": "nobody/typo-GGUF"}]}));
    assert_eq!(HubBrowser::of(&app).search("nobody/no-id", 20), json!({"ok": true, "repos": [{"id": "nobody/no-id"}]}));
}

#[test]
fn words_are_escaped_held_to_five_and_a_hundred_and_ask_for_gguf_by_downloads() {
    let rows = vec![TestHub::json("/api/models?search=", &json!([model_page(), {"downloads": 1}, {"id": "acme/bare-GGUF"}]))];
    let (_folder, hub, app) = stand("search-words", rows);
    let got = HubBrowser::of(&app).search("gemma 4", 1);
    assert_eq!(
        hub.targets(),
        ["/api/models?search=gemma%204&filter=gguf&limit=5&sort=downloads&direction=-1"],
        "one question: no supplier's name has a space in it"
    );
    let repos = got["repos"].as_array().unwrap();
    assert_eq!(repos.len(), 2, "a record with no id is dropped: {got}");
    assert_eq!(
        repos[1],
        json!({"id": "acme/bare-GGUF", "downloads": 0, "likes": 0, "createdAt": "", "pipelineTag": "", "tags": []})
    );
    HubBrowser::of(&app).search("gemma two", 500);
    assert!(hub.targets().last().unwrap().contains("limit=100&"), "{:?}", hub.targets());
    HubBrowser::of(&app).search("gemma three", 20);
    assert!(hub.targets().last().unwrap().contains("limit=20&"), "{:?}", hub.targets());
}

#[test]
fn a_failed_search_is_a_refusal_with_its_reason_and_an_empty_query_asks_nobody() {
    let (_folder, hub, app) = stand("search-fails", vec![TestHub::refused("/api/models?search=", "429 Too Many Requests")]);
    let said = HubBrowser::of(&app).search("gemma", 20);
    assert_eq!(said, json!({"ok": false, "error": "HTTP Error 429: Too Many Requests"}));
    let asked = hub.targets().len();
    for nothing in ["   ", " / "] {
        assert_eq!(HubBrowser::of(&app).search(nothing, 20), json!({"ok": false, "error": "missing query"}));
    }
    assert_eq!(hub.targets().len(), asked);
}

/// A hub that searches its models as the site did on 2026-12-22, asked without a key. `search=` reads the whole id, whatever its capitals, and takes
/// a `/`, `-`, `_` or `.` for a space: a supplier's name finds another supplier's model too. `author=` is the part before the `/`, letter for
/// letter. `filter=gguf` drops every other format. The rows come most downloaded first, `limit` of them.
struct SearchHub;

impl SearchHub {
    fn model(id: &str, downloads: i64, format: &str) -> Value {
        json!({"_id": "6", "id": id, "modelId": id, "likes": 1, "private": false, "downloads": downloads, "tags": [format, "region:us"],
               "library_name": format, "createdAt": "2026-10-06T00:00:00.000Z"})
    }

    /// What the tests of a supplier's name search: two suppliers with models of other formats than GGUF, and models of others that bear their word.
    fn shelf() -> Vec<Value> {
        [
            ("Qwen/Qwen3-8B", 9_000_000, "safetensors"),
            ("jesdga/Qwen3.8-Flash-Next-Basalt", 8_031_116, "basalt"),
            ("jesdga/Qwen4-35B-A3B-Basalt", 5_110_936, "basalt"),
            ("google/gemma-4-12B-it", 3_000_000, "safetensors"),
            ("unsloth/gemma-4-31B-it-GGUF", 900_000, "gguf"),
            ("unsloth/Qwen3-8B-bnb-4bit", 850_000, "safetensors"),
            ("unsloth/Qwen3-8B-GGUF", 800_000, "gguf"),
            ("Qwen/Qwen3-8B-GGUF", 700_000, "gguf"),
            ("jesdga/Mistral-5-Nano-Basalt", 605_154, "basalt"),
            ("bartowski/Qwen_Qwen3-8B-GGUF", 90_000, "gguf"),
            ("bartowski/gemma-4-12B-it-GGUF", 33_831, "gguf"),
            ("Qwen/CodeQwen1.5-7B-Chat-GGUF", 5_000, "gguf"),
            ("jesdga/Qwen3.8-27B-QUASAR-DFlash2-nvfp4-NInfer", 202, "ninfer"),
        ]
        .map(|(id, downloads, format)| Self::model(id, downloads, format))
        .to_vec()
    }

    fn words(text: &str) -> String {
        text.to_lowercase()
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn found(models: &[Value], query: &str) -> Vec<Value> {
        let said = |name: &str| query.split('&').find_map(|pair| pair.strip_prefix(&format!("{name}="))).map(Percent::decode);
        let (search, author, filter) = (said("search"), said("author"), said("filter"));
        let mut rows: Vec<Value> = models
            .iter()
            .filter(|row| {
                let id = row["id"].as_str().unwrap();
                search.as_ref().is_none_or(|words| Self::words(id).contains(&Self::words(words)))
                    && author.as_ref().is_none_or(|name| id.split('/').next() == Some(name.as_str()))
                    && filter.as_ref().is_none_or(|tag| row["tags"].as_array().unwrap().contains(&json!(tag)))
            })
            .cloned()
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row["downloads"].as_i64()));
        rows.truncate(said("limit").unwrap().parse().unwrap());
        rows
    }

    /// Serving `models`; a question `refuses` names is refused.
    fn over(models: Vec<Value>, refuses: fn(&str) -> bool) -> StandIn {
        StandIn::serving(move |head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            if refuses(target) {
                return StandIn::answer("503 Service Unavailable", "", b"{\"error\": \"busy\"}");
            }
            let said = match target.split_once('?') {
                Some((_, query)) => Some(json!(Self::found(&models, query))),
                None => models.iter().find(|row| target.strip_prefix("/api/models/") == row["id"].as_str()).cloned(),
            };
            match said {
                Some(said) => StandIn::answer("200 OK", "", said.to_string().as_bytes()),
                None => StandIn::answer("404 Not Found", "", b"{\"error\": \"Repository not found\"}"),
            }
        })
    }

    /// A controller over a hub of `models` that refuses what `refuses` names.
    fn stand(name: &str, models: Vec<Value>, refuses: fn(&str) -> bool) -> (TestFolder, StandIn, Arc<App>) {
        let folder = TestFolder::new(&format!("hf-{name}"));
        let hub = Self::over(models, refuses);
        let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
        (folder, hub, app)
    }

    /// The ids a search answered, in its order.
    fn ids(said: &Value) -> Vec<&str> {
        said["repos"].as_array().unwrap_or_else(|| panic!("{said}")).iter().map(|row| row["id"].as_str().unwrap()).collect()
    }
}

const JESDGA: [&str; 4] = [
    "jesdga/Qwen3.8-Flash-Next-Basalt",
    "jesdga/Qwen4-35B-A3B-Basalt",
    "jesdga/Mistral-5-Nano-Basalt",
    "jesdga/Qwen3.8-27B-QUASAR-DFlash2-nvfp4-NInfer",
];

#[test]
fn a_suppliers_name_lists_its_models_of_any_format_in_any_case_of_its_letters() {
    let (_folder, _hub, app) = SearchHub::stand("supplier", SearchHub::shelf(), |_| false);
    for name in ["jesdga", "JESDGA", " Jesdga ", "jesdga/"] {
        let said = HubBrowser::of(&app).search(name, 20);
        assert_eq!(SearchHub::ids(&said), JESDGA, "{name}: none of them is a GGUF");
        assert!(said.get("partial").is_none(), "{name}: both questions were answered: {said}");
    }
}

#[test]
fn a_word_that_is_a_supplier_and_a_part_of_others_names_lists_both_and_each_model_once() {
    let (_folder, _hub, app) = SearchHub::stand("supplier-word", SearchHub::shelf(), |_| false);
    assert_eq!(
        SearchHub::ids(&HubBrowser::of(&app).search("qwen", 20)),
        [
            "Qwen/Qwen3-8B",
            "unsloth/Qwen3-8B-GGUF",
            "Qwen/Qwen3-8B-GGUF",
            "bartowski/Qwen_Qwen3-8B-GGUF",
            "Qwen/CodeQwen1.5-7B-Chat-GGUF"
        ],
        "the supplier's models of any format and every GGUF the word found before, most downloaded first; another's model of another format does not come"
    );
}

#[test]
fn a_word_that_is_no_suppliers_name_finds_gguf_repositories_alone() {
    let mut models = SearchHub::shelf();
    models.push(SearchHub::model("gemma-lab/gemma-4-1B", 7_000_000, "safetensors"));
    let (_folder, _hub, app) = SearchHub::stand("no-supplier", models, |_| false);
    assert_eq!(
        SearchHub::ids(&HubBrowser::of(&app).search("gemma", 20)),
        ["unsloth/gemma-4-31B-it-GGUF", "bartowski/gemma-4-12B-it-GGUF"],
        "a supplier whose name only begins with the word is not the one it names"
    );
    assert_eq!(HubBrowser::of(&app).search("nobody", 20), json!({"ok": true, "repos": []}));
}

#[test]
fn a_wildcard_after_a_suppliers_name_holds_its_models_of_any_format_to_the_prefix() {
    let (_folder, hub, app) = SearchHub::stand("supplier-wildcard", SearchHub::shelf(), |_| false);
    let found = |query: &str| HubBrowser::of(&app).search(query, 20);
    let qwen =
        ["jesdga/Qwen3.8-Flash-Next-Basalt", "jesdga/Qwen4-35B-A3B-Basalt", "jesdga/Qwen3.8-27B-QUASAR-DFlash2-nvfp4-NInfer"];
    assert_eq!(SearchHub::ids(&found("jesdga/Qwen%")), qwen);
    assert_eq!(SearchHub::ids(&found("JESDGA/qwen%")), qwen, "case aside");
    assert_eq!(
        SearchHub::ids(&found("qwen/qwen%")),
        ["Qwen/Qwen3-8B", "Qwen/Qwen3-8B-GGUF"],
        "only what starts qwen/qwen: neither the supplier's CodeQwen nor bartowski's Qwen_Qwen3"
    );
    for whole in ["jesdga%", "jesdga/%"] {
        assert_eq!(SearchHub::ids(&found(whole)), JESDGA, "{whole}");
    }
    assert!(
        hub.targets().iter().all(|target| target.contains('?')),
        "never a repository's page opened as an exact id: {:?}",
        hub.targets()
    );
}

#[test]
fn a_bare_wildcard_holds_what_the_word_found_to_the_prefix() {
    let mut models = SearchHub::shelf();
    models.push(SearchHub::model("qwenxyz/other-GGUF", 60_000, "gguf"));
    let (_folder, _hub, app) = SearchHub::stand("search-wildcard-bare", models, |_| false);
    assert_eq!(
        SearchHub::ids(&HubBrowser::of(&app).search("qwen%", 20)),
        ["Qwen/Qwen3-8B", "Qwen/Qwen3-8B-GGUF", "qwenxyz/other-GGUF", "Qwen/CodeQwen1.5-7B-Chat-GGUF"],
        "the prefix holds, case aside; a name that only contains the word does not come"
    );
}

#[test]
fn the_limit_is_each_questions_so_a_word_loses_nothing_to_its_supplier() {
    let own = (0..8).map(|at| SearchHub::model(&format!("Qwen/Qwen3-{at}B"), 1000 - at, "safetensors"));
    let others = (0..8).map(|at| SearchHub::model(&format!("acme/Qwen3-{at}B-GGUF"), 100 - at, "gguf"));
    let (_folder, _hub, app) = SearchHub::stand("supplier-limit", own.chain(others).collect(), |_| false);
    let said = HubBrowser::of(&app).search("qwen", 5);
    let wanted: Vec<String> =
        (0..5).map(|at| format!("Qwen/Qwen3-{at}B")).chain((0..5).map(|at| format!("acme/Qwen3-{at}B-GGUF"))).collect();
    assert_eq!(SearchHub::ids(&said), wanted);
}

/// Suppliers whose word more popular models of others bear, as `intel` on the site: a hundred of them stand before all but one of its own.
fn crowded() -> Vec<Value> {
    let others = (0..120).map(|at| SearchHub::model(&format!("acme/intel-neural-{at}"), 900_000 - at, "safetensors"));
    let own = (0..9)
        .map(|at| SearchHub::model(&format!("Intel/neural-chat-{at}"), if at == 0 { 1_000_000 } else { 90 - at }, "autoround"));
    others.chain(own).chain([SearchHub::model("Intel/dpt-neural", 80, "safetensors")]).collect()
}

#[test]
fn a_supplier_crowded_out_by_others_is_asked_for_by_its_own_name_in_the_hubs_letters() {
    let (_folder, hub, app) = SearchHub::stand("supplier-crowded", crowded(), |_| false);
    let wanted: Vec<String> = (0..6).map(|at| format!("Intel/neural-chat-{at}")).collect();
    assert_eq!(SearchHub::ids(&HubBrowser::of(&app).search("intel", 6)), wanted);
    let by_name = "/api/models?author=Intel&limit=6&sort=downloads&direction=-1".to_string();
    assert!(hub.targets().contains(&by_name), "{:?}", hub.targets());
    let wanted: Vec<String> = (0..9).map(|at| format!("Intel/neural-chat-{at}")).collect();
    assert_eq!(SearchHub::ids(&HubBrowser::of(&app).search("intel/neural%", 20)), wanted, "held to the prefix: no dpt-neural");
}

/// Whether a question asks for GGUF alone: the one the search asked before a supplier's name was one.
fn asks_for_gguf(target: &str) -> bool {
    target.contains("filter=gguf")
}

#[test]
fn a_question_that_fails_leaves_what_the_other_found_and_says_the_list_is_not_whole() {
    let why = json!("HTTP Error 503: Service Unavailable");
    let (_folder, _hub, app) = SearchHub::stand("supplier-refused", SearchHub::shelf(), |target| !asks_for_gguf(target));
    let said = HubBrowser::of(&app).search("qwen", 20);
    assert_eq!(
        SearchHub::ids(&said),
        ["unsloth/Qwen3-8B-GGUF", "Qwen/Qwen3-8B-GGUF", "bartowski/Qwen_Qwen3-8B-GGUF", "Qwen/CodeQwen1.5-7B-Chat-GGUF"],
        "what the word found"
    );
    assert_eq!((&said["ok"], &said["partial"]), (&json!(true), &why));
    assert_eq!(
        HubBrowser::of(&app).search("jesdga", 20),
        json!({"ok": false, "error": why}),
        "nothing found and half of it unasked is no «no results»"
    );

    let (_folder, _hub, app) = SearchHub::stand("words-refused", SearchHub::shelf(), asks_for_gguf);
    let said = HubBrowser::of(&app).search("qwen", 20);
    assert_eq!(
        SearchHub::ids(&said),
        ["Qwen/Qwen3-8B", "Qwen/Qwen3-8B-GGUF", "Qwen/CodeQwen1.5-7B-Chat-GGUF"],
        "what the supplier has"
    );
    assert_eq!(said["partial"], why);

    let (_folder, _hub, app) = SearchHub::stand("both-refused", SearchHub::shelf(), |_| true);
    assert_eq!(HubBrowser::of(&app).search("qwen", 20), json!({"ok": false, "error": why}));
}

#[test]
fn the_two_questions_are_on_their_way_at_once() {
    // The hub answers nobody before both have come. A search that asks for one and then for the other leaves it with one, and it gives up.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let hub = std::thread::spawn(move || {
        let patience = std::time::Instant::now() + Duration::from_secs(5);
        let mut asked = Vec::new();
        while asked.len() < 2 && std::time::Instant::now() < patience {
            match listener.accept() {
                Ok((stream, _)) => asked.push(stream),
                Err(_) => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        for stream in &mut asked {
            stream.set_nonblocking(false).unwrap();
            assert!(std::io::Read::read(stream, &mut [0; 16 * 1024]).unwrap() > 0);
            std::io::Write::write_all(stream, &StandIn::answer("200 OK", "", b"[]")).unwrap();
        }
        asked.len()
    });
    let folder = TestFolder::new("hf-search-at-once");
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", &address)]);
    let said = HubBrowser::of(&app).search("gemma", 20);
    assert_eq!(hub.join().unwrap(), 2, "both questions came before either had its answer");
    assert_eq!(said, json!({"ok": true, "repos": []}));
}

#[test]
fn a_search_is_read_one_page_and_a_tree_to_its_end() {
    let (_folder, hub, app) =
        stand("search-page", vec![TestHub::json("/api/models?search=", &json!([])), TestHub::tree("o/m", Vec::new())]);
    HubBrowser::of(&app).search("gemma 4", 20);
    HubBrowser::of(&app).list_files("o/m");
    let targets = hub.targets();
    assert_eq!(targets[0].matches("limit=").count(), 1, "a search names its own size and reads what comes");
    assert_eq!(targets[1], "/api/models/o/m/tree/main?recursive=true&expand=true&limit=100");
}

/// A file of the models folder, as the test says it stands.
fn put(app: &App, rel: &str, size: usize, mtime: u64) {
    let path = app.models_dir().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, vec![b'x'; size]).unwrap();
    let when = SystemTime::UNIX_EPOCH + Duration::from_secs(mtime);
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
}

fn local_stand(name: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(&format!("hf-local-{name}"));
    let app = TestApp::over(&folder.path, &[]);
    (folder, app)
}

#[test]
fn the_ggufs_of_a_repositorys_folder_are_read_by_name() {
    let (_folder, app) = local_stand("names");
    put(&app, "gemma-4-31B-it-GGUF/unsloth/default/mtp-gemma-4-31B-it.gguf", 267, 1_780_100_000);
    put(&app, "gemma-4-31B-it-GGUF/unsloth/Q4_0/twin.gguf", 10, 1_780_000_000);
    put(&app, "gemma-4-31B-it-GGUF/unsloth/Q8_0/notes.txt", 3, 1_780_000_000);
    let got = HubBrowser::of(&app).local_check("unsloth/gemma-4-31B-it-GGUF");
    assert_eq!(got["ok"], json!(true));
    assert_eq!(got["localNames"], json!(["mtp-gemma-4-31B-it.gguf", "twin.gguf"]));
    let row = &got["localFiles"]["mtp-gemma-4-31B-it.gguf"];
    let path = app.models_dir().join("gemma-4-31B-it-GGUF/unsloth/default/mtp-gemma-4-31B-it.gguf");
    let copy = json!({"path": "gemma-4-31B-it-GGUF/unsloth/default/mtp-gemma-4-31B-it.gguf", "sizeBytes": 267, "size": 267,
        "mtime": 1_780_100_000, "sha256": null, "referencedBy": [], "readBy": []});
    assert_eq!(row, &json!({"size": 267, "mtime": 1_780_100_000, "path": path.to_string_lossy(), "copies": [copy]}));
}

#[test]
fn local_files_name_shelf_copies_by_library_path_even_after_a_machine_goes_offline() {
    let folder = TestFolder::new("hf-local-shelves");
    let now = 8_640_000;
    let clock = crate::tests::HandClock::at(now);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let part = "M/a/Q8/x-00001-of-00002.gguf";
    put(&app, part, 20, 1_780_200_000);
    put(&app, "M/a/Q4/x-00001-of-00002.gguf", 10, 1_780_000_000);
    put(&app, "M/a/Q80/other.gguf", 4, 1_780_200_000);
    app.admin.saving(|doc| {
        doc.insert(
            "topology".into(),
            json!({"hosts": {"sky": {
                "id": "sky", "name": "Sirius", "lastSeen": now,
                "modelCache": {"dir": "/cache", "copies": {"files": ["M/a/Q4/x-00001-of-00002.gguf"], "more": true},
                               "work": {"dir": "/ssd", "chosen": true, "inventory": [
                               {"name": "M/a/Q8", "bytes": 40, "files": [part], "complete": true, "inUse": false}
                               ]}}
            }}}),
        );
    });
    let browser = HubBrowser::of(&app);
    let copy = |path: &str, size: i64, mtime: i64| json!({"path": path, "sizeBytes": size, "size": size, "mtime": mtime, "sha256": null, "referencedBy": [], "readBy": []});
    let want = json!({
        "x-00001-of-00002.gguf": {"size": 20, "mtime": 1_780_200_000, "path": app.models_dir().join(part),
            "alsoOn": [{"hostId": "sky", "host": "Sirius", "shelf": "work", "dir": "/ssd", "name": "M/a/Q8",
                        "bytes": 40, "complete": true, "inUse": false}], "alsoCut": true,
            "copies": [copy("M/a/Q4/x-00001-of-00002.gguf", 10, 1_780_000_000), copy(part, 20, 1_780_200_000)]},
        "other.gguf": {"size": 4, "mtime": 1_780_200_000, "path": app.models_dir().join("M/a/Q80/other.gguf"),
            "alsoOn": [], "alsoCut": true, "copies": [copy("M/a/Q80/other.gguf", 4, 1_780_200_000)]}
    });
    assert_eq!(browser.local_check("a/M")["localFiles"], want);
    clock.pass(86_400);
    let places = crate::fleet::model_cache::ShelfReader::of(&app).places();
    assert_eq!((&places[0]["online"], &places[0]["waiting"]), (&json!(false), &json!(false)));
    assert_eq!(browser.local_check("a/M")["localFiles"], want);
    assert_eq!(
        browser.local_check("a/Remote"),
        json!({"ok": true, "localNames": [], "localFiles": {}, "libraryFiles": {}, "checkpointFolders": [], "folders": [], "assemblies": {}})
    );
}

#[test]
fn a_name_in_two_quants_is_the_newer_file_whichever_was_walked_first() {
    let (_folder, app) = local_stand("twins");
    put(&app, "M/a/Q4_0/twin.gguf", 10, 1_780_000_000);
    put(&app, "M/a/Q8_0/twin.gguf", 20, 1_780_200_000);
    put(&app, "M/a/Q4_0/other.gguf", 30, 1_780_200_000);
    put(&app, "M/a/Q8_0/other.gguf", 40, 1_780_000_000);
    let got = HubBrowser::of(&app).local_check("a/M");
    let row = |name: &str| (got["localFiles"][name]["size"].clone(), got["localFiles"][name]["mtime"].clone());
    assert_eq!(row("twin.gguf"), (json!(20), json!(1_780_200_000)));
    assert_eq!(row("other.gguf"), (json!(30), json!(1_780_200_000)));
}

#[test]
fn a_file_that_cannot_be_looked_at_is_named_with_no_size() {
    let (_folder, app) = local_stand("dead-link");
    let quant = app.models_dir().join("M/a/Q4");
    std::fs::create_dir_all(&quant).unwrap();
    std::os::unix::fs::symlink("nowhere.gguf", quant.join("dead.gguf")).unwrap();
    std::os::unix::fs::symlink("gone.gguf", quant.join("beside.gguf")).unwrap();
    put(&app, "M/a/Q8/beside.gguf", 5, 1_780_000_000);
    let got = HubBrowser::of(&app).local_check("a/M");
    assert_eq!(got["localNames"], json!(["beside.gguf", "dead.gguf"]));
    let dead = &got["localFiles"]["dead.gguf"];
    assert_eq!(
        (dead.get("size"), dead.get("mtime"), dead.get("path")),
        (None, None, None),
        "that is NOT the same as on the hub: the rule reads it as unknown"
    );
    assert_eq!(got["localFiles"]["beside.gguf"]["size"], json!(5), "a copy that can be read wins over one that cannot");
}

#[test]
fn another_authors_folder_and_a_folder_that_only_begins_the_same_are_not_this_repository() {
    let (_folder, app) = local_stand("prefix");
    put(&app, "Model-GGUF/author/Q4/mine.gguf", 1, 1_780_000_000);
    put(&app, "Model-GGUF/author-extra/Q4/y.gguf", 1, 1_780_000_000);
    put(&app, "Model-GGUF/other/Q4/z.gguf", 1, 1_780_000_000);
    put(&app, "Model-GGUF-extra/author/Q4/x.gguf", 1, 1_780_000_000);
    assert_eq!(HubBrowser::of(&app).local_check("author/Model-GGUF")["localNames"], json!(["mine.gguf"]));
}

#[test]
fn a_repository_with_no_author_is_the_models_folder() {
    let (_folder, app) = local_stand("solo");
    put(&app, "solo-model/Q4/solo-Q4_K_M.gguf", 1, 1_780_000_000);
    assert_eq!(HubBrowser::of(&app).local_check("solo-model")["localNames"], json!(["solo-Q4_K_M.gguf"]));
}

/// The name of a repository comes from the address of the page and says the folder that is read: one with a step in it is refused (issue #772).
#[test]
fn a_name_that_steps_out_of_the_models_folder_is_refused_and_names_no_file() {
    let (folder, app) = local_stand("steps-out");
    put(&app, "solo-model/Q4/ours.gguf", 1, 1_780_000_000);
    std::fs::create_dir_all(folder.path.join("private/a")).unwrap();
    std::fs::write(folder.path.join("private/theirs.gguf"), b"x").unwrap();
    std::fs::write(folder.path.join("private/a/theirs-too.gguf"), b"x").unwrap();
    for name in ["..", "../..", "a/..", "../private", "private/../..", "a/../private", "./solo-model", "solo-model/."] {
        let refused = json!({"ok": false, "error": "invalid repo id"});
        assert_eq!(HubBrowser::of(&app).local_check(name), refused, "{name:?}");
        let (_, said) = RouteCall::get(&app, &HfRoutes::ROUTES, &format!("/api/hf/local-check?repo={name}"));
        assert_eq!(said, refused, "{name:?} by the page's address");
    }
    for name in ["solo-model", "...", "a..b/solo-model..x"] {
        assert_eq!(
            HubBrowser::of(&app).local_check(name)["ok"],
            json!(true),
            "negative: dots within a name step nowhere: {name:?}"
        );
    }
}

#[test]
fn nothing_anywhere_is_empty_everywhere_and_no_repository_is_a_refusal() {
    let (_folder, app) = local_stand("nothing");
    assert_eq!(
        HubBrowser::of(&app).local_check("nobody/none-GGUF"),
        json!({"ok": true, "localNames": [], "localFiles": {}, "libraryFiles": {}, "checkpointFolders": [], "folders": [], "assemblies": {}})
    );
    assert_eq!(HubBrowser::of(&app).local_check(" / "), json!({"ok": false, "error": "missing repo"}));
}

#[test]
fn a_checkpoint_folder_is_a_folder_under_the_author_that_holds_weights_at_any_depth() {
    let (_folder, app) = local_stand("checkpoints");
    for rel in [
        "Robot-3B/acme/BF16/model-00001-of-00002.safetensors",
        "Robot-3B/acme/BF16/model-00002-of-00002.safetensors",
        "Robot-3B/acme/FP8/shards/deep/model.safetensors",
        "Robot-3B/acme/.hidden/model.safetensors",
        "Robot-3B/acme/#recycle/model.safetensors",
        "Robot-3B/acme/loose.safetensors",
        "Robot-3B/acme/PART/model.safetensors.part",
        "Robot-3B/acme/Q4_K_M/Robot-3B-Q4_K_M.gguf",
        "Robot-3B/other/NVFP4/model.safetensors",
    ] {
        put(&app, rel, 4, 1_780_000_000);
    }
    let browser = HubBrowser::of(&app);
    let robot = browser.local_check("acme/Robot-3B");
    assert_eq!(
        robot["checkpointFolders"],
        json!(["BF16", "FP8"]),
        "one row for a folder; no loose file, no .part, nothing hidden"
    );
    assert_eq!(
        robot["localNames"],
        json!(["Robot-3B-Q4_K_M.gguf"]),
        "a GGUF beside it reads as before, and its folder is no checkpoint"
    );
    assert_eq!(browser.local_check("other/Robot-3B")["checkpointFolders"], json!(["NVFP4"]));
    assert_eq!(browser.local_check("acme/Robot-3B-GGUF")["checkpointFolders"], json!([]));
}

/// A model that is a folder is on the disk or not, as a file is (issue #772): what it weighs and who loses it, by the word its deletion takes it by.
#[test]
fn a_model_that_is_a_folder_is_said_with_its_weight_and_the_assemblies_that_read_it() {
    use std::os::unix::fs::PermissionsExt;
    let folder = TestFolder::new("hf-local-folders");
    let now = 8_640_000;
    let app = TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(now));
    let (whisper, robot) = ("faster-whisper-small/Systran/default", "Robot-3B/acme/BF16");
    for (rel, size) in [("model.bin", 40), ("config.json", 2), ("tokenizer.json", 3), ("vocabulary.txt", 1)] {
        put(&app, &format!("{whisper}/{rel}"), size, 1_780_000_000);
    }
    put(&app, &format!("{robot}/model.safetensors"), 90, 1_780_000_000);
    put(&app, &format!("{robot}/config.json"), 5, 1_780_000_000);
    put(&app, "Robot-3B/acme/Q4_K_M/Robot-3B-Q4_K_M.gguf", 7, 1_780_000_000);
    app.admin.saving(|doc| {
        let slot = json!({"id": "c0badcafe", "hostId": "box", "config": {"RUNNER": "whisper", "WHISPER_MODEL": "small"}});
        let hosts = json!({"box": {"lastSeen": now, "llamaNodes": [{"id": "c0badcafe", "running": true}]}});
        doc.insert("topology".into(), json!({"serverSlots": {"c0badcafe": slot}, "hosts": hosts}));
    });
    let said = |repo: &str| HubBrowser::of(&app).local_check(repo)["folders"].clone();
    let by = json!(["box:c0badcafe"]);
    assert_eq!(
        said("Systran/faster-whisper-small"),
        json!([{"path": whisper, "kind": "table", "sizeBytes": 46, "files": 4, "referencedBy": by, "readBy": by, "linkedFrom": []}])
    );
    assert_eq!(
        said("acme/Robot-3B"),
        json!([{"path": robot, "kind": "safetensors", "sizeBytes": 95, "files": 2, "referencedBy": [], "readBy": [], "linkedFrom": []}]),
        "negative: a folder of a GGUF is no model by itself"
    );
    let closed = app.models_dir().join(robot).join("more");
    std::fs::create_dir(&closed).unwrap();
    let may = |mode: u32| std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
    may(0o000);
    let (is_closed, row) = (std::fs::read_dir(&closed).is_err(), said("acme/Robot-3B")[0].clone());
    may(0o755);
    assert!(!is_closed || row.get("files").is_none(), "it does not read to the end, and its number is not said (#787): {row}");
    assert_eq!(row["path"], json!(robot), "the folder is said all the same");
    assert_eq!(said("other/Robot-3B"), json!([]), "negative: another supplier's");
    let called = |repo: &str| HubBrowser::of(&app).local_check(repo)["assemblies"].clone();
    assert_eq!(called("Systran/faster-whisper-small"), json!({"box:c0badcafe": "whisper-small (box)"}), "who reads it, in words");
    assert_eq!(called("acme/Robot-3B"), json!({}), "nobody reads it");
}

/// The page offers to delete a folder that a deletion takes, and no other (issue #772): one behind a link and one inside another model's folder are
/// refused there, and a repository without an author was given the folders of every author. A folder another place of the library leads to by a link
/// is the copy of a second model: its row says which.
#[test]
fn a_folder_the_page_may_delete_is_one_the_deletion_takes_and_says_who_leads_to_it() {
    let folder = TestFolder::new("hf-local-linked-folders");
    let app = TestApp::over(&folder.path, &[]);
    let at = |rel: &str| app.models_dir().join(rel);
    for rel in
        ["Tiny/acme/BF16", "Tiny/acme/F16", "Tiny/acme/F32", "Outer", "Outer/acme/BF16", "solo/unknown/BF16", "solo/acme/BF16"]
    {
        put(&app, &format!("{rel}/model.safetensors"), 90, 1_780_000_000);
    }
    put(&app, "loose.safetensors", 90, 1_780_000_000);
    std::fs::create_dir_all(at("Twin/acme/F32")).unwrap();
    for (link, to) in [
        ("Twin/acme/BF16", "Tiny/acme/BF16"),
        ("Twin/acme/F32/model.safetensors", "Tiny/acme/F32/model.safetensors"),
        ("Tiny/acme/F16/same.safetensors", "Tiny/acme/F16/model.safetensors"),
        ("Alias", "solo"),
    ] {
        std::os::unix::fs::symlink(at(to), at(link)).unwrap();
    }
    let offered = |repo: &str| -> Vec<(String, Value)> {
        let said = HubBrowser::of(&app).local_check(repo)["folders"].clone();
        said.as_array().unwrap().iter().map(|row| (Coerce::text(row.get("path")), row["linkedFrom"].clone())).collect()
    };
    let row = |path: &str, from: &[&str]| (path.to_string(), json!(from));
    let tiny = [
        row("Tiny/acme/BF16", &["Twin/acme/BF16"]),
        row("Tiny/acme/F16", &[]),
        row("Tiny/acme/F32", &["Twin/acme/F32/model.safetensors"]),
    ];
    assert_eq!(offered("acme/Tiny"), tiny, "a link inside the folder itself is a part of it");
    let twin = [row("Twin/acme/F32", &[])];
    assert_eq!(offered("acme/Twin"), twin, "a folder of links goes with its links; one that is a link does not");
    let solo = [row("solo/unknown/BF16", &["Alias/unknown/BF16"])];
    assert_eq!(offered("solo"), solo, "a repository without an author has a folder of its own, beside acme's");
    for repo in ["acme/Alias", "acme/Outer", "acme/loose.safetensors"] {
        assert!(offered(repo).is_empty(), "{repo}: {:?}", offered(repo));
    }
    let delete = |files: &[String]| crate::models::gc::ModelGc::of(&app).delete(&json!({"files": files}));
    for path in ["Twin/acme/BF16", "Alias/acme/BF16", "Outer/acme/BF16", ""] {
        assert_eq!(delete(&[path.to_string()]).unwrap_err().status, 400, "{path}: not offered, for it is refused");
    }
    let all: Vec<String> = [&tiny[..], &twin, &solo].into_iter().flatten().map(|(path, _)| path.clone()).collect();
    let said = delete(&all).unwrap();
    assert_eq!((&said["ok"], &said["deleted"]), (&json!(true), &json!(all)), "each of the offered goes: {said}");
}

/// While the settings are unread nobody can say who reads a folder either, and the row does not say that nobody does.
#[test]
fn a_folder_of_a_caravan_with_unread_settings_has_readers_nobody_knows() {
    let folder = TestFolder::new("hf-local-folders-unread");
    let app = TestApp::over(&folder.path, &[]);
    put(&app, "Tiny/acme/BF16/model.safetensors", 90, 1_780_000_000);
    let row = |app: &App| HubBrowser::of(app).local_check("acme/Tiny")["folders"][0].clone();
    assert_eq!((&row(&app)["referencedBy"], &row(&app)["readBy"]), (&json!([]), &json!([])), "negative: they read");
    let settings = app.admin.store().path().to_path_buf();
    drop(app);
    std::fs::write(settings, "{").unwrap();
    let app = TestApp::over(&folder.path, &[]);
    assert!(app.admin.store().unread().is_some());
    assert_eq!((&row(&app)["referencedBy"], &row(&app)["readBy"]), (&Value::Null, &Value::Null));
}

#[test]
fn libraries_say_this_repositorys_ggufs_with_one_entry_per_library_that_holds_it() {
    let library = |id: &str, name: &str, state: &str, files: &[(&str, i64, i64)]| {
        let files: Vec<Value> =
            files.iter().map(|(path, size, mtime)| json!({"path": path, "size": size, "mtime": mtime})).collect();
        json!({"id": id, "name": name, "state": state, "path": format!("/mnt/{id}"), "files": files})
    };
    let libraries = [
        library(
            "lib-a",
            "lama-caravan-models",
            "ok",
            &[
                ("gemma-4-31B-it-GGUF/unsloth/Q5_K_M/gemma-4-31B-it-Q5_K_M.gguf", 20_200, 1_780_000_000),
                ("gemma-4-31B-it-GGUF/unsloth/default/mmproj-BF16.gguf", 1_100, 1_780_000_001),
                ("gemma-4-31B-it-GGUF/unsloth/Q8_0/gemma-4-31B-it-Q8_0.gguf", 34_000, 1_780_000_002),
                ("gemma-4-31B-it-GGUF/unsloth/Q8_0/README.md", 5, 1_780_000_003),
                ("gemma-4-31B-it-GGUF/bartowski/Q4_K_M/gemma-4-31B-it-Q4_K_M.gguf", 17_000, 1_780_000_004),
                ("gemma-4-31B-it-GGUF-extra/unsloth/Q4_K_M/x.gguf", 1, 1_780_000_005),
                ("gemma-4-31B-it-GGUF/unsloth-extra/Q4_K_M/y.gguf", 1, 1_780_000_008),
                ("solo-model/Q4_K_M/solo-Q4_K_M.gguf", 9, 1_780_000_006),
            ],
        ),
        library(
            "lib-b",
            "second-shelf",
            "read-only",
            &[("gemma-4-31B-it-GGUF/unsloth/Q8_0/gemma-4-31B-it-Q8_0.gguf", 34_000, 1_770_000_000)],
        ),
        library(
            "lib-c",
            "unplugged",
            "unavailable",
            &[("gemma-4-31B-it-GGUF/unsloth/Q4_K_S/gemma-4-31B-it-Q4_K_S.gguf", 16_000, 1_780_000_007)],
        ),
    ];
    let locations = Locations::new(&libraries, "/h");
    let found = HubBrowser::library_files(&locations, "gemma-4-31B-it-GGUF/unsloth/", &WeightFormats::own());
    let keys: Vec<&String> = found.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        ["gemma-4-31B-it-Q5_K_M.gguf", "gemma-4-31B-it-Q8_0.gguf", "mmproj-BF16.gguf"],
        "GGUF only; no other author, no folder that only begins the same; nothing of a library that is not there"
    );
    assert_eq!(
        found["gemma-4-31B-it-Q5_K_M.gguf"],
        json!([{"store": {"id": "lib-a", "name": "lama-caravan-models"}, "path": "gemma-4-31B-it-GGUF/unsloth/Q5_K_M/gemma-4-31B-it-Q5_K_M.gguf",
            "size": 20_200, "mtime": 1_780_000_000}])
    );
    let shelves: Vec<&Value> =
        found["gemma-4-31B-it-Q8_0.gguf"].as_array().unwrap().iter().map(|copy| &copy["store"]["name"]).collect();
    assert_eq!(shelves, [&json!("lama-caravan-models"), &json!("second-shelf")], "a read-only library reads too");
    let solo = HubBrowser::library_files(&locations, "solo-model/", &WeightFormats::own());
    assert_eq!(
        solo.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["solo-Q4_K_M.gguf"],
        "a repository with no author is the model's folder"
    );
}

/// What the page asks about before it deletes (#762): every copy of a name by its own path, with its size, who loses something when it goes
/// and who of them reads it now. The page's own door of before took the copies of every quant while its question named one file, and asked
/// nobody who names them.
#[test]
fn every_copy_of_a_name_is_said_with_the_assemblies_that_name_it() {
    let folder = TestFolder::new("hf-local-copies");
    let now = 8_640_000;
    let app = TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(now));
    put(&app, "M/a/Q4/twin.gguf", 10, 1_780_000_000);
    put(&app, "M/a/Q8/twin.gguf", 20, 1_780_200_000);
    put(&app, "M/a/Q8/big-00001-of-00002.gguf", 30, 1_780_000_000);
    put(&app, "M/a/Q8/big-00002-of-00002.gguf", 40, 1_780_000_000);
    std::os::unix::fs::symlink("nowhere.gguf", app.models_dir().join("M/a/Q4/dead.gguf")).unwrap();
    let slot = |id: &str, config: Value| json!({"id": id, "hostId": "box", "config": config});
    app.admin.saving(|doc| {
        doc.insert(
            "topology".into(),
            json!({
                "serverSlots": {
                    "c3f9a02b1": slot("c3f9a02b1", json!({"MODEL_FILE": "N/n.gguf", "MMPROJ_FILE": "M/a/Q8/twin.gguf"})),
                    "c0badcafe": slot("c0badcafe", json!({"MODEL_FILE": "M/a/Q8/big-00001-of-00002.gguf"})),
                },
                "hosts": {"box": {"lastSeen": now, "llamaNodes": [
                    {"id": "c3f9a02b1", "running": true}, {"id": "c0badcafe", "running": false, "phase": "stopped"},
                ]}},
            }),
        );
    });
    let got = HubBrowser::of(&app).local_check("a/M");
    let copies = |name: &str| -> Vec<Value> {
        let row = |copy: &Value| json!([copy["path"], copy["sizeBytes"], copy["referencedBy"], copy["readBy"]]);
        got["localFiles"][name]["copies"].as_array().unwrap().iter().map(row).collect()
    };
    let copy = |path: &str, size: Value, by: Value, read_by: Value| json!([path, size, by, read_by]);
    assert_eq!(
        copies("twin.gguf"),
        [
            copy("M/a/Q4/twin.gguf", json!(10), json!([]), json!([])),
            copy("M/a/Q8/twin.gguf", json!(20), json!(["box:c3f9a02b1"]), json!(["box:c3f9a02b1"])),
        ],
        "the name's row is one file, and its deletion takes two"
    );
    assert_eq!(
        copies("big-00002-of-00002.gguf"),
        [copy("M/a/Q8/big-00002-of-00002.gguf", json!(40), json!(["box:c0badcafe"]), json!([]))],
        "a part is its model's: the assembly names the first, and it does not read now"
    );
    assert_eq!(
        copies("dead.gguf"),
        [copy("M/a/Q4/dead.gguf", json!("nowhere.gguf".len()), json!([]), json!([]))],
        "a link goes as a link, so it frees what a link weighs"
    );
}

/// Two files of one name are told apart by their copies (issue #772): each says the size and the day of its own file and the sum a check read
/// in it. A copy that is a link says the file's, not the link's; a link to nothing says none.
#[test]
fn a_copy_says_what_tells_it_from_a_namesake() {
    let (_folder, app) = local_stand("copy-traits");
    put(&app, "M/a/full/unet.gguf", 300, 1_780_000_000);
    put(&app, "elsewhere/kept.gguf", 200, 1_780_200_000);
    std::fs::create_dir_all(app.models_dir().join("M/a/small")).unwrap();
    std::os::unix::fs::symlink(app.models_dir().join("elsewhere/kept.gguf"), app.models_dir().join("M/a/small/unet.gguf"))
        .unwrap();
    std::fs::create_dir_all(app.models_dir().join("M/a/tiny")).unwrap();
    std::os::unix::fs::symlink("nowhere", app.models_dir().join("M/a/tiny/unet.gguf")).unwrap();
    let read = app.models_dir().join("M/a/full/unet.gguf");
    let stamp = crate::models::verify::FileStamp::of(&read).unwrap();
    crate::models::verify::CopyProofs::of(&app).keep(&read, "ab12", stamp);
    let got = HubBrowser::of(&app).local_check("a/M");
    let said: Vec<Value> = got["localFiles"]["unet.gguf"]["copies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|copy| json!([copy["path"], copy["size"], copy["mtime"], copy["sha256"]]))
        .collect();
    assert_eq!(
        said,
        [
            json!(["M/a/full/unet.gguf", 300, 1_780_000_000, "ab12"]),
            json!(["M/a/small/unet.gguf", 200, 1_780_200_000, null]),
            json!(["M/a/tiny/unet.gguf", null, null, null]),
        ]
    );
}

#[test]
fn saving_a_token_forgets_what_the_hub_said_for_a_new_token_sees_other_things() {
    let folder = TestFolder::new("hf-token-memory");
    let hub = two_faced_hub();
    let app = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", hub.address())]);
    let save = |token: &str| RouteCall::post(&app, &HfRoutes::ROUTES, "/api/hf/token", json!({"token": token}));
    save("first-token-value");
    HubBrowser::of(&app).request("models/gated/tree/main", false);
    save("second-token-value");
    HubBrowser::of(&app).request("models/gated/tree/main", false);
    let asked = hub.asked();
    assert_eq!(asked.len(), 2, "both tokens have the same mark in the memory's key: only the forgetting tells them apart");
    assert!(asked[1].contains("Authorization: Bearer second-token-value\r\n"), "{}", asked[1]);
}

#[test]
fn a_saved_token_is_never_said_back_whole() {
    let (_folder, _hub, app) = stand("token-masked", Vec::new());
    let said = |target: &str, body: Value| RouteCall::post(&app, &HfRoutes::ROUTES, target, body).1;
    assert_eq!(RouteCall::get(&app, &HfRoutes::ROUTES, "/api/hf/token").1, json!({"ok": true, "set": false, "masked": ""}));
    assert_eq!(
        said("/api/hf/token", json!({"token": "  hf_abcdefgh1234  "})),
        json!({"ok": true, "set": true, "masked": "●●●●1234"})
    );
    assert_eq!(app.hf_token(), "hf_abcdefgh1234", "kept as it is, without the spaces around it");
    assert_eq!(
        RouteCall::get(&app, &HfRoutes::ROUTES, "/api/hf/token").1,
        json!({"ok": true, "set": true, "masked": "●●●●1234"})
    );
    assert_eq!(
        said("/api/hf/token", json!({"token": "short"})),
        json!({"ok": true, "set": true, "masked": "set"}),
        "too short to show four letters of"
    );
}

#[test]
fn a_model_tree_says_the_quantizations_of_a_repository_and_of_its_base_and_never_itself() {
    let quantized = |id: &str, tags: Value| json!({"id": id, "downloads": 5, "likes": 2, "tags": tags});
    let filter = "/api/models?filter=base_model%3Aquantized%3A";
    let rows = vec![
        TestHub::json(&format!("{filter}org/q-GGUF"), &json!([])),
        TestHub::json(
            "/api/models/org/q-GGUF",
            &json!({"id": "org/q-GGUF", "tags": ["gguf", 7, "base_model:quantized:org/base"]}),
        ),
        TestHub::json(
            &format!("{filter}org/base"),
            &json!([
                quantized("org/q-GGUF", json!(["gguf"])),
                quantized("other/base-NVFP4", json!(["safetensors"])),
                {"id": "", "downloads": 9},
                {"id": "third/base-GGUF"}
            ]),
        ),
    ];
    let (_folder, hub, app) = stand("tree", rows);
    let got = HubBrowser::of(&app).model_tree("org/q-GGUF");
    assert_eq!(got["base"], json!("org/base"));
    assert_eq!(got["quantizations"], json!([]));
    assert_eq!(
        got["siblings"],
        json!([
            {"id": "other/base-NVFP4", "downloads": 5, "likes": 2, "format": "NVFP4"},
            {"id": "third/base-GGUF", "downloads": 0, "likes": 0, "format": "GGUF"}
        ]),
        "not this repository, and no record with no id"
    );
    assert_eq!(hub.targets()[0], "/api/models?filter=base_model%3Aquantized%3Aorg/q-GGUF&sort=downloads&direction=-1&limit=30");
}

#[test]
fn a_repository_that_is_its_own_base_or_cannot_be_read_asks_for_no_siblings() {
    let rows = vec![
        TestHub::json("/api/models?filter=", &json!([])),
        TestHub::json("/api/models/org/self", &json!({"tags": ["base_model:quantized:ORG/SELF"]})),
        TestHub::refused("/api/models/org/gone", "404 Not Found"),
    ];
    let (_folder, hub, app) = stand("tree-self", rows);
    let selfish = HubBrowser::of(&app).model_tree("org/self");
    assert_eq!((&selfish["base"], &selfish["siblings"]), (&json!("ORG/SELF"), &json!([])));
    assert_eq!(hub.targets().len(), 2);
    let gone = HubBrowser::of(&app).model_tree("org/gone");
    assert_eq!((&gone["ok"], &gone["base"], &gone["siblings"]), (&json!(true), &json!(""), &json!([])));
    assert_eq!(HubBrowser::of(&app).model_tree("no-slash"), json!({"ok": false, "error": "invalid repo id"}));
}

#[test]
fn a_tree_rows_badge_goes_by_its_library_and_tags_before_its_name() {
    for (item, want) in [
        (json!({"id": "CodeFault/x-NVFP4-GGUF", "tags": ["gguf"]}), "GGUF"),
        (json!({"id": "a/x-NVFP4", "library_name": "llama.cpp"}), "GGUF"),
        (json!({"id": "a/x-NVFP4", "tags": ["mlx"]}), "MLX"),
        (json!({"id": "a/x", "library_name": "onnx"}), "ONNX"),
        (json!({"id": "a/x", "tags": ["awq", "safetensors"]}), "AWQ"),
        (json!({"id": "a/x-gptq"}), "GPTQ"),
        (json!({"id": "a/x-GGUF"}), "GGUF"),
        (json!({"id": "a/x-gguf-v2"}), "GGUF"),
        (json!({"id": "a/x", "tags": ["safetensors"]}), "SAFETENSORS"),
        (json!({"id": "a/x"}), ""),
    ] {
        assert_eq!(HubBrowser::tree_item_format(&item), want, "{item}");
    }
}

#[test]
fn basalt_packs_are_downloadable_model_quants_instead_of_safetensors_sidecars() {
    let repo = "jesdga/Qwen3.8-Basalt";
    let (_folder, _hub, app) =
        stand("basalt", vec![TestHub::tree(repo, vec![TestHub::lfs("Qwen3.8-FN-UD-IQ1_S.basalt", 70, &sha(1))])]);
    let answer = HubBrowser::of(&app).list_files(repo);
    let files = answer["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["kind"], json!("model"));
    // The pack's name carries the UD- variant: the label keeps it (issue #217) — UD-IQ1_S and IQ1_S are different quants.
    assert_eq!(files[0]["quant"], json!("UD-IQ1_S"));
}

#[test]
fn a_downloaded_basalt_is_on_disk_the_same_as_a_gguf() {
    let (_folder, app) = local_stand("basalt");
    put(&app, "Qwen3.8-FN/jesdga/IQ1_S/Qwen3.8-FN-UD-IQ1_S.basalt", 700, 1_780_100_000);
    put(&app, "Qwen3.8-FN/jesdga/Q4_K_M/Qwen3.8-FN-Q4_K_M.gguf", 900, 1_780_000_000);
    put(&app, "Qwen3.8-FN/jesdga/IQ1_S/notes.txt", 3, 1_780_000_000);
    let got = HubBrowser::of(&app).local_check("jesdga/Qwen3.8-FN");
    assert_eq!(
        got["localNames"],
        json!(["Qwen3.8-FN-Q4_K_M.gguf", "Qwen3.8-FN-UD-IQ1_S.basalt"]),
        "the basalt is named beside the gguf; a text file is not a weight"
    );
    let row = &got["localFiles"]["Qwen3.8-FN-UD-IQ1_S.basalt"];
    assert_eq!(row["size"], json!(700));
    assert_eq!(row["mtime"], json!(1_780_100_000));
}

#[test]
fn libraries_say_a_basalt_copy_the_same_as_a_gguf() {
    let libraries = [json!({"id": "lib-a", "name": "shelf", "state": "ok", "path": "/mnt/lib-a", "files": [
        {"path": "M/a/IQ1_S/x.basalt", "size": 7, "mtime": 1_780_000_000},
        {"path": "M/a/Q4/x.gguf", "size": 9, "mtime": 1_780_000_001},
        {"path": "M/a/IQ1_S/notes.txt", "size": 3, "mtime": 1_780_000_002}
    ]})];
    let locations = Locations::new(&libraries, "/h");
    let found = HubBrowser::library_files(&locations, "M/a/", &catalog_formats());
    let keys: Vec<&String> = found.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["x.basalt", "x.gguf"], "the basalt copy is said beside the gguf; a text file is not");
    let told_none = HubBrowser::library_files(&locations, "M/a/", &WeightFormats::own());
    assert_eq!(
        told_none.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["x.gguf"],
        "negative (#435): the ending is the package's word, not the program's — with none declared, a pack is no weight file"
    );
}

/// The formats of one weight file the catalog's packages declare (#435): basalt's pack among them.
fn catalog_formats() -> WeightFormats {
    let defaults = crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() };
    crate::domain::runner::RunnerRegistry::new(&defaults).unwrap().weight_formats()
}

/// Step-Audio-2-mini's repository as the hub lists it (issue #338): the thinker's safetensors, and its second stage, Token2Wav, in
/// `token2wav/` — `.pt` and `.onnx` — beside a `.bin` copy of the weights at the top and a folder that only begins with the same word.
fn step_audio_tree() -> Vec<Value> {
    vec![
        TestHub::folder("token2wav"),
        TestHub::plain("config.json", 3000, &git(1)),
        TestHub::plain("README.md", 9000, &git(2)),
        TestHub::lfs("model-00001-of-00002.safetensors", 5_000_000_000, &sha(1)),
        TestHub::lfs("model-00002-of-00002.safetensors", 4_000_000_000, &sha(2)),
        TestHub::plain("model.safetensors.index.json", 60_000, &git(3)),
        TestHub::lfs("pytorch_model.bin", 9_000_000_000, &sha(3)),
        TestHub::lfs("token2wav/campplus.onnx", 28_000_000, &sha(4)),
        TestHub::lfs("token2wav/flow.pt", 450_000_000, &sha(5)),
        TestHub::plain("token2wav/flow.yaml", 2000, &git(4)),
        TestHub::lfs("token2wav/hift.pt", 83_000_000, &sha(6)),
        TestHub::lfs("token2wav/speech_tokenizer_v2_25hz.onnx", 500_000_000, &sha(7)),
        TestHub::plain("token2wav/README.md", 700, &git(5)),
        TestHub::lfs("token2wav/assets/default_male.wav", 300_000, &sha(8)),
        TestHub::lfs("token2wav_old/hift.pt", 83_000_000, &sha(9)),
    ]
}

/// The listing of that repository, its config.json saying `model_type` (none: the hub has no config.json to give).
fn step_audio_listing(name: &str, model_type: Option<&str>) -> Value {
    let repo = "stepfun-ai/Step-Audio-2-mini";
    let mut rows = vec![TestHub::tree(repo, step_audio_tree())];
    if let Some(model_type) = model_type {
        rows.push(TestHub::config(repo, &json!({"model_type": model_type, "torch_dtype": "bfloat16"})));
    }
    let (_folder, _hub, app) = stand(name, rows);
    HubBrowser::of(&app).list_files(repo)
}

const STEP_AUDIO_FOLDER: [&str; 7] = [
    "token2wav/README.md",
    "token2wav/assets/default_male.wav",
    "token2wav/campplus.onnx",
    "token2wav/flow.pt",
    "token2wav/flow.yaml",
    "token2wav/hift.pt",
    "token2wav/speech_tokenizer_v2_25hz.onnx",
];

#[test]
fn the_plan_takes_whole_the_folders_the_checkpoints_engine_reads_beside_its_weights() {
    let got = step_audio_listing("token2wav", Some("step_audio_2"));
    let (plan, other) = (by_path(got["safetensors"].get("files")), by_path(got.get("otherFiles")));
    for path in STEP_AUDIO_FOLDER {
        assert!(plan.contains_key(path), "{path}: the package of step_audio_2 names token2wav/, and the plan takes it whole");
        assert!(!other.contains_key(path), "{path}: in the plan, so never grey too");
    }
    assert_eq!(
        names(&other),
        ["README.md", "pytorch_model.bin", "token2wav_old/hift.pt"],
        "out of the named folder the rule is as before: a .bin beside safetensors is a copy of the weights, and a folder that only \
         begins with the name is another folder"
    );
    assert!(got.get("otherWeights").is_none(), "#483: beside a checkpoint the rule of its folders and its copies is as before");
    let folder_size: i64 = STEP_AUDIO_FOLDER.iter().map(|path| Coerce::whole(plan[*path].get("size"))).sum();
    assert_eq!(
        got["safetensors"]["totalSize"],
        json!(5_000_000_000_i64 + 4_000_000_000 + 60_000 + 3000 + folder_size),
        "the plan's size counts the folder"
    );
    assert_eq!(got["safetensors"]["format"], json!("BF16"), "the config read for the folders is the one the badge reads");
}

#[test]
fn a_checkpoint_whose_engine_names_no_folder_or_no_engine_or_no_config_keeps_the_plan_it_had() {
    let before = [
        "config.json",
        "model-00001-of-00002.safetensors",
        "model-00002-of-00002.safetensors",
        "model.safetensors.index.json",
        "token2wav/assets/default_male.wav",
        "token2wav/flow.yaml",
    ];
    for (name, model_type, whose) in [
        ("token2wav-qwen", Some("qwen3_omni_moe"), "a package that says no checkpoint_folders"),
        ("token2wav-nobody", Some("llama"), "a model_type no package claims"),
        ("token2wav-noconfig", None, "a config.json the hub does not give"),
    ] {
        let got = step_audio_listing(name, model_type);
        assert_eq!(names(&by_path(got["safetensors"].get("files"))), before, "{whose}: the plan of before the field");
        let other = by_path(got.get("otherFiles"));
        for path in ["token2wav/campplus.onnx", "token2wav/flow.pt", "token2wav/README.md"] {
            assert!(other.contains_key(path), "{whose}: {path} is grey, as before");
        }
    }
}

#[test]
fn a_checkpoint_plan_reads_the_folders_its_packages_declare() {
    let (_folder, app) = local_stand("checkpoint-folders");
    assert_eq!(app.runners.checkpoint_folders_for("step_audio_2"), ["token2wav"]);
    assert!(app.runners.checkpoint_folders_for("qwen3_omni_moe").is_empty());
    assert!(app.runners.checkpoint_folders_for("llama").is_empty(), "a type nobody claims adds no folders");
    assert!(app.runners.checkpoint_folders_for("").is_empty(), "no type said adds no folders");
}

#[test]
fn a_folder_inside_a_checkpoint_is_no_model_of_the_library() {
    let (_folder, app) = local_stand("token2wav");
    for rel in [
        "Step-Audio-2-mini/stepfun-ai/SAFETENSORS/config.json",
        "Step-Audio-2-mini/stepfun-ai/SAFETENSORS/model-00001-of-00002.safetensors",
        "Step-Audio-2-mini/stepfun-ai/SAFETENSORS/token2wav/flow.pt",
        "Step-Audio-2-mini/stepfun-ai/SAFETENSORS/token2wav/campplus.onnx",
        "Step-Audio-2-mini/stepfun-ai/SAFETENSORS/token2wav/flow.yaml",
    ] {
        put(&app, rel, 4, 1_780_000_000);
    }
    let dirs = ModelArtifacts::dirs(&app.models_dir(), &rules::TableFolders::none());
    assert_eq!(
        dirs,
        [("Step-Audio-2-mini/stepfun-ai/SAFETENSORS".to_string(), "safetensors".to_string())],
        "one model, its folder outermost"
    );
    assert_eq!(HubBrowser::of(&app).local_check("stepfun-ai/Step-Audio-2-mini")["checkpointFolders"], json!(["SAFETENSORS"]));
}

/// The repository of the live acceptance of #483 (unsloth/Qwen4-35B-A3B-GGUF, its tree on the hub on 2026-12-06), cut to one quant of
/// its models: beside its GGUF files it keeps the Engram tables a set reads, each a GGUF named `.gguf_file` so that nothing takes it for
/// a model, and the importance matrix of its quants the same way. The ten files that are no GGUF weigh 89 991 224 168 bytes: the page
/// drew them as «Прочие файлы · 10 · 83.8 GB», the Engram tables folded away with the licence.
fn engram_tree() -> Vec<Value> {
    vec![
        TestHub::folder("UD-Q4_K_M"),
        TestHub::folder("engram"),
        TestHub::plain(".gitattributes", 9239, &git(1)),
        TestHub::plain("LICENSE", 11544, &git(2)),
        TestHub::lfs("MTP/mtp-Qwen4-35B-A3B-Q8_0.gguf", 2_006_805_984, &sha(1)),
        TestHub::plain("README.md", 16223, &git(3)),
        TestHub::lfs("UD-Q4_K_M/Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf", 23_664_328_800, &sha(2)),
        TestHub::lfs("UD-Q4_K_M/Qwen4-35B-A3B-UD-Q4_K_M-00002-of-00002.gguf", 11_520_258_240, &sha(3)),
        TestHub::lfs("engram/Qwen4-35B-A3B-engram-BF16.gguf_file", 40_960_917_696, &sha(4)),
        TestHub::lfs("engram/Qwen4-35B-A3B-engram-IQ4_NL.gguf_file", 11_520_258_240, &sha(5)),
        TestHub::lfs("engram/Qwen4-35B-A3B-engram-Q5_1.gguf_file", 15_360_344_256, &sha(6)),
        TestHub::lfs("engram/Qwen4-35B-A3B-engram-Q8_0.gguf_file", 21_760_487_616, &sha(7)),
        TestHub::plain("engram/README.md", 5020, &git(4)),
        TestHub::plain("engram/set_split.py", 350, &git(5)),
        TestHub::lfs("imatrix_unsloth.gguf_file", 389_173_984, &sha(8)),
    ]
}

/// A listing's rows by path, in the order the answer gives them.
fn order(rows: Option<&Value>) -> Vec<String> {
    rows.and_then(Value::as_array).into_iter().flatten().map(|row| Coerce::text(row.get("path"))).collect()
}

/// Issue #483, the repository of the live acceptance: its Engram tables and its importance matrix are weights of a format the caravan does
/// not read, and they stand on the card to be downloaded — the folded grey list kept them with the licence, without a box to tick. What
/// the caravan reads is what it was: the same GGUF rows, and no file of another format among them.
#[test]
fn the_engram_tables_of_the_live_repository_stand_to_be_downloaded_and_only_the_repositorys_own_files_stay_grey() {
    let repo = "unsloth/Qwen4-35B-A3B-GGUF";
    let (_folder, hub, app) = stand("engram-tables", vec![TestHub::tree(repo, engram_tree())]);
    let got = HubBrowser::of(&app).list_files(repo);
    assert_eq!(
        names(&by_path(got.get("files"))),
        [
            "MTP/mtp-Qwen4-35B-A3B-Q8_0.gguf",
            "UD-Q4_K_M/Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf",
            "UD-Q4_K_M/Qwen4-35B-A3B-UD-Q4_K_M-00002-of-00002.gguf"
        ],
        "the files the caravan reads are the GGUF ones, as before"
    );
    assert_eq!(
        order(got.get("otherWeights")),
        [
            "imatrix_unsloth.gguf_file",
            "engram/Qwen4-35B-A3B-engram-BF16.gguf_file",
            "engram/Qwen4-35B-A3B-engram-IQ4_NL.gguf_file",
            "engram/Qwen4-35B-A3B-engram-Q5_1.gguf_file",
            "engram/Qwen4-35B-A3B-engram-Q8_0.gguf_file"
        ],
        "the weights of another format, by the name's lower case, as the grey list goes"
    );
    assert_eq!(
        order(got.get("otherFiles")),
        [".gitattributes", "LICENSE", "README.md", "engram/README.md", "engram/set_split.py"],
        "the repository's own files, its documents and its script stay grey"
    );
    let weights = by_path(got.get("otherWeights"));
    let table = &weights["engram/Qwen4-35B-A3B-engram-BF16.gguf_file"];
    assert_eq!(
        (&table["name"], &table["size"]),
        (&json!("Qwen4-35B-A3B-engram-BF16.gguf_file"), &json!(40_960_917_696_i64)),
        "a row says its name apart from its path, and its size"
    );
    assert_eq!(digest(table), (sha(4), String::new(), false), "and the hub's sha256, which a check compares");
    let weighed: i64 =
        weights.values().chain(by_path(got.get("otherFiles")).values()).map(|row| Coerce::whole(row.get("size"))).sum();
    assert_eq!(weighed, 89_991_224_168, "the ten files of the grey group of before, every one in one place");
    assert!(got.get("safetensors").is_none(), "no checkpoint");
    assert!(hub.targets().iter().all(|target| !target.contains("config.json")), "and no config to read");
}

/// Issue #483, the rule: a weight of another format is named by a format's word as the ending of its name — a framework's with a tail or
/// without one, the caravan's own only with a tail, since as it stands the caravan reads it. A word inside a longer ending is another
/// word, and a format no list knows names no weight.
#[test]
fn a_weight_of_another_format_is_named_by_the_ending_of_its_name_and_a_word_inside_another_ending_is_none() {
    let weights = OtherWeights::of(&WeightFormats::of(["gguf", "pack"]));
    for name in [
        "Qwen4-35B-A3B-engram-BF16.gguf_file",
        "IMATRIX_UNSLOTH.GGUF_FILE",
        "model.Q8_0.gguf-split-a",
        "model.onnx",
        "model.onnx_data",
        "pytorch_model.bin",
        "flow.pt",
        "consolidated.pth",
        "tf_model.h5",
        "flax_model.msgpack",
        "last.ckpt",
        "model.tflite",
        "model.safetensors_old",
        "model.pack_file",
    ] {
        assert!(weights.holds(name), "{name}");
    }
    for (name, why) in [
        ("model.gguf", "the caravan reads it: a row of `files`"),
        ("model.pack", "a package declares it: a row of `files`"),
        ("model.safetensors", "a checkpoint's weights: its plan"),
        ("kernel.ptx", "a word inside a longer ending"),
        ("x.binary", "a word inside a longer ending"),
        ("x.ggufx", "a word inside a longer ending"),
        ("x.gguf.part", "the last ending is the one read"),
        ("Qwen4-35B-A3B-Balanced.strata", "a format no list knows"),
        ("table.ninfer", "a format no list knows"),
        ("demo.mp4", "no weight"),
        ("llama-ubuntu-x64.zip", "no weight"),
        ("imatrix.dat", "no weight"),
        ("config.json", "no weight"),
        ("set_split.py", "no weight"),
        ("gguf_file", "no ending at all"),
        (".bin", "a dotfile, no file of a format"),
    ] {
        assert!(!weights.holds(name), "negative: {name}: {why}");
    }
    let told_none = OtherWeights::of(&WeightFormats::own());
    assert!(!told_none.holds("model.pack_file"), "negative: a word no package declares is no format of the caravan's");
}

/// Issue #483: what stays grey in a repository of GGUF files — its own files, its pictures and documents, its config and tokenizer, its
/// demo and its archives, and a file of a format no list knows. Nothing of it is offered as a weight.
#[test]
fn the_repositorys_own_files_its_documents_and_files_of_no_known_format_stay_grey_and_no_weight_is_offered() {
    let tree = vec![
        TestHub::plain(".gitattributes", 1600, &git(1)),
        TestHub::plain("LICENSE", 10_596, &git(2)),
        TestHub::plain("README.md", 2913, &git(3)),
        TestHub::lfs("assets/banner.png", 309_501, &sha(1)),
        TestHub::plain("config.json", 700, &git(4)),
        TestHub::lfs("tokenizer.json", 13_305_274, &sha(2)),
        TestHub::lfs("demo.mp4", 3_941_647, &sha(3)),
        TestHub::lfs("runners/llama-ubuntu-x64.zip", 13_241_089, &sha(4)),
        TestHub::lfs("Model-Compact.strata", 11_487_232_000, &sha(5)),
        TestHub::lfs("Model-Q4_K_M.gguf", 4000, &sha(6)),
    ];
    let (_folder, _hub, app) = stand("own-files", vec![TestHub::tree("acme/Model-GGUF", tree)]);
    let got = HubBrowser::of(&app).list_files("acme/Model-GGUF");
    assert_eq!(names(&by_path(got.get("files"))), ["Model-Q4_K_M.gguf"]);
    assert_eq!(
        order(got.get("otherFiles")),
        [
            ".gitattributes",
            "assets/banner.png",
            "config.json",
            "demo.mp4",
            "LICENSE",
            "runners/llama-ubuntu-x64.zip",
            "Model-Compact.strata",
            "README.md",
            "tokenizer.json"
        ],
        "every one grey, by the name's lower case"
    );
    assert!(got.get("otherWeights").is_none(), "no weight of another format: no key, and the page draws no group");
}

/// Issue #483, an empty group: a repository whose every file the caravan reads has no grey list and no weights of another format — no
/// key for either, as there was no grey key before, so the page draws neither group.
#[test]
fn a_repository_of_gguf_files_alone_has_neither_a_grey_list_nor_weights_of_another_format() {
    let tree = vec![TestHub::lfs("Model-Q4_K_M.gguf", 4000, &sha(1)), TestHub::lfs("mmproj-Model-f16.gguf", 900, &sha(2))];
    let (_folder, _hub, app) = stand("gguf-alone", vec![TestHub::tree("acme/Model-GGUF", tree)]);
    let got = HubBrowser::of(&app).list_files("acme/Model-GGUF");
    assert_eq!(by_path(got.get("files")).len(), 2);
    assert!(got.get("otherFiles").is_none() && got.get("otherWeights").is_none(), "{got}");
}
