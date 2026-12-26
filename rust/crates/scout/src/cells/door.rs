//! The controller's way into one of this machine's cells (`rules::CellDoor`): the request handed to the cell on the loopback as it
//! came, its head with the fleet token taken out, then every byte both ways (passage.rs) until the cell has said all it had or its asker has
//! left. A plain answer, a stream and a WebSocket go through alike, and the scout reads none of them.
//!
//! Since step 7 of the owner's plan (Papyrus `caravan-scout-port-lease`, 2026-11-08) a cell listens on the loopback alone: this is
//! how the controller reaches a cell's health, its `/props`, a question of the Talk tab and a live talk, all of which it asked over
//! the network before.

use crate::cells::Cells;
use crate::cells::passage::{Passage, Patience};
use crate::entry::watched::Watched;
use net::Dial;
use rules::CellDoor;
use serde_json::{Value, json};
use std::io::{self, Write};
use std::net::TcpStream;
use std::time::Duration;
use wire::{Peer, Presence, RequestHead};

/// The door of this machine's cells.
pub struct Door<'cells> {
    cells: &'cells Cells,
}

impl<'cells> Door<'cells> {
    /// How long a cell gets to take the connection.
    const CONNECT: Duration = Duration::from_secs(5);
    /// The fields that stay here: the token opens the scout and not the cell, and the cell is told its own address instead.
    const KEPT_HERE: [&'static str; 3] = ["x-caravan-token", "host", "x-caravan-host"];

    /// The door of `cells`.
    pub fn of(cells: &'cells Cells) -> Self {
        Self { cells }
    }

    /// Hands the request of `head` to the cell it names, `came` what came past the head with it, and passes the bytes on both ways to the
    /// answer's end. `Err` is the scout's own refusal, said before a byte reached a cell: a path that names no cell, no such cell, a cell that
    /// holds no port, a cell that does not take the connection.
    pub fn pass(&self, head: &RequestHead, came: &[u8], client: &TcpStream) -> Result<(), (Value, u16)> {
        let (id, path) = CellDoor::read(&head.target)
            .ok_or_else(|| Self::refusal(format!("{} names no cell: {}<cell><path>", head.target, CellDoor::PREFIX), 404))?;
        let cell = self.cells.table.find(&id).ok_or_else(|| Self::refusal(format!("no cell {id} on this machine"), 404))?;
        let port = cell
            .port()
            .and_then(|port| u16::try_from(port).ok())
            .ok_or_else(|| Self::refusal(format!("cell {id} holds no port: it does not run"), 409))?;
        let unreached =
            |error: io::Error| Self::refusal(format!("cell {id} does not take connections on its port: {error}"), 502);
        let mut upstream = Self::reached(port, client).map_err(unreached)?;
        // What came past the head is the request's too: a body's first bytes.
        let mut request = Self::head_for_cell(head, &path, port);
        request.extend_from_slice(came);
        // A connection just made has room for the first bytes: one that takes none of them broke.
        let taken = upstream.set_nonblocking(true).and_then(|()| upstream.write(&request)).map_err(unreached)?;
        request.drain(..taken);
        Passage::between(client, &upstream, request, self.cells.clock.as_ref(), Patience::USUAL).run();
        Ok(())
    }

    /// The connection to the cell at `port`, waited for while its asker waits. The asker is looked at and not read: what it sent is the cell's (#772).
    fn reached(port: u16, asker: &TcpStream) -> io::Result<TcpStream> {
        let dial = Dial { turn: Watched::TURN, limit: Self::CONNECT };
        dial.open(CellDoor::LISTEN, port, &mut || match Peer::presence_at(asker) {
            Presence::Here => Ok(()),
            // One that closed only its own half has had a whole turn: more than the passage gives it (`Patience::USUAL`).
            Presence::Ended | Presence::Gone => Err(io::Error::new(io::ErrorKind::ConnectionAborted, "its asker left")),
        })
    }

    fn refusal(words: String, status: u16) -> (Value, u16) {
        (json!({"error": words}), status)
    }

    /// The head as the cell gets it: its own path, its own address, the token gone. A request of one answer closes after it, as
    /// every connection of the scout does; a WebSocket's upgrade keeps the client's words.
    fn head_for_cell(head: &RequestHead, path: &str, port: u16) -> Vec<u8> {
        let upgrade = head.headers.has("Upgrade");
        let mut out = format!("{} {path} HTTP/1.1\r\nHost: {}:{port}\r\n", head.method, CellDoor::LISTEN).into_bytes();
        for field in head.headers.iter() {
            let name = field.name.to_ascii_lowercase();
            if Self::KEPT_HERE.contains(&name.as_str()) || (!upgrade && name == "connection") {
                continue;
            }
            out.extend_from_slice(field.name.as_bytes());
            out.extend_from_slice(b": ");
            out.extend_from_slice(&field.value);
            out.extend_from_slice(b"\r\n");
        }
        if !upgrade {
            out.extend_from_slice(b"Connection: close\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::answering::UnderWay;
    use crate::tests::{NoTools, Soon, StoppedCell, TestCells, TestFolder};
    use net::Closing;
    use os::clock::{Clock, SystemClock};
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;
    use std::sync::Arc;

    fn head_of(raw: &str) -> RequestHead {
        RequestHead::read(&mut BufReader::new(raw.as_bytes())).unwrap()
    }

    #[test]
    fn the_cell_gets_its_own_path_and_address_and_no_token() {
        let head = head_of(
            "POST /api/cell/c22035/v1/chat/completions HTTP/1.1\r\nHost: 10.0.0.5:8092\r\nX-Caravan-Token: secret\r\nX-Caravan-Host: box\r\nConnection: keep-alive\r\nContent-Length: 2\r\nContent-Type: application/json\r\n\r\n",
        );
        let sent = String::from_utf8(Door::head_for_cell(&head, "/v1/chat/completions", 22001)).unwrap();
        assert!(sent.starts_with("POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:22001\r\n"), "{sent}");
        assert!(!sent.to_lowercase().contains("x-caravan-token"), "negative: the fleet token stays with the scout: {sent}");
        assert!(!sent.to_lowercase().contains("x-caravan-host"), "the machine name stays with the scout: {sent}");
        assert!(!sent.contains("10.0.0.5"), "negative: the scout's own address is not the cell's: {sent}");
        assert!(sent.contains("Content-Length: 2\r\n") && sent.contains("Content-Type: application/json\r\n"), "{sent}");
        assert!(sent.ends_with("Connection: close\r\n\r\n") && !sent.contains("keep-alive"), "one answer, then the end: {sent}");
    }

    #[test]
    fn a_websocket_keeps_its_upgrade() {
        let head = head_of(
            "GET /api/cell/c22024/backend HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: k\r\n\r\n",
        );
        let sent = String::from_utf8(Door::head_for_cell(&head, "/backend", 22024)).unwrap();
        assert!(sent.contains("Upgrade: websocket\r\n") && sent.contains("Connection: Upgrade\r\n"), "{sent}");
        assert!(!sent.contains("Connection: close"), "negative: an upgrade is not closed after one answer: {sent}");
    }

    fn a_port() -> (TcpListener, u16) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    /// The head of the request that comes to a cell, to its last line.
    fn head_at(reader: &mut impl BufRead) -> String {
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert!(reader.read_line(&mut head).unwrap() > 0, "the request ends within its head: {head}");
        }
        head
    }

    /// A cell at `listener` that reads a request whole and answers with what it read, then closes, as `http.server` does. Whoever came before it and asked
    /// nothing is let go.
    fn echo_cell(listener: TcpListener) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let asks = |socket: &TcpStream| matches!(socket.peek(&mut [0u8; 1]), Ok(1));
            let mut socket = std::iter::repeat_with(|| listener.accept().unwrap().0).find(asks).unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let head = head_at(&mut reader);
            let mut body = [0u8; 5];
            reader.read_exact(&mut body).unwrap();
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\n").unwrap();
            socket.write_all(&body).unwrap();
            head
        })
    }

