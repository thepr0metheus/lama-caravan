#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the test's own, and answers it compares itself")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;

/// The controller with two accounts, a viewer and an administrator, and the routes of the real one.
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    admin: String,
    viewer: String,
    routes: RouteTable,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(
            &folder.path,
            &[("CARAVAN_OUTSIDE_URL", "http://127.0.0.1:1"), ("CARAVAN_HUB_URL", "http://127.0.0.1:1")],
            HandClock::at(1_000),
        );
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
        Self { _folder: folder, routes: AllRoutes::table().unwrap(), admin: cookie(1), viewer: cookie(2), app }
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, answer) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if answer.is_empty() { Value::Null } else { serde_json::from_str(answer).unwrap() })
    }

    fn as_admin(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.admin.as_str())], body)
    }

    fn as_viewer(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.viewer.as_str())], body)
    }
}

#[test]
fn a_viewer_reads_an_administrator_changes_and_stale_edits_fail() {
    let s = Stand::new("nominations-http");
    let body = json!({"revision":0,"name":"Sewing"});
    let path = "/api/nominations/save";
    assert_eq!(s.as_viewer("POST", path, Some(body.clone())).0, 403);
    assert_eq!(s.as_admin("POST", path, Some(body.clone())).0, 200);
    assert_eq!(s.as_admin("POST", path, Some(body)).0, 409);
    let (status, page) = s.as_viewer("GET", "/api/nominations", None);
    assert_eq!(status, 200);
    assert_eq!(page["revision"], 1);
    assert_eq!(page["nominations"]["n1"]["name"], "Sewing");
    assert!(page["changes"][0].get("before").is_none());
    let (status, brief) =
        s.as_admin("POST", "/api/nominations/brief", Some(json!({"nomination":"code","count":3,"wish":"short"})));
    assert_eq!(status, 200);
    assert!(brief["text"].as_str().unwrap().contains("/api/agent/nominations/tasks"));
}
const ACCOUNTS: &str = "/api/auth/agents";
impl Stand {
    /// An agent's account with these grants, its token issued: its ID and its token.
    fn agent(&self, name: &str, grants: Value) -> (String, String) {
        let (_, created) = self.as_admin("POST", ACCOUNTS, Some(json!({"action": "create", "name": name})));
        let id = created["account"]["id"].as_str().unwrap().to_string();
        let issue = json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000});
        let token = self.as_admin("POST", ACCOUNTS, Some(issue)).1["token"].as_str().unwrap().to_string();
        let set = json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants});
        assert_eq!(self.as_admin("POST", ACCOUNTS, Some(set)).0, 200, "the grants of {name}");
        (id, token)
    }

    fn as_agent(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Authorization", &format!("Bearer {token}"))], body)
    }
    fn no_answer(dir: &std::path::Path) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                Self::no_answer(&path)
            } else {
                let data = std::fs::read(&path).unwrap();
                assert!(!String::from_utf8_lossy(&data).contains("RejectedReplyWhichMustNotPersist"), "{path:?}");
            }
        }
    }
}

#[test]
fn agents_have_two_independent_rights_and_never_store_an_answer() {
    let s = Stand::new("nominations-agents");
    let (_, writer) = s.agent("Writer", json!([{"action":"nominations.write","target":{}}]));
    let (_, marker) = s.agent("Marker", json!([{"action":"nominations.results","target":{}}]));
    let (_, none) = s.agent("Reader", json!([]));
    let base = "/api/agent/nominations";
    assert_eq!(s.as_agent(&none, "GET", base, None).0, 403);
    assert_eq!(s.as_agent(&marker, "GET", base, None).0, 200);
    let post = |token: &str, op: &str, b: Value| s.as_agent(token, "POST", &format!("{base}/{op}"), Some(b));
    for token in [&writer, &marker] {
        let night = json!({"action":"night","enabled":true});
        assert_ne!(post(token, "check", night.clone()).0, 200);
        assert_ne!(s.as_agent(token, "POST", "/api/nominations/check", Some(night)).0, 200);
        assert!(s.as_agent(token, "GET", base, None).1.get("check").is_none());
    }
    let b = json!({"revision":0,"nomination":"code","add":[{"text":"How many?"}]});
    assert_eq!(post(&marker, "tasks", b.clone()).0, 403);
    let (status, added) = post(&writer, "tasks", b);
    assert_eq!(status, 200, "{added}");
    assert_eq!(added["change"]["by"]["name"], "Writer");
    assert_ne!(post(&writer, "delete", json!({"revision":1,"nomination":"code"})).0, 200);
    crate::nominations::Book::edit(&s.app.nominations, |b| {
        b["participants"]["p"] = json!({"id":"p","name":"Sky"});
        Ok(Value::Null)
    })
    .unwrap();
    let mut b = json!({"revision":1,"participant":"p","results":[{"task":added["ids"][0],"mark":"yes","seconds":2}]});
    assert_eq!(post(&writer, "results", b.clone()).0, 403);
    b["testedAt"] = json!("2025-02-29");
    assert_eq!(post(&marker, "results", b.clone()).0, 400);
    b["testedAt"] = json!("2024-02-29");
    for version in ["not a version", "a/b", ".bad", &"v".repeat(81), "α"] {
        b["version"] = json!(version);
        assert_eq!(post(&marker, "results", b.clone()).0, 400);
    }
    b["version"] = json!("v".repeat(65));
    assert_eq!(post(&marker, "results", b.clone()).0, 200);
    let page = s.as_agent(&marker, "GET", base, None).1;
    assert_eq!(page["results"]["p"][added["ids"][0].as_str().unwrap()]["testedAt"], "2024-02-29");
    b["revision"] = json!(2);
    b["results"][0]["answer"] = json!("RejectedReplyWhichMustNotPersist");
    assert_eq!(post(&marker, "results", b.clone()).0, 400);
    assert_eq!(s.as_admin("POST", "/api/nominations/results", Some(b)).0, 400);
    s.app.agent_access.save_audit(None);
    Stand::no_answer(&s._folder.path);
    let hide = json!({"revision":2,"participant":"p","hidden":true});
    assert_eq!(s.as_admin("POST", "/api/nominations/participants", Some(hide)).0, 200);
    let page = s.as_agent(&writer, "GET", base, None).1;
    assert_eq!(page["participants"], json!({}));
    assert_eq!(page["results"], json!({}));
    assert!(!page.to_string().contains("Sky"));
}

