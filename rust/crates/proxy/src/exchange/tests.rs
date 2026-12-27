//! What a client hears, over a socket of its own: the head it gets, its fields and its words. And which rows its request went to.

use crate::clock::tests::HandClock;
use crate::clock::{Clock, SystemClock};
use crate::config::ProxyConfig;
use crate::connection::Connection;
use crate::listener::Listener;
use crate::proxy::Proxy;
use rules::Coerce;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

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

/// What a provider answers that speaks.
const SPOKEN: &str = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"spoken"}}]}"#;

/// A provider that answers every chat with one word, and how many asked it.
fn speaking() -> (u16, Arc<AtomicUsize>) {
    saying(&Arc::new(Mutex::new(whole_answer("200 OK", SPOKEN))))
}

/// The same with what stands in `answer` when a chat comes; an empty one breaks the connection off without a word. Whoever asks for a page, as the proxy
/// does of a cell, hears that there is none, and is not counted.
fn saying(answer: &Arc<Mutex<String>>) -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let (port, asked) = (listener.local_addr().unwrap().port(), Arc::new(AtomicUsize::new(0)));
    let (count, answer) = (Arc::clone(&asked), Arc::clone(answer));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut heard = [0u8; 4096];
            if stream.read(&mut heard).unwrap() == 0 {
                continue;
            }
            if !heard.starts_with(b"POST ") {
                stream.write_all(whole_answer("404 Not Found", "").as_bytes()).unwrap();
                continue;
            }
            count.fetch_add(1, Ordering::SeqCst);
            stream.write_all(answer.lock().unwrap().as_bytes()).unwrap();
        }
    });
    (port, asked)
}

/// A proxy on `clock` whose pool `words` is two accounts, one at each of `ports` in their order, and its data folder.
fn over_two_providers(name: &str, ports: [u16; 2], clock: Arc<dyn Clock>) -> (Proxy, PathBuf) {
    let folder = std::env::temp_dir().join(format!("caravan-exchange-{name}-{}", std::process::id()));
    let config = ProxyConfig::from_lookup(|said| match said {
        "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
        "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
        _ => None,
    })
    .unwrap();
    let proxy = Proxy::with_clock(config, clock);
    let account = |id: &str, port: u16| json!({"id": id, "name": id, "type": "custom", "baseUrl": format!("http://127.0.0.1:{port}/v1"), "authMode": "apiKey"});
    let accounts = [account("first", ports[0]), account("second", ports[1])];
    let rows = json!([{"id": "a", "accountId": "first", "model": "m"}, {"id": "b", "accountId": "second", "model": "m"}]);
    let client = json!({"label": "client", "id": "client-client", "kind": "consumer", "apiKey": "client-key"});
    for (file, said) in [
        (&proxy.config.proxies_file, json!({"routes": [client]})),
        (&proxy.config.cloud_file, json!({"accounts": accounts, "pools": [{"id": "p", "name": "words", "steps": rows}]})),
        (&proxy.config.secrets_file, json!({"first": {"apiKey": "k"}, "second": {"apiKey": "k"}})),
    ] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, said.to_string()).unwrap();
    }
    (proxy, folder)
}

