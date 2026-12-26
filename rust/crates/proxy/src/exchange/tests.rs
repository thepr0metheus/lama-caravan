//! What a client hears, over a socket of its own: the head it gets, its fields and its words. And which rows its request went to.

use crate::clock::{Clock, SystemClock};
use crate::config::ProxyConfig;
use crate::connection::Connection;
use crate::proxy::Proxy;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// All that a client hears that asks for model `a`, `mark`ed so by its on-demand group.
fn heard(name: &str, mark: &Value, stream: bool) -> String {
    let folder = std::env::temp_dir().join(format!("caravan-exchange-{name}-{stream}-{}", std::process::id()));
    let config = ProxyConfig::from_lookup(|said| match said {
        "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
        "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
        _ => None,
    })
    .unwrap();
    let proxy = Proxy::new(config);
    let client = json!({"label": "client", "id": "client-client", "kind": "consumer", "apiKey": "client-key"});
    let output = json!({"id": "mm:a", "upstreamType": "machine", "upstreamModel": "a", "upstreamHost": "h", "upstreamPort": 8092,
        "hostId": "box", "stopped": true, "onDemand": mark});
    let file = &proxy.config.proxies_file;
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, json!({"routes": [client], "routers": [{"id": "r", "outputs": [output]}]}).to_string()).unwrap();
    let told = client_hears(&proxy, "a", stream);
    drop(std::fs::remove_dir_all(&folder));
    told
}

/// All that a client hears of `proxy` that asks for `model`, over a socket of its own.
fn client_hears(proxy: &Proxy, model: &str, stream: bool) -> String {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (far, peer) = listener.accept().unwrap();
    let body = json!({"model": model, "messages": [{"role": "user", "content": "hi"}], "stream": stream}).to_string();
    let fields = format!("Authorization: Bearer client-key\r\nContent-Type: application/json\r\nContent-Length: {}", body.len());
    write!(near, "POST /v1/chat/completions HTTP/1.1\r\n{fields}\r\n\r\n{body}").unwrap();
    Connection::new(proxy, far, peer).serve();
    let mut told = String::new();
    near.read_to_string(&mut told).unwrap();
    told
}

/// Issue #755: a model that falls every time is refused for minutes, and a program hears for how many — in the field a client library sleeps by, and in
/// the words; in the words alone where its stream is open already. A refusal of half a minute says no time, as ever.
#[test]
fn a_program_hears_for_how_long_it_is_refused() {
    let until = SystemClock::new().epoch() as i64 + 570;
    let fell = json!({"group": "g1", "state": "failed", "why": "CUDA error: out of memory", "retryAt": until});
    let whole = heard("fell", &fell, false);
    assert!(whole.starts_with("HTTP/1.1 503 ") && whole.contains("Try again in 10 min."), "{whole}");
    let field = whole.lines().find_map(|line| line.strip_prefix("Retry-After: ")?.parse::<u64>().ok());
    assert!(field.is_some_and(|seconds| (540..=570).contains(&seconds)), "{whole}");
    let stream = heard("fell", &fell, true);
    assert!(stream.starts_with("HTTP/1.1 200 ") && stream.contains("Try again in 10 min."), "{stream}");
    let once = json!({"group": "g1", "state": "failed", "why": "the process ended with 1"});
    for stream in [false, true] {
        let told = heard("once", &once, stream);
        assert!(told.contains("Try again later.") && !told.contains("Retry-After"), "negative: {told}");
    }
}

/// A provider that answers every chat with one word, and how many asked it.
fn speaking() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let (port, asked) = (listener.local_addr().unwrap().port(), Arc::new(AtomicUsize::new(0)));
    let count = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut heard = [0u8; 4096];
            if stream.read(&mut heard).unwrap() == 0 {
                continue;
            }
            count.fetch_add(1, Ordering::SeqCst);
            let body = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"spoken"}}]}"#;
            let head = format!("Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close", body.len());
            write!(stream, "HTTP/1.1 200 OK\r\n{head}\r\n\r\n{body}").unwrap();
        }
    });
    (port, asked)
}

/// Issue #772: a provider nobody could connect to was tried by every request, and each waited for it before it went on to the next row.
#[test]
fn a_provider_that_takes_no_connection_costs_one_request_its_wait_and_not_every_one() {
    let folder = std::env::temp_dir().join(format!("caravan-exchange-unreached-{}", std::process::id()));
    let config = ProxyConfig::from_lookup(|said| match said {
        "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
        "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
        _ => None,
    })
    .unwrap();
    let proxy = Proxy::new(config);
    // An address that was free a moment ago: a connection to it is refused at once, and the test waits for nobody.
    let nobody = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let (port, asked) = speaking();
    let account = |id: &str, port: u16| json!({"id": id, "name": id, "type": "custom", "baseUrl": format!("http://127.0.0.1:{port}/v1"), "authMode": "apiKey"});
    let rows = json!([{"id": "a", "accountId": "silent", "model": "m"}, {"id": "b", "accountId": "speaking", "model": "m"}]);
    let write = |file: &std::path::Path, said: &Value| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, said.to_string()).unwrap();
    };
    write(
        &proxy.config.proxies_file,
        &json!({"routes": [{"label": "client", "id": "client-client", "kind": "consumer", "apiKey": "client-key"}]}),
    );
    write(
        &proxy.config.cloud_file,
        &json!({"accounts": [account("silent", nobody), account("speaking", port)], "pools": [{"id": "p", "name": "words", "steps": rows}]}),
    );
    write(&proxy.config.secrets_file, &json!({"silent": {"apiKey": "k"}, "speaking": {"apiKey": "k"}}));
    let row_of_the_first = || proxy.pools.snapshot()["pools"]["p"]["steps"][0]["reason"].clone();
    let first = client_hears(&proxy, "words", false);
    assert!(first.contains("spoken"), "{first}");
    assert_eq!(row_of_the_first(), json!("tried"), "the first request found it out, and went on to the next row");
    for _ in 0..2 {
        assert!(client_hears(&proxy, "words", false).contains("spoken"));
        assert_eq!(row_of_the_first(), json!("unreached"), "the next one did not go there at all");
    }
    assert_eq!(asked.load(Ordering::SeqCst), 3);
    drop(std::fs::remove_dir_all(&folder));
}
