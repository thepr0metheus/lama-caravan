#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::tests::{TestApp, TestFolder};
use serde_json::Value;
use std::io::{BufReader, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread::JoinHandle;

const PAGE: &str = "https://personaplex.example.org";
const CELL: &str = "c3f9a02b1";
const OTHER: &str = "c4b5c6d7e";
const PATIENCE: Option<Duration> = Some(Duration::from_secs(10));
/// What the stand-in scout answers: a page, and an upgrade to a WebSocket.
const ANSWER: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n<html>pp</html>";
const UPGRADED: &[u8] = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n";

/// The board's cells on the machine m1, whose scout is at `scout`: (name, runner, its page's address, whether it runs).
fn board(app: &App, scout: &str, cells: &[(&str, &str, &str, bool)]) {
    app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        for (cell, runner, page, _) in cells {
            topology.put_slot(cell, json!({"hostId": "m1", "config": {"RUNNER": runner, "PAGE_URL": page}}));
        }
        let nodes: Vec<Value> = cells.iter().map(|(cell, _, _, running)| json!({"id": cell, "running": running})).collect();
        let host = json!({"id": "m1", "agentUrl": format!("http://{scout}"), "llamaNodes": nodes});
        topology.hosts().insert("m1".to_string(), host);
    });
}

fn head_of(raw: &str) -> RequestHead {
    RequestHead::read(&mut BufReader::new(raw.as_bytes())).unwrap()
}

/// A request's head for the page's name, over the reverse proxy's https.
fn for_page(host: &str) -> String {
    format!("GET / HTTP/1.1\r\nHost: {host}\r\nX-Forwarded-Proto: https\r\n\r\n")
}

/// What a request finds: the scout's address and the cell, or the refusal's status and words; `None` for no page's request.
fn found(app: &App, raw: &str) -> Option<Result<(String, String), (u16, String)>> {
    let ask = CellPages::of(app).asked(&head_of(raw))?;
    Some(ask.way.map(|(way, cell)| (way.address(), cell)).map_err(|why| (why.status, why.message)))
}

fn reached(cell: &str) -> Option<Result<(String, String), (u16, String)>> {
    Some(Ok(("10.0.0.5:8092".to_string(), cell.to_string())))
}

#[test]
fn a_request_is_a_page_s_by_its_host_over_https_alone() {
    let folder = TestFolder::new("cell-page-asked");
    let app = TestApp::over(&folder.path, &[]);
    board(&app, "10.0.0.5:8092", &[(CELL, "personaplex", PAGE, true)]);
    assert_eq!(found(&app, &for_page("PersonaPlex.example.org:443")), reached(CELL), "the name, whatever its case and port");
    let through_two = "GET / HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: https, http\r\n\r\n";
    assert_eq!(found(&app, through_two), reached(CELL), "the browser's own scheme comes first");
    for raw in [
        "GET / HTTP/1.1\r\nHost: personaplex.example.org\r\n\r\n".to_string(),
        "GET / HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: http\r\n\r\n".to_string(),
        for_page("caravan.example.org"),
        "GET / HTTP/1.1\r\nX-Forwarded-Proto: https\r\n\r\n".to_string(),
    ] {
        assert_eq!(found(&app, &raw), None, "negative: the board's to answer — {raw:?}");
    }
}

/// Issue #735, the review of !1208: through the NAS's reverse proxy every request of the board asks this question. It leaves the
/// document as it was, and while somebody holds the document it is answered from the copy, with no wait for the lock.
#[test]
fn the_board_s_request_over_https_changes_nothing_and_waits_for_no_lock() {
    let folder = TestFolder::new("cell-page-board");
    let app = TestApp::over(&folder.path, &[]);
    board(&app, "10.0.0.5:8092", &[(CELL, "personaplex", PAGE, true)]);
    app.admin.save_if_touched();
    let changes = app.admin.store().changes();
    assert_eq!(found(&app, &for_page("caravan.example.org")), None, "the board's");
    assert_eq!(found(&app, &for_page("personaplex.example.org")), reached(CELL), "and the page's, found");
    assert!(!app.admin.store().touched(), "nothing changed, nothing marked for the writer");
    assert_eq!(app.admin.store().changes(), changes, "nothing changed, the copies stay the document's");
    let (held, hold) = (Arc::new(std::sync::Barrier::new(2)), Arc::new(std::sync::Barrier::new(2)));
    let holder = {
        let (app, held, hold) = (Arc::clone(&app), Arc::clone(&held), Arc::clone(&hold));
        std::thread::spawn(move || {
            app.admin.change(|_| {
                held.wait();
                hold.wait();
            })
        })
    };
    held.wait();
    let asked = std::time::Instant::now();
    assert_eq!(found(&app, &for_page("caravan.example.org")), None, "the board's, the document held");
    let waited = asked.elapsed();
    hold.wait();
    holder.join().unwrap();
    assert!(waited < Duration::from_secs(1), "answered from the copy while the document was held: {waited:?}");
}

