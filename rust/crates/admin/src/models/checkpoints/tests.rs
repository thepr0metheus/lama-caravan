//! What the controller reads off its models folder. Above all `GET /api/models` and `GET /api/models/download`, which a scout fetches a model by: both read the
//! folder the configuration names. They once read `LLAMA_HOME/models`, the same place only while the configuration says so: in a container the list was empty and every
//! download a 404 for a file the picker had just offered.

use super::*;
use crate::tests::{TestApp, TestFolder};
use crate::web::Exchange;
use std::fs;
use std::io::{BufReader, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use wire::{Headers, Percent, RequestHead};

const MIB: usize = 1_048_576;

/// What a download answered: its status, its head as it was sent, and its bytes.
pub struct Answer {
    pub status: u16,
    pub head: String,
    pub body: Vec<u8>,
}

/// `GET /api/models/download` with this query.
pub fn asked(app: &App, query: &str) -> Answer {
    asked_with(app, query, Headers::new())
}

/// The same with these fields.
pub fn asked_with(app: &App, query: &str, headers: Headers) -> Answer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (server, _) = listener.accept().unwrap();
    let reader = std::thread::spawn(move || {
        let mut raw = Vec::new();
        client.read_to_end(&mut raw).unwrap();
        raw
    });
    let mut source = BufReader::new(server.try_clone().unwrap());
    let head = RequestHead { method: "GET".to_string(), target: format!("/api/models/download{query}"), headers };
    let mut exchange = Exchange::new(head, &mut source, &server, "127.0.0.1".to_string(), 0, "test");
    ModelCheckpoints::of(app).serve_file(&mut exchange).unwrap();
    drop(exchange);
    server.shutdown(Shutdown::Both).unwrap();
    let raw = reader.join().unwrap();
    let cut = raw.windows(4).position(|four| four == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(raw.get(..cut).unwrap()).into_owned();
    Answer { status: head.split_whitespace().nth(1).unwrap().parse().unwrap(), head, body: raw.get(cut + 4..).unwrap().to_vec() }
}

/// A download of `rel`, as a scout asks for it.
fn served(app: &App, rel: &str) -> Answer {
    asked(app, &format!("?path={}", Percent::encode_path(rel)))
}

pub fn put(root: &Path, rel: &str, size: usize, fill: u8) -> PathBuf {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![fill; size]).unwrap();
    path
}

/// A controller whose folder holds a model, its projector, a vocabulary, three small files and a name with spaces; and a file that lies only where the old code read.
fn shelf(name: &str) -> (TestFolder, std::sync::Arc<App>) {
    let folder = TestFolder::new(name);
    let home = folder.path.join("home");
    let app = TestApp::over(&folder.path, &[("LLAMA_HOME", home.to_str().unwrap())]);
    let models = app.models_dir();
    put(&models, "Qwen/unsloth/Q4_K_M/qwen-Q4_K_M.gguf", 3 * MIB, b'q');
    put(&models, "Qwen/unsloth/Q4_K_M/mmproj-F16.gguf", 2 * MIB, b'x');
    put(&models, "projectors/vision-projector.gguf", 2 * MIB, b'x');
    put(&models, "vocabs/ggml-vocab-llama.gguf", 2 * MIB, b'x');
    put(&models, "stubs/tiny.gguf", 1023, b'x');
    put(&models, "stubs/edge.gguf", 1024, b'x');
    put(&models, "stubs/small.gguf", 500_000, b'x');
    put(&models, "stubs/mid.gguf", 2_883_584, b'x');
    put(&models, "My Model/Q8_0/my model-Q8_0.gguf", 4 * MIB, b'm');
    put(&models, "notes/readme.txt", 5000, b'x');
    put(&home, "models/stale/only-here.gguf", 3 * MIB, b's');
    (folder, app)
}