#[test]
fn nominations_follow_text_builds_and_retain_tested_facts_after_removal() {
    let s = Stand::new("nominations-auto");
    let id = "c12345678";
    s.app.admin.change(|doc| {
        doc.insert(
            "topology".into(),
            json!({
                "onDemandGroups":{"g1":{"hostId":"test","cellIds":[id,"c12345679"]}},
                "serverSlots":{
                    id:{"config":{"RUNNER":"llama-server","MODEL_FILE":"Lake/default/blue.gguf","EXTRA_ARGS":"--loop-passes 2"}},
                    "c12345679":{"config":{"RUNNER":"whisper","MODEL_FILE":"Voice/default/red.gguf"}}
                }
            }),
        );
    });
    let page = s.as_admin("GET", "/api/nominations", None).1;
    let p = &page["builds"][id]["id"];
    assert_eq!(page["participants"].as_object().unwrap().len(), 1);
    assert_eq!(page["participants"][p.as_str().unwrap()]["passes"], 2);
    assert_eq!(page["builds"][id]["passChoices"], json!([2, 3, 4]));
    let q =
        s.as_admin("POST", "/api/nominations/tasks", Some(json!({"nomination":"code","revision":0,"add":[{"text":"One?"}]}))).1;
    let result = json!({"revision":1,"participant":p,"results":[{"task":q["ids"][0],"mark":"yes"}]});
    assert_eq!(s.as_admin("POST", "/api/nominations/results", Some(result)).0, 200);
    s.app.admin.change(|doc| {
        doc.remove("topology");
    });
    let page = s.as_admin("GET", "/api/nominations", None).1;
    assert_eq!(page["participants"][p.as_str().unwrap()]["buildGone"], true);
    assert_eq!(page["scores"]["all"]["passed"], 1);
}

#[test]
fn nominations_refuse_the_whole_batch_and_keep_the_reference_answer_on_replacement() {
    let s = Stand::new("nominations-batch");
    let url = "/api/nominations/tasks";
    let batch = json!({"revision":0,"nomination":"logic","add":[{"text":"One?"},{"text":"Two?"},{"text":" "}]});
    let (status, error) = s.as_admin("POST", url, Some(batch));
    assert_eq!(status, 400);
    assert_eq!(error["params"]["index"], "3");
    let before = s.as_admin("GET", "/api/nominations", None).1;
    assert_eq!(before["revision"], 0);
    assert_eq!(before["tasks"], json!({}));
    let add = json!({"revision":0,"nomination":"logic","add":[{"text":"One?","answer":"A"}]});
    let id = s.as_admin("POST", url, Some(add)).1["ids"][0].clone();
    let replace = json!({"revision":1,"nomination":"logic","replace":[{"task":id,"text":"Two?","answer":"B"}]});
    let next = s.as_admin("POST", url, Some(replace)).1["ids"][0].clone();
    assert_ne!(id, next);
    let page = s.as_admin("GET", "/api/nominations", None).1;
    assert_eq!(page["tasks"][id.as_str().unwrap()]["answer"], "A");
    assert_eq!(page["tasks"][id.as_str().unwrap()]["removed"], true);
    assert_eq!(page["tasks"][next.as_str().unwrap()]["answer"], "B");
}

#[test]
fn nominations_identify_builds_by_effective_thinking() {
    let s = Stand::new("nominations-thinking");
    let mut slots = json!({});
    let mut ids = Vec::new();
    for (index, (extra, field)) in [
        ("--chat-template-kwargs '{\"enable_thinking\": false}'", json!("on")),
        ("--default-chat-template-kwargs '{\"enable_thinking\":true}'", json!("off")),
        ("", Value::Null),
        ("", json!("0")),
        ("", json!("off")),
        ("", json!(false)),
        ("", json!("")),
        ("--reasoning on --reasoning-budget 0 --reasoning on", Value::Null),
        ("--reasoning off --reasoning=on --reasoning-budget 12", Value::Null),
        ("--reasoning auto", json!("on")),
        ("--chat-template-kwargs '{broken}'", json!("on")),
        ("--reasoning off", json!("on")),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("c{:08}", index + 1);
        let mut config = json!({"RUNNER":"llama-server","MODEL_FILE":"Lake/default/blue.gguf","EXTRA_ARGS":extra});
        if !field.is_null() {
            config["ENABLE_THINKING"] = field;
        }
        slots[&id] = json!({"config":config});
        ids.push(id);
    }
    s.app.admin.change(|doc| {
        doc.insert("topology".into(), json!({"onDemandGroups":{"g1":{"hostId":"test","cellIds":ids}},"serverSlots":slots}));
    });
    let page = s.as_admin("GET", "/api/nominations", None).1;
    let build = |i: usize| &page["builds"][&ids[i]];
    for (i, group) in [0, 1, 2, 0, 0, 0, 2, 0, 1, 2, 2, 0].into_iter().enumerate() {
        assert_eq!(build(i)["thinking"], [json!(false), json!(true), Value::Null][group], "case {i}");
        assert_eq!(build(i)["id"], build(group)["id"]);
    }
    assert_eq!(page["participants"].as_object().unwrap().len(), 3);
}