/// Issue #772: a provider nobody could connect to was tried by every request, and each waited for it before it went on to the next row.
#[test]
fn a_provider_that_takes_no_connection_costs_one_request_its_wait_and_not_every_one() {
    let nobody = crate::refused::Refused::new();
    let (port, asked) = speaking();
    let (proxy, folder) = over_two_providers("unreached", [nobody.address().port(), port], Arc::new(SystemClock::new()));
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

/// How a provider fails a request before the first byte of its answer: by a status of its own, or by a connection that breaks off.
fn failures() -> Vec<String> {
    let failed = |status: &str| whole_answer(status, r#"{"error": {"message": "It failed."}}"#);
    let statuses =
        ["500 Internal Server Error", "502 Bad Gateway", "503 Service Unavailable", "504 Gateway Timeout", "529 Overloaded"];
    statuses.map(failed).into_iter().chain([String::new()]).collect()
}

/// Issue #787: every request asked a provider that fails, and only its failure sent it on to the next row. One request in half a minute asks it now.
#[test]
fn a_provider_that_fails_is_asked_by_one_request_and_not_by_every_one() {
    for (at, failure) in failures().into_iter().enumerate() {
        let (clock, answer) = (HandClock::at(1_000_000.0), Arc::new(Mutex::new(failure.clone())));
        let ((first, asked_first), (second, asked_second)) = (saying(&answer), speaking());
        let (proxy, folder) = over_two_providers(&format!("fails-{at}"), [first, second], clock.clone());
        // How many went to each row, once a request more was answered `after` seconds later: its client hears a word every time.
        let asked = |after: f64| {
            clock.step(after);
            let told = client_hears(&proxy, "words", false);
            assert!(told.starts_with("HTTP/1.1 200 ") && told.contains("spoken"), "{failure:?}: {told}");
            [&asked_first, &asked_second].map(|count| count.load(Ordering::SeqCst))
        };
        assert_eq!(asked(0.0), [1, 1], "{failure:?}: the first request finds it out, and goes on");
        assert_eq!([asked(0.0), asked(29.0)], [[1, 2], [1, 3]], "{failure:?}: whoever comes after it does not go there");
        assert_eq!(asked(1.0), [2, 4], "{failure:?}: its rest is over, and the first request asks it again");
        assert_eq!([asked(0.0), asked(29.5)], [[2, 5], [2, 6]], "{failure:?}: it failed again, and rests anew");
        *answer.lock().unwrap() = whole_answer("200 OK", SPOKEN);
        assert_eq!([asked(0.5), asked(0.0)], [[3, 6], [4, 6]], "{failure:?}: it answers, and is the first row as before");
        drop(std::fs::remove_dir_all(&folder));
    }
}

/// While one request waits to hear whether the provider is back, nobody else waits with it.
#[test]
fn a_provider_whose_rest_is_over_is_asked_by_one_request_at_a_time() {
    let (clock, answer) = (HandClock::at(1_000_000.0), Arc::new(Mutex::new(failures().remove(0))));
    let ((first, asked_first), (second, asked_second)) = (saying(&answer), speaking());
    let (proxy, folder) = over_two_providers("one-asks", [first, second], clock.clone());
    let asked = || [&asked_first, &asked_second].map(|count| count.load(Ordering::SeqCst));
    assert!(client_hears(&proxy, "words", false).contains("spoken"));
    clock.step(30.0);
    let (said, heard) = mpsc::channel();
    std::thread::scope(|scope| {
        // The provider thinks over its answer for as long as the test holds it.
        let mut held = answer.lock().unwrap();
        let asks = scope.spawn(|| client_hears(&proxy, "words", false));
        while asked()[0] < 2 && !asks.is_finished() {
            std::thread::sleep(Duration::from_millis(5));
        }
        scope.spawn(|| said.send(client_hears(&proxy, "words", false)));
        let meanwhile = heard.recv_timeout(Duration::from_secs(10));
        *held = whole_answer("200 OK", SPOKEN);
        drop(held);
        assert!(meanwhile.as_ref().is_ok_and(|told| told.contains("spoken")), "it waited with the first: {meanwhile:?}");
        assert!(asks.join().unwrap().contains("spoken"));
        assert_eq!(asked(), [2, 2], "the one that asked was answered there, the other went past it");
    });
    drop(std::fs::remove_dir_all(&folder));
}

/// A pool whose every provider failed a moment ago refuses nobody: each request goes through its rows in their order.
#[test]
fn a_pool_whose_every_provider_fails_asks_them_in_their_order() {
    for (at, failure) in failures().into_iter().enumerate() {
        let answers = [(); 2].map(|()| Arc::new(Mutex::new(failure.clone())));
        let [(first, asked_first), (second, asked_second)] = answers.each_ref().map(saying);
        let (proxy, folder) = over_two_providers(&format!("all-fail-{at}"), [first, second], HandClock::at(1_000_000.0));
        let asked = || [&asked_first, &asked_second].map(|count| count.load(Ordering::SeqCst));
        for time in 1..=3 {
            let told = client_hears(&proxy, "words", false);
            assert!(
                told.starts_with("HTTP/1.1 5") && !told.contains("pool"),
                "{failure:?}: a provider's failure, no pool's refusal: {told}"
            );
            assert_eq!(asked(), [time, time], "{failure:?}");
        }
        *answers[0].lock().unwrap() = whole_answer("200 OK", SPOKEN);
        assert!(client_hears(&proxy, "words", false).contains("spoken"));
        assert_eq!(asked(), [4, 3], "{failure:?}: the first of them is asked first");
        drop(std::fs::remove_dir_all(&folder));
    }
}

/// What a provider says of one request is no failure of it: the next request asks it first as before.
#[test]
fn a_provider_that_refuses_one_request_stays_the_first_row() {
    for (at, status) in ["400 Bad Request", "404 Not Found", "422 Unprocessable Entity"].into_iter().enumerate() {
        let answer = Arc::new(Mutex::new(whole_answer(status, r#"{"error": {"message": "It is not known here."}}"#)));
        let ((first, asked_first), (second, asked_second)) = (saying(&answer), speaking());
        let (proxy, folder) = over_two_providers(&format!("refuses-{at}"), [first, second], HandClock::at(1_000_000.0));
        let told = client_hears(&proxy, "words", false);
        assert!(told.starts_with("HTTP/1.1 4") && !told.contains("spoken"), "{status} is its client's: {told}");
        *answer.lock().unwrap() = whole_answer("200 OK", SPOKEN);
        assert!(client_hears(&proxy, "words", false).contains("spoken"));
        assert_eq!([asked_first, asked_second].map(|count| count.load(Ordering::SeqCst)), [2, 0], "{status}");
        drop(std::fs::remove_dir_all(&folder));
    }
}

/// Issue #772 (Р03): a machine was taken off the board while a request waited for its model. Ten seconds later the request goes on to the next row of
/// its pool, and with no row left its client hears what became of the model.
#[test]
fn a_request_whose_machine_left_the_board_goes_on_or_hears_why() {
    let folder = std::env::temp_dir().join(format!("caravan-exchange-gone-{}", std::process::id()));
    let config = ProxyConfig::from_lookup(|said| match said {
        "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
        "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
        _ => None,
    })
    .unwrap();
    let clock = HandClock::at(1_000_000.0);
    let proxy = Proxy::with_clock(config, clock.clone());
    let (port, _) = speaking();
    // Written whole beside the file and renamed: a request that waits reads the file four times a second.
    let write = |file: &std::path::Path, said: &Value| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file.with_extension("next"), said.to_string()).unwrap();
        std::fs::rename(file.with_extension("next"), file).unwrap();
    };
    let output = json!({"id": "mm:a", "upstreamType": "machine", "upstreamModel": "a", "upstreamHost": "h", "upstreamPort": 8092,
        "hostId": "box", "stopped": true, "onDemand": {"group": "g1", "state": "held"}});
    let board = |outputs: &[Value]| {
        let client = json!({"label": "client", "id": "client-client", "kind": "consumer", "apiKey": "client-key"});
        let said = json!({"routes": [client], "policy": {"queueYieldSec": 3000, "queueLimitSec": 3500}, "routers": [{"id": "r", "outputs": outputs}]});
        write(&proxy.config.proxies_file, &said);
    };
    let account = json!({"id": "speaking", "name": "speaking", "type": "custom", "baseUrl": format!("http://127.0.0.1:{port}/v1"), "authMode": "apiKey"});
    let (gone, next) = (json!({"id": "a", "output": "mm:a"}), json!({"id": "b", "accountId": "speaking", "model": "m"}));
    let pools =
        json!([{"id": "p1", "name": "two rows", "steps": [gone, next]}, {"id": "p2", "name": "one row", "steps": [gone]}]);
    write(&proxy.config.cloud_file, &json!({"accounts": [account], "pools": pools}));
    write(&proxy.config.secrets_file, &json!({"speaking": {"apiKey": "k"}}));
    let hears = |model: &'static str| {
        board(std::slice::from_ref(&output));
        let (said, heard) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| said.send(client_hears(&proxy, model, false)).unwrap());
            while proxy.board.pending_items().is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            board(&[]);
            clock.step(10.5);
            let told = heard.recv_timeout(std::time::Duration::from_secs(20)).ok();
            // One that waits on is let go, or the test would wait with it.
            clock.step(4_000.0);
            told
        })
    };
    let went_on = hears("two rows");
    assert!(went_on.as_ref().is_some_and(|told| told.contains("spoken")), "the next row answers: {went_on:?}");
    let told = hears("one row").unwrap_or_else(|| "it waits on".to_string());
    let words = "The model `one row` cannot be reached: no machine of the caravan has it now. Try again later.";
    assert!(told.starts_with("HTTP/1.1 503 ") && told.contains(words) && told.contains("\"model_gone\""), "{told}");
    drop(std::fs::remove_dir_all(&folder));
}

/// A provider that thinks for `long` over a request, and then answers it with `answer`, unless its asker has gone by then; and whether it had, for each
/// request.
pub(super) fn thinking(long: Duration, answer: &'static str) -> (u16, mpsc::Receiver<bool>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (left, asker_left) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut heard = [0u8; 4096];
            if stream.read(&mut heard).unwrap() == 0 {
                continue;
            }
            stream.set_read_timeout(Some(long)).unwrap();
            // Nothing more is sent to it: what comes back before the time is over is the connection's end.
            let waited = stream.read(&mut heard);
            let stayed = waited.is_err_and(|error| crate::stop::Waited::is(&error));
            if stayed {
                stream.write_all(answer.as_bytes()).unwrap();
            }
            left.send(!stayed).unwrap();
        }
    });
    (port, asker_left)
}

/// What opens the account of that provider.
const KEY: &str = "words-key-WXYZ";

/// A proxy whose pool `words` is one provider on `port`, and its data folder.
pub(super) fn over_a_provider(name: &str, port: u16) -> (Proxy, PathBuf) {
    let account = json!({"type": "custom", "baseUrl": format!("http://127.0.0.1:{port}/v1"), "authMode": "apiKey"});
    over_an_account(name, account, &json!({"apiKey": KEY}))
}

/// A proxy whose pool `words` is one `account` that `secret` opens, and its data folder.
fn over_an_account(name: &str, mut account: Value, secret: &Value) -> (Proxy, PathBuf) {
    let folder = std::env::temp_dir().join(format!("caravan-exchange-{name}-{}", std::process::id()));
    let config = ProxyConfig::from_lookup(|said| match said {
        "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
        "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
        _ => None,
    })
    .unwrap();
    let proxy = Proxy::new(config);
    account["id"] = json!("one");
    account["name"] = json!("one");
    let pool = json!({"id": "p", "name": "words", "steps": [{"id": "a", "accountId": "one", "model": "m"}]});
    let client = json!({"label": "client", "id": "client-client", "kind": "consumer", "apiKey": "client-key"});
    for (file, said) in [
        (&proxy.config.proxies_file, json!({"routes": [client]})),
        (&proxy.config.cloud_file, json!({"accounts": [account], "pools": [pool]})),
        (&proxy.config.secrets_file, json!({"one": secret})),
    ] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, said.to_string()).unwrap();
    }
    (proxy, folder)
}

/// A connection to the proxy on which `words` were asked for, before it is served: the client's end, the proxy's, and the client's address.
fn asked_for_words(stream: bool) -> (TcpStream, TcpStream, SocketAddr) {
    asked("/v1/chat/completions", json!({"messages": [{"role": "user", "content": "hi"}], "stream": stream}))
}

