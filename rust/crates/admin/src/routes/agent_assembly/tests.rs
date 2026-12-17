#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::{HandClock, PinsHeld, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;

const CATALOG: &str = "/api/agent/catalog";
const PREVIEW: &str = "/api/agent/drafts/preview";
const SAVE: &str = "/api/agent/drafts/save";
const MODEL: &str = "m/q.gguf";

/// A controller with one machine of two cards, one 8 GiB model in its folder, and two agent accounts with tokens.
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        let admin = format!("caravan_session={}", app.auth.create_session(1, "local", "test", 1_000).unwrap());
        let model = app.models_dir().join(MODEL);
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::File::create(&model).unwrap().set_len(8 * 1024 * 1024 * 1024).unwrap();
        let card = |index: &str, uuid: &str, free: &str| json!({"index": index, "uuid": uuid, "name": "RTX", "memoryTotalMiB": "24576", "memoryFreeMiB": free});
        let record = json!({"id": "box", "name": "Box", "lastSeen": 1_000, "cpu": {"ram": {"totalGb": 64.0, "usedGb": 16.0}},
            "gpus": [card("0", "GPU-a", "20000"), card("1", "GPU-b", "4096")],
            "buildFlags": {"llama-server": {"state": "read", "flags": ["--ctx-size"]}}});
        let record = PinsHeld::in_record(&app.runners, record);
        app.admin.saving(|doc| Topology::of(doc).hosts().insert("box".to_string(), record));
        Self { _folder: folder, app, routes: AllRoutes::table().unwrap(), admin }
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if body.is_empty() { Value::Null } else { serde_json::from_str(body).unwrap() })
    }

    /// An account with a token and these grants: its ID and its token.
    fn agent(&self, name: &str, grants: Value) -> (String, String) {
        let admin = [("Cookie", self.admin.as_str())];
        let (_, created) = self.call("POST", "/api/auth/agents", &admin, Some(json!({"action": "create", "name": name})));
        let id = created["account"]["id"].as_str().unwrap().to_string();
        let issue = json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000});
        let token = self.call("POST", "/api/auth/agents", &admin, Some(issue)).1["token"].as_str().unwrap().to_string();
        let set = json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants});
        assert_eq!(self.call("POST", "/api/auth/agents", &admin, Some(set)).0, 200);
        (id, token)
    }

    fn as_agent(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Authorization", &format!("Bearer {token}"))], body)
    }
}

fn placement(model: &str, gpus: Value) -> Value {
    json!({"action": "drafts.prepare", "target": {"hostId": "box", "engineId": "llama-server", "modelId": model, "gpuUuids": gpus}})
}

fn grants() -> Value {
    json!([
        {"action": "catalog.read", "target": {"hostId": "box"}},
        {"action": "params.read", "target": {"groupId": "tabContext"}},
        placement(MODEL, json!(["GPU-a", "GPU-b"])),
        placement("m/gone.gguf", json!(["GPU-z"])),
    ])
}

fn draft(gpus: Value, values: Value) -> Value {
    json!({"hostId": "box", "engineId": "llama-server", "modelId": MODEL, "gpuUuids": gpus, "values": values})
}

#[test]
fn an_agent_finds_an_available_model_and_card_and_nothing_its_grants_do_not_name() {
    let stand = Stand::new("agent-catalog-find");
    let (_, token) = stand.agent("Codex", grants());
    let (status, catalog) = stand.as_agent(&token, "GET", CATALOG, None);
    assert_eq!(status, 200, "{catalog}");
    let host = &catalog["hosts"][0];
    assert_eq!((host["id"].clone(), host["report"].clone()), (json!("box"), json!("online")));
    assert_eq!(host["ram"], json!({"totalMiB": 65536, "freeMiB": 49152}));
    assert_eq!(host["cards"][0]["uuid"], "GPU-a");
    assert_eq!(host["cards"][0]["memoryFreeMiB"], 20000);
    let ready = &host["placements"][0];
    assert_eq!(ready["modelId"], MODEL);
    assert_eq!(ready["installed"], "yes", "llama.cpp's build of before was found by the scout");
    assert_eq!((ready["available"].clone(), ready["reasons"].clone()), (json!(true), json!([])));
    let gone = &host["placements"][1];
    assert_eq!(gone["available"], false, "negative: a model the library lacks on a card the report lacks");
    assert_eq!(gone["reasons"], json!([{"code": "model_not_in_library"}, {"code": "gpu_missing", "gpuUuid": "GPU-z"}]));
    let model = catalog["models"].as_array().unwrap().iter().find(|row| row["id"] == MODEL).unwrap();
    assert_eq!((model["sizeMiB"].clone(), model["source"].clone()), (json!(8192), json!({"kind": "models-folder"})));

    let (_, found) = stand.as_agent(&token, "GET", &format!("{CATALOG}?q=GONE"), None);
    assert_eq!(found["hosts"][0]["placements"].as_array().unwrap().len(), 1, "the text narrows the placements");
    let (status, refused) = stand.as_agent(&token, "GET", &format!("{CATALOG}?hostId=other"), None);
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "negative: a machine outside the grants");
    assert!(!refused.to_string().contains("other\""), "a refusal says nothing of its target");

    let (_, empty) = stand.agent("Claude Code", json!([]));
    assert_eq!(stand.as_agent(&empty, "GET", CATALOG, None).1["hosts"], json!([]), "negative: no grant, no machine");
    let cookie = [("Cookie", stand.admin.as_str())];
    assert_eq!(stand.call("GET", CATALOG, &cookie, None).0, 401, "negative: a session is no agent");
}

