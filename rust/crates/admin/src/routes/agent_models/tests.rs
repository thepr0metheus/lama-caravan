//! An agent's downloads (issue #291) against a hub of the test's on loopback: files of a few thousand bytes, and one held half way until
//! the test lets it go. No network and no real model.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::models::agent_downloads::{ModelAsk, ModelShelf, Plan};
use crate::models::downloads::{DownloadFile, Downloads, Landing};
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const REPO: &str = "acme/m-GGUF";
const FILES: &str = "/api/agent/models/files";
const DOWNLOAD: &str = "/api/agent/models/download";
const JOBS: &str = "/api/agent/models/downloads";
const CANCEL: &str = "/api/agent/models/download/cancel";
const Q4: &str = "m-GGUF/acme/Q4_K_M/m-Q4_K_M.gguf";

fn bytes(size: usize, seed: usize) -> Vec<u8> {
    (0..size).map(|at| ((at * 31 + seed * 7) % 251) as u8).collect()
}

fn sha256(body: &[u8]) -> String {
    let mut digest = net::Sha256::new();
    digest.update(body);
    digest.hex()
}

/// How the hub hands a file over.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Give {
    /// All of it, from where it is asked.
    Whole,
    /// Half, then the rest once the test says `release`.
    Held,
    /// The first ask gets half and the connection closes, the second gets nothing more; from the third on, the rest from where it is asked.
    Cut,
}

/// A hub on loopback, a thread to each request: the listing of `REPO`, a search, and its files.
struct Hub {
    address: String,
    gate: Arc<(Mutex<bool>, Condvar)>,
    listing_waits: Arc<AtomicBool>,
    asked: Arc<Mutex<Vec<String>>>,
    /// The targets asked with a token, each with the token after it.
    signed: Arc<Mutex<Vec<String>>>,
}