/// The same for a request to `path` that says `body`.
fn asked(path: &str, mut body: Value) -> (TcpStream, TcpStream, SocketAddr) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (far, peer) = listener.accept().unwrap();
    body["model"] = json!("words");
    let body = body.to_string();
    let fields = format!("Authorization: Bearer client-key\r\nContent-Type: application/json\r\nContent-Length: {}", body.len());
    write!(near, "POST {path} HTTP/1.1\r\n{fields}\r\n\r\n{body}").unwrap();
    (near, far, peer)
}

/// What the board holds of the one client's requests: the `active` ones, or the `recent`.
fn requests_of(proxy: &Proxy, which: &str) -> Value {
    proxy.board.state_json(0.0, 0.0, 1, "")["agents"]["client-client"][which].clone()
}

/// The rows of `event` in the proxy's journal.
fn journal_of(proxy: &Proxy, event: &str) -> Vec<Value> {
    let days = std::fs::read_dir(&proxy.config.journal_folder).unwrap();
    let said: String = days.map(|day| std::fs::read_to_string(day.unwrap().path()).unwrap()).collect();
    said.lines().map(|row| serde_json::from_str::<Value>(row).unwrap()).filter(|row| row["event"] == event).collect()
}

pub(super) const WHOLE: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 6\r\nConnection: close\r\n\r\nspoken";
const EVENTS: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {\"a\": 1}\n\ndata: [DONE]\n\n";

/// Issue #772: the end of a client that had asked for the whole answer was looked at by nobody. Its model wrote on for up to ten minutes, and its place
/// was taken for as long.
#[test]
fn a_client_that_left_ends_its_request_whether_it_asked_for_a_stream_or_not() {
    for (stream, answer) in [(false, WHOLE), (true, EVENTS)] {
        let (port, asker_left) = thinking(Duration::from_secs(20), answer);
        let (proxy, folder) = over_a_provider(&format!("left-{stream}"), port);
        let (near, far, peer) = asked_for_words(stream);
        let began = Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| Connection::new(&proxy, far, peer).serve());
            std::thread::sleep(Duration::from_millis(500));
            drop(near);
        });
        assert!(began.elapsed() < Duration::from_secs(10), "stream {stream}: {:?}", began.elapsed());
        assert!(asker_left.recv().unwrap(), "stream {stream}: the model hears that nobody waits for its answer");
        let ended = requests_of(&proxy, "recent");
        assert_eq!(ended[0]["errorKind"], json!("client_disconnected"), "stream {stream}: {ended}");
        drop(std::fs::remove_dir_all(&folder));
    }
}

/// A client may close its own half once it has said all, and wait: a request piped through `nc` does. To the socket that is what a client's leaving is too.
#[test]
fn a_client_that_closed_only_its_own_half_gets_its_whole_answer() {
    for (stream, answer, said) in [(false, WHOLE, "\r\n\r\nspoken"), (true, EVENTS, "data: [DONE]\n\n")] {
        let (port, asker_left) = thinking(Duration::from_secs(5), answer);
        let (proxy, folder) = over_a_provider(&format!("half-{stream}"), port);
        let (mut near, far, peer) = asked_for_words(stream);
        near.shutdown(Shutdown::Write).unwrap();
        let mut told = String::new();
        std::thread::scope(|scope| {
            scope.spawn(|| Connection::new(&proxy, far, peer).serve());
            near.read_to_string(&mut told).unwrap();
        });
        assert!(told.starts_with("HTTP/1.1 200 OK\r\n") && told.ends_with(said), "stream {stream}: {told}");
        assert!(!asker_left.recv().unwrap(), "stream {stream}");
        drop(std::fs::remove_dir_all(&folder));
    }
}

/// A provider that answers with `head` and then writes `piece` after `piece` without a pause, for half a minute or until its asker has gone.
fn never_pausing(head: String, piece: &'static str) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        assert_ne!(stream.read(&mut [0u8; 8192]).unwrap(), 0);
        stream.write_all(head.as_bytes()).unwrap();
        for _ in 0..300 {
            if stream.write_all(piece.as_bytes()).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    port
}

/// An answer that is gathered whole before its client gets any of it, from a provider that writes without a pause: neither a write nor a wait said that the
/// client had left, and a request to a Responses client heard no stop of the board either (issue #772).
#[test]
fn a_request_whose_answer_is_gathered_ends_with_its_client_and_by_the_board() {
    let subscription = |port: u16| json!({"type": "openai-subscription", "accountType": "openai-subscription", "authMode": "oauth", "baseUrl": format!("http://127.0.0.1:{port}/backend-api")});
    let anthropic =
        |port: u16| json!({"type": "anthropic", "authMode": "apiKey", "baseUrl": format!("http://127.0.0.1:{port}/v1")});
    let chat = json!({"messages": [{"role": "user", "content": "hi"}]});
    let word = "data: {\"type\": \"response.output_text.delta\", \"delta\": \"a\"}\n\n";
    type Account<'a> = &'a (dyn Fn(u16) -> Value + Sync);
    let cases: [(&str, Account<'_>, &str, Value, &str, &'static str); 3] = [
        ("chat", &subscription, "/v1/chat/completions", chat.clone(), "text/event-stream", word),
        ("responses", &subscription, "/v1/responses", json!({"input": "hi"}), "text/event-stream", word),
        ("messages", &anthropic, "/v1/chat/completions", chat, "application/json", " "),
    ];
    let ended = |case: &(&str, Account<'_>, &str, Value, &str, &'static str), leaves: bool| {
        let (name, account, path, body, kind, piece) = case;
        let port = never_pausing(format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nConnection: close\r\n\r\n"), piece);
        let secret = json!({"apiKey": "k", "oauth": {"accessToken": "t"}});
        let (proxy, folder) = over_an_account(&format!("gathered-{name}-{leaves}"), account(port), &secret);
        proxy.pools.usage.keep_no_limits("one", proxy.clock.epoch());
        let (near, far, peer) = asked(path, body.clone());
        let mut client = Some(near);
        std::thread::scope(|scope| {
            scope.spawn(|| Connection::new(&proxy, far, peer).serve());
            std::thread::sleep(Duration::from_millis(1_500));
            if leaves {
                client = None;
                return;
            }
            let id = requests_of(&proxy, "active")[0]["id"].clone();
            let file = &proxy.config.proxies_file;
            let mut said: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            said["stopRequests"] = json!([{"id": id, "reason": "stopped on the board"}]);
            std::fs::write(file, said.to_string()).unwrap();
        });
        drop(std::fs::remove_dir_all(&folder));
        assert_eq!(client.is_none(), leaves, "one that is to be stopped by the board stays to the end");
        requests_of(&proxy, "recent")[0].clone()
    };
    std::thread::scope(|scope| {
        let asked: Vec<_> = cases
            .iter()
            .flat_map(|case| [(case, true), (case, false)])
            .map(|(case, leaves)| (case.0, leaves, scope.spawn(move || ended(case, leaves))))
            .collect();
        for (name, leaves, request) in asked {
            let ended = request.join().unwrap();
            let kind = if leaves { "client_disconnected" } else { "stopped" };
            assert_eq!(ended["errorKind"], json!(kind), "{name}: {ended}");
            assert!(ended["durationMs"].as_i64().unwrap() < 15_000, "{name}, leaves {leaves}: {ended}");
        }
    });
}

/// Issue #772: with nowhere to keep a new sign-in none is asked for, and the record of the request says why the account opened nothing. Its client hears what it
/// hears of any account that does not open.
#[test]
fn a_request_says_why_its_account_s_sign_in_is_not_renewed() {
    let (port, asked) = speaking();
    let address = format!("http://127.0.0.1:{port}");
    let account = json!({"type": "openai-subscription", "accountType": "openai-subscription", "authMode": "oauth",
        "baseUrl": format!("{address}/backend-api"), "oauthConfig": {"tokenUrl": format!("{address}/token"), "clientId": "app"}});
    let secret = json!({"oauth": {"accessToken": "ended", "refreshToken": "r", "expiresAt": 1}});
    let (proxy, folder) = over_an_account("not-renewed", account, &secret);
    proxy.pools.usage.keep_no_limits("one", proxy.clock.epoch());
    // The disk makes no new file: a folder stands where the account's lock would be, whichever thread asks for it.
    std::fs::create_dir(proxy.config.secrets_file.with_file_name("provider-secrets.json.one.lock")).unwrap();
    let told = client_hears(&proxy, "words", false);
    let ended = requests_of(&proxy, "recent")[0].clone();
    drop(std::fs::remove_dir_all(&folder));
    let why = "cloud account sign-in not renewed: there is nowhere to keep a new one (Is a directory (os error 21))";
    assert_eq!((&ended["error"], &ended["errorKind"]), (&json!(why), &json!("proxy_error")), "{ended}");
    assert!(told.starts_with("HTTP/1.1 502 ") && !told.contains("nowhere"), "{told}");
    assert_eq!(asked.load(Ordering::SeqCst), 0, "the provider was asked for nothing");
}

/// Issue #787: a request stood for its account's new sign-in, up to 15 s, while the one there was had almost a minute left.
#[test]
fn a_request_does_not_wait_for_a_new_sign_in_while_the_one_there_is_lasts() {
    let (port, asked) = speaking();
    // Takes a connection and says nothing.
    let silent = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = format!("http://{}/token", silent.local_addr().unwrap());
    let account = json!({"type": "custom", "authMode": "oauth", "baseUrl": format!("http://127.0.0.1:{port}/v1"),
        "oauthConfig": {"tokenUrl": address, "clientId": "app"}});
    let ends = SystemClock::new().epoch() as i64 + 50;
    let secret = json!({"oauth": {"accessToken": "old", "refreshToken": "r", "expiresAt": ends}});
    let (proxy, folder) = over_an_account("beside", account, &secret);
    let told = [client_hears(&proxy, "words", false), client_hears(&proxy, "words", true)];
    assert!(told.iter().all(|told| told.contains("spoken")), "{told:?}");
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert_eq!(proxy.drain.open(), 1, "one asks for the new one beside them, and this process does not end without it");
    drop(silent);
    while proxy.drain.open() > 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(std::fs::remove_dir_all(&folder));
}

/// A server that gives those who ask it for words these answers, one after another; whoever asks for a page hears that there is none.
fn answering(answers: Vec<String>) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut answers = answers.into_iter();
        for stream in listener.incoming() {
            let (mut stream, mut heard) = (stream.unwrap(), [0u8; 8192]);
            let count = stream.read(&mut heard).unwrap();
            let answer =
                if heard[..count].starts_with(b"POST ") { answers.next() } else { Some(whole_answer("404 Not Found", "")) };
            drop(stream.write_all(answer.unwrap().as_bytes()));
        }
    });
    port
}

