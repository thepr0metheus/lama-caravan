//! An agent's import of an engine's weights (#352) through its token, against Moonshine's own table and the voice clone's (#518), with
//! their origins stood in for on loopback (`CARAVAN_WEIGHTS_URL`). The stand-in has none of the real files: it answers short bodies, so a started import ends
//! refused by its sums, in words; the import that ends well is held in models/agent_downloads/weights/tests.rs, on a table of the
//! test's. No request leaves the machine.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::models::downloads::Downloads;
use crate::routes::AllRoutes;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const FILES: &str = "/api/agent/models/engine-weights";
const DOWNLOAD: &str = "/api/agent/models/engine-weights/download";
const JOBS: &str = "/api/agent/models/downloads";
const ENGLISH: &str = "medium-streaming-en/moonshine-ai/quantized_26_11_02";

/// A controller whose moonshine origin is a stand-in answering every file with ten bytes, an operator's session, and agents made on it.
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    admin: String,
    origin: StandIn,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let origin = StandIn::serving(|_| StandIn::answer("200 OK", "", b"ten bytes!"));
        let vars = [("CARAVAN_WEIGHTS_URL", origin.address()), ("CARAVAN_AGENT_DOWNLOAD_RESERVE_GIB", "0")];
        let app = TestApp::with_clock(&folder.path, &vars, HandClock::at(1_000));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        let admin = format!("caravan_session={}", app.auth.create_session(1, "local", "test", 1_000).unwrap());
        std::fs::create_dir_all(app.models_dir()).unwrap();
        Self { _folder: folder, app, admin, origin }
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let (app, (said, heard)) = (Arc::clone(&self.app), std::sync::mpsc::channel());
        std::thread::spawn(move || {
            let routes: RouteTable = AllRoutes::table().unwrap();
            drop(said.send(ServedOnce::answer(&app, &routes, &request).unwrap()));
        });
        let response =
            heard.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("{method} {path} did not answer in 10 s"));
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if body.is_empty() { Value::Null } else { serde_json::from_str(body).unwrap() })
    }

    fn as_admin(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.admin.as_str())], body)
    }

    /// An account with a token and these grants: its ID and its token.
    fn agent(&self, grants: Value) -> (String, String) {
        let (_, created) = self.as_admin("POST", "/api/auth/agents", Some(json!({"action": "create", "name": "Codex"})));
        let id = created["account"]["id"].as_str().unwrap().to_string();
        let issue = json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000});
        let token = self.as_admin("POST", "/api/auth/agents", Some(issue)).1["token"].as_str().unwrap().to_string();
        let set = json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants});
        assert_eq!(self.as_admin("POST", "/api/auth/agents", Some(set)).0, 200);
        (id, token)
    }

    fn as_agent(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Authorization", &format!("Bearer {token}"))], body)
    }

    /// Engine `engine` added to the caravan as the operator adds it on /engines: its licence agreed to at the version the page shows.
    fn added(&self, engine: &str) {
        let facts = self.app.runners.catalog_facts(engine).unwrap().clone();
        let license = json!({"spdx": facts.license.clone().unwrap(), "version": facts.version().unwrap()});
        let (status, added) = self.as_admin("POST", "/api/engines/add", Some(json!({"engine": engine, "license": license})));
        assert_eq!(status, 200, "{added}");
    }

    fn audit(&self, agent: &str) -> Vec<Value> {
        self.as_admin("GET", &format!("/api/auth/agent-audit?agentId={agent}"), None).1["events"].as_array().unwrap().clone()
    }

    /// The job as the agent reads it, once it ended.
    fn ended(&self, token: &str, id: &str) -> Value {
        for _ in 0..1000 {
            let (status, answer) = self.as_agent(token, "GET", &format!("{JOBS}?jobId={id}"), None);
            assert_eq!(status, 200, "{answer}");
            if answer["jobs"][0]["state"] != "running" {
                return answer["jobs"][0].clone();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{id} never ended");
    }
}

fn store(id: &str) -> Value {
    json!({"action": "models.download", "target": {"storeId": id}})
}

#[test]
fn without_the_grant_both_weights_tools_are_closed_and_a_call_is_refused_before_the_table_is_read() {
    let stand = Stand::new("agent-moonshine-no-grant");
    let placement = json!({"action": "drafts.prepare", "target": {"hostId": "box", "engineId": "llama-server", "modelId": "m/q.gguf", "gpuUuids": []}});
    let (id, token) = stand.agent(json!([placement]));
    let (_, me) = stand.as_agent(&token, "GET", "/api/agent/me", None);
    let tools: Vec<(Value, Value)> = me["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|tool| tool["name"].as_str().unwrap().starts_with("engine_weights_"))
        .map(|tool| (tool["name"].clone(), tool["granted"].clone()))
        .collect();
    assert_eq!(tools, [(json!("engine_weights_files"), json!(false)), (json!("engine_weights_download"), json!(false))], "{me}");

    let (status, refused) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&engine=moonshine&language=en"), None);
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")));
    let (status, refused) =
        stand.as_agent(&token, "POST", DOWNLOAD, Some(json!({"storeId": "local", "engine": "moonshine", "language": "en"})));
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "{refused}");
    assert!(Downloads::of(&stand.app).all().is_empty(), "negative: no job");
    assert!(stand.origin.asked().is_empty(), "negative: nothing fetched");
    let refusal = stand.audit(&id).into_iter().find(|event| event["kind"] == "refusal").unwrap();
    assert_eq!((refusal["action"].clone(), refusal["code"].clone()), (json!("models.download"), json!("insufficient_scope")));
    assert_eq!(refusal["target"], json!({"storeId": "local", "engine": "moonshine", "language": "en"}));
}

#[test]
fn an_agent_reads_the_catalog_and_a_set_s_files_with_their_places_sums_and_dated_sources() {
    let stand = Stand::new("agent-moonshine-files");
    let (_, token) = stand.agent(json!([store("local")]));
    let (status, catalog) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&engine=moonshine"), None);
    assert_eq!(status, 200, "{catalog}");
    assert_eq!(catalog["languages"].as_array().unwrap().len(), 8);
    assert_eq!(catalog["languages"][0], json!({"language": "en", "folder": ENGLISH, "files": 8, "bytes": 269306511}));
    assert!(catalog["voices"]["en-us"].as_array().unwrap().iter().any(|row| row["voice"] == "kokoro_af_heart"));
    assert!(catalog["room"]["freeBytes"].as_u64().unwrap() > 0, "{catalog}");

    let (status, set) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&engine=moonshine&language=en"), None);
    assert_eq!(status, 200, "{set}");
    let first = &set["files"][0];
    assert_eq!(first["dest"], json!(format!("{ENGLISH}/adapter.ort")));
    assert_eq!(
        first["url"],
        json!(format!("{}/model/medium-streaming-en/quantized_26_11_02/adapter.ort", stand.origin.address()))
    );
    assert_eq!(
        (first["size"].clone(), first["checksum"].clone()),
        (json!(3651256), json!({"algorithm": "crc32c", "value": "z/YpJw=="}))
    );
    assert_eq!(
        (first["source"].clone(), first["copy"].clone()),
        (json!("moonshine-v0.1.6"), json!({"state": "missing", "partialBytes": 0}))
    );
    assert_eq!(set["bytes"], json!(269306511));

    let query = format!("{FILES}?storeId=local&engine=moonshine&locale=en-us&voice=kokoro_af_heart");
    let (status, voice) = stand.as_agent(&token, "GET", &query, None);
    assert_eq!(status, 200, "{voice}");
    let files = voice["files"].as_array().unwrap();
    assert_eq!(files.len(), 10);
    assert!(files.iter().all(|file| file["dest"].as_str().unwrap().starts_with("moonshine-tts/moonshine-ai/default/")));
    assert!(files.iter().all(|file| file["checksum"]["algorithm"] == "md5" && file["source"] == "head-2026-12-01"), "{voice}");
    assert!(stand.origin.asked().is_empty(), "negative: a look fetches nothing");
}

/// The voice clone's table read through the route (#518): its sets by `model`, each with the folders it lands in, and a set's files at
/// the hub's addresses of the revision their numbers were read at, at the stand-in's origin, each with the hub's own sum.
#[test]
fn an_agent_reads_voice_clone_weight_sets_and_their_library_files() {
    let stand = Stand::new("agent-voice-clone-files");
    let (_, token) = stand.agent(json!([store("local")]));
    let query = format!("{FILES}?storeId=local&engine=voice-clone");
    let (status, catalog) = stand.as_agent(&token, "GET", &query, None);
    assert_eq!(status, 200, "{catalog}");
    assert!(catalog.get("languages").is_none() && catalog.get("voices").is_none(), "its sets are by model alone: {catalog}");
    let models = catalog["models"].as_array().unwrap();
    for (model, count, dest, address) in [
        (
            "xtts",
            3,
            "XTTS-v2/coqui/default/config.json",
            "/coqui/XTTS-v2/resolve/6c2b0d75eae4b7047358e3b6bd9325f857d43f77/config.json",
        ),
        (
            "f5",
            4,
            "vocos-mel-24khz/charactr/default/pytorch_model.bin",
            "/charactr/vocos-mel-24khz/resolve/0feb3fdd929bcd6649e0e7c5a688cf7dd012ef21/pytorch_model.bin",
        ),
        (
            "cosyvoice",
            12,
            "CosyVoice2-0.5B/FunAudioLLM/default/CosyVoice-BlankEN/model.safetensors",
            "/FunAudioLLM/CosyVoice2-0.5B/resolve/eec1ae6c79877dbd9379285cf8789c9e0879293d/CosyVoice-BlankEN/model.safetensors",
        ),
    ] {
        let row = models.iter().find(|row| row["model"] == model).unwrap_or_else(|| panic!("{model}: {catalog}"));
        assert_eq!(row["files"], json!(count), "{row}");
        let (status, plan) = stand.as_agent(&token, "GET", &format!("{query}&model={model}"), None);
        assert_eq!(status, 200, "{plan}");
        assert_eq!(plan["set"], json!({"engine": "voice-clone", "model": model}));
        assert_eq!((plan["files"].as_array().unwrap().len(), plan["bytes"].clone()), (count, row["bytes"].clone()), "{plan}");
        let file = plan["files"].as_array().unwrap().iter().find(|file| file["dest"] == dest).unwrap_or_else(|| panic!("{plan}"));
        assert_eq!(file["url"], json!(format!("{}{address}", stand.origin.address())), "{file}");
        assert_eq!(file["copy"], json!({"state": "missing", "partialBytes": 0}));
    }
    assert!(stand.origin.asked().is_empty(), "negative: a look fetches nothing");
}

/// An agent's import of a voice clone set (#518) is the same job of the same queue, each file held to the table's numbers, journalled by
/// its `model`: the stand-in's ten bytes are no file of the hub's, so the job ends refused by the first file's size and puts nothing in.
#[test]
fn an_agent_imports_a_voice_clone_set_by_model_and_its_job_holds_each_file_to_the_table_s_numbers() {
    let stand = Stand::new("agent-voice-clone-import");
    let (id, token) = stand.agent(json!([store("local")]));
    stand.added("voice-clone");
    let (status, started) =
        stand.as_agent(&token, "POST", DOWNLOAD, Some(json!({"storeId": "local", "engine": "voice-clone", "model": "xtts"})));
    assert_eq!(status, 200, "{started}");
    assert_eq!(
        (started["set"].clone(), started["started"].clone()),
        (json!({"engine": "voice-clone", "model": "xtts"}), json!(true))
    );
    let ended = stand.ended(&token, started["jobId"].as_str().unwrap());
    let words = "config.json in the library folder XTTS-v2/coqui/default: 10 bytes, its source gives 4368; it is not put into the library";
    assert_eq!(ended["error"], json!(words), "{ended}");
    assert!(!stand.app.models_dir().join("XTTS-v2/coqui/default/config.json").exists(), "negative: nothing put in");
    let asked = stand.origin.targets();
    let first = "/coqui/XTTS-v2/resolve/6c2b0d75eae4b7047358e3b6bd9325f857d43f77/config.json";
    assert_eq!(asked.first().map(String::as_str), Some(first), "at the revision its numbers were read at: {asked:?}");
    let operation = stand.audit(&id).into_iter().find(|event| event["kind"] == "operation").unwrap();
    assert_eq!(operation["target"], json!({"storeId": "local", "engine": "voice-clone", "model": "xtts", "files": 3}));
}

/// An import of an engine nobody added to the caravan waits for a person to add it on /engines (#523): there the person agrees to its
/// licence, beside the licence of its weights — XTTS-v2's are for non-commercial use only. Until then the import is refused in words that
/// name the engine and why, journalled with its code, and nothing is fetched; once the engine is added, the same request starts its job.
#[test]
fn an_import_waits_until_a_person_adds_the_engine_and_its_refusal_names_the_engine_and_why() {
    let stand = Stand::new("agent-voice-clone-not-added");
    let (id, token) = stand.agent(json!([store("local")]));
    let xtts = json!({"storeId": "local", "engine": "voice-clone", "model": "xtts"});
    let (status, refused) = stand.as_agent(&token, "POST", DOWNLOAD, Some(xtts.clone()));
    assert_eq!((status, refused["code"].clone()), (409, json!("engine_not_added")), "{refused}");
    let words = "voice-clone is not added to the caravan: a person adds it on /engines first — the licence of its weights is agreed to there";
    assert_eq!(refused["error"], json!(words));
    assert!(Downloads::of(&stand.app).all().is_empty() && stand.origin.asked().is_empty(), "negative: no job, nothing fetched");
    let refusal = stand.audit(&id).into_iter().find(|event| event["kind"] == "refusal").unwrap();
    assert_eq!((refusal["code"].clone(), refusal["target"].clone()), (json!("engine_not_added"), xtts.clone()));

    stand.added("voice-clone");
    let (status, started) = stand.as_agent(&token, "POST", DOWNLOAD, Some(xtts));
    assert_eq!((status, started["started"].clone()), (200, json!(true)), "{started}");
    stand.ended(&token, started["jobId"].as_str().unwrap());
}

#[test]
fn an_import_of_bytes_that_are_not_the_source_s_ends_in_words_and_puts_nothing_into_the_library() {
    let stand = Stand::new("agent-moonshine-import");
    let (id, token) = stand.agent(json!([store("local")]));
    stand.added("moonshine");
    let (status, started) =
        stand.as_agent(&token, "POST", DOWNLOAD, Some(json!({"storeId": "local", "engine": "moonshine", "language": "en"})));
    assert_eq!(status, 200, "{started}");
    assert_eq!((started["status"].clone(), started["started"].clone()), (json!("downloading"), json!(true)));
    assert_eq!(started["set"], json!({"engine": "moonshine", "language": "en"}));
    let job = started["jobId"].as_str().unwrap().to_string();
    assert!(started["files"].as_array().unwrap().iter().all(|file| file["copy"]["jobId"] == json!(job)), "{started}");

    let ended = stand.ended(&token, &job);
    assert_eq!((ended["state"].clone(), ended["ready"].clone()), (json!("error"), json!(false)), "{ended}");
    let words = format!(
        "adapter.ort in the library folder {ENGLISH}: 10 bytes, its source gives 3651256; it is not put into the library"
    );
    assert_eq!(ended["error"], json!(words));
    assert_eq!(ended["files"][0], json!({"dest": format!("{ENGLISH}/adapter.ort"), "integrity": "wrong-size", "modelId": null}));
    assert_eq!(ended["files"][1]["integrity"], "not_checked", "the job ended before it reached the next file");
    assert_eq!(
        (ended["set"].clone(), ended["author"]["agentId"].clone()),
        (json!({"engine": "moonshine", "language": "en"}), json!(id))
    );
    assert!(!stand.app.models_dir().join(ENGLISH).join("adapter.ort").exists(), "negative: nothing put in");

    let operation = stand.audit(&id).into_iter().find(|event| event["kind"] == "operation").unwrap();
    assert_eq!((operation["action"].clone(), operation["result"].clone()), (json!("models.download"), json!("ok")));
    assert_eq!(operation["target"], json!({"storeId": "local", "engine": "moonshine", "language": "en", "files": 8}));
}

#[test]
fn a_request_the_table_cannot_answer_is_refused_in_words_and_journalled_with_its_code() {
    let stand = Stand::new("agent-moonshine-refusals");
    let (id, token) = stand.agent(json!([store("local")]));
    stand.added("moonshine");
    stand.added("voice-clone");
    for (body, status, code, words) in [
        (
            json!({"storeId": "local", "engine": "moonshine", "language": "ru"}),
            404,
            "not_found",
            "moonshine has no recognizer of «ru»: en, es, zh, ja, ko, vi, uk, ar",
        ),
        (
            json!({"storeId": "local", "engine": "whisper", "language": "en"}),
            404,
            "not_found",
            "engine «whisper» carries no weights table an import reads; these do: strata, moonshine, voice-clone",
        ),
        (json!({"storeId": "local", "language": "en"}), 400, "invalid_parameter", "engine is required"),
        (
            json!({"storeId": "local", "engine": "moonshine", "locale": "en-us", "voice": "zipvoice_american_female"}),
            404,
            "not_found",
            "moonshine has no stock voice «zipvoice_american_female» of en-us",
        ),
        (
            json!({"storeId": "local", "engine": "moonshine", "language": "en", "voice": "kokoro_af_heart"}),
            400,
            "invalid_parameter",
            "this request names `language` and `voice`",
        ),
        (
            json!({"storeId": "local", "engine": "moonshine", "language": "en", "model": "first"}),
            400,
            "invalid_parameter",
            "this request names `language` and `model`",
        ),
        (
            json!({"storeId": "local", "engine": "moonshine", "model": "first"}),
            400,
            "invalid_parameter",
            "moonshine names its sets by `language`, or by `locale` and `voice`, not by `model`",
        ),
        (
            json!({"storeId": "local", "engine": "moonshine"}),
            400,
            "invalid_parameter",
            "name a set of moonshine: a recognizer by `language`: en, es, zh, ja, ko, vi, uk, ar; or a stock voice by `locale` and `voice`",
        ),
        (
            json!({"storeId": "local", "engine": "moonshine", "language": "en", "repo": "x"}),
            400,
            "invalid_parameter",
            "unknown field: repo",
        ),
        (
            json!({"storeId": "local", "engine": "voice-clone", "language": "en"}),
            400,
            "invalid_parameter",
            "voice-clone names its sets by `model`, not by `language`",
        ),
        (
            json!({"storeId": "local", "engine": "voice-clone", "model": "bark"}),
            404,
            "not_found",
            "voice-clone has no model «bark»: xtts, cosyvoice, f5",
        ),
        (
            json!({"storeId": "local", "engine": "voice-clone"}),
            400,
            "invalid_parameter",
            "name a set of voice-clone: a set by `model`: xtts, cosyvoice, f5",
        ),
    ] {
        let (said, refused) = stand.as_agent(&token, "POST", DOWNLOAD, Some(body.clone()));
        assert_eq!((said, refused["code"].clone()), (status, json!(code)), "{body}: {refused}");
        assert!(refused["error"].as_str().unwrap().contains(words), "{body}: {refused}");
    }
    let refusals: Vec<Value> = stand.audit(&id).into_iter().filter(|event| event["kind"] == "refusal").collect();
    let unknown = refusals.iter().find(|event| event["code"] == "not_found" && event["target"]["language"] == "ru").unwrap();
    assert_eq!(unknown["target"], json!({"storeId": "local", "engine": "moonshine", "language": "ru"}));
    assert!(Downloads::of(&stand.app).all().is_empty() && stand.origin.asked().is_empty(), "negative: no job, nothing fetched");
}

#[test]
fn a_file_of_another_size_at_a_place_of_the_set_is_refused_before_any_job_and_left_as_it_is() {
    let stand = Stand::new("agent-moonshine-differs");
    let (_, token) = stand.agent(json!([store("local")]));
    stand.added("moonshine");
    let place = stand.app.models_dir().join(ENGLISH).join("tokenizer.bin");
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, b"somebody else's tokenizer").unwrap();
    let (status, refused) =
        stand.as_agent(&token, "POST", DOWNLOAD, Some(json!({"storeId": "local", "engine": "moonshine", "language": "en"})));
    assert_eq!((status, refused["code"].clone()), (409, json!("copy_differs")), "{refused}");
    assert_eq!(refused["files"], json!([format!("{ENGLISH}/tokenizer.bin")]));
    assert_eq!(std::fs::read(&place).unwrap(), b"somebody else's tokenizer");
    assert!(Downloads::of(&stand.app).all().is_empty());
}