fn delete_part_of_a_batch(whole: bool) {
    let s = Stand::new(if whole { "nominations-history-category" } else { "nominations-history-task" });
    let (_, token) = s.agent("Marker", json!([{"action":"nominations.results","target":{}}]));
    let admin = |op: &str, body: Value| s.as_admin("POST", &format!("/api/nominations/{op}"), Some(body));
    let category = if whole { "logic" } else { "code" };
    let a = admin("tasks", json!({"revision":0,"nomination":"code","add":[{"text":"First?"}]})).1["ids"][0].clone();
    let b = admin("tasks", json!({"revision":1,"nomination":category,"add":[{"text":"ErasedQuestion?"}]})).1["ids"][0].clone();
    crate::nominations::Book::edit(&s.app.nominations, |book| {
        book["participants"]["p"] = json!({"id":"p","name":"Sky"});
        Ok(Value::Null)
    })
    .unwrap();
    assert_eq!(admin("results", json!({"revision":2,"participant":"p","results":[{"task":a,"mark":"no"}]})).0, 200);
    let both = json!({"revision":3,"participant":"p","results":[{"task":a,"mark":"yes"},{"task":b,"mark":"no"}]});
    assert_eq!(s.as_agent(&token, "POST", "/api/agent/nominations/results", Some(both)).0, 200);
    assert_eq!(admin("undo", json!({"revision":4,"change":3})).0, 409);
    assert_eq!(admin("tasks", json!({"revision":4,"nomination":category,"remove":[b]})).0, 200);
    let delete = if whole { json!({"revision":5,"nomination":category}) } else { json!({"revision":5,"task":b}) };
    assert_eq!(admin("delete", delete).0, 200);
    let contents = std::fs::read_to_string(s.app.paths.admin_state_file.with_file_name("nominations.json")).unwrap();
    assert!(!contents.contains("ErasedQuestion"));
    let (status, error) = admin("undo", json!({"revision":6,"change":3}));
    assert_eq!(status, 409);
    assert_eq!(error["params"]["who"], "Marker");
    assert_eq!(admin("undo", json!({"revision":6,"change":4})).0, 200);
    let page = s.as_admin("GET", "/api/nominations", None).1;
    assert_eq!(page["results"]["p"].as_object().unwrap().len(), 1);
    assert_eq!(page["results"]["p"][a.as_str().unwrap()]["mark"], "no");
}
#[test]
fn nominations_deleting_a_task_preserves_unrelated_conflicts() {
    delete_part_of_a_batch(false)
}
#[test]
fn nominations_deleting_a_category_preserves_unrelated_conflicts() {
    delete_part_of_a_batch(true)
}