/// A whole answer of `status` that says `body`.
fn whole_answer(status: &str, body: &str) -> String {
    let fields = format!("Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close", body.len());
    format!("HTTP/1.1 {status}\r\n{fields}\r\n\r\n{body}")
}

/// The same with a status of 200, in pieces of three bytes.
fn in_small_pieces(body: &str) -> String {
    let pieces: String =
        body.as_bytes().chunks(3).map(|piece| format!("{:x}\r\n{}\r\n", piece.len(), str::from_utf8(piece).unwrap())).collect();
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{pieces}0\r\n\r\n"
    )
}

/// A stream of `events`.
fn stream_of(events: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{events}")
}

/// A proxy whose model `words` is a cell on `port`, and its data folder.
fn over_a_cell(name: &str, port: u16) -> (Proxy, PathBuf) {
    let (proxy, folder) = over_a_provider(name, port);
    let client = json!({"label": "client", "id": "client-client", "kind": "consumer", "apiKey": "client-key"});
    let output = json!({"id": "mm:words", "upstreamType": "machine", "upstreamModel": "words", "upstreamHost": "127.0.0.1", "upstreamPort": port,
        "hostId": "box", "copyPorts": [port]});
    std::fs::write(
        &proxy.config.proxies_file,
        json!({"routes": [client], "routers": [{"id": "r", "outputs": [output]}]}).to_string(),
    )
    .unwrap();
    std::fs::write(&proxy.config.cloud_file, json!({"accounts": [], "pools": []}).to_string()).unwrap();
    (proxy, folder)
}

/// `file` with a change, written whole beside it and renamed: a request that waits reads the settings four times a second.
fn edit(file: &std::path::Path, change: impl FnOnce(&mut Value)) {
    let mut said: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    change(&mut said);
    std::fs::write(file.with_extension("next"), said.to_string()).unwrap();
    std::fs::rename(file.with_extension("next"), file).unwrap();
}

/// A proxy whose pool `words` is a cell at each port of `cells`, with what is said of its model beside, and then a provider on `port`; and its data folder.
fn over_cells_and_a_provider(name: &str, cells: &[(u16, Value)], port: u16) -> (Proxy, PathBuf) {
    let (proxy, folder) = over_a_provider(name, port);
    let (outputs, mut rows): (Vec<Value>, Vec<Value>) = cells
        .iter()
        .enumerate()
        .map(|(at, (port, more))| {
            let mut output = json!({"id": format!("mm:{at}"), "upstreamType": "machine", "upstreamModel": format!("m{at}"),
                "upstreamHost": "127.0.0.1", "upstreamPort": port, "hostId": "box", "copyPorts": [port]});
            Coerce::extend(&mut output, more);
            (output, json!({"id": format!("m{at}"), "output": format!("mm:{at}")}))
        })
        .unzip();
    edit(&proxy.config.proxies_file, |said| said["routers"] = json!([{"id": "r", "outputs": outputs}]));
    rows.push(json!({"id": "a", "accountId": "one", "model": "m"}));
    edit(&proxy.config.cloud_file, |said| said["pools"][0]["steps"] = json!(rows));
    (proxy, folder)
}

