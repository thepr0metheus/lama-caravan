//! The controller's listener: HTTP/1.1 with connections kept, one thread to a connection, as `ThreadingHTTPServer` did. Only what is decided per request is here: a route's work is its own.

use super::access::{Access, RouteAccess};
use super::exchange::Exchange;
use super::journal::Journalled;
use super::table::RouteTable;
use crate::app::App;
use crate::fleet::cell_page::CellPages;
use net::Closing;
use plumbing::Log;
use rules::AppError;
use serde_json::json;
use std::io::BufReader;
use std::net::{TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;
use wire::{HeadError, RequestHead};

/// The server.
pub struct AdminServer {
    app: Arc<App>,
    routes: Arc<RouteTable>,
    server_word: Arc<str>,
}

impl AdminServer {
    /// A connection quiet for this long ends.
    const IDLE: Duration = Duration::from_secs(30);

    /// A server over this controller.
    pub fn new(app: Arc<App>, routes: RouteTable) -> Self {
        let server_word: Arc<str> = Arc::from(format!("lama-caravan/{}", crate::VERSION));
        Self { app, routes: Arc::new(routes), server_word }
    }

    /// Serves `listener` for good.
    pub fn serve(&self, listener: &TcpListener) -> ! {
        loop {
            match listener.accept() {
                Ok((stream, peer)) => self.connection(stream, peer.ip().to_string()),
                Err(error) => {
                    Log::line(&format!("accept failed: {error}"));
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }

    fn connection(&self, stream: TcpStream, peer: String) {
        let (app, routes, word) = (Arc::clone(&self.app), Arc::clone(&self.routes), Arc::clone(&self.server_word));
        let started = std::thread::Builder::new().name("admin-connection".to_string()).spawn(move || {
            Connection { app: &app, routes: &routes, peer, server_word: &word }.serve(stream);
        });
        if let Err(error) = started {
            Log::line(&format!("no thread for a connection: {error}"));
        }
    }
}

/// One client's connection.
struct Connection<'server> {
    app: &'server App,
    routes: &'server RouteTable,
    peer: String,
    server_word: &'server str,
}

impl Connection<'_> {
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
        match method.as_str() {
            "GET" => match self.routes.get(&path) {
                Some(route) => route(self.app, exchange),
                None => Self::not_found(exchange),
            },
            "POST" => {
                // The body is read before the path is looked up: a bad body on an unknown path is its own answer.
                let body = exchange.read_body()?;
                if Journalled::keeps(&path) {
                    // Held from here to the answer, so that the journal's record is made of what this request was and what it got.
                    exchange.hold(self.app.now_whole(), Journalled::target(&body));
                }
                match self.routes.post(&path) {
                    Some(route) => route(self.app, exchange, body),
                    None => Self::not_found(exchange),
                }
            }
            _ => match self.routes.delete(&path) {
                Some(route) => route(self.app, exchange),
                None => Self::not_found(exchange),
            },
        }
    }

    fn not_found(exchange: &mut Exchange<'_>) -> Result<(), AppError> {
        exchange.send_json(&json!({"error": "Not found"}), 404);
        Ok(())
    }
}

/// Whether a request may proceed; a refusal is answered here, and every refusal ends the connection.
struct Guard;

impl Guard {
    fn allows(app: &App, exchange: &mut Exchange<'_>, path: &str, method: &str) -> Result<bool, AppError> {
        let first_run = !app.auth.enabled()?;
        let kind = RouteAccess::kind(method, path);
        if kind == Access::Public {
            return Ok(true);
        }
        if kind == Access::Metrics {
            let authorization = exchange.field_or_empty("Authorization");
            let bearer = rules::Coerce::strip(authorization.strip_prefix("Bearer ").unwrap_or(&authorization)).to_string();
            if app.auth.fleet_token_verify(&exchange.field_or_empty("X-Caravan-Token"))?
                || app.auth.fleet_token_verify(&bearer)?
            {
                return Ok(true);
            }
        }
        if kind == Access::Machine {
            if app.auth.fleet_token_verify(&exchange.field_or_empty("X-Caravan-Token"))? {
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
                return Ok(true);
            }
            exchange.agent_unauthenticated();
            return Ok(false);
        }
        let session = app.session_of(exchange)?;
        if let Some(session) = session {
            if !RouteAccess::role_may(&session.role, method, path) {
                exchange.close = true;
                exchange.send_json(&json!({"error": "read-only account"}), 403);
                return Ok(false);
            }
            return Ok(true);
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
    pub fn answer(app: &App, routes: &RouteTable, raw: &str) -> std::io::Result<String> {
        use std::io::{Read, Write};
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        client.set_read_timeout(Some(Duration::from_secs(10)))?;
        client.write_all(raw.as_bytes())?;
        let (served, _) = listener.accept()?;
        let reader = std::thread::spawn(move || {
            let mut answer = String::new();
            client.read_to_string(&mut answer).map(|_| answer)
        });
        Connection { app, routes, peer: "127.0.0.1".to_string(), server_word: "lama-caravan/test" }.serve(served);
        reader.join().map_err(|_| std::io::Error::other("the client's reader stopped"))?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::store::topology::Topology;
    use crate::tests::{TestApp, TestFolder};
    use std::io::{Read, Write};
    use std::net::TcpListener;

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
}