#[test]
fn nominations_preserve_template_json_from_alias_commands() {
    use crate::domain::{aliases::Aliases, engine_ids::EngineIds};
    let s = Stand::new("nominations-alias");
    let app = &s.app;
    let engine = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap().number);
    let draft = json!({"name":"Template", "group":"tabChat","comment":"Template switch","template":{"type":"boolean"},
        "commands":{&engine:{"on":["--chat-template-kwargs",r#"{"enable_thinking":true}"#],
            "off":["--chat-template-kwargs",r#"{"enable_thinking":false}"#]}}});
    let alias = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    let key = alias["id"].as_str().unwrap();
    let build = |values: Value, extra: &str| {
        json!({"engineId":engine,"values":values,
        "config":{"MODEL_FILE":"Lake/default/blue.gguf","EXTRA_ARGS":extra}})
    };
    app.admin.change(|doc| {
        doc.insert(
            "topology".into(),
            json!({"onDemandGroups":{"g1":{"hostId":"test","cellIds":["c12345671","c12345672","c12345673","c12345674"]}},
           "serverSlots":{"c12345671":build(json!({key:false}),""),"c12345672":build(json!({key:true}),""),
            "c12345673":build(json!({}),""),"c12345674":build(json!({key:false}),"--reasoning on")}}),
        );
    });
    let page = s.as_admin("GET", "/api/nominations", None).1;
    let builds = &page["builds"];
    assert_eq!(builds["c12345671"]["thinking"], false);
    assert_eq!(builds["c12345672"]["thinking"], true);
    assert_eq!(builds["c12345673"]["thinking"], Value::Null);
    assert_eq!(builds["c12345674"]["id"], builds["c12345672"]["id"]);
    assert_eq!(page["participants"].as_object().unwrap().len(), 3);
}

impl Stand {
    /// An engine ID with a start line of its own: the program, its port and its model, then `places`.
    fn own_line(&self, engine: &str, name: &str, places: &str) -> String {
        use crate::domain::engine_ids::EngineIds;
        let command = format!("serve --port {{port}} --model {{model}} {places}");
        let version = json!({"kind":"exact","value":name});
        let body = json!({"name":name,"engine":engine,"version":version,"launch":{"command":command,"health":"/health"}});
        let app = &self.app;
        let made = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &body)).unwrap();
        made["engineId"]["number"].as_str().unwrap().to_owned()
    }

    /// An alias that says `on` on each of `engines`: its id.
    fn alias(&self, name: &str, engines: &[&String], on: Value) -> String {
        use crate::domain::aliases::Aliases;
        let app = &self.app;
        let mut draft =
            json!({"name":name,"group":"tabChat","comment":"A made-up one","template":{"type":"boolean"},"commands":{}});
        for engine in engines {
            draft["commands"][engine.as_str()] = json!({"on":on,"off":[]});
        }
        let made = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
        made["id"].as_str().unwrap().to_owned()
    }

    /// These builds, all in one group.
    fn group_of(&self, slots: &Value) {
        let cells: Vec<_> = slots.as_object().unwrap().keys().collect();
        let topology = json!({"onDemandGroups":{"g1":{"hostId":"test","cellIds":cells}},"serverSlots":slots});
        self.app.admin.change(|doc| doc.insert("topology".into(), topology));
    }
}

/// The values and the own words of a build say how it runs only where its start writes them: the line of an engine ID with no place for them leaves
/// them lying in the build, and takes none of its fields (#787).
#[test]
fn nominations_read_off_a_build_only_what_its_start_writes() {
    let s = Stand::new("nominations-silent-values");
    let all = ["", "{commands}", "{extra}", "{commands} {extra}"];
    let ids: Vec<String> = all.iter().enumerate().map(|(i, places)| s.own_line("example", &format!("v{i}"), places)).collect();
    let engines: Vec<&String> = ids.iter().collect();
    let (loops, thinks) =
        (s.alias("Passes", &engines, json!(["--loop-passes", "4"])), s.alias("Thinking", &engines, json!(["--reasoning", "on"])));
    let mut slots = json!({});
    for (i, id) in ids.iter().enumerate() {
        slots[format!("c1234567{i}")] = json!({"engineId":id,"values":{&loops:true,&thinks:true},
            "config":{"MODEL_FILE":"Lake/default/blue.gguf","EXTRA_ARGS":"--loop-passes 3","ENABLE_THINKING":"off"}});
    }
    // The switch of this engine is a value of its build as well.
    slots["c12345679"] = json!({"engineId":s.own_line("strata", "v9", ""),
        "config":{"MODEL_FILE":"Lake/default/blue.gguf","STRATA_LOOP":"1"}});
    s.group_of(&slots);
    let builds = s.page()["builds"].clone();
    for (i, (passes, thinking)) in [(0, Value::Null), (4, json!(true)), (3, Value::Null), (3, json!(true))].iter().enumerate() {
        let build = &builds[format!("c1234567{i}")];
        assert_eq!((&build["passes"], &build["thinking"]), (&json!(passes), thinking), "«{}»", all[i]);
    }
    assert_eq!(builds["c12345679"]["passes"], 0);
}

/// Two builds of one file on two versions of its engine are one participant. Its check asks the one whose version the page names (#787).
#[test]
fn a_check_asks_the_build_whose_version_the_page_names() {
    let s = Stand::new("nominations-two-versions");
    let (older, newer) = (s.own_line("vllm", "v1", ""), s.own_line("vllm", "v2", ""));
    let build = |id: &str| json!({"engineId":id,"config":{"VLLM_MODEL":"Lake/default/blue.gguf"}});
    s.group_of(&json!({"c12345671":build(&older)}));
    let task = s.edit_book("tasks", json!({"nomination":"code","add":[{"text":"Sky?","answer":"blue"}]}))["ids"][0].clone();
    let person = s.page()["builds"]["c12345671"]["id"].clone();
    s.edit_book("results", json!({"participant":person,"results":[{"task":task,"mark":"yes"}]}));
    s.group_of(&json!({"c12345670":build(&newer),"c12345671":build(&older)}));
    let page = s.page();
    let id = person.as_str().unwrap();
    assert_eq!(page["participants"].as_object().unwrap().len(), 1, "one participant");
    assert_eq!(page["participants"][id]["version"], "v1");
    assert_eq!(page["check"]["offers"][id]["cell"], "c12345671");
}

#[test]
fn nominations_share_pass_flags_within_one_engine_id_but_never_model_metadata() {
    use crate::domain::{aliases::Aliases, engine_ids::EngineIds};
    let s = Stand::new("nominations-pass-choices");
    let app = &s.app;
    let new = |name: &str| {
        let body = json!({"name":name,"engine":"llama-server"});
        app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &body)).unwrap()["engineId"]["number"].clone()
    };
    let (sibling, alias, other) = (new("First"), new("Second"), new("Third"));
    let draft = json!({"name":"Pass count","group":"tabChat","comment":"Optional passes","template":{"type":"boolean"},
        "commands":{alias.as_str().unwrap():{"on":["--loop-passes","2"],"off":[]}}});
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    let build = |engine: &Value, model: &str, extra: &str| {
        json!({"engineId":engine,
        "config":{"MODEL_FILE":format!("Lake/default/{model}.gguf"),"EXTRA_ARGS":extra}})
    };
    app.admin.change(|doc| {
        doc.insert(
            "topology".into(),
            json!({"serverSlots":{
                "c12345671":build(&sibling,"one",""),
                "c12345672":build(&sibling,"two","--loop-passes 2"),
                "c12345673":build(&alias,"three",""),
                "c12345674":build(&other,"four",""),
                "c12345675":build(&other,"five","--override-kv x.loop.count=int:4")
            }}),
        );
    });
    let page = s.as_admin("GET", "/api/nominations", None).1;
    let builds = &page["builds"];
    assert_eq!(builds["c12345671"]["passes"], 0);
    assert_eq!(builds["c12345671"]["passChoices"], json!([2, 3, 4]));
    assert_eq!(builds["c12345673"]["passChoices"], json!([2, 3, 4]));
    assert_eq!(builds["c12345674"]["passChoices"], json!([]));
    assert_eq!(builds["c12345675"]["passChoices"], json!([2, 3, 4, 5, 6]));
    let body = json!({"revision":0,"cell":"c12345671","passes":3});
    assert_eq!(s.as_admin("POST", "/api/nominations/participants", Some(body)).0, 200);
}

#[test]
fn nominations_one_pass_is_plain_and_pairs_with_three() {
    let s = Stand::new("nominations-one");
    let build = |n: u32| {
        json!({"config":{"RUNNER":"llama-server","MODEL_FILE":"Sky-VarLoop/default/blue.gguf",
        "EXTRA_ARGS":format!("--override-kv sky.loop.count=int:{n}")}})
    };
    s.app.admin.change(|doc| {
        doc.insert(
            "topology".into(),
            json!({"onDemandGroups":{"g1":{"hostId":"test","cellIds":["c12345671","c12345672"]}},
            "serverSlots":{"c12345671":build(1),"c12345672":build(3)}}),
        );
    });
    let page = s.as_admin("GET", "/api/nominations", None).1;
    let plain = &page["builds"]["c12345671"];
    assert_eq!(plain["passes"], 0);
    assert_eq!(plain["builtIn"], false);
    assert_eq!(page["participants"].as_object().unwrap().len(), 2);
    assert_eq!(page["scores"]["all"]["pairs"].as_array().unwrap().len(), 1);
    assert_eq!(page["scores"]["all"]["pairs"][0]["plain"], plain["id"]);
    let body = json!({"revision":0,"cell":"c12345672","passes":1});
    let (status, result) = s.as_admin("POST", "/api/nominations/participants", Some(body));
    assert_eq!(status, 200);
    assert_eq!(result["participant"], plain["id"]);
}

impl Stand {
    fn page(&self) -> Value {
        self.as_admin("GET", "/api/nominations", None).1
    }

    fn edit_book(&self, op: &str, mut body: Value) -> Value {
        body["revision"] = self.page()["revision"].clone();
        let (status, result) = self.as_admin("POST", &format!("/api/nominations/{op}"), Some(body));
        assert_eq!(status, 200, "{result}");
        result
    }

    fn contents(&self) -> String {
        std::fs::read_to_string(self.app.paths.admin_state_file.with_file_name("nominations.json")).unwrap()
    }

    fn launches(&self, file: &str, runner: &str, lines: &[&str]) {
        let mut slots = json!({});
        let mut cells = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let cell = format!("c{i:08}");
            slots[&cell] = json!({"config":{"RUNNER":runner,"MODEL_FILE":file,"EXTRA_ARGS":line}});
            if runner == "strata" && i == 1 {
                slots[&cell]["config"]["STRATA_LOOP"] = json!("1");
            }
            cells.push(cell);
        }
        self.app.admin.change(|doc| {
            doc.insert("topology".into(), json!({"onDemandGroups":{"g":{"hostId":"local","cellIds":cells}},"serverSlots":slots}));
        });
    }

    fn check_three(&self, manual: bool) {
        self.launches(
            "Lake-VarLoop/default/sky.gguf",
            "llama-server",
            &["", "--override-kv x.loop.count=int:1", "--override-kv x.loop.count=int:3"],
        );
        let first = self.page();
        let builds = &first["builds"];
        assert_eq!(first["participants"].as_object().unwrap().len(), 3);
        let id = if manual {
            self.edit_book("participants", json!({"cell":"c00000000","passes":2,"builtIn":true}))["participant"].clone()
        } else {
            builds["c00000000"]["id"].clone()
        };
        let task = self.edit_book("tasks", json!({"nomination":"code","add":[{"text":"Sky?"}]}))["ids"][0].clone();
        let (_, token) = self.agent("Writer", json!([{"action":"nominations.results","target":{}}]));
        for person in [&id, &builds["c00000001"]["id"], &builds["c00000002"]["id"]] {
            let body = json!({"revision":self.page()["revision"],"participant":person,"results":[{"task":task,"mark":"yes"}]});
            assert_eq!(self.as_agent(&token, "POST", "/api/agent/nominations/results", Some(body)).0, 200);
        }
        let page = self.page();
        assert_eq!(page["participants"].as_object().unwrap().len(), 3);
        assert_eq!(page["scores"]["all"]["pairs"].as_array().unwrap().len(), 1);
        assert!(!page.to_string().contains("explicitPasses") && !self.contents().contains("explicitPasses"));
    }
}