/// What a client hears that asks for `words` at `path`: the first line of the head, and the body.
fn told_at(proxy: &Proxy, path: &str, body: Value) -> (String, String) {
    let (mut near, far, peer) = asked(path, body);
    Connection::new(proxy, far, peer).serve();
    let mut told = String::new();
    near.read_to_string(&mut told).unwrap();
    let (head, body) = told.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

const TOO_LONG: &str = "Its own words: prompt is too long: 250000 tokens > 200000 maximum";

/// Issue #772: the caravan states the reason of a provider's refusal in its own words, and its record of the request and its journal keep the provider's, with
/// the fields of the request shown in them as elsewhere. One of a status of 200 is a refusal too, wherever it says so, and an answer that is none goes as it came.
#[test]
fn a_provider_s_refusal_is_told_in_the_words_of_the_caravan() {
    let too_long = json!({"error": {"message": format!("{TOO_LONG}, {KEY}"), "type": "invalid_request_error"}}).to_string();
    let spent = json!({"error": {"message": format!("Its own words: Insufficient credits, {KEY}"), "code": 402}}).to_string();
    let broken_off = json!({"id": "r", "choices": [{"index": 0, "message": {"content": "spo"},
        "error": {"message": format!("Its own words: Insufficient credits, {KEY}"), "code": 402}}]});
    let answer = r#"{"error":null, "choices": [{"index": 0, "message": {"role": "assistant", "content": "spoken"}}]}"#;
    let answers = [("400 Bad Request", too_long.as_str()), ("200 OK", spent.as_str()), ("200 OK", answer), ("200 OK", "")];
    let whole = answers.map(|(status, body)| whole_answer(status, body));
    let port = answering([whole.to_vec(), vec![in_small_pieces(&broken_off.to_string()), in_small_pieces(answer)]].concat());
    let (proxy, folder) = over_a_provider("own-words", port);
    let told =
        [(); 6].map(|()| told_at(&proxy, "/v1/chat/completions", json!({"messages": [{"role": "user", "content": "hi"}]})));
    let recent = requests_of(&proxy, "recent");
    let journal = [journal_of(&proxy, "upstream_response"), journal_of(&proxy, "finished")].concat();
    drop(std::fs::remove_dir_all(&folder));
    let error = |told: &(String, String)| serde_json::from_str::<Value>(&told.1).unwrap()["error"].clone();
    assert_eq!(told[0].0, "HTTP/1.1 400 Bad Request");
    let words = "The request exceeds the context window of the model `words`: this model's maximum context length is 200000 tokens, and the request holds 250000. Please reduce the length of the messages.";
    let expected = json!({"message": words, "type": "invalid_request_error", "param": null, "code": "context_length_exceeded"});
    assert_eq!(error(&told[0]), expected);
    assert_eq!(told[1].0, "HTTP/1.1 402 Payment Required");
    let words = "The account behind the model `words` has nothing left to pay its provider with. The operator must top it up, or give the model another account.";
    let expected = json!({"message": words, "type": "invalid_request_error", "param": null, "code": "insufficient_quota"});
    assert_eq!(error(&told[1]), expected);
    assert_eq!(told[2], ("HTTP/1.1 200 OK".to_string(), answer.to_string()));
    assert_eq!(told[3], ("HTTP/1.1 200 OK".to_string(), String::new()));
    assert_eq!((&told[4], &told[5]), (&told[1], &told[2]), "whatever pieces it comes in");
    let of_the_record = |at: usize| (recent[at]["status"].clone(), recent[at]["error"].clone());
    assert_eq!(of_the_record(4), of_the_record(1), "{recent}");
    assert_eq!(of_the_record(0), (json!(400), json!(format!("{TOO_LONG}, ...WXYZ"))), "{recent}");
    assert_eq!(of_the_record(1), (json!(402), json!("Its own words: Insufficient credits, ...WXYZ")), "{recent}");
    assert_eq!(of_the_record(2), (json!(200), json!("")), "{recent}");
    let kept = json!(journal).to_string();
    assert!(journal.len() == 12 && kept.contains(TOO_LONG) && !kept.contains(KEY), "{kept}");
}

/// A refusal that says a conversation back is longer than what is read of it (`ERROR_KEPT`): its reason is what the provider says, and not what the conversation does.
#[test]
fn a_refusal_longer_than_what_is_kept_of_it_is_told_by_its_provider_s_words() {
    let conversation = format!("write a rate limit for our server {}", "and test it ".repeat(1000));
    let field =
        json!({"detail": [{"loc": ["body", "messages"], "msg": "Extra inputs are not permitted", "input": conversation}]});
    let too_long = json!({"error": {"message": TOO_LONG}, "request": conversation});
    let answers = [("422 Unprocessable Entity", field), ("400 Bad Request", too_long)];
    let answers = answers.map(|(status, refusal)| whole_answer(status, &refusal.to_string()));
    let (proxy, folder) = over_a_provider("long-refusal", answering(answers.to_vec()));
    let chat = json!({"messages": [{"role": "user", "content": "hi"}]});
    let told = [(); 2].map(|()| told_at(&proxy, "/v1/chat/completions", chat.clone()));
    drop(std::fs::remove_dir_all(&folder));
    let heard = told.each_ref().map(|(head, body)| {
        let error = serde_json::from_str::<Value>(body).unwrap()["error"].clone();
        (head.split(' ').nth(1).unwrap(), error["code"].clone())
    });
    let expected = [("422", Value::Null), ("400", json!("context_length_exceeded"))];
    assert_eq!(heard, expected, "{told:?}");
}

/// A failure inside an answer of 200 names no status as often as not: it is told with that of its reason. No more of it is kept than of any other refusal, and an
/// `error` that says nothing leaves the answer it stands in as it came.
#[test]
fn a_failure_inside_a_good_answer_keeps_its_reason_and_its_size() {
    let failure = |code: &str, words: &str| json!({"error": {"message": words, "code": code}}).to_string();
    let beside = |error: Value| json!({"error": error, "choices": [{"index": 0, "message": {"content": "spoken"}}]}).to_string();
    let refusals = [
        (failure("context_length_exceeded", "It did not go."), "400", "context_length_exceeded"),
        (failure("rate_limit_exceeded", "It did not go."), "429", "rate_limit_exceeded"),
        (failure("model_not_found", "It did not go."), "404", "model_not_found"),
        (failure("invalid_api_key", "It did not go."), "502", "upstream_auth"),
        (failure("a_word_of_its_own", "It did not go."), "502", "upstream_error"),
        (failure("a_word_of_its_own", &format!("{TOO_LONG}{}", " and more".repeat(116_000))), "400", "context_length_exceeded"),
    ];
    let answers =
        [json!({"code": 0, "message": ""}), json!({"retryable": false}), json!({"details": [], "more": {}})].map(beside);
    let bodies = refusals.iter().map(|(body, ..)| body).chain(&answers);
    let port = answering(bodies.map(|body| whole_answer("200 OK", body)).collect());
    let (proxy, folder) = over_a_provider("within-an-answer", port);
    let chat = json!({"messages": [{"role": "user", "content": "hi"}]});
    let heard = || told_at(&proxy, "/v1/chat/completions", chat.clone());
    let told = refusals.each_ref().map(|_| heard());
    let whole = answers.each_ref().map(|_| heard());
    let (recent, journal) = (requests_of(&proxy, "recent"), journal_of(&proxy, "finished"));
    drop(std::fs::remove_dir_all(&folder));
    for ((head, body), (_, status, code)) in told.iter().zip(&refusals) {
        let error = &serde_json::from_str::<Value>(body).unwrap()["error"];
        assert_eq!((head.split(' ').nth(1), &error["code"]), (Some(*status), &json!(code)), "{body}");
    }
    assert_eq!(whole, answers.map(|answer| ("HTTP/1.1 200 OK".to_string(), answer)));
    let of_the_record: Vec<_> = recent.as_array().unwrap().iter().map(|item| item["status"].clone()).collect();
    assert_eq!(json!(of_the_record), json!([400, 429, 404, 401, 502, 400, 200, 200, 200]));
    let (kept, longest) = (recent[5]["error"].as_str().unwrap(), journal.iter().map(|row| row.to_string().len()).max());
    assert!(kept.contains(TOO_LONG) && kept.len() == 300 && longest.unwrap() < 8_192, "{kept}, {longest:?}");
}

/// The next of those who come to `listener` that asks for words, heard. Whoever asks for a page hears nothing.
fn next_asker(listener: &TcpListener) -> TcpStream {
    let mut askers = listener.incoming().map(|stream| {
        let (mut stream, mut heard) = (stream.unwrap(), [0u8; 8192]);
        let count = stream.read(&mut heard).unwrap();
        heard[..count].starts_with(b"POST ").then_some(stream)
    });
    askers.find_map(|stream| stream).unwrap()
}

/// A provider keeps the client of a slow whole answer by blank lines: they go on as they come, and what follows them is told as ever.
#[test]
fn the_blank_lines_before_a_slow_answer_go_on_at_once() {
    let answer = r#"{"choices": [{"index": 0, "message": {"role": "assistant", "content": "spoken"}}]}"#;
    let refusal = json!({"error": {"message": TOO_LONG, "code": 400}}).to_string();
    for (name, rest) in [("answer", answer), ("refusal", refusal.as_str())] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (seen, was_seen) = mpsc::channel();
        let rest = rest.to_string();
        std::thread::spawn(move || {
            let mut stream = next_asker(&listener);
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n\n").unwrap();
            was_seen.recv_timeout(Duration::from_secs(5)).unwrap();
            stream.write_all(rest.as_bytes()).unwrap();
        });
        let (proxy, folder) = over_a_provider(&format!("blank-{name}"), port);
        let (mut near, far, peer) = asked_for_words(false);
        let (mut told, mut piece) = (String::new(), [0u8; 1024]);
        std::thread::scope(|scope| {
            scope.spawn(|| Connection::new(&proxy, far, peer).serve());
            while !told.ends_with("\r\n\r\n\n") {
                let count = near.read(&mut piece).unwrap();
                assert_ne!(count, 0, "{name}: nothing came before the answer: {told}");
                told.push_str(str::from_utf8(&piece[..count]).unwrap());
            }
            seen.send(()).unwrap();
            near.read_to_string(&mut told).unwrap();
        });
        let recent = requests_of(&proxy, "recent")[0].clone();
        drop(std::fs::remove_dir_all(&folder));
        let (head, body) = told.split_once("\r\n\r\n\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{told}");
        if name == "answer" {
            assert_eq!((body, &recent["status"]), (answer, &json!(200)));
            continue;
        }
        let error = serde_json::from_str::<Value>(body).unwrap_or_else(|_| panic!("{told}"))["error"].clone();
        assert_eq!(error["code"], json!("context_length_exceeded"), "{told}");
        assert_eq!((&recent["status"], &recent["error"]), (&json!(400), &json!(TOO_LONG)), "{recent}");
    }
}