/// The rule of a plan's two lists (#348), held to the codes the API document names: `reasons` holds only what makes a start impossible,
/// and any one of them makes it unavailable; `unknowns` holds what the plan does not know and runs without, and makes nothing
/// unavailable. The two lists of codes share none, so a code moved from one to the other is a change of the document too.
struct Invariant;

impl Invariant {
    fn codes(schema: &str) -> Vec<String> {
        let spec: Value = serde_json::from_str(include_str!("../openapi.json")).unwrap();
        let listed = spec["components"]["schemas"][schema]["properties"]["code"]["enum"].as_array().unwrap();
        listed.iter().map(|code| code.as_str().unwrap().to_string()).collect()
    }

    /// One answer that says `reasons` and `unknowns`, and by `said` whether it is available (`available` or `status`; none to say).
    fn holds(answer: &Value, said: &str) {
        let (refusing, unknowing) = (Self::codes("AgentPlanReason"), Self::codes("AgentPlanUnknown"));
        assert!(refusing.iter().all(|code| !unknowing.contains(code)), "a code is either a refusal or an unknown");
        let codes = |list: &str| -> Vec<String> {
            answer[list]
                .as_array()
                .unwrap_or_else(|| panic!("{list} is always said: {answer}"))
                .iter()
                .map(|row| row["code"].as_str().unwrap().to_string())
                .collect()
        };
        let (reasons, unknowns) = (codes("reasons"), codes("unknowns"));
        assert!(reasons.iter().all(|code| refusing.contains(code)), "only a refusal is a reason: {reasons:?}");
        assert!(unknowns.iter().all(|code| unknowing.contains(code)), "only an unknown is an unknown: {unknowns:?}");
        match said {
            "available" => assert_eq!(answer["available"], json!(reasons.is_empty()), "{answer}"),
            "status" => assert_eq!(answer["status"], json!(if reasons.is_empty() { "ready" } else { "unavailable" }), "{answer}"),
            _ => {}
        }
    }
}

/// Issue #288 under the rule of #424: the catalog and the preview read one standing of the engine, the version of its package in use on
/// the machine — the start's own reading —, and never the help of a build of before. With a version in use the plan is ready whatever the
/// machine's help says (unread, absent, never said); with none in use it is refused in `reasons` before anything is asked of the scout,
/// and a scout that says nothing of its installs leaves it not known. The help #348 could not read was a build of before's: no start
/// runs on one now.
#[test]
fn an_engine_stands_for_an_agent_by_the_version_in_use_and_never_by_a_help_of_before() {
    let stand = Stand::new("agent-help-unread");
    let (_, token) = stand.agent("Codex", grants());
    let set = |key: &str, said: Value| {
        stand.app.admin.saving(|doc| {
            Topology::of(doc).hosts().get_mut("box").unwrap()[key] = said;
        });
    };
    let read = |stand: &Stand| {
        let catalog = stand.as_agent(&token, "GET", CATALOG, None).1;
        let preview = stand.as_agent(&token, "POST", PREVIEW, Some(draft(json!(["GPU-a"]), json!({})))).1;
        (catalog["hosts"][0].clone(), preview)
    };
    let invariant = |(host, preview): &(Value, Value)| {
        Invariant::holds(&host["placements"][0], "available");
        Invariant::holds(preview, "status");
        Invariant::holds(&host["engines"][0], "");
        Invariant::holds(&preview["engine"], "");
    };

    for help in [
        json!({"llama-server": {"state": "failed", "error": "vllm did not answer in time"}}),
        json!({"llama-server": {"state": "absent"}}),
        json!({}),
    ] {
        set("buildFlags", help.clone());
        let said = read(&stand);
        invariant(&said);
        let (host, preview) = said;
        let placement = &host["placements"][0];
        assert_eq!(
            (placement["available"].clone(), placement["installed"].clone(), placement["unknowns"].clone()),
            (json!(true), json!("yes"), json!([])),
            "the version in use, whatever the help {help}: {placement}"
        );
        assert_eq!(
            (preview["status"].clone(), preview["reasons"].clone(), preview["unknowns"].clone()),
            (json!("ready"), json!([]), json!([])),
            "{preview}"
        );
        assert!(preview["config"].is_object(), "the plan is written without the help");
    }

    set("buildFlags", json!({"llama-server": {"state": "read", "flags": ["--ctx-size"]}}));
    for (installs, installed, code) in
        [(json!([]), "no", "engine_not_installed"), (Value::Null, "unknown", "engine_install_unknown")]
    {
        set("installedEngines", installs);
        let said = read(&stand);
        invariant(&said);
        let (host, preview) = said;
        let placement = &host["placements"][0];
        assert_eq!(
            (placement["available"].clone(), placement["installed"].clone()),
            (json!(false), json!(installed)),
            "negative: {code}, whatever the help of before says: {placement}"
        );
        assert_eq!((placement["reasons"].clone(), placement["unknowns"].clone()), (json!([{"code": code}]), json!([])));
        assert_eq!((preview["status"].clone(), preview["reasons"].clone()), (json!("unavailable"), json!([{"code": code}])));
    }
}

