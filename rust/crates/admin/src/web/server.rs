//! The controller's listener: HTTP/1.1 with connections kept, one thread to a connection, as `ThreadingHTTPServer` did, as many as the
//! intake lets in (web/admission.rs). Only what is decided per request is here: a route's work is its own.

use super::access::{Access, RouteAccess};
use super::admission::{Admission, Opened, Turn};
use super::exchange::Exchange;
use super::journal::Journalled;
use super::table::RouteTable;
use crate::app::App;
use crate::config::shown::sent_back::SentBack;
use crate::config::shown::viewer::ViewerSight;
use crate::fleet::cell_page::CellPages;
use crate::nominations::Desk;
use crate::store::auth::SessionInfo;
use net::Closing;
use plumbing::Log;
use rules::AppError;
use serde_json::json;
use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;
use wire::{HeadError, Reply, RequestHead};

/// The server.
pub struct AdminServer {
    app: Arc<App>,
    routes: Arc<RouteTable>,
    server_word: Arc<str>,
    intake: Arc<Admission>,
}

impl AdminServer {
    /// A connection quiet for this long ends.
    const IDLE: Duration = Duration::from_secs(30);

    /// A server over this controller.
    pub fn new(app: Arc<App>, routes: RouteTable) -> Self {
        Self::admitting(app, routes, Admission::usual())
    }

    /// A server whose intake is `intake`: a test's is small.
    fn admitting(app: Arc<App>, routes: RouteTable, intake: Admission) -> Self {
        let server_word: Arc<str> = Arc::from(format!("lama-caravan/{}", crate::VERSION));
        Self { app, routes: Arc::new(routes), server_word, intake: Arc::new(intake) }
    }