/// The same in a stream: the event of a failure is told so, in the shape it has, and every other goes as it came. The journal keeps what the provider said.
#[test]
fn a_failure_in_a_provider_s_stream_is_told_in_the_words_of_the_caravan() {
    let spoken = "data: {\"choices\": [{\"index\": 0, \"delta\": {\"content\": \"spo\"}}],  \"error\": null}\n\n: a comment\n\n";
    let said = |of: &str| {
        format!("{{\"error\": {{\"message\": \"Its own words: Rate limit reached, {of}\", \"code\": \"rate_limit_exceeded\"}}}}")
    };
    let (failed, end) = (format!("data: {}\n\n", said(KEY)), "data: [DONE]\n\n");
    let chat = json!({"messages": [{"role": "user", "content": "hi"}], "stream": true});
    let streams = [format!("{spoken}{failed}{end}"), format!("{spoken}{end}")].map(|events| stream_of(&events));
    let (proxy, folder) = over_a_provider("own-words-stream", answering(streams.to_vec()));
    let [(_, told), (_, whole)] = [(); 2].map(|()| told_at(&proxy, "/v1/chat/completions", chat.clone()));
    let journal = journal_of(&proxy, "upstream_stream_failed");
    drop(std::fs::remove_dir_all(&folder));
    assert_eq!(whole, format!("{spoken}{end}"));
    let kept: Vec<_> = journal.iter().map(|row| row["upstreamErrorBody"].as_str().unwrap()).collect();
    assert_eq!(kept, [said("...WXYZ")], "one row, of the stream that failed");
    let event = told.strip_prefix(spoken).and_then(|rest| rest.strip_suffix(end)).unwrap_or_else(|| panic!("{told}"));
    let event: Value = serde_json::from_str(event.strip_prefix("data: ").unwrap()).unwrap();
    let expected = json!({"message": "The model `words` is busy. Try again later.", "code": "rate_limit_exceeded"});
    assert_eq!(event, json!({"error": expected}));

    let account = |port: u16| json!({"type": "openai-subscription", "accountType": "openai-subscription", "authMode": "oauth", "baseUrl": format!("http://127.0.0.1:{port}/backend-api")});
    let begun =
        "event: response.created\ndata: {\"type\": \"response.created\",  \"response\": {\"id\": \"r\", \"error\": null}}\n\n";
    let failed = json!({"type": "response.failed", "response": {"id": "r", "error": {"code": "context_length_exceeded", "message": TOO_LONG}}});
    let stream = stream_of(&format!("{begun}event: response.failed\ndata: {failed}\n\n"));
    let port = answering(vec![stream.clone(), stream]);
    let (proxy, folder) = over_an_account("own-words-responses", account(port), &json!({"oauth": {"accessToken": "t"}}));
    proxy.pools.usage.keep_no_limits("one", proxy.clock.epoch());
    let [(_, told), (gathered, _)] =
        [true, false].map(|stream| told_at(&proxy, "/v1/responses", json!({"input": "hi", "stream": stream})));
    let journal = journal_of(&proxy, "upstream_stream_failed");
    drop(std::fs::remove_dir_all(&folder));
    assert_eq!(gathered, "HTTP/1.1 502 Bad Gateway");
    let kept: Vec<_> = journal.iter().map(|row| row["upstreamErrorBody"].as_str().unwrap()).collect();
    assert_eq!(kept, [failed.to_string(), failed.to_string()], "a row of each, whichever way its client asked");
    let event = told.strip_prefix(begun).and_then(|rest| rest.strip_prefix("event: response.failed\ndata: "));
    let event: Value = serde_json::from_str(event.unwrap_or_else(|| panic!("{told}"))).unwrap();
    let error = &event["response"]["error"];
    assert_eq!(
        (&event["type"], &event["response"]["id"], &error["code"]),
        (&failed["type"], &json!("r"), &json!("context_length_exceeded"))
    );
    let words = error["message"].as_str().unwrap();
    assert!(
        words.starts_with("The request exceeds the context window of the model `words`: ") && !words.contains("Its own"),
        "{told}"
    );
}

/// JSON is read 128 lists deep, and an answer told within another begins anew. A connection has a stack of its own size, and goes on to the end of its stream.
#[test]
fn a_failure_told_within_another_over_and_over_is_told_as_any() {
    let deep = |said: String, _| format!("{}{}{}", "[".repeat(127), json!(said), "]".repeat(127));
    let end = "data: [DONE]\n\n";
    // Nine such answers are within the letters that are read of one string, seventeen are far over them.
    for times in [9, 17] {
        let failed = json!({"error": {"message": (0..times).fold("Rate limit reached".to_string(), deep)}});
        let (proxy, folder) = over_a_provider("deep-words", answering(vec![stream_of(&format!("data: {failed}\n\n{end}"))]));
        let chat = json!({"messages": [{"role": "user", "content": "hi"}], "stream": true});
        let told = std::thread::scope(|scope| {
            let connection = std::thread::Builder::new().stack_size(Listener::STACK);
            connection.spawn_scoped(scope, || told_at(&proxy, "/v1/chat/completions", chat)).unwrap().join().unwrap().1
        });
        drop(std::fs::remove_dir_all(&folder));
        let words = "The provider behind the model `words` failed while it answered. Try again later.";
        assert_eq!(told, format!("data: {}\n\n{end}", json!({"error": {"message": words}})), "{times}");
    }
}

/// A reason the caravan does not know is told with the provider's own sentence, with the fields of the request shown in it as elsewhere. It is the same wherever
/// the provider says it: in a refusal, in an answer of 200, in a stream of each kind.
#[test]
fn a_provider_s_own_sentence_goes_to_the_client_as_the_journal_shows_it() {
    let words = r"The `wobble` of words/key/WXYZ must come before `wibble`, as words\/key\/WXYZ and words/ke, or a.person@mail.invalid, say: see https://console.provider.invalid/keys for org-ours, req_7f3 or 123e4567-e89b-12d3-a456-426614174000";
    let secret = json!({"apiKey": "words/key/WXYZ", "oauth": {"accessToken": "words/key/WXYZ"}});
    let told_as = "The `wobble` of ...WXYZ must come before `wibble`, as ...WXYZ and ..., or … say: see … for … … or …";
    let error = format!("{{\"message\": \"{words}\", \"type\": \"invalid_request_error\"}}");
    let refusal = format!("{{\"error\": {error}}}");
    let answers = [
        whole_answer("400 Bad Request", &refusal),
        whole_answer("200 OK", &refusal),
        stream_of(&format!("data: {refusal}\n\ndata: [DONE]\n\n")),
    ];
    let port = answering(answers.to_vec());
    let account = json!({"type": "custom", "baseUrl": format!("http://127.0.0.1:{port}/v1"), "authMode": "apiKey"});
    let (proxy, folder) = over_an_account("own-sentence", account, &secret);
    let chat = |stream: bool| json!({"messages": [{"role": "user", "content": "hi"}], "stream": stream});
    let [refused, within, streamed] = [false, false, true].map(|stream| told_at(&proxy, "/v1/chat/completions", chat(stream)).1);
    drop(std::fs::remove_dir_all(&folder));
    let event = streamed.strip_prefix("data: ").and_then(|rest| rest.strip_suffix("\n\ndata: [DONE]\n\n"));
    for said in [refused.as_str(), within.as_str(), event.unwrap_or_else(|| panic!("{streamed}"))] {
        let said: Value = serde_json::from_str(said).unwrap();
        assert_eq!(said["error"]["message"], told_as, "{said}");
    }

    let failed = format!("{{\"type\": \"response.failed\", \"response\": {{\"id\": \"r\", \"error\": {error}}}}}");
    let port = answering(vec![stream_of(&format!("event: response.failed\ndata: {failed}\n\n"))]);
    let account = json!({"type": "openai-subscription", "accountType": "openai-subscription", "authMode": "oauth",
        "baseUrl": format!("http://127.0.0.1:{port}/backend-api")});
    let (proxy, folder) = over_an_account("own-sentence-responses", account, &secret);
    proxy.pools.usage.keep_no_limits("one", proxy.clock.epoch());
    let (_, told) = told_at(&proxy, "/v1/responses", json!({"input": "hi", "stream": true}));
    drop(std::fs::remove_dir_all(&folder));
    let event = told.strip_prefix("event: response.failed\ndata: ").unwrap_or_else(|| panic!("{told}"));
    let event: Value = serde_json::from_str(event).unwrap();
    assert_eq!(event["response"]["error"]["message"], told_as, "{told}");
}