#[test]
fn a_preview_plans_the_draft_and_weighs_its_ram_and_vram_by_the_start_s_own_plan() {
    let stand = Stand::new("agent-draft-preview");
    let (_, token) = stand.agent("Codex", grants());
    let (status, roomy) = stand.as_agent(&token, "POST", PREVIEW, Some(draft(json!(["GPU-a"]), json!({"context": 4096}))));
    assert_eq!(status, 200, "{roomy}");
    assert_eq!(roomy["status"], "ready");
    let config = &roomy["config"];
    assert_eq!((config["RUNNER"].clone(), config["MODEL_FILE"].clone()), (json!("llama-server"), json!(MODEL)));
    assert_eq!((config["DEVICE"].clone(), roomy["draft"]["values"]["context"].clone()), (json!("CUDA0"), json!(4096)));
    assert_eq!(roomy["memory"]["ram"]["ram"], Value::Null, "every layer fits the card: nothing is promised to RAM");
    assert_eq!(roomy["memory"]["vram"]["weightsOnCardsMiB"], 8192);
    assert_eq!(
        (roomy["memory"]["vram"]["fit"].clone(), roomy["memory"]["vram"]["unweighed"].clone()),
        (json!("unweighed"), json!(["kvCache", "engineBuffers"])),
        "a file of no header: its cache is weighed by nothing, and no run of it was measured (#349)"
    );

    // The small card: what it cannot hold stays in RAM, by the promise a start sends its scout, and the machine sizes its ceiling by it.
    let (_, tight) = stand.as_agent(&token, "POST", PREVIEW, Some(draft(json!(["GPU-b"]), json!({}))));
    assert_eq!(tight["memory"]["ram"]["ram"]["reserveMiB"], 4096, "{tight}");
    assert_eq!(tight["memory"]["ram"]["ceiling"]["totalMiB"], 65536);
    assert_eq!(tight["memory"]["vram"]["weightsOnCardsMiB"], 4096);
    assert_eq!(
        (tight["memory"]["vram"]["freeMiB"].clone(), tight["memory"]["vram"]["fit"].clone()),
        (json!(4096), json!("unweighed")),
        "defect-history (#349): the weights the promise leaves on the card always \"fit\" it, as the promise takes the rest"
    );

    for (body, why) in [
        (draft(json!([]), json!({})), "the processor is no card of the grant"),
        (draft(json!(["GPU-a"]), json!({"temperature": 0.5})), "a parameter of a group the agent may not read"),
        (json!({"hostId": "box", "engineId": "llama-server", "modelId": "m/other.gguf", "gpuUuids": ["GPU-a"]}), "another model"),
        (json!({"hostId": "box", "engineId": "vllm", "modelId": MODEL, "gpuUuids": ["GPU-a"]}), "another engine"),
    ] {
        let (status, refused) = stand.as_agent(&token, "POST", PREVIEW, Some(body));
        assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "negative: {why}");
    }
    let (status, _) = stand.as_agent(&token, "POST", PREVIEW, Some(json!({"hostId": "box", "command": "rm -rf /"})));
    assert_eq!(status, 400, "negative: a field no draft has");
}

/// Issue #349, the acceptance: a model whose cache of the window it was trained for does not fit the card is not `fits` — and a draft
/// that fits by everything the caravan weighs is not `above` either, since the weights and the cache are no bound of what the engine
/// puts on a card. The preview names what it did not weigh; the cache is the need's own figure, never a second arithmetic of it.
#[test]
fn a_preview_never_says_a_card_fits_by_weights_and_cache_alone_and_names_what_it_did_not_weigh() {
    let stand = Stand::new("agent-draft-preview-cache");
    // A dense 70B-like header over an 8 GiB file: 80 blocks of 8 key-value heads of 128, trained for 128 thousand tokens — a cache of
    // 40 GiB for the trained window, 1.25 GiB for 4096 tokens.
    let header = crate::tests::gguf_of(&[
        ("general.architecture", json!("llama")),
        ("llama.block_count", json!(80)),
        ("llama.embedding_length", json!(8192)),
        ("llama.context_length", json!(131_072)),
        ("llama.attention.head_count", json!(64)),
        ("llama.attention.head_count_kv", json!(8)),
        ("llama.attention.key_length", json!(128)),
        ("llama.attention.value_length", json!(128)),
    ]);
    let wide = "m/wide.gguf";
    let mut file = std::fs::File::create(stand.app.models_dir().join(wide)).unwrap();
    std::io::Write::write_all(&mut file, &header).unwrap();
    file.set_len(8 * 1024 * 1024 * 1024).unwrap();
    let grants = json!([{"action": "params.read", "target": {"groupId": "tabContext"}}, placement(wide, json!(["GPU-a"]))]);
    let (_, token) = stand.agent("Claude Code", grants);
    let vram = |values: Value| {
        let body = json!({"hostId": "box", "engineId": "llama-server", "modelId": wide, "gpuUuids": ["GPU-a"], "values": values});
        let (status, said) = stand.as_agent(&token, "POST", PREVIEW, Some(body));
        assert_eq!(status, 200, "{said}");
        said["memory"]["vram"].clone()
    };

    let trained = vram(json!({}));
    assert_eq!((trained["weightsOnCardsMiB"].clone(), trained["kvCacheMiB"].clone()), (json!(8192), json!(40_960)), "{trained}");
    assert_eq!(trained["freeMiB"], 20_000, "the cache alone is twice the card's free memory");
    assert_ne!(trained["fit"], "fits", "the acceptance of #349");
    assert_eq!(
        (trained["fit"].clone(), trained["needFrom"].clone(), trained["needMiB"].clone(), trained["unweighed"].clone()),
        (json!("unweighed"), json!("parts"), Value::Null, json!(["engineBuffers"])),
        "no whole figure: the parts are said, the engine's own buffers named unweighed"
    );

    let small = vram(json!({"context": 4096}));
    assert_eq!(small["kvCacheMiB"], 1280, "{small}");
    assert_eq!(
        small["fit"], "unweighed",
        "negative: a draft that fits by every weighed part is no refusal, and no promise either"
    );
    assert_eq!(small["unweighed"], json!(["engineBuffers"]));
    assert_eq!(small["lastRun"], Value::Null, "the machine keeps no assembly of it: nothing ever ran");
}

