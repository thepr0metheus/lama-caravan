//! What a client hears of a refusal, over a socket of its own: the head it gets, its fields and its words.

use crate::clock::{Clock, SystemClock};
use crate::config::ProxyConfig;
use crate::connection::Connection;
use crate::proxy::Proxy;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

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
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (far, peer) = listener.accept().unwrap();
    let body = json!({"model": "a", "messages": [{"role": "user", "content": "hi"}], "stream": stream}).to_string();
    let fields = format!("Authorization: Bearer client-key\r\nContent-Type: application/json\r\nContent-Length: {}", body.len());
    write!(near, "POST /v1/chat/completions HTTP/1.1\r\n{fields}\r\n\r\n{body}").unwrap();
    Connection::new(&proxy, far, peer).serve();
    let mut told = String::new();
    near.read_to_string(&mut told).unwrap();
    drop(std::fs::remove_dir_all(&folder));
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