/// Of a JSON answer no more is gathered than its first mebibyte: that goes on before the provider has written the end, and the end after it. A client that leaves
/// before so much has come lets the provider go.
#[test]
fn an_answer_too_long_to_be_gathered_goes_on_before_its_end() {
    const LONG: Duration = Duration::from_secs(10);
    let answer = json!({"choices": [{"index": 0, "message": {"content": "spoken, ".repeat(196_608)}}]}).to_string();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let ((heard, was_heard), (says, provider)) = (mpsc::channel(), mpsc::channel());
    let said = whole_answer("200 OK", &answer);
    std::thread::spawn(move || {
        let (most, end) = said.as_bytes().split_at(said.len() - 200_000);
        let mut stream = next_asker(&listener);
        most.chunks(50_000).for_each(|piece| stream.write_all(piece).unwrap());
        was_heard.recv_timeout(LONG).unwrap();
        stream.write_all(end).unwrap();
        // To the next one it writes a mebibyte in twenty seconds, and never pauses for long.
        let mut stream = next_asker(&listener);
        for (at, piece) in most.chunks(1_000).enumerate() {
            if stream.write_all(piece).is_err() {
                return says.send("let go").unwrap();
            }
            if at == 10 {
                says.send("begun").unwrap();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let (proxy, folder) = over_a_provider("long-answer", port);
    let [(mut stays, far, peer), (leaves, other, its_peer)] = [(); 2].map(|()| asked_for_words(false));
    stays.set_read_timeout(Some(LONG)).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| Connection::new(&proxy, far, peer).serve());
        let mut told = vec![0u8; 1 << 20];
        stays.read_exact(&mut told).expect("nothing of the answer came before its end");
        heard.send(()).unwrap();
        stays.read_to_end(&mut told).unwrap();
        let told = String::from_utf8(told).unwrap();
        let (_, body) = told.split_once("\r\n\r\n").unwrap();
        assert_eq!((body.len(), body == answer), (answer.len(), true));
        scope.spawn(|| Connection::new(&proxy, other, its_peer).serve());
        assert_eq!(provider.recv_timeout(LONG), Ok("begun"));
        drop(leaves);
        assert_eq!(provider.recv_timeout(LONG), Ok("let go"));
    });
    drop(std::fs::remove_dir_all(&folder));
}

/// A cell's failure is told as it was: its words are the caravan's own machine's.
#[test]
fn what_a_cell_says_of_a_failure_goes_as_it_came() {
    let failed =
        json!({"error": {"message": TOO_LONG, "code": "a-code-of-its-own", "type": "invalid_request_error"}}).to_string();
    let events = format!("data: {failed}\n\ndata: [DONE]\n\n");
    let port = answering(vec![whole_answer("400 Bad Request", &failed), whole_answer("200 OK", &failed), stream_of(&events)]);
    let (proxy, folder) = over_a_cell("a-cell-s-words", port);
    let chat = |stream: bool| json!({"messages": [{"role": "user", "content": "hi"}], "stream": stream});
    let told = [false, false, true].map(|stream| told_at(&proxy, "/v1/chat/completions", chat(stream)));
    drop(std::fs::remove_dir_all(&folder));
    let refused: Value = serde_json::from_str(&told[0].1).unwrap();
    assert_eq!(
        (&refused["error"]["message"], &refused["error"]["code"]),
        (&json!(TOO_LONG), &json!("a-code-of-its-own")),
        "{told:?}"
    );
    assert_eq!(told[1], ("HTTP/1.1 200 OK".to_string(), failed));
    assert_eq!(told[2], ("HTTP/1.1 200 OK".to_string(), events));
}

/// What an engine says of an address it does not know.
const UNKNOWN: &str = r#"{"error":{"code":404,"message":"File Not Found","type":"not_found_error"}}"#;

/// Its program was `told` that, in the engine's words.
fn hears_the_engine(told: &(String, String)) -> bool {
    let said: Value = serde_json::from_str(&told.1).unwrap();
    told.0 == "HTTP/1.1 404 Not Found" && said["error"]["message"] == "File Not Found"
}

/// Issue #787: one program asked a model for an address its engine does not know, and whoever asked the model next was refused for half a minute.
#[test]
fn an_address_an_engine_does_not_know_is_no_failure_of_its_model() {
    let port = answering(vec![whole_answer("404 Not Found", UNKNOWN), whole_answer("200 OK", SPOKEN)]);
    let (proxy, folder) = over_a_cell("unknown-address", port);
    let told = [
        told_at(&proxy, "/v1/embeddings", json!({"input": "hi"})),
        told_at(&proxy, "/v1/chat/completions", json!({"messages": [{"role": "user", "content": "hi"}]})),
    ];
    drop(std::fs::remove_dir_all(&folder));
    assert!(hears_the_engine(&told[0]), "{told:?}");
    assert_eq!(told[1], ("HTTP/1.1 200 OK".to_string(), SPOKEN.to_string()));
}

/// Issue #787: the next row of the pool may know the address. The request goes on to it by itself, as after a failure, and the model it left stays the first
/// row for everybody. The machine's own word, that it has no such model, sends the request on as well, and the row rests.
#[test]
fn an_address_an_engine_does_not_know_is_asked_of_the_next_row() {
    let no_model = json!({"error": {"code": "model_not_found", "message": "The model `m0` does not exist."}}).to_string();
    let open = json!({"onDemand": {"group": "g1", "state": "open"}});
    // What is said of the first row's model, what its 404 says, and which of the two rows the next request goes to.
    let cases = [
        (json!({}), UNKNOWN, [2, 1]),
        (json!({}), "", [2, 1]),
        (open.clone(), UNKNOWN, [2, 1]),
        (json!({}), no_model.as_str(), [1, 2]),
        (open, no_model.as_str(), [2, 1]),
    ];
    for (at, (said, refusal, then)) in cases.into_iter().enumerate() {
        let case = format!("{said} {refusal:?}");
        let answer = Arc::new(Mutex::new(whole_answer("404 Not Found", refusal)));
        let ((first, asked_first), (second, asked_second)) = (saying(&answer), speaking());
        let (proxy, folder) = over_cells_and_a_provider(&format!("next-knows-{at}"), &[(first, said)], second);
        let asked = || [&asked_first, &asked_second].map(|count| count.load(Ordering::SeqCst));
        let told = told_at(&proxy, "/v1/rerank", json!({"query": "hi", "documents": ["there"]}));
        assert_eq!((told, asked()), (("HTTP/1.1 200 OK".to_string(), SPOKEN.to_string()), [1, 1]), "{case}");
        let went_on: Vec<Value> = journal_of(&proxy, "pool_retry")
            .into_iter()
            .map(|row| json!([row["stepId"], row["status"], row["reason"]]))
            .collect();
        assert_eq!(went_on, [json!(["m0", 404, "status"])], "{case}");
        *answer.lock().unwrap() = whole_answer("200 OK", SPOKEN);
        assert!(client_hears(&proxy, "words", false).contains("spoken"), "{case}");
        assert_eq!(asked(), then, "{case}: whoever comes next");
        drop(std::fs::remove_dir_all(&folder));
    }
}

/// The same past two such rows, and in a stream that was opened before the first of them was asked: its program hears the answer, and no word of a failure.
#[test]
fn a_stream_goes_on_past_every_engine_that_does_not_know_its_address() {
    let unknown = Arc::new(Mutex::new(whole_answer("404 Not Found", UNKNOWN)));
    let [(first, asked_first), (second, asked_second)] = [(); 2].map(|()| saying(&unknown));
    let (third, asked_third) = saying(&Arc::new(Mutex::new(stream_of("data: {\"a\": \"spoken\"}\n\ndata: [DONE]\n\n"))));
    let (proxy, folder) = over_cells_and_a_provider("stream-goes-on", &[(first, json!({})), (second, json!({}))], third);
    let told = client_hears(&proxy, "words", true);
    let went_on = journal_of(&proxy, "pool_retry").len();
    drop(std::fs::remove_dir_all(&folder));
    assert!(told.starts_with("HTTP/1.1 200 ") && told.contains("spoken") && !told.contains("error"), "{told}");
    assert_eq!([asked_first, asked_second, asked_third].map(|count| count.load(Ordering::SeqCst)), [1, 1, 1]);
    assert_eq!(went_on, 2);
}

/// The next row takes no request of this kind: the program hears the engine's own words, and not the pool's.
#[test]
fn an_address_no_other_row_may_be_asked_for_is_refused_in_the_words_of_the_engine() {
    let (first, asked_first) = saying(&Arc::new(Mutex::new(whole_answer("404 Not Found", UNKNOWN))));
    let (second, asked_second) = speaking();
    let (proxy, folder) = over_cells_and_a_provider("nobody-knows", &[(first, json!({}))], second);
    let told = told_at(&proxy, "/v1/responses", json!({"input": "hi"}));
    let went_on = journal_of(&proxy, "pool_retry").len();
    drop(std::fs::remove_dir_all(&folder));
    assert!(hears_the_engine(&told), "{told:?}");
    assert_eq!(([asked_first, asked_second].map(|count| count.load(Ordering::SeqCst)), went_on), ([1, 0], 0));
}

/// What is said of a model of an on-demand group that is in this `state`.
fn of_a_group(state: &str) -> Value {
    json!({"onDemand": {"group": "g1", "state": state, "why": "said"}})
}

/// What a client hears of the pool `words` whose second row's model comes into `state` once `when` holds. `held`: the first row's answer, kept back until then.
fn told_as_the_second_comes_into(
    proxy: &Proxy,
    state: &str,
    (path, body): (&str, Value),
    when: &dyn Fn() -> bool,
    held: Option<MutexGuard<'_, String>>,
) -> (String, String) {
    std::thread::scope(|scope| {
        let request = scope.spawn(|| told_at(proxy, path, body));
        while !when() && !request.is_finished() {
            std::thread::sleep(Duration::from_millis(5));
        }
        edit(&proxy.config.proxies_file, |said| said["routers"][0]["outputs"][1]["onDemand"]["state"] = json!(state));
        drop(held);
        request.join().unwrap()
    })
}

/// Issue #787: the model on the card of an on-demand group does not know the address, and the next one of the group is on no card. The group would take the one off
/// its card for the other, at each such request. So the request goes past that row to one that answers now, or its program hears the engine at once, and nobody
/// waits for the other model. What that row is as the engine answers counts, and not what it was as the request came.
#[test]
fn an_address_a_model_of_a_group_does_not_know_brings_no_other_onto_a_card() {
    let (for_any, for_cells) =
        (("/v1/rerank", json!({"query": "hi", "documents": ["there"]})), ("/v1/responses", json!({"input": "hi"})));
    // What the second row is as the request comes and as the first one answers, what is asked for, and which rows were asked: the third is a provider, which
    // takes no request of the second kind.
    let cases = [
        (["held", "held"], &for_cells, [1, 0, 0]),
        (["held", "held"], &for_any, [1, 0, 1]),
        (["open", "held"], &for_cells, [1, 0, 0]),
        (["held", "open"], &for_cells, [1, 1, 0]),
        (["failed", "failed"], &for_cells, [1, 0, 0]),
        (["off", "off"], &for_cells, [1, 0, 0]),
        (["silent", "silent"], &for_any, [1, 0, 1]),
    ];
    for (at, ([came, answered], asked, goes)) in cases.into_iter().enumerate() {
        let case = format!("{came} {answered} {}", asked.0);
        let unknown = Arc::new(Mutex::new(whole_answer("404 Not Found", UNKNOWN)));
        let ((first, asked_first), (second, asked_second), (third, asked_third)) = (saying(&unknown), speaking(), speaking());
        let cells = [(first, of_a_group("open")), (second, of_a_group(came))];
        let (proxy, folder) = over_cells_and_a_provider(&format!("on-no-card-{at}"), &cells, third);
        // With a patience of its own, a pool goes to a model that is busy before a later row that is ready.
        edit(&proxy.config.proxies_file, |said| said["policy"] = json!({"queueYieldSec": 5, "queueLimitSec": 5}));
        let is_asked = || asked_first.load(Ordering::SeqCst) == 1;
        let told = told_as_the_second_comes_into(&proxy, answered, asked.clone(), &is_asked, Some(unknown.lock().unwrap()));
        let queued = journal_of(&proxy, "queued").len();
        drop(std::fs::remove_dir_all(&folder));
        assert_eq!([asked_first, asked_second, asked_third].map(|count| count.load(Ordering::SeqCst)), goes, "{case}: {told:?}");
        assert_eq!(queued, goes[0] + goes[1], "{case}: nobody stands in the queue of a model that is on no card");
        if goes == [1, 0, 0] {
            assert!(hears_the_engine(&told), "{case}: {told:?}");
        } else {
            assert_eq!(told, ("HTTP/1.1 200 OK".to_string(), SPOKEN.to_string()), "{case}");
        }
    }
}

/// From an ordinary model such a request goes on to any row, and to a model of a group that is on no card it waits for: a pool whose first engine does not know an
/// address, and whose second does, would answer every request for it with a 404. A failure of a group's own model sends its request on to that one too, as ever.
#[test]
fn a_request_an_ordinary_model_or_a_failure_sends_on_waits_for_a_model_of_a_group() {
    for (name, said, status) in
        [("ordinary", json!({}), "404 Not Found"), ("failed", of_a_group("open"), "500 Internal Server Error")]
    {
        let refused = Arc::new(Mutex::new(whole_answer(status, UNKNOWN)));
        let ((first, asked_first), (second, asked_second), (third, asked_third)) = (saying(&refused), speaking(), speaking());
        let cells = [(first, said), (second, of_a_group("held"))];
        let (proxy, folder) = over_cells_and_a_provider(&format!("waits-for-a-group-{name}"), &cells, third);
        let waits = || asked_first.load(Ordering::SeqCst) == 1 && !proxy.board.pending_items().is_empty();
        let told = told_as_the_second_comes_into(&proxy, "open", ("/v1/responses", json!({"input": "hi"})), &waits, None);
        drop(std::fs::remove_dir_all(&folder));
        assert_eq!(told, ("HTTP/1.1 200 OK".to_string(), SPOKEN.to_string()), "{name}");
        assert_eq!([asked_first, asked_second, asked_third].map(|count| count.load(Ordering::SeqCst)), [1, 1, 0], "{name}");
    }
}