    /// The door of a machine whose cell `c1` is at `port`, over the connection of one asker: the asker's end of it, and the count of what is
    /// under way. The connection is answered on a thread of its own and closed at the end, as the scout's server does it.
    fn asked_of(port: u16, name: &str, question: &str) -> (TcpStream, Arc<UnderWay>) {
        let folder = TestFolder::new(name);
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
        let cells = TestCells::with(&folder, "http://127.0.0.1:9", Arc::new(NoTools), clock).cells;
        cells.table.hold(&cells.table.at("c1"), Some(i64::from(port)));
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut asker = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        asker.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        asker.write_all(question.as_bytes()).unwrap();
        let (served, _) = listener.accept().unwrap();
        let connections = Arc::new(UnderWay::default());
        let begun = connections.begin();
        std::thread::spawn(move || {
            let _begun = begun;
            let mut reader = BufReader::new(&served);
            let head = RequestHead::read(&mut reader).unwrap();
            if let Err((words, status)) = Door::of(&cells).pass(&head, reader.buffer(), &served) {
                write!(&served, "HTTP/1.1 {status}\r\n\r\n{words}").unwrap();
            }
            Closing::of(&served);
        });
        (asker, connections)
    }

    #[test]
    fn bytes_pass_both_ways_and_the_cell_s_end_ends_the_client_s() {
        let (listener, port) = a_port();
        let cell = echo_cell(listener);
        // The body's first bytes come with the head, and lie in the reader the head was read by.
        let question = "POST /api/cell/c1/x HTTP/1.1\r\nContent-Length: 5\r\n\r\nhel";
        let (mut asker, connections) = asked_of(port, "door-answered", question);
        asker.write_all(b"lo").unwrap();
        let mut answer = String::new();
        asker.read_to_string(&mut answer).unwrap();
        assert!(
            answer.starts_with("HTTP/1.1 200 OK") && answer.ends_with("hello"),
            "the body came whole, its first bytes too: {answer}"
        );
        assert!(cell.join().unwrap().starts_with("POST /x HTTP/1.1\r\n"));
        Soon::until("the answered question is under way no more", || connections.now() == 0);
    }