#[test]
fn a_page_goes_to_the_one_cell_of_its_name_that_runs_and_says_why_when_none_or_two_do() {
    let folder = TestFolder::new("cell-page-which");
    let app = TestApp::over(&folder.path, &[]);
    let scout = "10.0.0.5:8092";
    let others = [("c5a6b7c8d", "minicpm-omni", PAGE, true), ("c6b7c8d9e", "personaplex", "https://other.example.org", true)];
    let with = |cells: &[(&str, &str, &str, bool)]| {
        app.admin.change(|doc| Topology::of(doc).slots().clear());
        board(&app, scout, &[cells, &others].concat());
    };
    with(&[(CELL, "personaplex", PAGE, false), (OTHER, "personaplex", "https://PERSONAPLEX.example.org/talk", true)]);
    assert_eq!(found(&app, &for_page("personaplex.example.org")), reached(OTHER), "the one that runs, whatever its path");
    with(&[(CELL, "personaplex", PAGE, true), (OTHER, "personaplex", PAGE, true)]);
    assert_eq!(
        found(&app, &for_page("personaplex.example.org")),
        Some(Err((
            409,
            format!(
                "cells {CELL}, {OTHER} all serve the page personaplex.example.org: stop all but one, or give each a name of its own"
            )
        ))),
        "negative: two running cells of one name are not guessed between"
    );
    with(&[(CELL, "personaplex", PAGE, false), (OTHER, "personaplex", PAGE, false)]);
    assert_eq!(
        found(&app, &for_page("personaplex.example.org")),
        Some(Err((
            409,
            format!(
                "no cell that serves the page personaplex.example.org runs: cell {CELL} is not running on m1: start it first; \
                 cell {OTHER} is not running on m1: start it first"
            )
        )))
    );
    with(&[(CELL, "personaplex", PAGE, false)]);
    assert_eq!(
        found(&app, &for_page("personaplex.example.org")),
        Some(Err((409, format!("cell {CELL} is not running on m1: start it first")))),
        "a stopped page says so, and is not the board's"
    );
    with(&[]);
    assert_eq!(found(&app, &for_page("personaplex.example.org")), None, "negative: a runner that serves no page names none");
    board(&app, "10.0.0.5", &[(CELL, "personaplex", PAGE, true)]);
    assert_eq!(
        found(&app, &for_page("personaplex.example.org")),
        Some(Err((409, "machine m1 has not said its scout's address".to_string())))
    );
}

#[test]
fn the_scout_s_door_gets_the_cell_s_path_the_scout_s_address_and_the_fleet_token_alone() {
    let folder = TestFolder::new("cell-page-head");
    let app = TestApp::over(&folder.path, &[]);
    app.auth.create_user("owner", "a-long-password", "admin", 1).unwrap();
    let token = app.auth.fleet_token_ensure().unwrap();
    board(&app, "10.0.0.5:8092", &[(CELL, "personaplex", PAGE, true)]);
    let raw = "GET /api/chat?voice_prompt=NATF2.pt HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: https\r\n\
               Upgrade: websocket\r\nConnection: upgrade\r\nX-Caravan-Token: forged\r\nSec-WebSocket-Key: k\r\n\r\n";
    let ask = CellPages::of(&app).asked(&head_of(raw)).unwrap();
    let (way, _) = ask.way.as_ref().unwrap();
    let sent = String::from_utf8(PageAsk::head_for_door(&head_of(raw), way)).unwrap();
    assert!(
        sent.starts_with(&format!("GET /api/cell/{CELL}/api/chat?voice_prompt=NATF2.pt HTTP/1.1\r\nHost: 10.0.0.5:8092\r\n")),
        "{sent}"
    );
    assert!(sent.contains(&format!("X-Caravan-Token: {token}\r\n")), "the door opens to the controller's token: {sent}");
    assert!(!sent.contains("forged"), "negative: a token the browser sent goes no further: {sent}");
    assert!(!sent.contains("personaplex.example.org"), "negative: the page's name stays here: {sent}");
    for field in ["Upgrade: websocket\r\n", "Connection: upgrade\r\n", "Sec-WebSocket-Key: k\r\n", "X-Forwarded-Proto: https\r\n"]
    {
        assert!(sent.contains(field), "the browser's {field:?} goes on: {sent}");
    }
    assert!(sent.ends_with("k\r\n\r\n"), "{sent}");
}