#[test]
fn a_saved_draft_has_its_author_and_a_revision_that_guards_it() {
    let stand = Stand::new("agent-draft-save");
    let (codex, token) = stand.agent("Codex", grants());
    let (status, saved) = stand.as_agent(&token, "POST", SAVE, Some(draft(json!(["GPU-a"]), json!({"context": 4096}))));
    assert_eq!(status, 200, "{saved}");
    let row = &saved["draft"];
    assert_eq!((row["revision"].clone(), row["author"]["agentId"].clone()), (json!(1), json!(codex)));
    assert_eq!((saved["ready"].clone(), saved["unchanged"].clone()), (json!(true), json!(false)));
    let id = row["id"].as_str().unwrap().to_string();
    assert!(id.starts_with('d') && id.len() == 17, "{id}");

    let mut again = draft(json!(["GPU-a"]), json!({"context": 4096}));
    again["id"] = json!(id);
    let (_, same) = stand.as_agent(&token, "POST", SAVE, Some(again.clone()));
    assert_eq!((same["unchanged"].clone(), same["draft"]["revision"].clone()), (json!(true), json!(1)), "a retry writes nothing");
    let mut changed = again.clone();
    changed["values"] = json!({"context": 8192});
    changed["revision"] = json!(1);
    let (_, next) = stand.as_agent(&token, "POST", SAVE, Some(changed.clone()));
    assert_eq!(next["draft"]["revision"], 2, "{next}");
    changed["values"] = json!({"context": 2048});
    assert_eq!(stand.as_agent(&token, "POST", SAVE, Some(changed)).0, 409, "negative: a revision the draft left behind");

    let (_, other) = stand.agent("Claude Code", grants());
    let (status, refused) = stand.as_agent(&other, "POST", SAVE, Some(again.clone()));
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "negative: another account's draft");
    let (_, preview) = stand.as_agent(&token, "POST", PREVIEW, Some(again));
    assert_eq!(preview["current"], json!({"id": id, "revision": 2}), "a preview names the kept draft's revision");

    let (_, catalog) = stand.as_agent(&token, "GET", CATALOG, None);
    assert_eq!(catalog["hosts"][0]["drafts"][0]["id"], json!(id), "the catalog lists the agent's own drafts");
    let (_, theirs) = stand.as_agent(&other, "GET", CATALOG, None);
    assert_eq!(theirs["hosts"][0]["drafts"], json!([]), "negative: and not another account's");
    let cookie = [("Cookie", stand.admin.as_str())];
    let (_, audit) = stand.call("GET", &format!("/api/auth/agent-audit?agentId={codex}"), &cookie, None);
    let saves = audit["events"].as_array().unwrap().iter().filter(|event| event["action"] == "drafts.prepare").count();
    assert_eq!(saves, 4, "every save is journalled with its outcome, the retry and the conflict among them");
}

#[test]
fn a_draft_takes_its_set_s_values_under_its_own_and_refuses_another_engine_s_set() {
    let stand = Stand::new("agent-draft-set");
    let (_, token) = stand.agent("Codex", grants());
    let put = |id: &str, engine: &str| {
        let set = json!({"id": id, "source": "owner", "name": "Long", "engine": engine, "values": {"context": 32768}});
        stand.app.admin.saving(|doc| crate::domain::launch_sets::LaunchSets::put(doc, &stand.app.runners, set, "", "t")).unwrap();
    };
    put("s-long", "llama-server");
    put("s-vllm", "vllm");
    let with = |set: &str, values: Value| {
        let mut body = draft(json!(["GPU-a"]), values);
        body["setId"] = json!(set);
        stand.as_agent(&token, "POST", PREVIEW, Some(body))
    };
    let (status, taken) = with("s-long", json!({}));
    assert_eq!((status, taken["draft"]["values"]["context"].clone()), (200, json!(32768)), "{taken}");
    let (_, over) = with("s-long", json!({"context": 4096}));
    assert!(over["config"].get("CTX_SIZE").is_none() && taken["config"].get("CTX_SIZE").is_none());
    assert_eq!(over["draft"]["values"], json!({"context": 4096}), "the draft keeps the values it settled on");
    for (preview, expected) in [(&taken, "32768"), (&over, "4096")] {
        let body = json!({"config":preview["config"],"values":preview["draft"]["values"]});
        let (_, line) = stand.call("POST", "/api/llama-command-preview", &[("Cookie", &stand.admin)], Some(body));
        assert!(
            line["tokens"]
                .as_array()
                .is_some_and(|words| words.windows(2).any(|pair| pair[0] == "--ctx-size" && pair[1] == expected)),
            "{line}"
        );
    }
    assert_eq!(with("s-vllm", json!({})).0, 400, "negative: a set of another engine");
    assert_eq!(with("s-none", json!({})).0, 404, "negative: a set that is not kept");
}