    /// Serves `listener` for good.
    pub fn serve(&self, listener: &TcpListener) -> ! {
        loop {
            match listener.accept() {
                Ok((stream, peer)) => match self.intake.open() {
                    Some(opened) => self.connection(stream, peer.ip().to_string(), opened),
                    None => Self::full(&stream),
                },
                Err(error) => {
                    Log::line(&format!("accept failed: {error}"));
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }

    fn connection(&self, stream: TcpStream, peer: String, opened: Opened) {
        let (app, routes, word, intake) =
            (Arc::clone(&self.app), Arc::clone(&self.routes), Arc::clone(&self.server_word), Arc::clone(&self.intake));
        let started = std::thread::Builder::new().name("admin-connection".to_string()).spawn(move || {
            Connection { app: &app, routes: &routes, peer, server_word: &word, intake: &intake }.serve(stream);
            drop(opened);
        });
        if let Err(error) = started {
            Log::line(&format!("no thread for a connection: {error}"));
        }
    }

    /// A connection past the most the intake keeps: told so on the listener's own thread, which may wait for nothing. What the client
    /// sent already is read and thrown away, so that the close does not reset the answer; what comes later may still reset it.
    fn full(stream: &TcpStream) {
        if stream.set_nonblocking(true).is_err() {
            return;
        }
        let (mut source, mut sent) = (stream, [0u8; 16 << 10]);
        // A few reads at most: a client that sends on and on does not hold the listener.
        for _ in 0..4 {
            if !matches!(source.read(&mut sent), Ok(read) if read > 0) {
                break;
            }
        }
        let body = json!({"error": Admission::FULL}).to_string();
        let reply = Reply::new(503)
            .field("Content-Type", "application/json")
            .field("Content-Length", body.len().to_string())
            .field("Connection", "close");
        let mut out = stream;
        // absent-ok: a client that cannot take five hundred bytes now is not waited for; the connection closes either way.
        drop(out.write_all(&[reply.head(), body.into_bytes()].concat()));
        drop(stream.shutdown(std::net::Shutdown::Write));
    }
}

/// One client's connection.
struct Connection<'server> {
    app: &'server App,
    routes: &'server RouteTable,
    peer: String,
    server_word: &'server str,
    intake: &'server Admission,
}

impl<'server> Connection<'server> {
    fn serve(&self, stream: TcpStream) {
        if stream.set_read_timeout(Some(AdminServer::IDLE)).is_err() || stream.set_nodelay(true).is_err() {
            return;
        }
        let Ok(out) = stream.try_clone() else {
            return;
        };
        self.requests(&mut BufReader::new(stream), &out);
        Closing::of(&out);
    }

    /// The requests of this connection, one after another, until one of them or the client ends it.
    fn requests(&self, source: &mut BufReader<TcpStream>, out: &TcpStream) {
        loop {
            let head = match RequestHead::read(source) {
                Ok(head) => head,
                Err(HeadError::Closed | HeadError::Io(_)) => return,
                Err(HeadError::Malformed(words)) => {
                    let now = self.app.now_seconds();
                    let bare = RequestHead { method: "GET".to_string(), target: "/".to_string(), headers: wire::Headers::new() };
                    Exchange::new(bare, source, out, self.peer.clone(), now, self.server_word).send_error_page(
                        400,
                        &format!("Bad request syntax ({words})"),
                        "Bad request syntax or unsupported method",
                    );
                    return;
                }
            };
            if !self.one(head, source, out) {
                return;
            }
        }
    }

    /// Answers one request; whether the connection goes on. A request for a cell's own page is the cell's, whole, before every rule of
    /// the board's: it carries no session of the board, and its paths are the cell's (fleet/cell_page.rs).
    fn one(&self, head: RequestHead, source: &mut BufReader<TcpStream>, out: &TcpStream) -> bool {
        let wants_close = head.headers.text_of("Connection").to_lowercase().contains("close");
        let mut exchange = Exchange::new(head, source, out, self.peer.clone(), self.app.now_seconds(), self.server_word);
        let handled = catch_unwind(AssertUnwindSafe(|| match CellPages::of(self.app).asked(exchange.head()) {
            Some(page) => {
                page.answer(&mut exchange);
                Ok(())
            }
            None => self.handle(&mut exchange),
        }));
        match handled {
            Ok(Ok(())) => {}
            Ok(Err(error)) => Self::fail(&mut exchange, &error),
            Err(_) => Self::fail(&mut exchange, &AppError::with_status("internal error", 500)),
        }
        // A download accepted before its worker started has already consumed the held request.
        Journalled::wrote(self.app, &mut exchange);
        !(wants_close || exchange.close)
    }

    /// Answers an error; if the answer has already started, ends the connection instead of corrupting what was being sent.
    fn fail(exchange: &mut Exchange<'_>, error: &AppError) {
        if exchange.responded() {
            exchange.close = true;
            Log::line(&format!("failed mid-response on {}: {}", exchange.parsed.path, error.message));
            return;
        }
        exchange.send_json(&error.answer(), error.status);
    }

    fn handle(&self, exchange: &mut Exchange<'_>) -> Result<(), AppError> {
        let method = exchange.method().to_string();
        let path = exchange.parsed.path.clone();
        if !matches!(method.as_str(), "GET" | "POST" | "DELETE") {
            exchange.send_error_page(501, &format!("Unsupported method ('{method}')"), "Server does not support this operation");
            return Ok(());
        }
        if !Guard::allows(self.app, exchange, &path, &method)? {
            return Ok(());
        }
        Guard::settings_read(self.app, exchange, &path, &method)?;
        // A POST's body is read before the path is looked up: a bad body on an unknown path is its own answer. And before the turn at
        // the intake: a client that left behind a body it sent is seen gone only once the body is read.
        let body = if method == "POST" { Some(exchange.read_body()?) } else { None };
        if let Some(body) = body.as_ref().filter(|_| RouteAccess::saves(&method, &path)) {
            SentBack::refuse(body)?;
        }
        let turn = self.turn(exchange, &method, &path);
        if !turn.goes_on() {
            return Ok(());
        }
        match body {
            Some(body) => {
                if Journalled::keeps(&path) {
                    // Held from here to the answer, so that the journal's record is made of what this request was and what it got.
                    exchange.hold(self.app.now_whole(), Journalled::target(&body));
                }
                match self.routes.post(&path) {
                    Some(route) => route(self.app, exchange, body),
                    None => Self::not_found(exchange),
                }
            }
            None if method == "GET" => match self.routes.get(&path) {
                Some(route) => route(self.app, exchange),
                None => Self::not_found(exchange),
            },
            None => match self.routes.delete(&path) {
                Some(route) => route(self.app, exchange),
                None => Self::not_found(exchange),
            },
        }
    }

    /// The request's turn at the intake: at once for what it does not hold, else a place, or an end. A client that left is not answered,
    /// one that waited the patience is told the controller is busy; either way the connection ends.
    fn turn(&self, exchange: &mut Exchange<'_>, method: &str, path: &str) -> Turn<'server> {
        if self.routes.is_file(path) || !Admission::holds(method, path) {
            return Turn::Free;
        }
        let turn = self.intake.wait(self.app.clock.as_ref(), || exchange.client_left());
        if !turn.goes_on() {
            exchange.close = true;
        }
        if matches!(turn, Turn::Busy) {
            exchange.send_json(&json!({"error": Admission::BUSY}), 503);
        }
        turn
    }

    fn not_found(exchange: &mut Exchange<'_>) -> Result<(), AppError> {
        exchange.send_json(&json!({"error": "Not found"}), 404);
        Ok(())
    }
}

/// Whether a request may proceed; a refusal is answered here, and every refusal ends the connection.
struct Guard;

impl Guard {
    /// The one gate of a caravan that did not read its settings (`Store::unread`), after the caller is known: an edit is refused whole, before
    /// its body is read. The document in memory is empty then: an edit would be lost with the next start, and a deletion would find no assembly that
    /// needs the file.
    fn settings_read(app: &App, exchange: &mut Exchange<'_>, path: &str, method: &str) -> Result<(), AppError> {
        let unread = if RouteAccess::edits(method, path) { app.admin.store().unread() } else { None };
        let Some(unread) = unread else {
            return Ok(());
        };
        exchange.close = true;
        Err(unread.refusal())
    }

    /// The same of a signed-in account. A page that reads is told by a key why it shows nothing, and says it in its reader's language.
    fn account_may(app: &App, exchange: &mut Exchange<'_>, session: &SessionInfo, path: &str, method: &str) -> bool {
        if RouteAccess::role_may(&session.role, method, path) {
            exchange.reads_by(if session.is_admin() { None } else { app.admin.read(|doc| ViewerSight::of(path, doc)) });
            return true;
        }
        exchange.close = true;
        let refusal = AppError::new("read-only account");
        let refusal = if RouteAccess::reads(method, path) {
            refusal.said("onlyAdminSees", [("path", path)])
        } else {
            refusal.said("accountOnlyReads", std::iter::empty::<(&str, &str)>())
        };
        exchange.send_json(&refusal.answer(), 403);
        false
    }

    /// Whether the one who asks may, and what of the answer it reads: a machine, an agent and an administrator the whole of it, any other account with
    /// the secrets hidden (#772).
    fn allows(app: &App, exchange: &mut Exchange<'_>, path: &str, method: &str) -> Result<bool, AppError> {
        let first_run = !app.auth.enabled()?;
        let kind = RouteAccess::kind(method, path);
        if kind == Access::Public {
            exchange.reads_by(None);
            return Ok(true);
        }
        if kind == Access::Metrics {
            let authorization = exchange.field_or_empty("Authorization");
            let bearer = rules::Coerce::strip(authorization.strip_prefix("Bearer ").unwrap_or(&authorization)).to_string();
            if app.auth.fleet_token_verify(&exchange.field_or_empty("X-Caravan-Token"))?
                || app.auth.fleet_token_verify(&bearer)?
            {
                exchange.reads_by(None);
                return Ok(true);
            }
        }
        if kind == Access::Machine {
            if app.auth.fleet_token_verify(&exchange.field_or_empty("X-Caravan-Token"))? {
                exchange.reads_by(None);
                return Ok(true);
            }
            exchange.close = true;
            exchange.send_json(&json!({"error": "fleet token required (X-Caravan-Token)"}), 401);
            return Ok(false);
        }
        if kind == Access::Agent {
            if !first_run {
                exchange.agent = app.agent_access.identify(&exchange.field_or_empty("Authorization"), app.now_whole())?;
            }
            if exchange.agent.is_some() {
                exchange.reads_by(None);
                return Ok(true);
            }
            exchange.agent_unauthenticated();
            return Ok(false);
        }
        if kind == Access::Judge {
            // Before the body is read: whoever has no key of a judge who is at work hears one and the same answer.
            exchange.reads_by(None);
            exchange.close = true;
            Desk::of(app, &exchange.field_or_empty("Authorization")).admits(app.now_whole())?;
            exchange.close = false;
            return Ok(true);
        }
        if let Some(session) = app.session_of(exchange)? {
            return Ok(Self::account_may(app, exchange, &session, path, method));
        }
        exchange.close = true;
        if method == "GET" && (path == "/" || !path.starts_with("/api/")) {
            exchange.start(
                302,
                &[("Location", if first_run { "/setup" } else { "/login" }.to_string()), ("Content-Length", "0".to_string())],
            );
            return Ok(false);
        }
        let words = if first_run { "no account yet: create the first one at /setup" } else { "authentication required" };
        exchange.send_json(&json!({"error": words}), 401);
        Ok(false)
    }
}

/// One client's request through the whole server, for a test: the cell pages, the guard of sessions, the route table and the handler,
/// as a request meets them. The board's own tests serve it on no routes; a topic's tests on the whole table, so a viewer's write is
/// refused where the guard refuses it and an author is the one the session names (issue #226).
#[cfg(test)]
pub struct ServedOnce;

#[cfg(test)]
impl ServedOnce {
    /// What the client reads back for `raw`, its request whole, served by `routes` over `app`. The connection ends when the request or
    /// its answer ends it (`Connection: close`); the client reads while the server writes, so a long answer cannot wait on a full socket.
    /// It waits a minute: a request that takes 2 s of a free machine takes many times that beside other builds, and what hangs for good is
    /// stopped by the runner of the tests.
    pub fn answer(app: &App, routes: &RouteTable, raw: &str) -> std::io::Result<String> {
        use std::io::{Read, Write};
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        client.set_read_timeout(Some(Duration::from_secs(60)))?;
        client.write_all(raw.as_bytes())?;
        let (served, _) = listener.accept()?;
        let reader = std::thread::spawn(move || {
            let mut answer = String::new();
            client.read_to_string(&mut answer).map(|_| answer)
        });
        let intake = Admission::usual();
        Connection { app, routes, peer: "127.0.0.1".to_string(), server_word: "lama-caravan/test", intake: &intake }
            .serve(served);
        reader.join().map_err(|_| std::io::Error::other("the client's reader stopped"))?
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::store::topology::Topology;
    use crate::tests::{TestApp, TestFolder};
    use crate::web::Routes;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    use std::time::Instant;

    /// One connection to the board, answered as the server answers it, on a board of no routes.
    fn asked(app: &App, raw: &str) -> String {
        ServedOnce::answer(app, &RouteTable::default(), raw).unwrap()
    }

    #[test]
    fn a_page_s_request_is_the_cell_s_before_the_board_asks_for_a_session() {
        let folder = TestFolder::new("server-page");
        let app = TestApp::over(&folder.path, &[]);
        app.auth.create_user("owner", "a-long-password", "admin", 1).unwrap();
        let scout = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = scout.local_addr().unwrap().to_string();
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            let config = serde_json::json!({"RUNNER": "personaplex", "PAGE_URL": "https://personaplex.example.org"});
            topology.put_slot("c3f9a02b1", serde_json::json!({"hostId": "m1", "config": config}));
            let host = serde_json::json!({"id": "m1", "agentUrl": format!("http://{address}"), "llamaNodes": [{"id": "c3f9a02b1", "running": true}]});
            topology.hosts().insert("m1".to_string(), host);
        });
        let door = std::thread::spawn(move || {
            let (mut socket, _) = scout.accept().unwrap();
            let mut head = [0u8; 4096];
            let count = socket.read(&mut head).unwrap();
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n<html>pp</html>").unwrap();
            String::from_utf8_lossy(head.get(..count).unwrap_or_default()).into_owned()
        });
        let page = asked(&app, "GET / HTTP/1.1\r\nHost: personaplex.example.org\r\nX-Forwarded-Proto: https\r\n\r\n");
        assert!(page.ends_with("\r\n\r\n<html>pp</html>"), "the cell's page, with no session of the board: {page}");
        assert!(door.join().unwrap().starts_with("GET /api/cell/c3f9a02b1/ HTTP/1.1\r\n"), "through the scout's door");
        let board = asked(&app, "GET / HTTP/1.1\r\nHost: personaplex.example.org\r\nConnection: close\r\n\r\n");
        assert!(
            board.starts_with("HTTP/1.1 302 ") && board.contains("Location: /login\r\n"),
            "negative: not over https, the board's: {board}"
        );
    }

    /// A route that answers only when the test lets it, and counts its requests. A route is a plain `fn`, so its counts live in
    /// statics of this module; one test serves it.
    struct SlowRoute;

    static SLOW: AtomicBool = AtomicBool::new(true);
    static INSIDE: AtomicUsize = AtomicUsize::new(0);
    static MOST_INSIDE: AtomicUsize = AtomicUsize::new(0);
    static WORKED: AtomicUsize = AtomicUsize::new(0);

    impl SlowRoute {
        /// What one answer holds while it works: a megabyte, as /api/system-monitor held its copy of the history (issue #735).
        const HELD: usize = 1 << 20;

        fn answer(_: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
            WORKED.fetch_add(1, SeqCst);
            MOST_INSIDE.fetch_max(INSIDE.fetch_add(1, SeqCst) + 1, SeqCst);
            let held = vec![1u8; Self::HELD];
            while SLOW.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
            INSIDE.fetch_sub(1, SeqCst);
            h.ok(&json!({"held": held.len()}));
            Ok(())
        }
    }

    /// A tab of the board, ten times faster: it asks every 50 ms, gives up after 300 ms and closes its connection, as the page's
    /// `AbortSignal.timeout(4000)` and the NAS's nginx after it do (static/js/polling.js). How many it asked.
    fn tab(address: SocketAddr, until: Instant, ask: &[u8]) -> usize {
        let mut asked = 0;
        while Instant::now() < until {
            asked += 1;
            let mut socket = TcpStream::connect(address).unwrap();
            socket.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            socket.write_all(ask).unwrap();
            // Given up: whatever came, or nothing, the socket closes here.
            drop(socket.read_to_end(&mut Vec::new()));
            std::thread::sleep(Duration::from_millis(50));
        }
        asked
    }

    /// Issue #735: the NAS's controller answered the board after its 4 s, the board asked again, and every request it had given up kept
    /// its thread and what that thread held: 1949 threads and 5.5 GB on 2026-12-21, none of them ever answered. A request whose client
    /// left before its turn does no work, and only so many are worked on at once, however many wait.
    #[test]
    fn slow_answers_keep_no_thread_and_do_no_work_for_a_client_that_left() {
        /// What the controller works on at once: two to each of the NAS's four cores.
        const AT_ONCE: usize = 8;
        let folder = TestFolder::new("server-slow");
        let app = TestApp::over(&folder.path, &[]);
        let mut routes = RouteTable::default();
        routes.add(Routes { get: &[("/api/packages", SlowRoute::answer)], post: &[], delete: &[] }).unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = AdminServer::new(app, routes);
        // A thread to each connection open: what the intake counts is what the NAS's process listed, 1929 `admin-connection` threads.
        let intake = Arc::clone(&server.intake);
        std::thread::spawn(move || -> () { server.serve(&listener) });
        let until = Instant::now() + Duration::from_secs(2);
        let ask = b"GET /api/packages HTTP/1.1\r\nHost: board\r\nConnection: close\r\n\r\n";
        let tabs: Vec<_> = (0..8).map(|_| std::thread::spawn(move || tab(address, until, ask))).collect();
        let asked: usize = tabs.into_iter().map(|tab| tab.join().unwrap()).sum();
        // The tabs have left, and the answers are still slow: what is still held is held for nobody.
        std::thread::sleep(Duration::from_millis(500));
        let (most, threads) = (MOST_INSIDE.load(SeqCst), intake.connections());
        SLOW.store(false, SeqCst);
        let asked_again = Instant::now();
        let mut socket = TcpStream::connect(address).unwrap();
        socket.write_all(b"GET /api/packages HTTP/1.1\r\nHost: board\r\nConnection: close\r\n\r\n").unwrap();
        let mut answer = String::new();
        socket.read_to_string(&mut answer).unwrap();
        let waited = asked_again.elapsed();
        assert!(most <= AT_ONCE, "{most} of {asked} requests were worked on at once");
        assert!(threads <= AT_ONCE, "{threads} threads kept for {asked} requests nobody waits for");
        let worked = WORKED.load(SeqCst);
        assert!(worked <= AT_ONCE + 1, "{worked} of {asked} requests did their work, though their clients had left");
        assert!(answer.starts_with("HTTP/1.1 200 ") && waited < Duration::from_millis(500), "once fast, fast again: {waited:?}");
    }

    /// A route that reads the admin document, as most of the board's do, and counts its requests: the one test that serves it owns them.
    struct DocumentRoute;

    static DOC_WORKED: AtomicUsize = AtomicUsize::new(0);
    static DOC_INSIDE: AtomicUsize = AtomicUsize::new(0);
    static DOC_MOST_INSIDE: AtomicUsize = AtomicUsize::new(0);

    impl DocumentRoute {
        fn answer(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
            DOC_WORKED.fetch_add(1, SeqCst);
            DOC_MOST_INSIDE.fetch_max(DOC_INSIDE.fetch_add(1, SeqCst) + 1, SeqCst);
            let slots = app.admin.read(|doc| doc.len());
            DOC_INSIDE.fetch_sub(1, SeqCst);
            h.ok(&json!({"sections": slots}));
            Ok(())
        }
    }

    /// Issue #735, the review of !1208: on the NAS every request of the board comes through DSM's reverse proxy with the board's `Host`
    /// and `X-Forwarded-Proto: https`, and so asks whether it is a cell's page before anything else. That question took the admin
    /// document's lock, before the intake: while something held the lock, every request given up waited for it with its thread, and
    /// once it was free each did its work for nobody. Now no request waits for the lock before its turn, and a request whose client
    /// left does no work, a place free or not.
    #[test]
    fn a_request_of_the_board_through_the_nas_s_proxy_waits_for_no_lock_before_its_turn() {
        const AT_ONCE: usize = 8;
        let folder = TestFolder::new("server-proxied");
        let app = TestApp::over(&folder.path, &[]);
        let mut routes = RouteTable::default();
        routes.add(Routes { get: &[("/api/packages", DocumentRoute::answer)], post: &[], delete: &[] }).unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = AdminServer::new(Arc::clone(&app), routes);
        let intake = Arc::clone(&server.intake);
        std::thread::spawn(move || -> () { server.serve(&listener) });
        // Something holds the document: the writer's pass, a long change of the operator's, a convoy before it.
        let (hold, held) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let holder = {
            let (app, hold, held) = (Arc::clone(&app), Arc::clone(&hold), Arc::clone(&held));
            std::thread::spawn(move || {
                app.admin.change(|_| {
                    held.store(true, SeqCst);
                    while hold.load(SeqCst) {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                })
            })
        };
        while !held.load(SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let proxied =
            b"GET /api/packages HTTP/1.1\r\nHost: board.example.org\r\nX-Forwarded-Proto: https\r\nConnection: close\r\n\r\n";
        let until = Instant::now() + Duration::from_secs(2);
        let tabs: Vec<_> = (0..8).map(|_| std::thread::spawn(move || tab(address, until, proxied))).collect();
        let asked: usize = tabs.into_iter().map(|tab| tab.join().unwrap()).sum();
        std::thread::sleep(Duration::from_millis(500));
        let (most, threads, worked) = (DOC_MOST_INSIDE.load(SeqCst), intake.connections(), DOC_WORKED.load(SeqCst));
        hold.store(false, SeqCst);
        holder.join().unwrap();
        // The lock is free: what still waited for it goes on now, and none of its clients is there.
        std::thread::sleep(Duration::from_millis(500));
        let worked_after = DOC_WORKED.load(SeqCst);
        let (answer, waited) = ask(address, std::str::from_utf8(proxied).unwrap());
        assert!(threads <= AT_ONCE, "{threads} threads kept for {asked} requests nobody waits for");
        assert!(most <= AT_ONCE, "{most} of {asked} requests were worked on at once");
        assert_eq!(
            worked_after,
            worked,
            "{} requests did their work once the lock was free, though their clients had left",
            worked_after - worked
        );
        assert!(
            answer.starts_with("HTTP/1.1 200 ") && waited < Duration::from_millis(500),
            "the lock free, answered at once: {waited:?}"
        );
    }

    fn plain(_: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&json!({"ok": true}));
        Ok(())
    }

    fn plain_write(_: &App, h: &mut Exchange<'_>, _: serde_json::Value) -> Result<(), AppError> {
        h.ok(&json!({"ok": true}));
        Ok(())
    }

    /// A server over `folder` on a few plain routes behind `intake`: where it listens, and an owner's session in it.
    fn serving(folder: &TestFolder, intake: Admission) -> (SocketAddr, String) {
        let app = TestApp::over(&folder.path, &[]);
        app.auth.create_user("owner", "a-long-password", "admin", 1).unwrap();
        let account = app.auth.verify_login("owner", "a-long-password", "127.0.0.1", app.now()).unwrap();
        let session = app.auth.open_session(&account, "127.0.0.1", "test", app.now_whole()).unwrap();
        let mut routes = RouteTable::default();
        let get = Routes {
            get: &[("/api/packages", plain), ("/api/health", plain)],
            post: &[("/api/packages", plain_write)],
            delete: &[],
        };
        routes.add(get).unwrap();
        routes.add_files("/js/", plain);
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = AdminServer::admitting(app, routes, intake);
        std::thread::spawn(move || -> () { server.serve(&listener) });
        (address, session)
    }

    /// What `raw` is answered, and how long the answer took.
    fn ask(address: SocketAddr, raw: &str) -> (String, Duration) {
        let asked = Instant::now();
        let mut socket = TcpStream::connect(address).unwrap();
        socket.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        socket.write_all(raw.as_bytes()).unwrap();
        let mut answer = String::new();
        drop(socket.read_to_string(&mut answer));
        (answer, asked.elapsed())
    }

    #[test]
    fn a_read_with_no_place_is_told_the_controller_is_busy_and_health_files_and_writes_go_at_once() {
        let folder = TestFolder::new("server-busy");
        let (address, session) = serving(&folder, Admission::new(0, 0.3, 16));
        // The request does not ask for the connection to end: an answer read whole within 2 s says the server ended it.
        let (busy, waited) = ask(address, "GET /api/packages HTTP/1.1\r\nHost: board\r\n\r\n");
        assert!(busy.starts_with("HTTP/1.1 503 ") && busy.contains(Admission::BUSY), "told busy: {busy}");
        assert!(
            waited >= Duration::from_millis(300) && waited < Duration::from_secs(2),
            "after the patience, and ended: {waited:?}"
        );
        for raw in [
            "GET /api/health HTTP/1.1\r\nHost: board\r\nConnection: close\r\n\r\n".to_string(),
            format!("GET /js/main.js HTTP/1.1\r\nHost: board\r\nCookie: caravan_session={session}\r\nConnection: close\r\n\r\n"),
            format!(
                "POST /api/packages HTTP/1.1\r\nHost: board\r\nCookie: caravan_session={session}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            ),
        ] {
            let (answer, waited) = ask(address, &raw);
            let line = raw.lines().next().unwrap_or_default();
            assert!(
                answer.starts_with("HTTP/1.1 200 ") && waited < Duration::from_millis(250),
                "negative: {line} at once: {answer} {waited:?}"
            );
        }
    }

    #[test]
    fn a_connection_past_the_most_is_told_busy_at_the_door() {
        let folder = TestFolder::new("server-full");
        let (address, _) = serving(&folder, Admission::new(8, 20.0, 1));
        let kept = TcpStream::connect(address).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let (refused, waited) = ask(address, "GET /api/packages HTTP/1.1\r\nHost: board\r\nConnection: close\r\n\r\n");
        assert!(refused.starts_with("HTTP/1.1 503 ") && refused.contains(Admission::FULL), "told at the door: {refused}");
        assert!(waited < Duration::from_millis(250), "at once: {waited:?}");
        drop(kept);
        let served = (0..20).find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            let (answer, _) = ask(address, "GET /api/packages HTTP/1.1\r\nHost: board\r\nConnection: close\r\n\r\n");
            answer.starts_with("HTTP/1.1 200 ").then_some(answer)
        });
        assert!(served.is_some(), "negative: once the kept connection ended, the next one is served");
    }
}