/// The scout's door as a stand-in: each connection's head and body as they came, and an answer of its own. A WebSocket's upgrade is
/// answered 101 and its bytes are sent back as they come.
fn stand_in_scout() -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let scout = std::thread::spawn(move || {
        let mut heard = Vec::new();
        for _ in 0..2 {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(PATIENCE).unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let head = RequestHead::read(&mut reader).unwrap();
            let mut said = format!("{} {}", head.method, head.target);
            let mut socket = socket;
            if head.headers.has("Upgrade") {
                socket.write_all(UPGRADED).unwrap();
                let mut talk = Vec::new();
                drop(reader.read_to_end(&mut talk));
                said.push_str(&format!(" talk {}", String::from_utf8_lossy(&talk)));
            } else {
                let length: usize = head.headers.text_of("Content-Length").parse().unwrap();
                let mut body = vec![0u8; length];
                reader.read_exact(&mut body).unwrap();
                said.push_str(&format!(
                    " body {} token {}",
                    String::from_utf8_lossy(&body),
                    head.headers.text_of("X-Caravan-Token")
                ));
                socket.write_all(ANSWER).unwrap();
            }
            heard.push(said);
        }
        heard
    });
    (address, scout)
}

/// This controller's side of one client's connection: its head read as the server reads it, then the page's answer.
fn controller(app: Arc<App>, listener: TcpListener) -> JoinHandle<()> {
    std::thread::spawn(move || {
        for _ in 0..2 {
            let (socket, _) = listener.accept().unwrap();
            let out = socket.try_clone().unwrap();
            let mut source = BufReader::new(socket);
            let head = RequestHead::read(&mut source).unwrap();
            let mut exchange = Exchange::new(head, &mut source, &out, "127.0.0.1".to_string(), 0, "lama-caravan/test");
            let ask = CellPages::of(&app).asked(exchange.head()).unwrap();
            ask.answer(&mut exchange);
            assert!(exchange.close, "the connection ends with the page's answer");
        }
    })
}

#[test]
fn a_page_and_its_websocket_pass_through_the_scout_s_door_both_ways() {
    let folder = TestFolder::new("cell-page-pass");
    let app = TestApp::over(&folder.path, &[]);
    let (scout, heard) = stand_in_scout();
    board(&app, &scout, &[(CELL, "personaplex", PAGE, true)]);
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let serving = controller(app, listener);

    let mut client = TcpStream::connect(address).unwrap();
    client.set_read_timeout(PATIENCE).unwrap();
    client
        .write_all(b"POST /x?y=1 HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: https\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhel")
        .unwrap();
    client.write_all(b"lo").unwrap();
    let mut answer = Vec::new();
    client.read_to_end(&mut answer).unwrap();
    assert_eq!(answer, ANSWER, "the cell's answer as it came, and the end of the connection after it");

    let mut client = TcpStream::connect(address).unwrap();
    client.set_read_timeout(PATIENCE).unwrap();
    client
        .write_all(b"GET /api/chat HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: https\r\nUpgrade: websocket\r\nConnection: upgrade\r\n\r\n")
        .unwrap();
    let mut head = vec![0u8; UPGRADED.len()];
    client.read_exact(&mut head).unwrap();
    assert_eq!(head, UPGRADED, "the cell's own handshake");
    client.write_all(b"ping").unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    let mut rest = Vec::new();
    client.read_to_end(&mut rest).unwrap();
    serving.join().unwrap();
    assert_eq!(
        heard.join().unwrap(),
        [format!("POST /api/cell/{CELL}/x?y=1 body hello token "), format!("GET /api/cell/{CELL}/api/chat talk ping")],
        "the body came whole, its first bytes too, and the talk went on after the upgrade"
    );
}