impl Hub {
    /// `(name, body, how, said size)`: `said size` is what the listing says, which may be more than the body.
    fn new(files: Vec<(&'static str, Vec<u8>, Give, u64)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let listing_waits = Arc::new(AtomicBool::new(false));
        let (asked, signed) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
        let listing: Vec<Value> = files
            .iter()
            .map(|(name, body, _, said)| json!({"type": "file", "path": name, "size": said, "lfs": {"oid": sha256(body), "size": said}}))
            .collect();
        let files = Arc::new(files);
        let (held, slow, heard, tokens) =
            (Arc::clone(&gate), Arc::clone(&listing_waits), Arc::clone(&asked), Arc::clone(&signed));
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let (files, gate, listing, heard) = (Arc::clone(&files), Arc::clone(&held), listing.clone(), Arc::clone(&heard));
                let (slow, tokens) = (Arc::clone(&slow), Arc::clone(&tokens));
                std::thread::spawn(move || {
                    let released = || {
                        let (open, wake) = &*gate;
                        let mut opened = open.lock().unwrap();
                        while !*opened {
                            opened = wake.wait(opened).unwrap();
                        }
                    };
                    let mut head = vec![0u8; 16 * 1024];
                    let read = stream.read(&mut head).unwrap_or(0);
                    let target = String::from_utf8_lossy(&head[..read]).split_whitespace().nth(1).unwrap_or("").to_string();
                    if let Some(token) =
                        String::from_utf8_lossy(&head[..read]).lines().find_map(|line| line.strip_prefix("Authorization: "))
                    {
                        tokens.lock().unwrap().push(format!("{target} {token}"));
                    }
                    heard.lock().unwrap().push(target.clone());
                    let json = |body: &Value| {
                        let text = body.to_string();
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                            text.len()
                        )
                    };
                    if target.starts_with(&format!("/api/models/{REPO}/tree/main")) {
                        if slow.load(Ordering::SeqCst) {
                            released();
                        }
                        drop(stream.write_all(json(&json!(listing)).as_bytes()));
                    } else if target.starts_with("/api/models?") {
                        drop(stream.write_all(json(&json!([{"id": REPO, "downloads": 7}])).as_bytes()));
                    } else if let Some((_, body, how, _)) =
                        files.iter().find(|(name, ..)| target == format!("/{REPO}/resolve/main/{name}"))
                    {
                        let asked = String::from_utf8_lossy(&head[..read]).into_owned();
                        let from: usize = asked
                            .lines()
                            .find_map(|line| line.strip_prefix("Range: bytes=")?.strip_suffix('-')?.parse().ok())
                            .unwrap_or(0);
                        let cuts = heard.lock().unwrap().iter().filter(|said| **said == target).count();
                        let rest = &body[from..];
                        let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", rest.len());
                        let first = match how {
                            Give::Whole => rest.len(),
                            Give::Held => rest.len() / 2,
                            Give::Cut if cuts == 1 => rest.len() / 2,
                            Give::Cut if cuts == 2 => 0,
                            Give::Cut => rest.len(),
                        };
                        drop(stream.write_all(head.as_bytes()));
                        drop(stream.write_all(&rest[..first]));
                        drop(stream.flush());
                        if *how == Give::Held {
                            released();
                            drop(stream.write_all(&rest[first..]));
                        }
                    } else {
                        drop(stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"));
                    }
                });
            }
        });
        Self { address, gate, listing_waits, asked, signed }
    }

    /// From now on the listing too waits for `release`.
    fn hold_listing(&self) {
        self.listing_waits.store(true, Ordering::SeqCst);
    }

    fn release(&self) {
        let (open, wake) = &*self.gate;
        *open.lock().unwrap() = true;
        wake.notify_all();
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    /// Waits for a request whose target holds `part`.
    fn heard(&self, part: &str) {
        for _ in 0..1000 {
            if self.asked().iter().any(|target| target.contains(part)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the hub was never asked for {part}");
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.release();
    }
}

/// A controller whose hub is `hub`, an operator's session, and agent accounts made on it.
struct Stand {
    folder: TestFolder,
    app: Arc<App>,
    admin: String,
    hub: Hub,
}

impl Stand {
    fn new(name: &str, hub: Hub) -> Self {
        let folder = TestFolder::new(name);
        let app = Self::controller(&folder, &hub);
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        let admin = format!("caravan_session={}", app.auth.create_session(1, "local", "test", 1_000).unwrap());
        std::fs::create_dir_all(app.models_dir()).unwrap();
        Self { folder, app, admin, hub }
    }

    fn controller(folder: &TestFolder, hub: &Hub) -> Arc<App> {
        let vars = [("CARAVAN_HUB_URL", hub.address.as_str()), ("CARAVAN_AGENT_DOWNLOAD_RESERVE_GIB", "0")];
        TestApp::with_clock(&folder.path, &vars, HandClock::at(1_000))
    }

    /// A new controller over the same folder: what it knows is what the disk and its files kept, and nothing of the jobs in memory.
    fn restart(&mut self) {
        self.app.admin.save().unwrap();
        self.app = Self::controller(&self.folder, &self.hub);
    }

    /// One request, answered within 10 s: a lock held over the hub or the disk while a download runs would hold every page, and
    /// this call says so instead of waiting with it.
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
        let response = heard
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("{method} {path} did not answer in 10 s: something holds a lock while a download runs"));
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if body.is_empty() { Value::Null } else { serde_json::from_str(body).unwrap() })
    }

    fn as_admin(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.admin.as_str())], body)
    }

    /// An account with a token and these grants: its ID and its token.
    fn agent(&self, name: &str, grants: Value) -> (String, String) {
        let (_, created) = self.as_admin("POST", "/api/auth/agents", Some(json!({"action": "create", "name": name})));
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

    fn download(&self, token: &str, store: &str, files: &[&str]) -> (u16, Value) {
        self.as_agent(token, "POST", DOWNLOAD, Some(json!({"storeId": store, "repo": REPO, "files": files})))
    }

    /// The plan of a download of `files` as the door makes it, before the rights are read again and it starts.
    fn plan(&self, files: &[&str]) -> Plan {
        let ask = ModelAsk::read(&json!({"storeId": "local", "repo": REPO, "files": files})).unwrap();
        ModelShelf::of(&self.app).plan(&ask).unwrap()
    }

    /// The job as the agent reads it, once `until` holds of it.
    fn job_until(&self, token: &str, id: &str, until: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..1000 {
            let (status, answer) = self.as_agent(token, "GET", &format!("{JOBS}?jobId={id}"), None);
            assert_eq!(status, 200, "{answer}");
            if until(&answer["jobs"][0]) {
                return answer["jobs"][0].clone();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{id} never came to the state asked");
    }

    /// Waits for the end of a check of content: the record that proves a file is there before it, while its other files still read `checking`.
    fn check_ended(&self, id: &str) {
        for _ in 0..1000 {
            if self.as_admin("GET", &format!("/api/hf/verify?job={id}"), None).1["job"]["done"] == true {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the check {id} never ended");
    }

    fn audit(&self, agent: &str) -> Vec<Value> {
        self.as_admin("GET", &format!("/api/auth/agent-audit?agentId={agent}"), None).1["events"].as_array().unwrap().clone()
    }
}

fn store(id: &str) -> Value {
    json!({"action": "models.download", "target": {"storeId": id}})
}

fn small_hub() -> Hub {
    Hub::new(vec![("m-Q4_K_M.gguf", bytes(3000, 1), Give::Whole, 3000), ("m-Q8_0.gguf", bytes(5000, 2), Give::Held, 5000)])
}

#[test]
fn without_the_grant_an_agent_has_no_model_tool_and_a_call_is_refused_in_words_before_the_hub_is_asked() {
    let stand = Stand::new("agent-models-no-grant", small_hub());
    let placement = json!({"action": "drafts.prepare", "target": {"hostId": "box", "engineId": "llama-server", "modelId": "m/q.gguf", "gpuUuids": []}});
    let (id, token) = stand.agent("Codex", json!([placement]));
    let (_, me) = stand.as_agent(&token, "GET", "/api/agent/me", None);
    let tools: Vec<(Value, Value)> = me["tools"]
        .as_array()
        .unwrap()
        .iter()
        // The tools of the download grant, by the grant and not by the name: five of models and two of engine weights.
        // The marks of #720 (`model_fits_*`) are read under drafts.prepare and download nothing.
        .filter(|tool| tool["actions"] == json!(["models.download"]))
        .map(|tool| (tool["name"].clone(), tool["granted"].clone()))
        .collect();
    assert_eq!(tools.len(), 7, "{me}");
    assert!(tools.iter().all(|(_, granted)| *granted == json!(false)), "negative: drafts.prepare opens no download: {tools:?}");

    let (status, refused) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")));
    let words = refused["error"].as_str().unwrap();
    assert!(words.contains("models.download") && words.contains("«local»") && words.contains("System → Agents"), "{words}");
    let (status, refused) = stand.download(&token, "local", &["m-Q4_K_M.gguf"]);
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")));
    assert!(stand.hub.asked().is_empty(), "negative: a refused request asks the hub nothing: {:?}", stand.hub.asked());
    assert!(Downloads::of(&stand.app).all().is_empty(), "negative: and starts no job");
    let refusal = stand.audit(&id).into_iter().find(|event| event["kind"] == "refusal").unwrap();
    assert_eq!((refusal["action"].clone(), refusal["code"].clone()), (json!("models.download"), json!("insufficient_scope")));
    assert_eq!(refusal["target"], json!({"storeId": "local", "repo": REPO}));

    let (_, accounts) = stand.as_admin("GET", "/api/auth/agents", None);
    assert_eq!(
        accounts["resources"]["stores"][0],
        json!({"id": "local", "name": "", "role": "local"}),
        "the editor offers the stores"
    );
}

#[test]
fn an_agent_downloads_a_file_the_check_compares_it_with_the_hub_and_a_repeat_names_the_copy() {
    let stand = Stand::new("agent-models-download", small_hub());
    let (id, token) = stand.agent("Codex", json!([store("local")]));
    let (_, me) = stand.as_agent(&token, "GET", "/api/agent/me", None);
    assert!(
        me["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|tool| tool["actions"] == json!(["models.download"]))
            .all(|tool| tool["granted"] == true)
    );
    let (status, found) = stand.as_agent(&token, "GET", "/api/agent/models/search?storeId=local&q=m-GGUF", None);
    assert_eq!((status, found["repos"][0]["id"].clone()), (200, json!(REPO)), "{found}");
    let (status, supplied) = stand.as_agent(&token, "GET", "/api/agent/models/search?storeId=local&q=ACME", None);
    let repos = supplied["repos"].as_array().unwrap();
    assert_eq!((status, repos.len(), repos[0]["id"].clone()), (200, 1, json!(REPO)), "by the supplier's name, once: {supplied}");
    let of_any_format = "/api/models?search=ACME&limit=100&sort=downloads&direction=-1";
    assert!(stand.hub.asked().iter().any(|asked| asked == of_any_format), "the /hf page's search: {:?}", stand.hub.asked());

    let (status, files) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    assert_eq!(status, 200, "{files}");
    let q4 = &files["files"][0];
    assert_eq!((q4["dest"].clone(), q4["quant"].clone(), q4["size"].clone()), (json!(Q4), json!("Q4_K_M"), json!(3000)));
    assert_eq!((q4["copy"].clone(), q4["modelId"].clone()), (json!({"state": "missing", "partialBytes": 0}), Value::Null));
    assert_eq!(q4["sha256"], json!(sha256(&bytes(3000, 1))));
    assert!(files["room"]["freeBytes"].as_u64().unwrap() > 0 && files["room"]["pendingBytes"] == 0, "{files}");

    let (status, started) = stand.download(&token, "local", &["m-Q4_K_M.gguf"]);
    assert_eq!(status, 200, "{started}");
    assert_eq!((started["status"].clone(), started["started"].clone()), (json!("downloading"), json!(true)));
    let job = started["jobId"].as_str().unwrap().to_string();
    assert_eq!(started["files"][0]["copy"]["jobId"], json!(job));
    assert_eq!(started["files"][0]["copy"]["bytesTotal"], json!(3000), "the job's progress is named with it");
    assert!(started["operationId"].is_string());

    let done = stand.job_until(&token, &job, |row| row["ready"] == true);
    assert_eq!((done["state"].clone(), done["integrity"]["state"].clone()), (json!("done"), json!("checked")), "{done}");
    assert_eq!(
        done["files"][0],
        json!({"dest": Q4, "integrity": "same", "modelId": Q4}),
        "the check read the file and found the hub's sha256"
    );
    assert_eq!(done["author"], json!({"kind": "agent", "agentId": id, "name": "Codex"}));
    assert_eq!((done["mine"].clone(), done["cancellable"].clone()), (json!(true), json!(false)));
    assert_eq!(std::fs::read(stand.app.models_dir().join(Q4)).unwrap(), bytes(3000, 1));

    let (status, again) = stand.download(&token, "local", &["m-Q4_K_M.gguf"]);
    assert_eq!(status, 200, "{again}");
    assert_eq!(
        (again["status"].clone(), again["started"].clone(), again["jobId"].clone()),
        (json!("present"), json!(false), Value::Null)
    );
    assert_eq!(
        (again["files"][0]["copy"].clone(), again["files"][0]["modelId"].clone()),
        (json!({"state": "present"}), json!(Q4))
    );
    let fetched = stand.hub.asked().iter().filter(|target| target.contains("/resolve/")).count();
    assert_eq!(fetched, 1, "negative: a repeat fetches nothing");
    let operations = stand.audit(&id).into_iter().filter(|event| event["kind"] == "operation" && event["result"] == "ok").count();
    assert_eq!(operations, 2, "each download is journalled as an operation of models.download");
}

#[test]
fn a_repeat_returns_the_running_job_and_only_the_account_that_started_a_job_cancels_it() {
    let hub = Hub::new(vec![
        ("m-Q8_0.gguf", bytes(5000, 2), Give::Held, 5000),
        ("m-Q6_K.gguf", bytes(4000, 3), Give::Held, 4000),
        ("m-Q5_K_M.gguf", bytes(4000, 4), Give::Held, 4000),
    ]);
    let stand = Stand::new("agent-models-cancel", hub);
    let (_, codex) = stand.agent("Codex", json!([store("local")]));
    let (_, claude) = stand.agent("Claude Code", json!([store("local")]));
    let q8 = json!({"path": "m-Q8_0.gguf", "name": "m-Q8_0.gguf", "size": 5000, "destDir": "m-GGUF/acme/Q8_0"});
    let (_, by_operator) = stand.as_admin("POST", "/api/hf/download", Some(json!({"repo": REPO, "files": [q8]})));
    let operator_job = by_operator["jobId"].as_str().unwrap().to_string();

    let (status, page) = stand.as_admin("GET", "/api/hf/download/jobs", None);
    assert_eq!(
        (status, page["jobs"][0]["jobId"].clone()),
        (200, json!(operator_job)),
        "the /hf page reads while the download is held"
    );
    let (status, files) = stand.as_agent(&codex, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    assert_eq!((status, files["files"][0]["copy"]["state"].clone()), (200, json!("downloading")), "{files}");
    let (status, joined) = stand.download(&codex, "local", &["m-Q8_0.gguf"]);
    assert_eq!(status, 200, "{joined}");
    assert_eq!(
        (joined["started"].clone(), joined["jobId"].clone()),
        (json!(false), Value::Null),
        "negative: no second job for one file"
    );
    let copy = &joined["files"][0]["copy"];
    assert_eq!(
        (copy["state"].clone(), copy["jobId"].clone(), copy["bytesTotal"].clone()),
        (json!("downloading"), json!(operator_job), json!(5000))
    );
    assert_eq!(joined["status"], "downloading");
    let row = stand.job_until(&codex, &operator_job, |_| true);
    assert_eq!(row["author"], json!({"kind": "operator", "user": "operator"}));
    assert_eq!(
        (row["mine"].clone(), row["cancellable"].clone(), row["integrity"]["state"].clone()),
        (json!(false), json!(false), json!("not_asked"))
    );
    let (status, refused) = stand.as_agent(&codex, "POST", CANCEL, Some(json!({"jobId": operator_job})));
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")));
    assert!(refused["error"].as_str().unwrap().contains("an operator"), "{refused}");

    let (_, own) = stand.download(&codex, "local", &["m-Q6_K.gguf"]);
    let own_job = own["jobId"].as_str().unwrap().to_string();
    let (status, refused) = stand.as_agent(&claude, "POST", CANCEL, Some(json!({"jobId": own_job})));
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "negative: another agent's job");
    assert!(refused["error"].as_str().unwrap().contains("another agent account"), "{refused}");

    let models = stand.app.models_dir().to_string_lossy().into_owned();
    let q5 = DownloadFile::of(
        &json!({"path": "m-Q5_K_M.gguf", "name": "m-Q5_K_M.gguf", "size": 4000, "destDir": "m-GGUF/acme/Q5_K_M"}),
    );
    let unsigned = Downloads::of(&stand.app).start(REPO, Landing::one(q5), &models, "").unwrap();
    let (status, refused) = stand.as_agent(&codex, "POST", CANCEL, Some(json!({"jobId": unsigned})));
    assert_eq!(
        (status, refused["code"].clone()),
        (403, json!("insufficient_scope")),
        "negative: a job with no author is no agent's"
    );
    assert!(refused["error"].as_str().unwrap().contains("did not record"), "{refused}");

    let (status, cancelled) = stand.as_agent(&codex, "POST", CANCEL, Some(json!({"jobId": own_job})));
    assert_eq!(status, 200, "{cancelled}");
    stand.hub.release();
    let ended = stand.job_until(&codex, &own_job, |row| row["state"] == "cancelled");
    assert_eq!((ended["ready"].clone(), ended["files"][0]["modelId"].clone()), (json!(false), Value::Null));
    let (status, late) = stand.as_agent(&codex, "POST", CANCEL, Some(json!({"jobId": own_job})));
    assert_eq!((status, late["code"].clone()), (409, json!("already_finished")));
    let (status, gone) = stand.as_agent(&codex, "POST", CANCEL, Some(json!({"jobId": "nope"})));
    assert_eq!((status, gone["code"].clone()), (404, json!("not_found")));
}

#[test]
fn a_download_is_refused_with_its_reason_for_a_store_a_copy_of_another_size_and_too_little_room() {
    let hub =
        Hub::new(vec![("m-Q4_K_M.gguf", bytes(3000, 1), Give::Whole, 3000), ("m-Q2_K.gguf", bytes(10, 5), Give::Whole, 1 << 60)]);
    let stand = Stand::new("agent-models-refusals", hub);
    let library = stand.app.models_dir().with_file_name("library");
    std::fs::create_dir_all(&library).unwrap();
    let row = json!({"id": "lib-1", "name": "NAS", "path": library.to_string_lossy()});
    stand.app.admin.saving(|doc| doc.insert("modelStores".to_string(), json!([row])));
    let (id, token) = stand.agent("Codex", json!([store("local"), store("lib-1"), store("ghost")]));

    let (status, refused) = stand.download(&token, "lib-1", &["m-Q4_K_M.gguf"]);
    assert_eq!((status, refused["code"].clone()), (409, json!("store_not_writable")), "{refused}");
    let (status, refused) = stand.download(&token, "ghost", &["m-Q4_K_M.gguf"]);
    assert_eq!((status, refused["code"].clone()), (404, json!("not_found")), "{refused}");
    let (status, refused) = stand.download(&token, "local", &["README.md"]);
    assert_eq!((status, refused["code"].clone()), (400, json!("invalid_parameter")), "{refused}");
    let (status, refused) =
        stand.as_agent(&token, "POST", DOWNLOAD, Some(json!({"storeId": "local", "repo": REPO, "files": [], "x": 1})));
    assert_eq!((status, refused["code"].clone()), (400, json!("invalid_parameter")), "{refused}");

    let (status, refused) = stand.download(&token, "local", &["m-Q2_K.gguf"]);
    assert_eq!((status, refused["code"].clone()), (507, json!("no_space")), "{refused}");
    assert_eq!(refused["needBytes"], json!(1_u64 << 60));
    assert!(refused["freeBytes"].is_u64() && refused["pendingBytes"] == 0, "{refused}");
    assert!(refused["error"].as_str().unwrap().contains(&(1_u64 << 60).to_string()), "the words name what is asked");

    let place = stand.app.models_dir().join(Q4);
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, b"older").unwrap();
    let (status, refused) = stand.download(&token, "local", &["m-Q4_K_M.gguf"]);
    assert_eq!(
        (status, refused["code"].clone(), refused["files"].clone()),
        (409, json!("copy_differs"), json!([Q4])),
        "{refused}"
    );
    assert_eq!(std::fs::read(&place).unwrap(), b"older", "negative: an agent never writes over a copy");
    let (_, files) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    assert_eq!(files["files"][0]["copy"], json!({"state": "differs", "size": 5, "sha256": null}));

    assert!(Downloads::of(&stand.app).all().is_empty(), "negative: no refusal starts a job");
    let codes: Vec<Value> =
        stand.audit(&id).iter().filter(|event| event["kind"] == "refusal").map(|event| event["code"].clone()).collect();
    for code in ["store_not_writable", "not_found", "invalid_parameter", "no_space", "copy_differs"] {
        assert!(codes.contains(&json!(code)), "{code} is journalled: {codes:?}");
    }
}

#[test]
fn a_cut_download_or_a_file_no_check_has_read_is_no_copy_and_the_check_alone_proves_one() {
    let hub = Hub::new(vec![
        ("m-Q4_K_M.gguf", bytes(3000, 1), Give::Cut, 3000),
        ("m-Q8_0.gguf", bytes(5000, 2), Give::Whole, 5000),
        ("m-Q6_K.gguf", bytes(4000, 3), Give::Whole, 4000),
    ]);
    let stand = Stand::new("agent-models-proof", hub);
    let (_, token) = stand.agent("Codex", json!([store("local")]));
    let copy_of = |dest: &str| {
        let (_, files) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
        files["files"].as_array().unwrap().iter().find(|file| file["dest"] == dest).unwrap()["copy"].clone()
    };

    let (_, first) = stand.download(&token, "local", &["m-Q4_K_M.gguf"]);
    let cut = stand.job_until(&token, first["jobId"].as_str().unwrap(), |row| row["state"] == "error");
    assert_eq!((cut["ready"].clone(), cut["files"][0]["modelId"].clone()), (json!(false), Value::Null), "{cut}");
    assert!(!stand.app.models_dir().join(Q4).exists(), "a cut download names no file");
    assert_eq!(copy_of(Q4), json!({"state": "missing", "partialBytes": 1500}), "negative: a partial is no copy");
    let (_, again) = stand.download(&token, "local", &["m-Q4_K_M.gguf"]);
    assert_eq!(again["started"], true, "a cut download may start again: {again}");
    let done = stand.job_until(&token, again["jobId"].as_str().unwrap(), |row| row["ready"] == true);
    assert_eq!(done["files"][0]["integrity"], "same");
    let ranges: Vec<String> = stand.hub.asked().into_iter().filter(|target| target.ends_with("m-Q4_K_M.gguf")).collect();
    assert_eq!(ranges.len(), 3, "the third ask resumed the partial: {ranges:?}");
    assert_eq!(copy_of(Q4), json!({"state": "present"}));

    let q8 = "m-GGUF/acme/Q8_0/m-Q8_0.gguf";
    std::fs::create_dir_all(stand.app.models_dir().join(q8).parent().unwrap()).unwrap();
    std::fs::write(stand.app.models_dir().join(q8), bytes(5000, 2)).unwrap();
    assert_eq!(copy_of(q8)["state"], "unverified", "negative: a file of the hub's size no check has read is no copy");
    let (status, checking) = stand.download(&token, "local", &["m-Q8_0.gguf"]);
    assert_eq!(status, 200, "{checking}");
    assert_eq!((checking["status"].clone(), checking["started"].clone()), (json!("checking"), json!(false)), "{checking}");
    stand.check_ended(checking["checkId"].as_str().unwrap());
    assert_eq!(copy_of(q8), json!({"state": "present"}), "the check read the hub's sha256 and its record proves the copy");
    std::fs::write(stand.app.models_dir().join(q8), bytes(5000, 9)).unwrap();
    assert_eq!(copy_of(q8)["state"], "unverified", "negative: a file written since its check is not the copy the check read");

    let q6 = "m-GGUF/acme/Q6_K/m-Q6_K.gguf";
    std::fs::create_dir_all(stand.app.models_dir().join(q6).parent().unwrap()).unwrap();
    std::fs::write(stand.app.models_dir().join(q6), bytes(4000, 8)).unwrap();
    stand.download(&token, "local", &["m-Q6_K.gguf"]);
    for _ in 0..500 {
        if copy_of(q6)["state"] == "differs" {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(copy_of(q6)["sha256"], json!(sha256(&bytes(4000, 8))), "the check read another sha256 than the hub's");
    let (status, refused) = stand.download(&token, "local", &["m-Q6_K.gguf"]);
    assert_eq!(
        (status, refused["code"].clone()),
        (409, json!("copy_differs")),
        "negative: a copy of other content is not written over"
    );
}

/// Two files of one name are two places for an agent too (issue #772): a copy of the one is no copy of the other, and each says its own check.
#[test]
fn two_files_of_one_name_are_two_places_and_each_is_checked_as_itself() {
    let (full, small) = (bytes(3000, 1), bytes(2000, 2));
    let hub = Hub::new(vec![
        ("full/unet.gguf", full.clone(), Give::Whole, 3000),
        ("small/unet.gguf", small.clone(), Give::Whole, 2000),
    ]);
    let stand = Stand::new("agent-models-namesakes", hub);
    let (_, token) = stand.agent("Codex", json!([store("local")]));
    let place = |folder: &str| format!("m-GGUF/acme/{folder}/unet.gguf");
    let (_, files) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    let dests: Vec<&Value> = files["files"].as_array().unwrap().iter().map(|file| &file["dest"]).collect();
    assert_eq!(dests, [&json!(place("full")), &json!(place("small"))]);
    let (status, started) = stand.download(&token, "local", &["full/unet.gguf", "small/unet.gguf"]);
    assert_eq!(status, 200, "{started}");
    let done = stand.job_until(&token, started["jobId"].as_str().unwrap(), |row| row["ready"] == true);
    let row = |folder: &str| json!({"dest": place(folder), "integrity": "same", "modelId": place(folder)});
    assert_eq!(done["files"], json!([row("full"), row("small")]), "{done}");
    let written = |folder: &str| std::fs::read(stand.app.models_dir().join(place(folder))).unwrap();
    assert_eq!((written("full"), written("small")), (full, small));
}

/// Two files of one request that land at one place (issue #772): the second was written over the first, the answer was 200, and the job never came to be
/// `ready`. The page was refused in words, and an agent was not.
#[test]
fn two_files_of_one_place_are_refused_to_an_agent_in_words_and_nothing_starts() {
    let paths = [
        "unet.gguf",
        "default/unet.gguf",
        "m-Q4_K_M.gguf",
        "Q4_K_M/m-Q4_K_M.gguf",
        "a-x/unet.gguf",
        "a/x/unet.gguf",
        "b/x/unet.gguf",
    ];
    let hub = Hub::new(paths.iter().enumerate().map(|(at, path)| (*path, bytes(3000, at), Give::Whole, 3000)).collect());
    let stand = Stand::new("agent-models-one-place", hub);
    let (_, token) = stand.agent("Codex", json!([store("local")]));
    for (place, first, second) in [
        ("default/unet.gguf", "unet.gguf", "default/unet.gguf"),
        ("Q4_K_M/m-Q4_K_M.gguf", "m-Q4_K_M.gguf", "Q4_K_M/m-Q4_K_M.gguf"),
        ("a-x/unet.gguf", "a-x/unet.gguf", "a/x/unet.gguf"),
    ] {
        let (status, refused) = stand.download(&token, "local", &[first, second]);
        let words = format!("two files of the request land at one place, m-GGUF/acme/{place}: {first} and {second}");
        assert_eq!((status, &refused["code"], &refused["error"]), (400, &json!("invalid_parameter"), &json!(words)), "{refused}");
    }
    assert!(Downloads::of(&stand.app).all().is_empty(), "negative: no refusal starts a job");
    let (status, started) = stand.download(&token, "local", &["a/x/unet.gguf", "b/x/unet.gguf"]);
    assert_eq!(status, 200, "two files of two places go: {started}");
    stand.job_until(&token, started["jobId"].as_str().unwrap(), |row| row["ready"] == true);
}

/// The second file of one place, asked for while the first is on its way there (#793): it was taken for the first, the answer was 200, and the file never came.
#[test]
fn a_place_another_file_is_on_its_way_to_is_refused_to_an_agent_with_a_code_of_its_own() {
    let (first, second) = ("m-Q4_K_M.gguf", "Q4_K_M/m-Q4_K_M.gguf");
    let hub = Hub::new(vec![(first, bytes(3000, 1), Give::Held, 3000), (second, bytes(3000, 2), Give::Whole, 3000)]);
    let stand = Stand::new("agent-models-place-taken", hub);
    let (id, token) = stand.agent("Codex", json!([store("local")]));
    let (_, started) = stand.download(&token, "local", &[first]);
    let job = started["jobId"].as_str().unwrap().to_string();
    stand.job_until(&token, &job, |row| row["bytesDone"] == 1500);
    let (status, refused) = stand.download(&token, "local", &[second]);
    let said = refused["error"].as_str().unwrap();
    assert_eq!((status, &refused["code"]), (409, &json!("place_taken")), "{refused}");
    assert!([first, second, Q4].iter().all(|word| said.contains(word)), "the words name the place and both files: {said}");
    let (_, files) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    let state = |path: &str| {
        let rows = files["files"].as_array().unwrap();
        rows.iter().find(|row| row["path"] == path).map(|row| row["copy"]["state"].clone())
    };
    assert_eq!((state(first), state(second)), (Some(json!("downloading")), Some(json!("missing"))), "{files}");
    let codes: Vec<Value> = stand.audit(&id).iter().map(|event| event["code"].clone()).collect();
    assert!(codes.contains(&json!("place_taken")), "{codes:?}");
    let (_, again) = stand.download(&token, "local", &[first]);
    assert_eq!(again["files"][0]["copy"]["jobId"], json!(job), "negative: a repeat of the first is told of its job: {again}");
    stand.hub.release();
    stand.job_until(&token, &job, |row| row["done"] == true || row["ready"] == true);
}

#[test]
fn after_a_restart_a_lost_job_is_named_with_its_partial_and_a_repeat_goes_on_from_it() {
    let hub = Hub::new(vec![("m-Q8_0.gguf", bytes(5000, 2), Give::Held, 5000)]);
    let mut stand = Stand::new("agent-models-restart", hub);
    let (_, token) = stand.agent("Codex", json!([store("local")]));
    let (_, started) = stand.download(&token, "local", &["m-Q8_0.gguf"]);
    let job = started["jobId"].as_str().unwrap().to_string();
    stand.job_until(&token, &job, |row| row["bytesDone"] == 2500);
    stand.restart();

    let (status, lost) = stand.as_agent(&token, "GET", &format!("{JOBS}?jobId={job}"), None);
    assert_eq!((status, lost["code"].clone()), (404, json!("job_lost")), "negative: not \"no such download\": {lost}");
    let words = lost["error"].as_str().unwrap();
    assert!(
        words.contains("restarted")
            && words.contains("m-Q8_0.gguf.part holds 2500 bytes")
            && words.contains("model_download again"),
        "{words}"
    );
    assert_eq!(lost["partials"], json!([{"repo": REPO, "dest": "m-GGUF/acme/Q8_0/m-Q8_0.gguf", "partialBytes": 2500}]));
    let (status, cancel) = stand.as_agent(&token, "POST", CANCEL, Some(json!({"jobId": job})));
    assert_eq!((status, cancel["code"].clone()), (404, json!("job_lost")), "{cancel}");
    let (_, files) = stand.as_agent(&token, "GET", &format!("{FILES}?storeId=local&repo={REPO}"), None);
    assert_eq!(
        files["files"][0]["copy"],
        json!({"state": "missing", "partialBytes": 2500}),
        "the bytes are there, the copy is not"
    );
    let (status, never) = stand.as_agent(&token, "GET", &format!("{JOBS}?jobId=never"), None);
    assert_eq!((status, never["code"].clone()), (404, json!("not_found")), "a job no partial names is no job");
}

/// The start of a download runs under the agents' rights, and an agent's read of the settings holds `admin.json` while it waits for those rights: a start that
/// asks for `admin.json` too stops both for ever, and the controller with them (#765). One file here is fetched and the other checked: the two places that asked.
#[test]
fn a_start_waits_for_nobody_who_holds_the_main_document() {
    let stand = Stand::new("agent-models-order", small_hub());
    let place = stand.app.models_dir().join(Q4);
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, bytes(3000, 1)).unwrap();
    stand.app.admin.change(|doc| doc.insert("hfToken".to_string(), json!("hf_test")));
    let plan = stand.plan(&["m-Q4_K_M.gguf", "m-Q8_0.gguf"]);
    let (app, (said, heard)) = (Arc::clone(&stand.app), std::sync::mpsc::channel());
    let started = stand.app.admin.read(|_| {
        std::thread::spawn(move || drop(said.send(plan.start(&app, json!({"kind": "agent", "agentId": "a", "name": "Codex"})))));
        heard.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("a start waited for admin.json for 10 s"))
    });
    let started = started.unwrap();
    assert_eq!(started["started"], true, "the missing file is fetched: {started}");
    assert!(started["checkId"].is_string(), "and the one that lies there is checked: {started}");
    stand.hub.heard("/resolve/main/m-Q8_0.gguf");
    let signed = stand.hub.signed.lock().unwrap().clone();
    assert!(
        signed.contains(&format!("/{REPO}/resolve/main/m-Q8_0.gguf Bearer hf_test")),
        "with the token of the settings: {signed:?}"
    );
}

#[test]
fn a_grant_withdrawn_while_the_hub_lists_starts_nothing_and_the_refusal_is_journalled() {
    let stand = Stand::new("agent-models-withdrawn", small_hub());
    let (id, token) = stand.agent("Codex", json!([store("local")]));
    stand.hub.hold_listing();
    let (status, refused) = std::thread::scope(|scope| {
        let asked = scope.spawn(|| stand.download(&token, "local", &["m-Q4_K_M.gguf"]));
        stand.hub.heard("/tree/main");
        let nothing = json!({"action": "set-grants", "id": id, "revision": 3, "grants": []});
        assert_eq!(stand.as_admin("POST", "/api/auth/agents", Some(nothing)).0, 200);
        stand.hub.release();
        asked.join().unwrap()
    });
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "{refused}");
    assert!(Downloads::of(&stand.app).all().is_empty(), "negative: a grant no longer held starts no job");
    let refusals: Vec<Value> = stand.audit(&id).into_iter().filter(|event| event["kind"] == "refusal").collect();
    assert_eq!(refusals.len(), 1, "the refusal is journalled, once: {refusals:?}");
    assert_eq!(
        (refusals[0]["action"].clone(), refusals[0]["code"].clone(), refusals[0]["target"].clone()),
        (json!("models.download"), json!("insufficient_scope"), json!({"storeId": "local", "repo": REPO}))
    );
}

#[test]
fn two_requests_that_both_found_a_file_missing_start_one_download_of_it() {
    let stand = Stand::new("agent-models-two-plans", small_hub());
    let (first, second) = (stand.plan(&["m-Q8_0.gguf"]), stand.plan(&["m-Q8_0.gguf"]));
    let author = json!({"kind": "agent", "agentId": "a", "name": "Codex"});
    let first = first.start(&stand.app, author.clone()).unwrap();
    let second = second.start(&stand.app, author).unwrap();
    assert_eq!(first["started"], true, "{first}");
    assert_eq!(
        (second["started"].clone(), second["jobId"].clone()),
        (json!(false), Value::Null),
        "negative: no second job: {second}"
    );
    assert_eq!(second["files"][0]["copy"]["jobId"], first["jobId"], "the second names the first one's: {second}");
    assert_eq!(Downloads::of(&stand.app).all().len(), 1);
}