#[test]
fn a_job_held_to_sums_is_ready_once_every_file_read_to_its_sum() {
    let stand = Stand::new("agent-moonshine-ready");
    let (id, token) = stand.agent(json!([store("local")]));
    let places = [format!("{ENGLISH}/adapter.ort"), format!("{ENGLISH}/tokenizer.bin")];
    let author = json!({"kind": "agent", "agentId": id, "name": "Codex"});
    let job = |sums: Value, done: bool| {
        json!({"status": if done { "done" } else { "running" }, "done": done, "error": null, "repo": Downloads::DIRECT_SOURCE,
            "filePaths": places, "total_bytes": 20, "total_bytes_done": 20, "current_path": "", "author": author, "storeId": "local",
            "set": {"engine": "moonshine", "language": "en"}, "sums": sums})
    };
    let downloads = Downloads::of(&stand.app);
    downloads.put_job("half", job(json!({&places[0]: {"state": "same", "fetched": true}}), false));
    downloads.put_job(
        "whole",
        job(json!({&places[0]: {"state": "same", "fetched": true}, &places[1]: {"state": "same", "fetched": false}}), true),
    );
    let read = |job: &str| stand.as_agent(&token, "GET", &format!("{JOBS}?jobId={job}"), None).1["jobs"][0].clone();
    let half = read("half");
    assert_eq!((half["ready"].clone(), half["files"][1]["integrity"].clone()), (json!(false), json!("pending")));
    assert_eq!(half["integrity"]["state"], "checking");
    downloads.put_job("short", job(json!({&places[0]: {"state": "same", "fetched": true}}), true));
    let short = read("short");
    assert_eq!((short["ready"].clone(), short["files"][1]["integrity"].clone()), (json!(false), json!("not_checked")), "{short}");
    let whole = read("whole");
    assert_eq!((whole["ready"].clone(), whole["integrity"]["state"].clone()), (json!(true), json!("checked")), "{whole}");
    assert!(whole["files"].as_array().unwrap().iter().all(|file| file["integrity"] == "same"));
}