#[test]
fn a_manual_count_leaves_explicit_launches_addressable() {
    Stand::new("manual-count").check_three(true);
}

#[test]
fn saving_an_unknown_count_does_not_hide_a_sibling() {
    Stand::new("automatic-count").check_three(false);
}

#[test]
fn a_named_builtin_only_replaces_the_unmarked_build() {
    for (runner, line) in [("llama-server", "--loop-passes 3"), ("strata", "")] {
        let s = Stand::new("marked-build");
        s.launches("Lake/default/sky.gguf", runner, &["", line]);
        let explicit = s.page()["builds"]["c00000001"].clone();
        assert!(explicit["passes"].as_u64().unwrap() > 0);
        s.edit_book("participants", json!({"cell":"c00000000","passes":4,"builtIn":true}));
        let page = s.page();
        assert_eq!(page["participants"].as_object().unwrap().len(), 2, "{runner}");
        assert!(page["participants"][explicit["id"].as_str().unwrap()].is_object());
    }
}

#[test]
fn deleting_a_category_scrubs_undone_additions_and_replacements() {
    for replace in [false, true] {
        let s = Stand::new("forgotten-tasks");
        let op = if replace {
            let old = s.edit_book("tasks", json!({"nomination":"code","add":[{"text":"First"}]}));
            json!({"nomination":"code","replace":[{"task":old["ids"][0],"text":"ErasedText","answer":"ErasedKey"}]})
        } else {
            json!({"nomination":"code","add":[{"text":"ErasedText"},{"text":"Second","answer":"ErasedKey"}]})
        };
        let edit = s.edit_book("tasks", op);
        let undo = s.edit_book("undo", json!({"change":edit["revision"]}));
        assert!(s.contents().contains("ErasedText"));
        let deleted = s.edit_book("delete", json!({"nomination":"code"}));
        assert_eq!(deleted["change"]["removed"], usize::from(replace), "only tasks still in the book");
        let disk = s.contents();
        assert!(!disk.contains("ErasedText") && !disk.contains("ErasedKey"));
        let restore = json!({"revision":deleted["revision"],"change":undo["revision"]});
        assert_eq!(s.as_admin("POST", "/api/nominations/undo", Some(restore)).0, 400);
    }
}

