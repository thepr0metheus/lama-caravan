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
        let host = json!({"id": "m1", "agentUrl": format!("http://{scout}"), "scoutVersion": "2.89.0", "llamaNodes": nodes});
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
/// document as it was, and while somebody holds the document the board's is answered from the copy, with no wait for the lock.
#[test]
fn the_board_s_request_over_https_changes_nothing_and_waits_for_no_lock() {
    let folder = TestFolder::new("cell-page-board");
    let app = TestApp::over(&folder.path, &[]);
    board(&app, "10.0.0.5:8092", &[(CELL, "personaplex", PAGE, true)]);
    app.admin.save_if_touched();
    assert_eq!(found(&app, &for_page("caravan.example.org")), None, "the board's");
    assert_eq!(found(&app, &for_page("personaplex.example.org")), reached(CELL), "and the page's, found");
    assert!(!app.admin.store().touched(), "nothing changed, nothing marked for the writer");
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
    with(&[(CELL, "personaplex", PAGE, true)]);
    app.admin.change(|doc| Topology::of(doc).hosts()["m1"]["llamaNodes"][0]["checkPasses"] = json!(3));
    assert_eq!(
        found(&app, &for_page("personaplex.example.org")),
        Some(Err((
            409,
            format!("cell {CELL} runs for a check of the nominations now: a request or a message to it ends that run")
        ))),
        "a run of a check answers the check alone (#778)"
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
fn the_scout_s_door_gets_the_cell_s_path_and_the_controller_s_fields_alone() {
    let folder = TestFolder::new("cell-page-head");
    let app = TestApp::over(&folder.path, &[]);
    app.auth.create_user("owner", "a-long-password", "admin", 1).unwrap();
    let token = app.auth.fleet_token_ensure().unwrap();
    board(&app, "10.0.0.5:8092", &[(CELL, "personaplex", PAGE, true)]);
    let raw = "GET /api/chat?voice_prompt=NATF2.pt HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: https\r\n\
               Upgrade: websocket\r\nConnection: upgrade\r\nX-Caravan-Token: forged\r\nX-Caravan-Host: forged\r\nSec-WebSocket-Key: k\r\n\r\n";
    let ask = CellPages::of(&app).asked(&head_of(raw)).unwrap();
    let (way, _) = ask.way.as_ref().unwrap();
    let sent = String::from_utf8(PageAsk::head_for_door(&head_of(raw), way)).unwrap();
    assert!(
        sent.starts_with(&format!("GET /api/cell/{CELL}/api/chat?voice_prompt=NATF2.pt HTTP/1.1\r\nHost: 10.0.0.5:8092\r\n")),
        "{sent}"
    );
    assert!(sent.contains(&format!("X-Caravan-Token: {token}\r\n")), "the door opens to the controller's token: {sent}");
    assert!(sent.contains("X-Caravan-Host: m1\r\n"), "and it is told whose cell this is: {sent}");
    assert!(!sent.contains("forged"), "negative: a token or a machine the browser named goes no further: {sent}");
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

/// Whose a page's request is while the admin document changes and while another thread holds it (issue #735, the review of !1208:
/// R1). Through a whole server over TCP, with a stand-in scout's door for each machine, as the reviewer's probe asked: a cell that no
/// longer names the page gets not a byte, two that name it get nothing and the request a refusal, and the board does not answer a name
/// the last change gave a page.
mod whose {
    use crate::app::App;
    use crate::domain::engine_adds::EngineAdds;
    use crate::domain::engine_ids::EngineIds;
    use crate::fleet::reports::FleetReads;
    use crate::settings::SettingsBundle;
    use crate::store::topology::Topology;
    use crate::tests::{TestApp, TestFolder};
    use crate::web::server::ServedOnce;
    use crate::web::{Exchange, RouteTable, Routes};
    use rules::AppError;
    use serde_json::{Value, json};
    use std::io::{BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Barrier, Mutex};
    use std::time::Duration;
    use wire::RequestHead;

    const A: &str = "c3f9a02b1";
    const B: &str = "c4b5c6d7e";
    const PAGE: &str = "https://page.example.org";
    const PATIENCE: Option<Duration> = Some(Duration::from_secs(10));
    /// How long the document stays held after the request was sent: long enough for the request to reach whatever it waits at.
    const HELD: Duration = Duration::from_millis(300);
    /// A package added by link whose cells run by its own start line; `[page]` is laid over it where its cells serve a page.
    const SERVE: &str = concat!(
        "format = 1\n\n[engine]\nid = \"sierra-serve\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Sierra serve\"\n\n",
        "[models]\nartifacts = [\"llm-gguf\"]\nformats = [\"gguf\"]\nmodel_field = \"MODEL_FILE\"\nmodel_files = [\"MODEL_FILE\"]\n",
        "give = \"file\"\n\n[server]\nhealth = \"/health\"\ndefault_health_path = \"/health\"\napi = \"openai\"\ntoken_context = true\n\n",
        "[start]\nfields = [\"CTX_SIZE\"]\ncommand = \"{home}/bin/serve --host {host} --port {port} --model {model}\"\n\n",
        "[[start.args]]\nwords = [\"--ctx\", \"{CTX_SIZE}\"]\n\n[[start.args]]\nwords = [\"{extra}\"]\n\n",
        "[start.env]\nSERVE_LIB = \"{home}/lib\"\n\n",
        "[source.git]\nurl = \"https://example.org/sierra-serve.git\"\ntag = \"v1\"\n",
        "commit = \"0123456789abcdef0123456789abcdef01234567\"\n\n[license]\nspdx = \"MIT\"\n"
    );
    const PAGED: &str = "\n[page]\nfield = \"PAGE_URL\"\n";

    /// A machine's scout door as a stand-in: every connection it takes, with the request's target, answered with that target. It closes
    /// when the test lets it go, its thread and its socket with it: a test leaves nothing open behind it in the tests' one process.
    struct Door {
        address: String,
        heard: Arc<Mutex<Vec<String>>>,
        closed: Arc<AtomicBool>,
    }

    impl Door {
        fn open() -> Self {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let address = listener.local_addr().unwrap().to_string();
            let heard = Arc::new(Mutex::new(Vec::new()));
            let kept = Arc::clone(&heard);
            let closed = Arc::new(AtomicBool::new(false));
            let closing = Arc::clone(&closed);
            std::thread::spawn(move || {
                for socket in listener.incoming() {
                    if closing.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(mut socket) = socket else { return };
                    socket.set_read_timeout(PATIENCE).unwrap();
                    // A connection is heard before a byte of it is read: "not a byte" is "no connection".
                    let index = {
                        let mut heard = kept.lock().unwrap();
                        heard.push(String::new());
                        heard.len() - 1
                    };
                    let target = RequestHead::read(&mut BufReader::new(socket.try_clone().unwrap())).map(|head| head.target);
                    let target = target.unwrap_or_default();
                    kept.lock().unwrap()[index].clone_from(&target);
                    let body = format!("door {target}");
                    drop(write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()));
                }
            });
            Self { address, heard, closed }
        }

        fn heard(&self) -> Vec<String> {
            self.heard.lock().unwrap().clone()
        }
    }

    impl Drop for Door {
        /// Its thread waits for a connection: one more, after the word to close, lets it see the word.
        fn drop(&mut self) {
            self.closed.store(true, Ordering::SeqCst);
            drop(TcpStream::connect(&self.address));
        }
    }

    /// Cell A on machine m1 behind door `a`, with the page; cell B on m2 behind door `b`, with a page of another name; both running.
    fn fleet(app: &App, a: &Door, b: &Door) {
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            for (cell, host, page, door) in [(A, "m1", PAGE, a), (B, "m2", "https://other.example.org", b)] {
                topology.put_slot(cell, json!({"hostId": host, "config": {"RUNNER": "personaplex", "PAGE_URL": page}}));
                let machine = json!({"id": host, "agentUrl": format!("http://{}", door.address), "llamaNodes": [{"id": cell, "running": true}]});
                topology.hosts().insert(host.to_string(), machine);
            }
        });
    }

    /// One change of the document that gives cells new page addresses.
    fn pages(app: &App, given: &[(&str, &str)]) {
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            for (cell, page) in given {
                topology.slots().get_mut(*cell).unwrap()["config"]["PAGE_URL"] = json!(page);
            }
        });
    }

    fn board_answer(_: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&json!({"board": true}));
        Ok(())
    }

    /// What a browser gets for `host`, through the reverse proxy's https: the controller's server takes the request whole
    /// (`ServedOnce`, the way of every connection, a cell's page asked before the board's rules), on one route of the board's, which says
    /// it is the board's. Nothing of the server outlives the answer.
    fn ask(app: &App, host: &str) -> String {
        let mut routes = RouteTable::default();
        routes.add(Routes { get: &[("/api/packages", board_answer)], post: &[], delete: &[] }).unwrap();
        let raw = format!("GET /api/packages HTTP/1.1\r\nHost: {host}\r\nX-Forwarded-Proto: https\r\nConnection: close\r\n\r\n");
        ServedOnce::answer(app, &routes, &raw).unwrap()
    }

    /// `ask` from a thread of its own.
    fn asking(app: &Arc<App>, host: &str) -> std::thread::JoinHandle<String> {
        let (app, host) = (Arc::clone(app), host.to_string());
        std::thread::spawn(move || ask(&app, &host))
    }

    /// What a browser gets for `host` while another thread holds the document, which lets it go `HELD` after the request went.
    fn asked_while_held(app: &Arc<App>, host: &str) -> String {
        let (held, done) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
        let holder = {
            let (app, held, done) = (Arc::clone(app), Arc::clone(&held), Arc::clone(&done));
            std::thread::spawn(move || {
                app.admin.read(|_| {
                    held.wait();
                    done.wait();
                })
            })
        };
        held.wait();
        let asked = asking(app, host);
        std::thread::sleep(HELD);
        done.wait();
        holder.join().unwrap();
        asked.join().unwrap()
    }

    fn reached(answer: &str, cell: &str) -> bool {
        answer.starts_with("HTTP/1.1 200 ") && answer.ends_with(&format!("door /api/cell/{cell}/api/packages"))
    }

    /// The settings of another controller, applied to `app` as a person applies them, by the settings' file (`SettingsBundle`): cell A
    /// on the package added by link (with `[page]` where `paged`), cell B on PersonaPlex, both running behind doors `a` and `b`, with
    /// the page addresses `given`. The import replaces the document whole (`AdminStore::import`): no other change follows it. The
    /// other controller's folder is named `source`.
    fn imported(app: &App, (a, b): (&Door, &Door), source: &str, paged: bool, given: [&str; 2]) {
        let folder = TestFolder::new(source);
        let source = TestApp::over(&folder.path, &[]);
        let package = if paged { format!("{SERVE}{PAGED}") } else { SERVE.to_string() };
        let link = json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
        let added =
            json!({"sierra-serve": {"from": "link", "by": "test", "at": 1, "agreed": [], "link": link, "package": package}});
        source.admin.change(|doc| {
            doc.insert("addedEngines".to_string(), added);
            assert!(EngineAdds::linked(doc, &source.runners).unwrap().get("sierra-serve").unwrap().reading.is_ok());
            let mut topology = Topology::of(doc);
            let cells = [(A, "m1", "sierra-serve", given[0], a), (B, "m2", "personaplex", given[1], b)];
            for (cell, host, runner, page, door) in cells {
                topology.put_slot(cell, json!({"hostId": host, "config": {"RUNNER": runner, "PAGE_URL": page}}));
                let machine = json!({"id": host, "agentUrl": format!("http://{}", door.address), "llamaNodes": [{"id": cell, "running": true}]});
                topology.hosts().insert(host.to_string(), machine);
            }
            for (cell, _, runner, _, _) in cells {
                let number = EngineIds::ensure_for_engine(doc, &source.runners, runner).unwrap().number;
                doc["topology"]["serverSlots"][cell]["engineId"] = json!(number);
            }
        });
        let file = SettingsBundle::of(&source).export(false).unwrap();
        let result = SettingsBundle::of(app).apply(&file, "").unwrap();
        assert!(result["written"].as_array().unwrap().contains(&json!("admin-state")), "{result}");
    }

    #[test]
    fn two_running_cells_of_one_name_make_a_refusal_when_a_machine_has_not_said_its_scout_s_address() {
        // The cell of the machine that said no address is the first of the two, then the second: neither order hides the other cell.
        for (silent, cell) in [("m1", A), ("m2", B)] {
            let folder = TestFolder::new(&format!("cell-page-no-address-{silent}"));
            let app = TestApp::over(&folder.path, &[]);
            let (a, b) = (Door::open(), Door::open());
            fleet(&app, &a, &b);
            pages(&app, &[(B, PAGE)]);
            let report = json!({"host": {"id": silent}, "llamaNodes": [{"id": cell, "running": true}]});
            let recorded = FleetReads::of(&app).record(&report, false).unwrap().unwrap();
            assert_eq!(
                (recorded["llamaNodes"][0]["running"].clone(), Value::from(recorded["agentUrl"].as_str().unwrap_or(""))),
                (json!(true), json!("")),
                "the machine reports its cell running and says no scout's address"
            );
            let answer = ask(&app, "page.example.org");
            assert!(answer.starts_with("HTTP/1.1 409 "), "two running cells of one name, {silent} said no address: {answer}");
            assert!(answer.contains("all serve the page page.example.org"), "the refusal says why: {answer}");
            assert_eq!(
                (a.heard(), b.heard()),
                (Vec::<String>::new(), Vec::<String>::new()),
                "negative: neither scout gets a byte"
            );
        }
    }

    #[test]
    fn a_linked_package_s_cell_and_a_built_in_one_of_one_name_make_a_refusal_after_an_import() {
        let folder = TestFolder::new("cell-page-linked-twice");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        imported(&app, (&a, &b), "cell-page-linked-twice-source", true, [PAGE, PAGE]);
        let answer = ask(&app, "page.example.org");
        assert!(answer.starts_with("HTTP/1.1 409 "), "both cells run and name the page: {answer}");
        assert!(answer.contains("all serve the page page.example.org"), "the refusal says why: {answer}");
        assert_eq!((a.heard(), b.heard()), (Vec::<String>::new(), Vec::<String>::new()), "negative: neither scout gets a byte");
    }

    #[test]
    fn a_linked_package_s_page_reaches_its_cell_at_once_after_an_import() {
        let folder = TestFolder::new("cell-page-linked-once");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        imported(&app, (&a, &b), "cell-page-linked-once-source", true, ["https://linked.example.org", PAGE]);
        let answer = ask(&app, "linked.example.org");
        assert!(!answer.contains("board"), "negative: the board answers no name the import gave a page: {answer}");
        assert!(reached(&answer, A), "the cell of the package added by link: {answer}");
        assert_eq!(b.heard(), Vec::<String>::new());
    }

    #[test]
    fn a_set_of_engines_that_does_not_read_gives_no_page_to_a_linked_package_s_cell_and_keeps_the_others() {
        let folder = TestFolder::new("cell-page-linked-unreadable");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        imported(&app, (&a, &b), "cell-page-linked-unreadable-source", true, ["https://linked.example.org", PAGE]);
        assert!(reached(&ask(&app, "linked.example.org"), A), "the page is A's while the set reads");
        app.admin.change(|doc| doc["addedEngines"]["sierra-serve"]["from"] = json!("nowhere"));
        assert!(app.admin.read(|doc| EngineAdds::linked(doc, &app.runners)).is_err(), "the set does not read now");
        let answer = ask(&app, "linked.example.org");
        assert_eq!(a.heard().len(), 1, "negative: no reading of the set from before gives A the page: {answer}");
        assert!(answer.starts_with("HTTP/1.1 200 ") && answer.contains("board"), "the name is no page's now: {answer}");
        assert!(reached(&ask(&app, "page.example.org"), B), "a cell of a runner of the program keeps its page");
    }

    #[test]
    fn a_page_its_package_no_longer_serves_is_the_board_s_at_once_after_an_import() {
        let folder = TestFolder::new("cell-page-linked-revoked");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        imported(&app, (&a, &b), "cell-page-linked-revoked-source", true, ["https://linked.example.org", PAGE]);
        // The package with its page as the registry and the names hold it once any page of the engines read it and anything changed.
        app.admin.read(|doc| EngineAdds::linked(doc, &app.runners)).unwrap();
        app.admin.change(|_| ());
        assert!(reached(&ask(&app, "linked.example.org"), A), "the page is A's before its package is replaced");
        imported(&app, (&a, &b), "cell-page-linked-revoked-source", false, ["https://linked.example.org", PAGE]);
        let answer = ask(&app, "linked.example.org");
        assert_eq!(a.heard().len(), 1, "negative: the cell whose package serves no page any more gets nothing more: {answer}");
        assert!(answer.starts_with("HTTP/1.1 200 ") && answer.contains("board"), "no cell serves the page now: {answer}");
    }

    #[test]
    fn a_page_moved_to_another_cell_reaches_the_new_one_alone_while_the_document_is_held() {
        let folder = TestFolder::new("cell-page-moved");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        fleet(&app, &a, &b);
        pages(&app, &[(A, "https://elsewhere.example.org"), (B, PAGE)]);
        let answer = asked_while_held(&app, "page.example.org");
        assert_eq!(a.heard(), Vec::<String>::new(), "negative: the cell that lost the name gets not a byte");
        assert!(reached(&answer, B), "the cell the last change named: {answer}");
    }

    #[test]
    fn a_new_page_s_name_is_not_answered_by_the_board_while_the_document_is_held() {
        let folder = TestFolder::new("cell-page-new");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        fleet(&app, &a, &b);
        pages(&app, &[(B, "https://fresh.example.org")]);
        let answer = asked_while_held(&app, "fresh.example.org");
        assert!(!answer.contains("board"), "negative: the board answers no name the last change gave a page: {answer}");
        assert!(reached(&answer, B), "{answer}");
        assert_eq!(a.heard(), Vec::<String>::new());
    }

    #[test]
    fn a_page_moving_while_the_request_comes_never_reaches_the_cell_it_leaves() {
        let folder = TestFolder::new("cell-page-moving");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        fleet(&app, &a, &b);
        let (started, go) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
        let mover = {
            let (app, started, go) = (Arc::clone(&app), Arc::clone(&started), Arc::clone(&go));
            std::thread::spawn(move || {
                app.admin.change(|doc| {
                    started.wait();
                    go.wait();
                    let mut topology = Topology::of(doc);
                    topology.slots().get_mut(A).unwrap()["config"]["PAGE_URL"] = json!("https://elsewhere.example.org");
                    topology.slots().get_mut(B).unwrap()["config"]["PAGE_URL"] = json!(PAGE);
                })
            })
        };
        started.wait();
        let asked = asking(&app, "page.example.org");
        std::thread::sleep(HELD);
        go.wait();
        mover.join().unwrap();
        let answer = asked.join().unwrap();
        assert_eq!(
            a.heard(),
            Vec::<String>::new(),
            "negative: the change came first, and the cell it took the name from gets nothing"
        );
        assert!(reached(&answer, B), "the cell the change gave the name: {answer}");
    }

    #[test]
    fn a_second_cell_given_the_name_makes_a_refusal_and_neither_gets_a_byte() {
        let folder = TestFolder::new("cell-page-twice");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        fleet(&app, &a, &b);
        pages(&app, &[(B, PAGE)]);
        let answer = asked_while_held(&app, "page.example.org");
        assert!(answer.starts_with("HTTP/1.1 409 "), "two running cells of one name: {answer}");
        assert!(answer.contains("all serve the page page.example.org"), "the refusal says why: {answer}");
        assert_eq!((a.heard(), b.heard()), (Vec::<String>::new(), Vec::<String>::new()), "negative: neither gets a byte");
    }

    #[test]
    fn a_page_whose_cells_are_gone_reaches_none_of_them() {
        let folder = TestFolder::new("cell-page-gone");
        let app = TestApp::over(&folder.path, &[]);
        let (a, b) = (Door::open(), Door::open());
        fleet(&app, &a, &b);
        pages(&app, &[(B, PAGE)]);
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            topology.slots().shift_remove(A);
            topology.slots().shift_remove(B);
        });
        let answer = asked_while_held(&app, "page.example.org");
        assert_eq!(
            (a.heard(), b.heard()),
            (Vec::<String>::new(), Vec::<String>::new()),
            "negative: a cell taken away gets nothing"
        );
        assert!(
            answer.starts_with("HTTP/1.1 200 ") && answer.contains("board"),
            "no cell names it now: the board's, as before #735: {answer}"
        );
    }
}