    /// Issue #781: a model that hangs takes a question and never answers. The board asks it again and again, each time for a second or so, and
    /// every question it left stayed open here for as long as the model hung: at the end the machine had no files left, and none of its models
    /// answered.
    #[test]
    fn a_question_to_a_silent_cell_ends_soon_after_its_asker_left() {
        let (silent, port) = a_port();
        let question = "GET /api/cell/c1/health HTTP/1.1\r\nHost: x\r\n\r\n";
        let (asker, connections) = asked_of(port, "door-left", question);
        let (mut at_cell, _) = silent.accept().unwrap();
        let mut asked = [0u8; 4];
        at_cell.read_exact(&mut asked).unwrap();
        assert_eq!((&asked, connections.now()), (b"GET ", 1), "the cell has the question, and says nothing");
        drop(asker);
        Soon::until("the question is under way no more", || connections.now() == 0);
        Soon::until("the cell's side is closed too", || at_cell.write_all(b"HTTP/1.1 200 OK\r\n\r\n").is_err());
    }

    /// Issue #772: a model stopped in its tracks takes no connection more. The page asks it every three seconds, and each question stood here for five, its asker
    /// long gone: a release found no moment with no connection for ten minutes.
    #[test]
    fn a_question_to_a_cell_that_takes_no_connection_ends_with_its_asker() {
        let cell = StoppedCell::new();
        let question = "GET /api/cell/c1/health HTTP/1.1\r\nHost: x\r\n\r\n";
        // It says its end and stays to hear what it was refused for: the end of the wait, or its own.
        let (mut asker, connections) = asked_of(cell.port(), "door-full-left", question);
        asker.shutdown(std::net::Shutdown::Write).unwrap();
        let mut answer = String::new();
        asker.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 502") && answer.contains("its asker left"), "{answer}");
        Soon::until("the question is under way no more", || connections.now() == 0);
        drop(cell);
    }

    /// The look at the asker takes nothing: what it sent is the cell's.
    #[test]
    fn a_cell_that_takes_a_connection_late_gets_the_request_whole() {
        let cell = StoppedCell::new();
        let question = "POST /api/cell/c1/x HTTP/1.1\r\nContent-Length: 5\r\n\r\nhel";
        let (mut asker, _connections) = asked_of(cell.port(), "door-late", question);
        asker.write_all(b"lo").unwrap();
        // Longer than a look at the asker.
        std::thread::sleep(Watched::TURN + Watched::TURN / 2);
        let cell = echo_cell(cell.goes_on());
        let mut answer = String::new();
        asker.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200 OK") && answer.ends_with("hello"), "{answer}");
        assert!(cell.join().unwrap().starts_with("POST /x HTTP/1.1\r\n"));
    }

    /// As much of a request is held here as a request may be long (`Patience::USUAL`): its asker's end stands behind all of it.
    #[test]
    fn an_asker_that_left_in_the_middle_of_a_long_request_is_heard_whatever_the_cell_reads() {
        let (silent, port) = a_port();
        let question = format!("POST /api/cell/c1/x HTTP/1.1\r\nContent-Length: {}\r\n\r\n", 200 << 20);
        let (mut asker, connections) = asked_of(port, "door-long-left", &question);
        let (at_cell, _) = silent.accept().unwrap();
        asker.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
        asker.write_all(&vec![7u8; 48 << 20]).unwrap();
        assert_eq!(connections.now(), 1);
        drop(asker);
        Soon::until("the question is under way no more", || connections.now() == 0);
        drop(at_cell);
    }

    /// A model refuses a request it has not read, and leaves. Its asker sends the rest before it looks at the answer, as most do: a connection that breaks under
    /// it takes the answer with it.
    #[test]
    fn the_rest_of_a_refused_request_is_taken_from_its_asker() {
        const LONG: usize = 6 << 20;
        const REFUSAL: &str = "HTTP/1.1 413 Payload Too Large\r\n\r\ntoo long";
        let (refuses, port) = a_port();
        let question = format!("POST /api/cell/c1/x HTTP/1.1\r\nContent-Length: {LONG}\r\n\r\n");
        let (mut asker, connections) = asked_of(port, "door-refused", &question);
        let (mut at_cell, _) = refuses.accept().unwrap();
        head_at(&mut BufReader::new(&at_cell));
        at_cell.write_all(REFUSAL.as_bytes()).unwrap();
        drop(at_cell);
        // The answer's end is here: nothing passes any more, and all that is left is the closing.
        let mut answer = String::new();
        asker.read_to_string(&mut answer).unwrap();
        assert_eq!(answer, REFUSAL);
        asker.write_all(&vec![7u8; LONG]).unwrap();
        asker.shutdown(std::net::Shutdown::Write).unwrap();
        Soon::until("the question is under way no more", || connections.now() == 0);
    }
}