#[test]
fn deleting_a_category_discards_old_names_but_records_its_id() {
    let s = Stand::new("forgotten-name");
    s.edit_book("save", json!({"id":"logic","name":"Yellow"}));
    s.edit_book("delete", json!({"nomination":"logic"}));
    assert_eq!(s.as_admin("POST", "/api/nominations/undo", Some(json!({"revision":2,"change":1}))).0, 400);
    s.edit_book("delete", json!({"nomination":"code"}));
    assert!(!s.contents().contains("Yellow"));
    assert_eq!(s.page()["changes"][0]["categories"], json!(["logic"]));
}

#[test]
fn a_builtin_reasoning_variant_keeps_the_original_launch() {
    let s = Stand::new("reasoning-copy");
    s.launches("Lake/default/blue.gguf", "llama-server", &[""]);
    let old = s.page()["builds"]["c00000000"]["id"].clone();
    s.edit_book("participants", json!({"cell":"c00000000","passes":2,"builtIn":true,"reasoning":"long"}));
    let page = s.page();
    assert_eq!(page["participants"].as_object().unwrap().len(), 2);
    assert!(page["participants"][old.as_str().unwrap()].is_object());
}

#[test]
fn the_overall_nomination_can_be_hidden_but_not_deleted() {
    let s = Stand::new("nominations-overall");
    let (status, body) = s.as_admin("POST", "/api/nominations/delete", Some(json!({"revision":0,"nomination":"all"})));
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["key"], "nominationKeepAll");
    let hidden = s.as_admin("POST", "/api/nominations/save", Some(json!({"revision":0,"id":"all","hidden":true})));
    assert_eq!(hidden.0, 200);
}

#[test]
fn a_new_nomination_follows_the_last_occupied_position() {
    let s = Stand::new("nominations-after-gap");
    let save = |b| s.as_admin("POST", "/api/nominations/save", Some(b)).0;
    assert_eq!(save(json!({"revision":0,"id":"code","order":42})), 200);
    assert_eq!(save(json!({"revision":1,"name":"Sewing"})), 200);
    let page = s.as_admin("GET", "/api/nominations", None).1;
    assert_eq!(page["nominations"]["n2"]["order"], 43);
}

#[test]
fn an_agent_without_the_right_is_refused_before_the_builds_are_read() {
    let s = Stand::new("nominations-no-right");
    let (_, token) = s.agent("Reader", json!([]));
    let (send, receive) = std::sync::mpsc::channel();
    let refused = std::thread::scope(|scope| {
        s.app.admin.read(|_| {
            scope.spawn(|| {
                let answer =
                    s.as_agent(&token, "POST", "/api/agent/nominations/save", Some(json!({"revision":0,"name":"Sewing"})));
                let _sent = send.send(answer);
            });
            receive.recv_timeout(std::time::Duration::from_secs(5))
        })
    });
    let (status, body) = refused.unwrap();
    assert_eq!(status, 403);
    assert_eq!(body["code"], "insufficient_scope");
    assert!(body["operationId"].is_string());
}

#[test]
fn checks_are_admin_only_and_the_night_is_off_by_default() {
    let s = Stand::new("nominations-checks");
    let path = "/api/nominations/check";
    let body = json!({"action":"night","enabled":true});
    assert_eq!(s.as_viewer("GET", "/api/nominations", None).1["check"]["enabled"], false);
    assert_eq!(s.as_viewer("POST", path, Some(body.clone())).0, 403);
    assert_eq!(s.as_admin("POST", path, Some(body)).0, 200);
    let page = s.as_viewer("GET", "/api/nominations", None).1;
    assert_eq!(page["check"]["enabled"], true);
    assert!(page["check"].get("queue").is_none());
    assert_eq!(s.as_admin("POST", path, Some(json!({"action":"stop"}))).0, 409);
}

#[test]
fn checks_reject_a_second_run_and_explain_a_restart() {
    use crate::nominations::checks::Checks;
    let s = Stand::new("check-restart");
    s.launches("Lake/default/blue.gguf", "llama-server", &[""]);
    s.edit_book("tasks", json!({"nomination":"code","add":[{"text":"Add two ones","answer":"2"}]}));
    let page = s.page();
    let id = page["participants"].as_object().unwrap().keys().next().unwrap();
    let start = json!({"action":"start","participants":[id],"nominations":["code"],"when":"now","revision":page["revision"]});
    let path = "/api/nominations/check";
    assert_eq!(s.as_admin("POST", path, Some(start.clone())).0, 200);
    assert_eq!(s.as_admin("POST", path, Some(start)).0, 409);
    assert_eq!(s.page()["check"]["state"], "running");
    Checks::recover(&s.app);
    let status = s.page()["check"].clone();
    assert_eq!(status["state"], "restarted");
    assert_eq!(status["done"], 0);
    assert!(status.get("queue").is_none());
}