/// Issue #519, the acceptance in code: an engine whose model field takes a word of its own — one of its package's closed set (the voice
/// clone's `xtts`) or a word its table knows (Moonshine's language `en`) — is planned with that word in its own field, and the word is
/// never looked for in the library: neither the catalog, nor the preview, nor the save says `model_not_in_library` of it. A word the
/// engine does not take is refused in words: the voice clone's name the words it takes.
#[test]
fn a_word_of_the_engine_s_own_stands_in_its_field_and_is_never_looked_for_in_the_library() {
    let stand = Stand::new("agent-draft-engine-word");
    let target =
        |engine: &str, model: &str, gpus: Value| json!({"hostId": "box", "engineId": engine, "modelId": model, "gpuUuids": gpus});
    let grant =
        |engine: &str, model: &str, gpus: Value| json!({"action": "drafts.prepare", "target": target(engine, model, gpus)});
    let grants = json!([
        {"action": "catalog.read", "target": {"hostId": "box"}},
        grant("voice-clone", "xtts", json!(["GPU-a"])),
        grant("moonshine", "en", json!(["GPU-a"])),
        grant("moonshine", "en", json!([])),
        grant("voice-clone", "zipvoice", json!(["GPU-a"])),
        grant("moonshine", "xx", json!([])),
    ]);
    let (_, token) = stand.agent("Codex", grants);
    let library =
        |answer: &Value| answer["reasons"].as_array().unwrap().iter().any(|reason| reason["code"] == "model_not_in_library");

    for (engine, model, field) in [("voice-clone", "xtts", "TTS_ENGINE"), ("moonshine", "en", "MOONSHINE_MODEL")] {
        let (status, preview) = stand.as_agent(&token, "POST", PREVIEW, Some(target(engine, model, json!(["GPU-a"]))));
        assert_eq!(status, 200, "{preview}");
        Invariant::holds(&preview, "status");
        assert!(!library(&preview), "defect-history (#519): {engine} took {model} for a model of the library: {preview}");
        assert_eq!((preview["status"].clone(), preview["config"][field].clone()), (json!("ready"), json!(model)), "{preview}");
        assert_eq!(preview["model"], json!({"id": model, "source": {"kind": "engine"}}), "the engine's own word, said as one");
        let (status, saved) = stand.as_agent(&token, "POST", SAVE, Some(target(engine, model, json!(["GPU-a"]))));
        assert_eq!((status, saved["ready"].clone()), (200, json!(true)), "{saved}");
    }
    // On the processor the model is never the library's either; where the placement goes there is #520's question (below).
    let (_, processor) = stand.as_agent(&token, "POST", PREVIEW, Some(target("moonshine", "en", json!([]))));
    assert!(!library(&processor), "{processor}");

    let (_, catalog) = stand.as_agent(&token, "GET", CATALOG, None);
    let placements = catalog["hosts"][0]["placements"].as_array().unwrap();
    for placement in placements {
        Invariant::holds(placement, "available");
        assert!(!library(placement), "the catalog reads the same rule: {placement}");
    }
    let xtts = placements.iter().find(|row| row["modelId"] == "xtts").unwrap();
    assert_eq!(xtts["available"], true, "{xtts}");
    let models = catalog["models"].as_array().unwrap();
    assert!(models.contains(&json!({"id": "xtts", "source": {"kind": "engine"}})), "{models:?}");
    assert!(models.contains(&json!({"id": "en", "source": {"kind": "engine"}})), "{models:?}");

    let zipvoice = placements.iter().find(|row| row["modelId"] == "zipvoice").unwrap();
    let refused = zipvoice["reasons"].as_array().unwrap();
    assert_eq!(
        (zipvoice["available"].clone(), refused.len(), refused[0]["code"].clone()),
        (json!(false), 1, json!("engine_refuses"))
    );
    let (status, said) = stand.as_agent(&token, "POST", PREVIEW, Some(target("voice-clone", "zipvoice", json!(["GPU-a"]))));
    assert_eq!(status, 400, "negative: no engine of the voice clone is zipvoice: {said}");
    let words = said["error"].as_str().unwrap();
    assert!(["TTS_ENGINE", "xtts", "cosyvoice", "f5", "zipvoice"].iter().all(|word| words.contains(word)), "{words}");
    assert_eq!(refused[0]["message"], json!(words), "the catalog and the preview say the engine's one refusal");
    let (status, said) = stand.as_agent(&token, "POST", PREVIEW, Some(target("moonshine", "xx", json!([]))));
    assert_eq!(status, 400, "negative: a language Moonshine's table does not hold: {said}");
    assert!(said["error"].as_str().unwrap().contains("xx"), "{said}");
}

/// Issue #520, the acceptance in code: an agent drafts an engine its package says computes on the processor alone (moonshine) with no
/// card, on a machine of two cards, and the plan is ready: its config shows the engine no card, the plan takes none, and neither the
/// preview, nor the save, nor the catalog says a reason of the placement. An engine whose package does not say so (the voice clone) is
/// still refused the processor by name, in the preview and in the catalog alike.
#[test]
fn an_engine_on_the_processor_alone_is_drafted_there_and_takes_no_card() {
    let stand = Stand::new("agent-draft-cpu-only");
    let target = |engine: &str, model: &str| json!({"hostId": "box", "engineId": engine, "modelId": model, "gpuUuids": []});
    let grants = json!([
        {"action": "catalog.read", "target": {"hostId": "box"}},
        {"action": "drafts.prepare", "target": target("moonshine", "en")},
        {"action": "drafts.prepare", "target": target("voice-clone", "xtts")},
    ]);
    let (_, token) = stand.agent("Codex", grants);

    let (status, preview) = stand.as_agent(&token, "POST", PREVIEW, Some(target("moonshine", "en")));
    assert_eq!((status, preview["status"].clone(), preview["reasons"].clone()), (200, json!("ready"), json!([])), "{preview}");
    assert_eq!(preview["config"]["ENV"], "CUDA_VISIBLE_DEVICES=", "the engine is shown no card: {preview}");
    assert_eq!(preview["cards"], json!([]), "the plan takes no card of the two: {preview}");
    assert_eq!(preview["memory"]["vram"]["fit"], "processor", "its memory weighs no card: {preview}");
    let (status, saved) = stand.as_agent(&token, "POST", SAVE, Some(target("moonshine", "en")));
    assert_eq!((status, saved["ready"].clone(), saved["reasons"].clone()), (200, json!(true), json!([])), "{saved}");

    let (status, refused) = stand.as_agent(&token, "POST", PREVIEW, Some(target("voice-clone", "xtts")));
    assert_eq!(
        (status, refused["status"].clone(), refused["config"].clone()),
        (200, json!("unavailable"), Value::Null),
        "{refused}"
    );
    assert_eq!(
        refused["reasons"],
        json!([{"code": "placement_cpu_unsupported"}]),
        "negative: not on the processor alone: {refused}"
    );

    let (_, catalog) = stand.as_agent(&token, "GET", CATALOG, None);
    let placements = catalog["hosts"][0]["placements"].as_array().unwrap();
    let of = |engine: &str| placements.iter().find(|row| row["engineId"] == engine).unwrap();
    let moonshine = of("moonshine");
    let said = (moonshine["processor"].clone(), moonshine["available"].clone(), moonshine["reasons"].clone());
    assert_eq!(said, (json!(true), json!(true), json!([])), "the catalog reads the same rule: {moonshine}");
    let clone = of("voice-clone");
    assert_eq!(
        clone["reasons"],
        json!([{"code": "placement_cpu_unsupported"}]),
        "negative: the catalog refuses it alike: {clone}"
    );
}

