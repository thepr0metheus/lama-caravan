//! What the state file says of the next request of each pool, over a data folder of the test's own.

use super::*;
use crate::config::ProxyConfig;
use serde_json::json;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

/// A data folder with these outputs and these pools, and a proxy over it.
struct Folder {
    path: PathBuf,
}

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("caravan-next-rows-{name}-{}", std::process::id()));
        for part in ["config", "state"] {
            std::fs::create_dir_all(path.join(part)).unwrap();
        }
        Self { path }
    }

    fn write(&self, file: &str, said: &str) {
        std::fs::write(self.path.join(file), said).unwrap();
        // The settings are read again when a file's time moves: two writes of one test are two moments.
        std::thread::sleep(Duration::from_millis(20));
    }

    fn outputs(&self, outputs: &Value) {
        // A request waits its turn at a busy model, and at one that stands in its group: with no patience it would go on to a ready row.
        let said = json!({"routes": [], "policy": {"queueYieldSec": 3000}, "routers": [{"id": "r", "outputs": outputs}]});
        self.write("config/agent-proxies.json", &said.to_string());
    }

    fn pools(&self, pools: &Value) {
        let accounts = json!([{"id": "sub", "name": "sub", "type": "openai-subscription", "accountType": "openai-subscription",
                               "baseUrl": "http://127.0.0.1:9/backend-api", "authMode": "oauth"}]);
        self.write("config/cloud-providers.json", &json!({"accounts": accounts, "pools": pools}).to_string());
        let oauth = json!({"sub": {"oauth": {"accessToken": "a", "refreshToken": "b", "expiresAt": 9_000_000_000_i64}}});
        std::fs::create_dir_all(self.path.join("secrets")).unwrap();
        self.write("secrets/provider-secrets.json", &oauth.to_string());
    }

    fn proxy(&self) -> Proxy {
        let config = ProxyConfig::from_lookup(|name| match name {
            "CARAVAN_DATA_DIR" => Some(self.path.to_string_lossy().into_owned()),
            "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
            _ => None,
        });
        Proxy::new(config.unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

fn output(name: &str, jobs: &Value, mark: &Value) -> Value {
    json!({"id": format!("mm:{name}"), "upstreamType": "machine", "upstreamModel": name, "hostId": "box", "upstreamHost": "127.0.0.1",
           "upstreamPort": 9, "copyPorts": [1], "jobs": jobs, "onDemand": mark})
}

fn pool(id: &str, outputs: &[&str]) -> Value {
    let steps: Vec<Value> =
        outputs.iter().map(|name| json!({"id": format!("to-{name}"), "output": format!("mm:{name}")})).collect();
    json!({"id": id, "name": id, "steps": steps})
}

#[test]
fn every_pool_is_told_before_a_request_comes_and_again_only_when_it_moves() {
    let (folder, llm) = (Folder::new("moves"), json!(["llm"]));
    let held = json!({"group": "g", "state": "held"});
    let failed = json!({"group": "g", "state": "failed", "why": "it did not start"});
    folder.outputs(&json!([output("one", &llm, &held), output("two", &llm, &Value::Null)]));
    folder.pools(
        &json!([pool("p1", &["one", "two"]), pool("p2", &["two"]), {"id": "p3", "name": "p3", "steps": [{"id": "open"}]}]),
    );
    let (proxy, mut next) = (folder.proxy(), NextRows::default());
    assert_eq!(next.snapshot(), json!({}), "nothing is said before it is counted");
    assert!(next.count(&proxy));
    let first = json!({
        "p1": {"order": ["to-one", "to-two"], "reasons": {"to-one": "busy", "to-two": "ready"}},
        "p2": {"order": ["to-two"], "reasons": {"to-two": "ready"}},
        "p3": {"order": [], "reasons": {"open": "not_connected"}},
    });
    assert_eq!(next.snapshot(), first, "no request came yet, and every pool has its answer: nobody is one");
    assert!(!next.count(&proxy), "nothing moved: the state file has nothing new to say");
    folder.outputs(&json!([output("one", &llm, &failed), output("two", &llm, &Value::Null)]));
    assert!(next.count(&proxy));
    assert_eq!(next.snapshot()["p1"], json!({"order": ["to-two"], "reasons": {"to-one": "turned_away", "to-two": "ready"}}));
    assert_eq!(proxy.pools.snapshot(), json!({"pools": {}, "events": []}), "negative: no request was decided by any of it");
}

#[test]
fn no_machine_is_asked_for_its_places() {
    let (folder, machine) = (Folder::new("asks-nobody"), TcpListener::bind("127.0.0.1:0").unwrap());
    let mut one = output("one", &json!(["llm"]), &Value::Null);
    one["upstreamPort"] = json!(machine.local_addr().unwrap().port());
    folder.outputs(&json!([one]));
    folder.pools(&json!([pool("p", &["one"])]));
    let mut next = NextRows::default();
    next.count(&folder.proxy());
    assert_eq!(next.snapshot()["p"]["order"], json!(["to-one"]));
    machine.set_nonblocking(true).unwrap();
    let nobody = machine.accept().map(drop).map_err(|error| error.kind());
    assert_eq!(nobody, Err(ErrorKind::WouldBlock), "the writer of the state file does not wait for a machine");
}

#[test]
fn a_pool_of_speech_and_one_with_a_limit_nobody_read_say_so() {
    let folder = Folder::new("kinds");
    let ear = output("ear", &json!(["asr"]), &Value::Null);
    let chat = output("chat", &json!(["llm"]), &Value::Null);
    folder.outputs(&json!([ear, chat]));
    let to_the_subscription = json!({"id": "to-sub", "accountId": "sub", "model": "m"});
    let mut hears = pool("hears", &["ear"]);
    hears["steps"].as_array_mut().unwrap().push(json!({"id": "gone", "output": "mm:gone"}));
    let mut talks = pool("talks", &["chat"]);
    talks["steps"].as_array_mut().unwrap().insert(0, to_the_subscription);
    folder.pools(&json!([hears, talks]));
    let mut next = NextRows::default();
    next.count(&folder.proxy());
    let hears = json!({"order": ["to-ear"], "reasons": {"to-ear": "ready", "gone": "output_missing"}});
    assert_eq!(next.snapshot()["hears"], hears);
    let talks = json!({"order": ["to-sub", "to-chat"], "reasons": {"to-sub": "unread", "to-chat": "ready"}});
    assert_eq!(next.snapshot()["talks"], talks, "a limit nobody read is said as such, not as an answer");
}

#[test]
fn a_new_process_recalls_the_limits_of_the_one_before_whatever_file_it_finds() {
    let folder = Folder::new("recalls");
    folder.outputs(&json!([]));
    folder.pools(&json!([{"id": "p", "name": "p", "steps": [{"id": "to-sub", "accountId": "sub", "model": "m"}]}]));
    let said = |proxy: &Proxy| {
        let mut next = NextRows::default();
        next.count(proxy);
        next.snapshot()["p"]["reasons"]["to-sub"].clone()
    };
    let left = json!({"subscriptionUsage": {"sub": {"windows": [{"seconds": 18000, "usedPct": 5, "resetAt": 9_000_000_000_i64}], "readAt": 10.0}}});
    folder.write("state/agent-proxy-state.json", &left.to_string());
    let path = folder.proxy().config.state_file.clone();
    assert_eq!(path, folder.path.join("state/agent-proxy-state.json"), "the file this test writes is the one the proxy reads");
    assert_eq!(said(&folder.proxy()), "ready", "the limit was read once, by a process that is gone");
    for broken in ["", "{", "null", "[1]", "\u{0}\u{1}"] {
        folder.write("state/agent-proxy-state.json", broken);
        assert_eq!(said(&folder.proxy()), "unread", "{broken:?}: the proxy stands, and knows nothing");
    }
    std::fs::remove_file(path).unwrap();
    assert_eq!(said(&folder.proxy()), "unread", "no file yet: the first process of all");
}