/// After an update the page has the check at work, and says that it is about to go on until the machines have reported: to a viewer as well (#790).
#[test]
fn a_check_that_an_update_broke_off_is_told_to_go_on() {
    use crate::nominations::checks::Checks;
    let s = Stand::new("check-goes-on");
    s.launches("Lake/default/blue.gguf", "llama-server", &[""]);
    s.edit_book(
        "tasks",
        json!({"nomination":"code","add":[{"text":"Add two ones","answer":"2"},{"text":"Add two twos","answer":"4"}]}),
    );
    let page = s.page();
    let id = page["participants"].as_object().unwrap().keys().next().unwrap();
    let start = json!({"action":"start","participants":[id],"nominations":["code"],"when":"now","revision":page["revision"]});
    assert_eq!(s.as_admin("POST", "/api/nominations/check", Some(start)).0, 200);
    let told = || {
        let check = s.as_viewer("GET", "/api/nominations", None).1["check"].clone();
        assert_eq!(check, s.page()["check"]);
        (check["state"].clone(), check["resuming"].clone(), check["total"].clone())
    };
    assert_eq!(told(), (json!("running"), json!(false), json!(2)));
    Checks::handing_over(&s.app, || ());
    Checks::recover(&s.app);
    assert_eq!(told(), (json!("running"), json!(true), json!(2)));
}

/// What a window asks for may have changed while it stood open. The refusal names that change, and lays an edit of the nominations on nobody who made none (#787).
#[test]
fn a_check_says_what_has_changed_since_its_window_opened() {
    let s = Stand::new("check-late-window");
    s.launches("Lake/default/blue.gguf", "llama-server", &["", "--loop-passes 2"]);
    s.app.admin.change(|doc| {
        for slot in doc["topology"]["serverSlots"].as_object_mut().unwrap().values_mut() {
            slot["hostId"] = json!("local");
        }
        for (key, said) in [("cards", json!([0])), ("sliceMinutes", json!(5)), ("waitSeconds", json!(10))] {
            doc["topology"]["onDemandGroups"]["g"][key] = said;
        }
    });
    let set = |key: &str, said: Value| s.app.admin.change(|doc| doc["topology"]["onDemandGroups"]["g"][key] = said);
    s.edit_book("tasks", json!({"nomination":"code","add":[{"text":"Add two ones","answer":"2"}]}));
    let page = s.page();
    let [one, two] = [0, 1].map(|at| page["builds"][format!("c{at:08}")]["id"].clone());
    let said = |body: Value| {
        let (status, refused) = s.as_admin("POST", "/api/nominations/check", Some(body));
        (status, refused["key"].clone())
    };
    let start = |people: &[&Value]| {
        said(json!({"action":"start","participants":people,"nominations":["code"],"when":"night","revision":page["revision"]}))
    };
    set("on", json!(false));
    assert_eq!(start(&[&one]), (409, json!("nomGroupOff")));
    set("on", json!(true));
    set("cellIds", json!(["c00000000"]));
    assert_eq!(start(&[&one, &two]), (409, json!("nomNoGroup")), "its row left the page with its build");
    assert_eq!(start(&[&one]).0, 200);
    let number = s.page()["check"]["number"].as_u64().unwrap();
    assert_eq!(start(&[&one]), (409, json!("nomCheckChanged")), "the nominations are as they were");
    assert_eq!(said(json!({"action":"stop","number":number + 1})), (409, json!("nomCheckChanged")));
    assert_eq!(said(json!({"action":"stop","number":number})).0, 200);
    s.edit_book("save", json!({"id":"code","hidden":false}));
    assert_eq!(start(&[&one]), (409, json!("nominationStale")), "somebody edited them");
}

impl Stand {
    /// The offer of a check to a participant whose loop of `passes` a person found inside the file of the first build.
    fn offer_of_a_loop_inside(&self, passes: u64, then: impl FnOnce()) -> (Value, Value) {
        self.edit_book("tasks", json!({"nomination":"code","add":[{"text":"Add two ones","answer":"2"}]}));
        let named = self.edit_book("participants", json!({"cell":"c00000000","passes":passes,"builtIn":true}));
        then();
        let check = self.page()["check"].clone();
        (named["participant"].clone(), check)
    }
}

#[test]
fn checks_offer_a_model_whose_name_does_not_tell_of_the_loop_inside() {
    let s = Stand::new("loop-inside");
    s.launches("Lake/default/sky.gguf", "llama-server", &[""]);
    let (id, check) = s.offer_of_a_loop_inside(3, || {});
    let offer = &check["offers"][id.as_str().unwrap()];
    assert_eq!((&offer["reason"], &offer["cell"]), (&Value::Null, &json!("c00000000")), "{offer}");
    assert_eq!((&offer["newCount"], &check["newCount"]), (&json!(1), &json!(1)), "the night has its task to ask");
    let listed = s.page()["participants"].clone();
    assert!(listed.as_object().unwrap().keys().eq([id.as_str().unwrap()]), "one row of both: {listed}");
    let start = json!({"action":"start","participants":[id],"nominations":["code"],"when":"now","revision":2});
    assert_eq!(s.as_admin("POST", "/api/nominations/check", Some(start)).0, 200);
}

#[test]
fn checks_do_not_take_a_loop_inside_the_file_for_a_build_that_names_its_own() {
    for (runner, line) in [("llama-server", "--loop-passes 3"), ("strata", "")] {
        let s = Stand::new("loop-named");
        s.launches("Lake/default/sky.gguf", runner, &["", line]);
        let leaves = || {
            s.app.admin.change(|doc| doc["topology"]["onDemandGroups"]["g"]["cellIds"] = json!(["c00000001"]));
        };
        let (id, check) = s.offer_of_a_loop_inside(5, leaves);
        assert_eq!(check["offers"][id.as_str().unwrap()]["reason"], "variant", "{runner}: {check}");
        assert_eq!(check["newCount"], 1, "{runner}: of the build itself");
    }
}