#[test]
fn a_preview_with_no_engine_id_refuses_without_creating_one() {
    let stand = Stand::new("agent-no-id");
    let (_, token) = stand.agent("Codex", grants());
    stand.app.admin.saving(|doc| doc.insert("engineIds".into(), json!({"ids":[],"next":1})));
    let read = || stand.app.admin.read(|doc| (doc.get("engineIds").cloned(), doc.get("paramEntries").cloned()));
    let before = read();
    let (status, answer) = stand.as_agent(&token, "POST", PREVIEW, Some(draft(json!(["GPU-a"]), json!({"context":4096}))));
    assert_eq!(status, 400, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("engine ID"), "{answer}");
    assert_eq!(read(), before);
}

#[test]
fn package_fields_survive_save_and_alias_values_are_never_reinterpreted_as_fields() {
    let stand = Stand::new("agent-package-fields");
    let target = |engine: &str| json!({"hostId":"box","engineId":engine,"modelId":MODEL,"gpuUuids":["GPU-a"]});
    let mut allowed = grants();
    for engine in ["translate", "seamless", "custom"] {
        allowed.as_array_mut().unwrap().push(json!({"action":"drafts.prepare","target":target(engine)}));
    }
    let (_, token) = stand.agent("Codex", allowed);
    let ask = |route, body| stand.as_agent(&token, "POST", route, Some(body));
    let before = || stand.app.admin.read(|doc| doc.get("agentDrafts").cloned());
    for engine in ["translate", "seamless", "custom", "llama-server"] {
        for field in ["MODEL_FILE", "N_GPU_LAYERS", "MAIN_GPU", "RUNNER", "PORT", "API_KEY", "DEVICE", "ENV", "u-language"] {
            let mut body = target(engine);
            body["fields"] = json!({(field):"PRIVATE"});
            let (status, refusal) = ask(SAVE, body);
            assert_eq!(status, 400, "{engine} {field} {refusal}");
            assert!(!refusal.to_string().contains("PRIVATE"));
        }
        if engine != "llama-server" {
            let mut body = target(engine);
            body["values"] = json!({"target-language":"PRIVATE"});
            for path in [PREVIEW, SAVE] {
                let (status, refusal) = ask(path, body.clone());
                assert_eq!(status, 400, "{refusal}");
                assert!(refusal.to_string().contains("target-language") && !refusal.to_string().contains("PRIVATE"));
            }
        }
    }
    assert!(before().is_none_or(|rows| rows.as_object().unwrap().is_empty()));
    for (engine, field, word) in [("translate", "TRANSLATE_TGT_LANG", "deu_Latn"), ("seamless", "SEAMLESS_TGT_LANG", "deu")] {
        let mut body = target(engine);
        body["fields"] = json!({(field):word});
        let (status, preview) = ask(PREVIEW, body.clone());
        assert_eq!(status, 200, "{preview}");
        assert_eq!(preview["config"][field], word);
        let (status, saved) = ask(SAVE, body);
        assert_eq!(status, 200, "{saved}");
        assert_eq!(saved["draft"]["fields"][field], word);
        let draft = &saved["draft"];
        let mut retry = target(engine);
        for key in ["id", "revision", "fields"] {
            retry[key] = draft[key].clone();
        }
        assert_eq!(ask(SAVE, retry).1["unchanged"], true);
        assert!(crate::domain::agent_assembly::DraftAsk::of_kept(draft).is_ok());
    }
}

#[test]
fn every_missing_command_is_named_before_preview_or_save() {
    let stand = Stand::new("draft-missing-commands");
    let (_, token) = stand.agent("Codex", grants());
    let number = stand.app.admin.saving(|doc| {
        let id = crate::domain::engine_ids::EngineIds::first_of_engine(doc, &stand.app.runners, "llama-server")
            .unwrap()
            .unwrap()
            .number;
        for key in ["context", "kv-cache"] {
            let alias = &mut doc["paramEntries"][key];
            alias["group"] = json!("tabContext");
            alias["commands"].as_object_mut().unwrap().shift_remove(&id);
        }
        id
    });
    let before = || stand.app.admin.read(|doc| doc.get("agentDrafts").cloned());
    let kept = before();
    let ask = |path| {
        stand.as_agent(&token, "POST", path, Some(draft(json!(["GPU-a"]), json!({"context":987654,"kv-cache":"PRIVATE"}))))
    };
    let (status, answer) = ask(PREVIEW);
    assert_eq!(status, 400, "{answer}");
    let error = answer["error"].as_str().unwrap();
    for word in [number.as_str(), "context", "kv-cache", "/params"] {
        assert!(error.contains(word), "{answer}");
    }
    assert!(!answer.to_string().contains("987654") && !answer.to_string().contains("PRIVATE"));
    let (status, saved) = ask(SAVE);
    assert_eq!(status, 400, "{saved}");
    assert_eq!(saved["error"], answer["error"]);
    assert_eq!(before(), kept);
}