fn paths_of(listing: &Value) -> Vec<String> {
    listing["models"].as_array().unwrap().iter().map(|row| row["path"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_list_is_of_the_configured_folder_and_of_its_models_alone() {
    let (_folder, app) = shelf("list");
    let listing = ModelCheckpoints::of(&app).gguf_models();
    assert_eq!((&listing["ok"], listing["modelsDir"].as_str()), (&json!(true), app.models_dir().to_str()));
    let paths = paths_of(&listing);
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted, "in order of their paths");
    assert_eq!(
        paths,
        [
            "My Model/Q8_0/my model-Q8_0.gguf",
            "Qwen/unsloth/Q4_K_M/qwen-Q4_K_M.gguf",
            "stubs/edge.gguf",
            "stubs/mid.gguf",
            "stubs/small.gguf",
        ],
        "no projector or vocabulary, no file under 1 KiB, nothing but .gguf, and nothing from under LLAMA_HOME/models"
    );
    let row = |path: &str| listing["models"].as_array().unwrap().iter().find(|row| row["path"] == path).unwrap().clone();
    assert_eq!(
        row("Qwen/unsloth/Q4_K_M/qwen-Q4_K_M.gguf"),
        json!({"path": "Qwen/unsloth/Q4_K_M/qwen-Q4_K_M.gguf", "name": "qwen-Q4_K_M.gguf", "sizeMiB": 3, "dir": "Qwen/unsloth/Q4_K_M"}),
        "the path from the folder, the name, the size, the folder it sits in"
    );
    assert_eq!(
        row("stubs/small.gguf")["sizeMiB"],
        json!(0),
        "half a MiB is listed with a size of 0, not dropped: only a file under 1 KiB is"
    );
    assert_eq!(row("stubs/mid.gguf")["sizeMiB"], json!(3), "sizes are rounded, not cut");
    assert_eq!(row("stubs/edge.gguf")["sizeMiB"], json!(0), "a file of 1 KiB exactly is a model");
}

#[test]
fn a_download_is_the_exact_bytes_and_says_what_they_are() {
    let (_folder, app) = shelf("bytes");
    let got = served(&app, "Qwen/unsloth/Q4_K_M/qwen-Q4_K_M.gguf");
    assert_eq!(got.status, 200);
    assert_eq!(got.body, vec![b'q'; 3 * MIB]);
    for field in [
        "Content-Type: application/octet-stream",
        "Content-Length: 3145728",
        "Content-Disposition: attachment; filename=\"qwen-Q4_K_M.gguf\"",
    ] {
        assert!(got.head.contains(field), "{field} in {}", got.head);
    }
    assert_eq!(
        served(&app, "My Model/Q8_0/my model-Q8_0.gguf").body,
        vec![b'm'; 4 * MIB],
        "a name with spaces reads back to the same file"
    );
}

#[test]
fn every_row_the_list_offers_can_be_downloaded() {
    let (_folder, app) = shelf("offers");
    let listing = ModelCheckpoints::of(&app).gguf_models();
    let models = app.models_dir();
    assert!(!paths_of(&listing).is_empty());
    for path in paths_of(&listing) {
        let got = served(&app, &path);
        assert_eq!((got.status, got.body.len() as u64), (200, fs::metadata(models.join(&path)).unwrap().len()), "{path}");
    }
}

#[test]
fn a_file_of_a_library_is_given_too_and_nothing_else_is_reached_that_way() {
    let (folder, app) = shelf("library");
    let library = folder.path.join("nas");
    put(&library, "Far/a/Q4/far.gguf", 3 * MIB, b'f');
    let registry = crate::models::stores::StoreRegistry::of(&app);
    assert!(registry.add(library.to_str().unwrap(), "NAS", true).is_ok());
    registry.statuses(false);
    let got = served(&app, "Far/a/Q4/far.gguf");
    assert_eq!((got.status, got.body.len()), (200, 3 * MIB), "a machine needs no mount of its own: {}", got.head);
    assert!(got.body.iter().all(|byte| *byte == b'f'));
    assert_eq!(served(&app, "Far/a/Q4/not-there.gguf").status, 404, "what a look did not find");
    assert_eq!(served(&app, "Far/a/../a/Q4/far.gguf").status, 404, "the path is a key, not a way to walk");
    let ours = served(&app, "stubs/tiny.gguf");
    assert_eq!((ours.status, ours.body.len()), (200, 1023), "the models folder as ever");
}

#[test]
fn a_download_refuses_what_it_should_not_give() {
    let (folder, app) = shelf("refuses");
    let models = app.models_dir();
    let statuses = |rel: &str| {
        let got = served(&app, rel);
        assert!(got.body.is_empty(), "{rel}: a refusal has no bytes");
        assert!(got.head.contains("Content-Length: 0"), "{rel}: and says so");
        got.status
    };
    let nothing = asked(&app, "");
    assert_eq!((nothing.status, nothing.body.len()), (400, 0), "no path");
    assert_eq!(statuses("   "), 400, "a blank path is no path");
    assert_eq!(statuses("Qwen/unsloth/Q4_K_M/not-there.gguf"), 404, "no such file");
    assert_eq!(statuses("Qwen/unsloth"), 404, "a folder is no file");
    assert_eq!(statuses("stale/only-here.gguf"), 404, "a file that lies only under LLAMA_HOME/models is not given");
    assert_eq!(
        statuses("../home/models/stale/only-here.gguf"),
        403,
        "a path that leaves the folder, though the file it names is there"
    );
    assert_eq!(statuses("Qwen/../../home/models/stale/only-here.gguf"), 403, "and through a folder inside it");
    assert_eq!(statuses("/etc/hosts"), 403, "an absolute path is outside it");
    std::os::unix::fs::symlink(folder.path.join("home/models/stale/only-here.gguf"), models.join("linked.gguf")).unwrap();
    assert_eq!(statuses("linked.gguf"), 403, "a link that leads out of it: a library is read by a scout from its own mount");
    std::os::unix::fs::symlink("nowhere.gguf", models.join("dead.gguf")).unwrap();
    assert_eq!(statuses("dead.gguf"), 404, "a link that leads nowhere");
    std::os::unix::fs::symlink("Qwen/unsloth/Q4_K_M/qwen-Q4_K_M.gguf", models.join("inside.gguf")).unwrap();
    assert_eq!(served(&app, "inside.gguf").body.len(), 3 * MIB, "negative: a link that stays inside is the file it names");
}

#[test]
fn the_folder_of_the_saved_configuration_is_read_over_the_default() {
    let folder = TestFolder::new("saved");
    let app = TestApp::over(&folder.path, &[]);
    let named = folder.path.join("named");
    put(&named, "Named/named.gguf", 2 * MIB, b'n');
    put(&app.paths.default_models_dir, "Default/default.gguf", 2 * MIB, b'd');
    fs::create_dir_all(app.paths.start_script.parent().unwrap()).unwrap();
    fs::write(
        &app.paths.start_script,
        format!("# BEGIN LLAMA CONFIG\nLLAMA_MODELS_DIR=\"{}\"\n# END LLAMA CONFIG\n", named.display()),
    )
    .unwrap();
    assert_eq!(paths_of(&ModelCheckpoints::of(&app).gguf_models()), ["Named/named.gguf"], "the list");
    assert_eq!(served(&app, "Named/named.gguf").body, vec![b'n'; 2 * MIB], "and the download");
    assert_eq!(served(&app, "Default/default.gguf").status, 404, "negative: the default is no part of it");
}

#[test]
fn a_folder_that_is_not_there_is_said_and_nothing_falls_back_on_the_other_one() {
    let folder = TestFolder::new("nowhere");
    let (home, nowhere) = (folder.path.join("home"), folder.path.join("nowhere"));
    put(&home, "models/stale/only-here.gguf", 3 * MIB, b's');
    let app =
        TestApp::over(&folder.path, &[("LLAMA_HOME", home.to_str().unwrap()), ("LLAMA_MODELS_DIR", nowhere.to_str().unwrap())]);
    assert_eq!(
        ModelCheckpoints::of(&app).gguf_models(),
        json!({"ok": false, "error": format!("models dir not found: {}", nowhere.display()), "models": []}),
        "the list says which folder was asked for"
    );
    assert_eq!(served(&app, "stale/only-here.gguf").status, 404, "and a download does not go to the other one");
}

#[test]
fn a_token_of_kv_cache_weighs_what_vllm_counts() {
    // The owner's Cosmos-Reason2-2B: vLLM asked 0.88 GiB for a length of 8192, which is 8192 × this.
    let cosmos = json!({"dtype": "x", "text_config": {"num_hidden_layers": 28, "num_attention_heads": 16, "num_key_value_heads": 8, "head_dim": 128, "hidden_size": 2048, "dtype": "bfloat16"}});
    assert_eq!(ModelCheckpoints::kv_per_token(&cosmos), Some(114_688));
    let omni = json!({"dtype": "bfloat16", "thinker_config": {"text_config": {"num_hidden_layers": 48, "num_attention_heads": 32, "num_key_value_heads": 4, "head_dim": 128}}});
    assert_eq!(ModelCheckpoints::kv_per_token(&omni), Some(98_304), "the dtype of the whole model stands for its text part");
    let plain = json!({"num_hidden_layers": 12, "num_attention_heads": 8, "hidden_size": 1024, "torch_dtype": "float32"});
    assert_eq!(
        ModelCheckpoints::kv_per_token(&plain),
        Some(2 * 12 * 8 * 128 * 4),
        "no head_dim and no kv heads: from the hidden size and the heads"
    );
    for unknown in [
        json!({}),
        json!({"num_hidden_layers": 12}),
        json!({"num_hidden_layers": 12, "num_attention_heads": 8}),
        json!({"num_hidden_layers": 12, "num_attention_heads": 8, "hidden_size": 4}),
    ] {
        assert_eq!(ModelCheckpoints::kv_per_token(&unknown), None, "{unknown}");
    }
}

#[test]
fn a_model_of_experts_says_how_many_and_a_model_that_names_none_has_none() {
    // Qwen3-Omni nests its language model twice deep; DeepSeek and Mixtral name the figure their own way.
    let omni = json!({"thinker_config": {"text_config": {"num_experts": 128, "num_experts_per_tok": 8}}});
    assert_eq!(ModelCheckpoints::experts_of(&omni), 128);
    assert_eq!(ModelCheckpoints::experts_of(&json!({"n_routed_experts": 256, "num_experts_per_tok": 8})), 256);
    assert_eq!(ModelCheckpoints::experts_of(&json!({"text_config": {"num_local_experts": 8}})), 8);
    assert_eq!(ModelCheckpoints::experts_of(&json!({"moe_num_experts": 64})), 64);
    // The owner's Cosmos-Reason2-2B names none: it reads all its weights for every token.
    let cosmos = json!({"text_config": {"num_hidden_layers": 28, "hidden_size": 2048}});
    assert_eq!(ModelCheckpoints::experts_of(&cosmos), 0);
    for dense in
        [json!({"num_experts": 1}), json!({"num_experts": 0}), json!({"num_experts": "8"}), json!({"num_experts_per_tok": 8})]
    {
        assert_eq!(
            ModelCheckpoints::experts_of(&dense),
            0,
            "{dense}: one expert, a word or a share alone is no model of experts"
        );
    }
}

#[test]
fn a_rows_experts_are_said_only_when_its_config_was_read() {
    let folder = TestFolder::new("checkpoint-experts");
    let omni = folder.path.join("omni");
    std::fs::create_dir_all(&omni).unwrap();
    std::fs::write(
        omni.join("config.json"),
        json!({"model_type": "qwen3_omni_moe", "thinker_config": {"text_config": {"num_experts": 128}}}).to_string(),
    )
    .unwrap();
    let app = TestApp::over(&folder.path, &[]);
    assert_eq!(ModelCheckpoints::of(&app).facts(&omni).get("expertCount"), Some(&json!(128)));
    let bare = folder.path.join("bare");
    std::fs::create_dir_all(&bare).unwrap();
    assert_eq!(
        ModelCheckpoints::of(&app).facts(&bare).get("expertCount"),
        None,
        "no config.json: not 0, which would say the model has none"
    );
    let broken = folder.path.join("broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("config.json"), "{not json").unwrap();
    assert_eq!(
        ModelCheckpoints::of(&app).facts(&broken).get("expertCount"),
        None,
        "a config.json that cannot be read says nothing either"
    );
}

/// Issue #154: openbmb/MiniCPM-o-4_5-awq names the classes of its own Python code under `auto_map`, and the page learns it before a start
/// from both lists that carry a checkpoint's facts — `/api/state`'s rows and the listing's — by the one rule of `CheckpointConfig`.
#[test]
fn a_rows_own_code_is_said_only_when_the_files_that_name_it_were_read() {
    let folder = TestFolder::new("checkpoint-own-code");
    let app = TestApp::over(&folder.path, &[]);
    let place = |name: &str, config: Option<String>| {
        let at = app.models_dir().join(name);
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("model.safetensors"), b"w").unwrap();
        if let Some(text) = config {
            fs::write(at.join("config.json"), text).unwrap();
        }
        at
    };
    let minicpm = json!({"model_type": "minicpmo", "auto_map": {"AutoConfig": "configuration_minicpmo.MiniCPMOConfig"}});
    let minicpm = place("MiniCPM-o-4_5-awq/openbmb/AWQ", Some(minicpm.to_string()));
    let qwen = place("Qwen/nvidia/NVFP4", Some(json!({"model_type": "qwen3"}).to_string()));
    let bare = place("Bare/x/BF16", None);
    let broken = place("Broken/x/BF16", Some("{not json".to_string()));
    let checkpoints = ModelCheckpoints::of(&app);
    let said = |at: &Path| checkpoints.facts(at).get("customCode").cloned();
    assert_eq!(said(&minicpm), Some(json!(true)), "auto_map names the model's own code");
    assert_eq!(said(&qwen), Some(json!(false)), "a config.json that names none");
    assert_eq!(said(&bare), None, "no config.json: not known — not false, which would say it needs none");
    assert_eq!(said(&broken), None, "a config.json that cannot be read says nothing either");
    let rows = checkpoints.st_artifacts(&BuildFields::new());
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).and_then(|row| row.get("customCode")).cloned();
    assert_eq!(
        [row("MiniCPM-o-4_5-awq/openbmb/AWQ"), row("Qwen/nvidia/NVFP4"), row("Bare/x/BF16")],
        [Some(json!(true)), Some(json!(false)), None],
        "the rows of /api/state say the same, and a row whose config.json was not read says nothing of it"
    );
}

/// Issue #172, the case #154 was blind to: MiniCPM-o names `AutoProcessor` in `preprocessor_config.json` and its `config.json` says nothing of
/// its own code. The row is the page's only word about the trust a start needs, so the row carries what the folder's files say together — and
/// a file of those that gave no answer keeps the row silent rather than letting it say «none».
#[test]
fn a_row_names_the_own_code_a_tokenizers_or_a_processors_file_named() {
    let folder = TestFolder::new("checkpoint-own-code-files");
    let app = TestApp::over(&folder.path, &[]);
    let at = |name: &str, files: &[(&str, &str)]| {
        let place = app.models_dir().join(name);
        fs::create_dir_all(&place).unwrap();
        fs::write(place.join("model.safetensors"), b"w").unwrap();
        for (file, text) in files {
            fs::write(place.join(file), text).unwrap();
        }
        place
    };
    let quiet = json!({"model_type": "minicpmo"}).to_string();
    let tokenizer = json!({"auto_map": {"AutoTokenizer": "tokenization_minicpmo_fast.MiniCPMTokenizer"}}).to_string();
    let processor = json!({"auto_map": {"AutoProcessor": "processing_minicpmo.MiniCPMProcessor"}}).to_string();
    let named = at("named/x/AWQ", &[("config.json", &quiet), ("tokenizer_config.json", &tokenizer)]);
    let processor_named = at("processor/x/AWQ", &[("config.json", &quiet), ("preprocessor_config.json", &processor)]);
    let unread = at("unread/x/AWQ", &[("config.json", &quiet), ("processor_config.json", "{not json")]);
    let nested = at("nested/x/AWQ", &[("config.json", &quiet)]);
    fs::create_dir_all(nested.join("snapshots")).unwrap();
    fs::write(nested.join("snapshots/tokenizer_config.json"), &tokenizer).unwrap();
    let checkpoints = ModelCheckpoints::of(&app);
    let said = |place: &Path| checkpoints.facts(place).get("customCode").cloned();
    assert_eq!(said(&named), Some(json!(true)), "the tokenizer's file names the classes the config does not");
    assert_eq!(said(&processor_named), Some(json!(true)), "...and so does the processor's file");
    assert_eq!(
        said(&unread),
        None,
        "a file that gave no answer keeps the row silent: not known, which is no word about the trust"
    );
    assert_eq!(said(&nested), Some(json!(false)), "a file of a subfolder is not this checkpoint's");
    let rows = checkpoints.st_artifacts(&BuildFields::new());
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).and_then(|row| row.get("customCode")).cloned();
    assert_eq!(
        [row("named/x/AWQ"), row("processor/x/AWQ"), row("unread/x/AWQ")],
        [Some(json!(true)), Some(json!(true)), None],
        "and the rows the Settings step reads carry the same words"
    );
}

/// Issue #168, the shelf of the machine page: this list was a walk of its own, grouping by every folder that named a
/// `.safetensors` — so each snapshot of a cache was a row, and so was the folder of the empty marker files `.no_exist`
/// (a 404 named `model.safetensors` leaves one). The page drew "snapshots" and ".no_exist" as two quants of the model and
/// assembled a launch of them; the start died reading a magic number out of a marker, or handed the path on as a repo id.
/// Now the shelf asks the mover's and the collector's one rule (`ModelArtifacts::dirs`): a cache is ONE model, and its housekeeping is no
/// file anyone can launch. Since #436 a cache is no row of this list at all, under the whisper/ and translate/ of before as under any
/// other folder: no start hands one to a cell. The clean-up lists it whole (`ModelGc::list_unused`).
#[test]
fn a_cache_is_no_row_and_its_housekeeping_is_no_file() {
    let folder = TestFolder::new("cache-one-row");
    let app = TestApp::over(&folder.path, &[]);
    let hash = "6b33edc9";
    let config_text = json!({"model_type": "nllb-200", "max_position_embeddings": 1024}).to_string();
    for rel in ["translate/models--facebook--nllb-200-distilled-600M", "hub/models--Qwen--Qwen3-0.6B"] {
        let cache = app.models_dir().join(rel);
        fs::create_dir_all(cache.join("refs")).unwrap();
        fs::write(cache.join("refs/main"), format!("{hash}\n")).unwrap();
        fs::create_dir_all(cache.join("blobs")).unwrap();
        fs::write(cache.join("blobs/oid1"), vec![b'w'; 2048]).unwrap();
        fs::create_dir_all(cache.join(format!("snapshots/{hash}"))).unwrap();
        std::os::unix::fs::symlink("../../blobs/oid1", cache.join(format!("snapshots/{hash}/model.safetensors"))).unwrap();
        fs::write(cache.join(format!("snapshots/{hash}/config.json")), config_text.clone()).unwrap();
        fs::create_dir_all(cache.join(format!(".no_exist/{hash}"))).unwrap();
        fs::write(cache.join(format!(".no_exist/{hash}/model.safetensors")), "").unwrap();
    }
    let whisper = app.models_dir().join("whisper/models--Systran--faster-whisper-large-v3");
    fs::create_dir_all(whisper.join("snapshots/h1")).unwrap();
    fs::write(whisper.join("snapshots/h1/model.bin"), vec![b'w'; 4096]).unwrap();
    let checkpoint = app.models_dir().join("Qwen3-0.6B/Qwen/BF16");
    fs::create_dir_all(&checkpoint).unwrap();
    fs::write(checkpoint.join("model.safetensors"), vec![b'w'; 512]).unwrap();
    let qwen = json!({"model_type": "qwen3"}).to_string();
    fs::write(checkpoint.join("config.json"), &qwen).unwrap();

    let rows = ModelCheckpoints::of(&app).st_artifacts(&BuildFields::new());
    let paths: Vec<&str> = rows.iter().map(|row| row["path"].as_str().unwrap_or_default()).collect();
    assert_eq!(
        paths,
        ["Qwen3-0.6B/Qwen/BF16"],
        "the checkpoint beside them; negative: no cache, and nothing inside one — `snapshots`, `.no_exist`, `refs`, `blobs` are no files \
         to launch"
    );
    let size = 512 + i64::try_from(qwen.len()).unwrap_or_default();
    assert_eq!((&rows[0]["kind"], &rows[0]["arch"], &rows[0]["size"]), (&json!("safetensors"), &json!("qwen3"), &json!(size)));
}

/// Issue #228: the folder /hf downloads an NLLB checkpoint into is one row of the translator's, its format its weights', as the folder
/// loads them; a folder that is not whole says the format the path gives it, as any other folder does. Its kind is `table`, the one word
/// of every table's folder, and its row says the runner (#438): until then the kind was the runner's id.
#[test]
fn an_nllb_library_folder_is_one_row_with_its_weights_format() {
    let folder = TestFolder::new("checkpoints-nllb-folder");
    let app = TestApp::over(&folder.path, &[]);
    let whole = app.models_dir().join("nllb-200-3.3B/facebook/default");
    let short = app.models_dir().join("nllb-200-1.3B/facebook/default");
    for (at, names) in [
        (&whole, &["config.json", "tokenizer_config.json", "tokenizer.json", "pytorch_model.bin"][..]),
        (&short, &["config.json"][..]),
    ] {
        fs::create_dir_all(at).unwrap();
        for name in names {
            fs::write(at.join(name), json!({"model_type": "m2m_100", "max_position_embeddings": 1024}).to_string()).unwrap();
        }
    }
    let rows = ModelCheckpoints::of(&app).st_artifacts(&BuildFields::new());
    let row = |path: &str| rows.iter().find(|one| one["path"] == path).cloned().unwrap_or(Value::Null);
    let said = row("nllb-200-3.3B/facebook/default");
    assert_eq!(
        (said["kind"].as_str(), said["runner"].as_str(), said["format"].as_str(), said["name"].as_str()),
        (Some("table"), Some("translate"), Some("PyTorch"), Some("nllb-200-3.3B"))
    );
    assert_eq!(said["contextLength"], json!(1024), "what its config.json says");
    assert_eq!(
        row("nllb-200-1.3B/facebook/default")["format"],
        json!("ST"),
        "negative: a folder short of its files loads no weights"
    );
}

#[test]
fn a_cells_model_gets_a_short_name() {
    assert_eq!(ModelCheckpoints::display_name("Q/a/b/x.GGUF"), "x.GGUF");
    assert_eq!(ModelCheckpoints::display_name("/m/Qwen/nvidia/NVFP4"), "Qwen");
    assert_eq!(ModelCheckpoints::display_name("~/m/Qwen/other"), "other");
    assert_eq!(ModelCheckpoints::display_name("nvidia/Qwen"), "Qwen");
    assert_eq!(ModelCheckpoints::display_name("Qwen/nvidia/NVFP4"), "Qwen");
    assert_eq!(ModelCheckpoints::display_name(""), "");
}

#[test]
fn a_window_is_found_where_a_family_keeps_it() {
    assert_eq!(ModelCheckpoints::window_of(&json!({"max_position_embeddings": 5})), 5);
    assert_eq!(ModelCheckpoints::window_of(&json!({"thinker_config": {"text_config": {"max_position_embeddings": 7}}})), 7);
    assert_eq!(ModelCheckpoints::window_of(&json!({"max_position_embeddings": true})), 0);
    assert_eq!(ModelCheckpoints::window_of(&json!({})), 0);
}

/// A part of a file, as a machine with no copy reads a model.
#[test]
fn a_part_of_a_file_is_given_as_it_is_asked() {
    let folder = TestFolder::new("download-part");
    let app = TestApp::over(&folder.path, &[]);
    let root = app.models_dir();
    let path = root.join("a/part.gguf");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, (0..=255u8).collect::<Vec<u8>>()).unwrap();
    fs::write(root.join("a/empty.gguf"), b"").unwrap();
    let ranged = |rel: &str, range: &str| {
        let mut headers = Headers::new();
        headers.push("Range", range);
        asked_with(&app, &format!("?path={}", Percent::encode_path(rel)), headers)
    };
    let some = ranged("a/part.gguf", "bytes=10-19");
    assert_eq!(some.status, 206);
    assert_eq!(some.body, (10..=19u8).collect::<Vec<u8>>());
    assert!(some.head.contains("Content-Range: bytes 10-19/256"), "{}", some.head);
    assert!(some.head.contains("Content-Length: 10"), "{}", some.head);
    let tail = ranged("a/part.gguf", "bytes=250-");
    assert_eq!((tail.status, tail.body), (206, (250..=255u8).collect::<Vec<u8>>()));
    let first = ranged("a/part.gguf", "bytes=0-0");
    assert_eq!((first.status, first.body), (206, vec![0u8]));
    let validator = first.head.lines().find(|line| line.starts_with("X-Caravan-Source: ")).unwrap();
    assert!(some.head.contains(validator));
    let over = ranged("a/part.gguf", "bytes=250-999");
    assert!(over.head.contains("Content-Range: bytes 250-255/256"), "{}", over.head);
    let past = ranged("a/part.gguf", "bytes=256-");
    assert_eq!((past.status, past.body), (416, Vec::new()));
    assert!(past.head.contains("Content-Range: bytes */256"), "the size goes along: {}", past.head);
    let nothing = ranged("a/empty.gguf", "bytes=0-0");
    assert_eq!(nothing.status, 416);
    assert!(nothing.head.contains("Content-Range: bytes */0"), "a file of nothing says so: {}", nothing.head);
    let plain = ranged("a/part.gguf", "bytes=nonsense");
    assert_eq!((plain.status, plain.body.len()), (200, 256), "a span that does not read: the whole file");
    assert!(!plain.head.contains("Content-Range"), "{}", plain.head);
    let whole = served(&app, "a/part.gguf");
    assert_eq!((whole.status, whole.body.len()), (200, 256), "no span: what a copy has always been given");
    assert!(whole.head.contains(validator));
    fs::remove_file(&path).unwrap();
    fs::write(&path, [1u8; 256]).unwrap();
    assert!(!served(&app, "a/part.gguf").head.contains(validator));
    assert_eq!(ranged("a/none.gguf", "bytes=0-0").status, 404);
    assert_eq!(ranged("../part.gguf", "bytes=0-0").status, 403, "a span opens no door");
}