#[test]
fn checks_do_not_take_a_loop_inside_the_file_for_the_same_file_on_another_engine() {
    let s = Stand::new("loop-elsewhere");
    let file = "Lake/default/sky.gguf";
    s.launches(file, "llama-server", &[""]);
    let (id, check) = s.offer_of_a_loop_inside(3, || s.launches(file, "strata", &[""]));
    assert_eq!(check["offers"][id.as_str().unwrap()]["reason"], "group", "{check}");
    assert_eq!(check["newCount"], 1, "of the build itself");
}

/// Three builds that were asked five tasks of «code» and have solved all of them, four and one.
fn town(name: &str) -> Stand {
    let s = Stand::new(name);
    let cells = ["c12345671", "c12345672", "c12345673"];
    let mut slots = json!({});
    for (cell, model) in cells.iter().zip(["blue", "red", "green"]) {
        slots[cell] = json!({"config":{"RUNNER":"llama-server","MODEL_FILE":format!("Lake-{model}/default/{model}.gguf")}});
    }
    s.app.admin.change(|doc| {
        doc.insert("topology".into(), json!({"onDemandGroups":{"g":{"hostId":"test","cellIds":cells}},"serverSlots":slots}));
    });
    let add: Vec<_> = (1..=5).map(|n| json!({"text":format!("PrivateQuestion {n}?")})).collect();
    let tasks = s.edit_book("tasks", json!({"nomination":"code","add":add}))["ids"].clone();
    for (cell, solved) in cells.iter().zip([5, 4, 1]) {
        let mark = |(at, task)| json!({"task":task,"mark":if at < solved { "yes" } else { "no" }});
        let results: Vec<_> = tasks.as_array().unwrap().iter().enumerate().map(mark).collect();
        s.edit_book("results", json!({"participant":s.page()["builds"][cell]["id"],"results":results}));
    }
    s
}

/// The list of builds is told who is the first in what, and nothing of how that was found out. An agent may be a judge tomorrow: it is told no places (#792).
#[test]
fn people_read_the_places_and_agents_do_not() {
    let s = town("nomination-places");
    let path = "/api/nominations/places";
    let (status, told) = s.as_admin("GET", path, None);
    assert_eq!(status, 200, "{told}");
    let first = json!({"nomination":"code","place":1,"passes":0,"builtIn":false,"solved":5,"asked":5});
    assert_eq!(told["builds"]["c12345671"][1], first);
    assert_eq!(told["builds"]["c12345672"][1]["place"], 2);
    assert!(told["builds"].get("c12345673").is_none(), "the last of three has no place");
    assert_eq!(s.as_viewer("GET", path, None), (200, told.clone()), "an account that only reads sees them too");
    for private in ["PrivateQuestion", "\"t1-1\"", "mark", "gguf", "judg"] {
        assert!(!told.to_string().contains(private), "{private}");
    }
    let page = s.page();
    let rows = page["scores"]["code"]["scores"].as_array().unwrap();
    assert_eq!(
        rows.iter().map(|row| row["place"].clone()).collect::<Vec<_>>(),
        [json!(1), json!(2), Value::Null],
        "the page says the same"
    );

    assert_eq!(s.call("GET", path, &[], None).0, 401);
    let grants = json!([{"action":"nominations.write","target":{}},{"action":"nominations.results","target":{}}]);
    let (_, token) = s.agent("Ada", grants);
    assert_eq!(s.as_agent(&token, "GET", path, None).0, 401);
    assert_ne!(s.as_agent(&token, "GET", "/api/agent/nominations/places", None).0, 200);
    let (status, page) = s.as_agent(&token, "GET", "/api/agent/nominations", None);
    assert_eq!(status, 200);
    assert_eq!(page["scores"]["code"]["scores"][0]["solved"], 5);
    assert!(!page.to_string().contains("\"place\""), "{}", page["scores"]["code"]);
    assert!(page["sources"].as_object().unwrap().values().all(|source| source.get("order").is_none()), "{}", page["sources"]);
}

/// An agent that writes categories gives one its emoji as a person does, and is held to the same rule (#792).
#[test]
fn an_agent_with_the_right_gives_a_category_its_emoji() {
    let s = Stand::new("nominations-emoji");
    let (_, writer) = s.agent("Writer", json!([{"action":"nominations.write","target":{}}]));
    let (_, marker) = s.agent("Marker", json!([{"action":"nominations.results","target":{}}]));
    let save = |token: &str, body: Value| s.as_agent(token, "POST", "/api/agent/nominations/save", Some(body));
    assert_eq!(save(&marker, json!({"revision":0,"id":"code","emoji":"🚀"})).0, 403);
    assert_eq!(s.as_viewer("POST", "/api/nominations/save", Some(json!({"revision":0,"id":"code","emoji":"🚀"}))).0, 403);
    assert_eq!(s.page()["revision"], 0);
    let (status, made) = save(&writer, json!({"revision":0,"name":"Sewing","emoji":"🪡"}));
    assert_eq!(status, 200, "{made}");
    let (status, refused) = save(&writer, json!({"revision":1,"id":"code","emoji":"🪡"}));
    assert_eq!((status, &refused["key"], &refused["params"]["nomination"]), (400, &json!("nominationEmojiTaken"), &json!("n1")));
    let (_, page) = s.as_agent(&writer, "GET", "/api/agent/nominations", None);
    let seen = s.as_viewer("GET", "/api/nominations", None).1;
    for page in [page, seen] {
        assert_eq!((&page["nominations"]["n1"]["emoji"], &page["nominations"]["code"]["emoji"]), (&json!("🪡"), &json!("💻")));
    }
}