/// The three rows with cleared fields exercise different boundaries. SetOnEngine's intermediate values are not a saved set.
struct ClearedDraft<'a> {
    stand: &'a Stand,
    token: &'a str,
}

impl ClearedDraft<'_> {
    fn snapshot(&self) -> Value {
        self.stand.app.admin.read(|doc| {
            json!({
                "drafts":doc.get("agentDrafts"), "sets":doc.get("launchSets"), "topology":doc.get("topology")
            })
        })
    }

    fn admin(&self, path: &str, body: Option<Value>) -> (u16, Value) {
        self.stand.call(if body.is_some() { "POST" } else { "GET" }, path, &[("Cookie", &self.stand.admin)], body)
    }

    fn refused(&self, body: &Value, status: u16, reason: &str) {
        let before = self.snapshot();
        for path in [PREVIEW, SAVE] {
            let (code, answer) = self.stand.as_agent(self.token, "POST", path, Some(body.clone()));
            assert_eq!(code, status, "{path}: {answer}");
            assert_eq!(answer["error"], reason, "{path}: {answer}");
            assert_eq!(self.snapshot(), before, "{path}");
        }
    }

    /// The stored draft has the same values as the preview. Compare the actual command words with the empty form's line.
    fn words(&self, body: &Value, expected: &Value) -> Vec<Value> {
        let mut before = self.snapshot();
        let (code, preview) = self.stand.as_agent(self.token, "POST", PREVIEW, Some(body.clone()));
        assert_eq!(code, 200, "{preview}");
        assert_eq!(preview["draft"]["values"], *expected);
        assert_eq!(self.snapshot(), before);
        let (code, saved) = self.stand.as_agent(self.token, "POST", SAVE, Some(body.clone()));
        assert_eq!(code, 200, "{saved}");
        let id = saved["draft"]["id"].as_str().unwrap();
        assert_eq!(saved["draft"]["values"], *expected);
        let after = self.snapshot();
        assert_eq!(after["drafts"][id]["values"], *expected);
        before["drafts"][id] = after["drafts"][id].clone();
        assert_eq!(after, before);
        let request =
            json!({"config":preview["config"],"engineId":"E1","values":after["drafts"][id]["values"],"runnerCommand":true});
        let (code, line) = self.admin("/api/llama-command-preview", Some(request));
        assert_eq!(code, 200, "{line}");
        assert_eq!(line["ok"], true, "{line}");
        let words = line["tokens"].as_array().unwrap();
        assert!(words.iter().any(|word| word.as_str().is_some_and(|s| s.ends_with(MODEL))), "{line}");
        words.clone()
    }

    fn check(&self, set: &Value, linked: &Value, cleared: &str) {
        let first = match cleared {
            "context,kv-cache,u-prompt-cache,u-temperature" => "context",
            "u-vllm-only" | "u-loop" => cleared,
            _ => panic!("unexpected cleared aliases: {cleared}"),
        };
        let before = self.snapshot();
        let mut create = set.clone();
        create["id"] = json!("newset");
        let (code, refused) = self.admin("/api/launch-sets/put", Some(create));
        assert_eq!(code, 400, "{refused}");
        assert_eq!(refused["error"], format!("invalid value for {first}"));
        assert_eq!(self.snapshot(), before);

        // An old record remains on disk, excluded by LaunchSets::structure, even for an agent with all required grants.
        let (code, list) = self.admin("/api/launch-sets", None);
        assert_eq!(code, 200, "{list}");
        assert_eq!(list["unread"], 1);
        assert_eq!(list["sets"], json!([]));
        self.refused(linked, 404, "Unknown launch set");

        // LaunchValues.of (test_js_launch_sets.py) emits {}, without a setId. A direct input still checks command ownership.
        let empty = self.words(&draft(json!([]), json!({})), &json!({}));
        for flag in ["--ctx-size", "--cache-type-k", "--cache-type-v", "--temp", "--cache-prompt", "--no-cache-prompt", "--loop"]
        {
            assert!(!empty.contains(&json!(flag)), "{empty:?}");
        }
        let direct = draft(json!([]), set["values"].clone());
        let (_, limited) = self.stand.agent(first, json!([placement(MODEL, json!([]))]));
        let previous = self.snapshot();
        for path in [PREVIEW, SAVE] {
            let (code, denied) = self.stand.as_agent(&limited, "POST", path, Some(direct.clone()));
            assert_eq!((code, denied["code"].clone()), (403, json!("insufficient_scope")));
            assert_eq!(self.snapshot(), previous);
        }
        if first == "u-vllm-only" {
            self.refused(
                &direct,
                400,
                "No command on E1 for u-vllm-only. Send values without these aliases or add their commands on /params.",
            );
            self.refused(&draft(json!([]), json!({"u-vllm-only":0.25,"u-language":"eng_Latn"})), 400,
                "No command on E1 for u-vllm-only, u-language. Send values without these aliases or add their commands on /params.");
        } else {
            assert_eq!(self.words(&direct, &set["values"]), empty);
        }
        let (control, extra) = if first == "context" {
            (json!({"u-loop":true}), vec![json!("--loop")])
        } else {
            (json!({"u-temperature":"0.75"}), vec![json!("--temp"), json!("0.75")])
        };
        assert_eq!(self.words(&draft(json!([]), control.clone()), &control), [empty.clone(), extra].concat());

        let window = json!({"context":4096});
        let put = json!({"id":"ctrl","name":"control","source":"owner","values":window});
        assert_eq!(self.admin("/api/launch-sets/put", Some(put)).0, 200);
        let (code, list) = self.admin("/api/launch-sets", None);
        assert_eq!(code, 200);
        assert_eq!(list["unread"], 1);
        assert_eq!(list["sets"].as_array().unwrap().len(), 1);
        assert_eq!(list["sets"][0]["id"], "ctrl");
        let mut ctrl = linked.clone();
        ctrl["setId"] = json!("ctrl");
        assert_eq!(self.words(&ctrl, &window), [empty, vec![json!("--ctx-size"), json!("4096")]].concat());
    }
}