/// Issue #529: a Qwen4-35B-A3B build's folder is no checkpoint the form offers or a trial takes, though its Loop file is a safetensors:
/// it is one model of Strata by the table Strata's runner carries (`engines/strata/qwen4_files.json`), a folder of listed files, which
/// a page would take for a checkpoint: it knows a table's folder only by the `table` of its runner's row (#440), and this table is in
/// none. The clean-up lists it whole, as Strata's build `compact`,
/// and no file of it alone: its PLE table is a GGUF, which the clean-up would have offered to delete apart from the build. A GGUF
/// outside a table's folder keeps its row.
#[test]
fn a_qwen4_build_s_folder_is_no_checkpoint_and_the_clean_up_lists_it_as_strata_s_build() {
    let folder = TestFolder::new("checkpoints-qwen4-build");
    let app = TestApp::over(&folder.path, &[]);
    let rel = "Qwen4-35B-A3B-Strata/strata-engine/compact";
    let build = app.models_dir().join(rel);
    fs::create_dir_all(build.join("tokenizer")).unwrap();
    let own = [
        "Qwen4-35B-A3B-Compact.strata",
        "Qwen4-35B-A3B-PLE-Q4.gguf",
        "Qwen4-35B-A3B-Loop.safetensors",
        "tokenizer/tokenizer.json",
    ];
    for name in own {
        fs::write(build.join(name), vec![b'w'; 64]).unwrap();
    }
    let apart = "Qwen4-35B-A3B-Strata/strata-engine/Qwen4-35B-A3B-PLE-Q8_0.gguf";
    fs::write(app.models_dir().join(apart), vec![b'w'; 32]).unwrap();
    let rows = ModelCheckpoints::of(&app).st_artifacts(&BuildFields::new());
    assert_eq!(rows, Vec::<Value>::new(), "negative: no checkpoint of its Loop file");
    let listing = crate::models::gc::ModelGc::of(&app).list_unused();
    let files = listing["files"].as_array().unwrap();
    let row = files.iter().find(|row| row["path"] == rel).cloned().unwrap_or(Value::Null);
    assert_eq!(
        (&row["kind"], &row["runner"], &row["word"], &row["sizeBytes"]),
        (&json!("table"), &json!("strata"), &json!("compact"), &json!(256)),
        "one folder, its four files weighed: {listing}"
    );
    let paths: Vec<&Value> = files.iter().map(|row| &row["path"]).collect();
    assert_eq!(paths, [&json!(apart), &json!(rel)], "nothing in the build's folder is a row of its own: {listing}");
}