/// The same inputs as SetOnEngine.apply. The page can show omissions, the agent must get the complete set or a refusal.
#[test]
fn draft_on_the_shared_alias_table() {
    let table: Value = serde_json::from_str(include_str!("../../../../../../scripts/fixtures/set-on-alias-cases.json")).unwrap();
    let catalog = &table["catalog"];
    let stand = Stand::new("draft-on-aliases");
    let mut rights = json!([placement(MODEL,json!([])),{"action":"params.read","target":{"groupId":"tabContext"}}]);
    let entries = rights.as_array_mut().unwrap();
    entries.push(json!({"action":"params.read","target":{"groupId":"tabSampling"}}));
    for engine in ["vllm", "translate", "custom"] {
        let mut right = placement(MODEL, json!([]));
        right["target"]["engineId"] = json!(engine);
        entries.push(right);
    }
    let (_, token) = stand.agent("Codex", rights);
    let cases = table["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    let mut empty = std::collections::BTreeSet::new();
    let mut original = 0;
    let mut errors = Vec::new();
    for case in cases {
        let mut set = case["set"].clone();
        set["id"] = json!("shared");
        set["source"] = json!("owner");
        set["name"] = json!("Shared");
        stand.app.admin.saving(|doc| {
            let ids: Vec<_> = catalog["engineIds"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, row)| json!({"number":row["number"],"engine":row["engine"],"version":{"kind":"package"},"place":i+1}))
                .collect();
            doc.insert("engineIds".into(), json!({"next":14,"ids":ids}));
            let mut groups = json!({});
            for group in catalog["groups"].as_array().unwrap() {
                groups[group["id"].as_str().unwrap()] = group.clone();
            }
            doc.insert("paramGroups".into(), json!({"groups":groups,"order":["tabContext","tabSampling"]}));
            let mut aliases = json!({});
            for row in catalog["aliases"].as_array().unwrap() {
                let mut stored = row.clone();
                stored["comment"] = row["name"].clone();
                aliases[row["id"].as_str().unwrap()] = stored;
            }
            doc.insert("paramEntries".into(), if case["unread"] == true { json!("unread") } else { aliases });
            doc.insert("launchSets".into(), json!({"shared":set}));
        });
        let mut body = draft(json!([]), json!({}));
        body["engineId"] = case["runner"].clone();
        body["setId"] = json!("shared");
        let mut cleared: Vec<_> = set["values"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, v)| v.is_null() || *v == "")
            .map(|(id, _)| id.as_str())
            .collect();
        if !cleared.is_empty() {
            cleared.sort_unstable();
            let key = cleared.join(",");
            assert!(empty.insert(key.clone()), "duplicate {key}");
            ClearedDraft { stand: &stand, token: &token }.check(&set, &body, &key);
            assert_eq!(stand.app.admin.read(|doc| doc["launchSets"]["shared"].clone()), set);
            continue;
        }
        original += 1;
        let (status, answer) = stand.as_agent(&token, "POST", PREVIEW, Some(body.clone()));
        let filtered = case.get("notForModel").is_some();
        if case["runner"] == "llama-server" && set["engine"] == "llama-server" {
            let (code, kept) = stand.as_agent(&token, "POST", SAVE, Some(body.clone()));
            if code != 200 || kept["draft"]["values"] != set["values"] {
                errors.push(format!("save on E1: {code} {}", kept["error"]));
            }
            stand.app.admin.saving(|doc| {
                let ids = &mut doc["engineIds"]["ids"];
                ids[0]["place"] = json!(2);
                ids[1]["place"] = json!(1);
                ids.as_array_mut().unwrap().swap(0, 1);
            });
            let drafts = || stand.app.admin.read(|doc| doc.get("agentDrafts").cloned());
            let before = drafts();
            let (code, refused) = stand.as_agent(&token, "POST", PREVIEW, Some(body.clone()));
            let saved = stand.as_agent(&token, "POST", SAVE, Some(body.clone()));
            let message = refused["error"].as_str().unwrap_or("");
            if code != 400
                || !message.contains("E2")
                || !message.contains("context")
                || message.contains("8192")
                || saved.0 != code
                || saved.1["error"] != refused["error"]
                || before != drafts()
            {
                errors.push(format!("E2: {code} {message}"));
            }
        }
        if case["skipped"] == json!([]) || filtered {
            if status != 200 || answer["draft"]["values"] != case["set"]["values"] {
                errors.push(format!("{} {status} {} {}", case["why"], answer["error"], answer["draft"]["values"]));
            }
            if filtered {
                body["setId"] = Value::Null;
                body["values"] = case["values"].clone();
                let (status, answer) = stand.as_agent(&token, "POST", PREVIEW, Some(body));
                assert_eq!(status, 200, "{answer} {errors:?}");
                assert_eq!(answer["draft"]["values"], case["values"]);
            }
        } else {
            let saved = stand.as_agent(&token, "POST", SAVE, Some(body));
            if status < 400 || saved.0 != status || saved.1["error"] != answer["error"] || answer.to_string().contains("q5_1") {
                errors.push(format!("{} {status} {}", case["why"], answer["error"]));
            }
        }
        assert_eq!(stand.app.admin.read(|doc| doc["launchSets"]["shared"].clone()), set);
    }
    assert_eq!((original, empty.len()), (18, 3));
    assert!(errors.is_empty(), "{errors:?}");
}
