//! The client's side of a request: everything written to it goes through here.

use crate::clock::Clock;
use crate::stop::Ending;
use rules::{Keepalive, Told};
use serde_json::Value;
use std::io::Write;
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;
use wire::{HttpDate, Peer, Presence, Reply};

/// The socket to the client, and what is known of it. A failed write is the only direct word a request gets that its client is
/// gone, so every write ends the same way: `Ending::ClientGone`, never an upstream's blame.
pub struct ClientSide {
    peer: Peer,
    clock: Arc<dyn Clock>,
    head_sent: bool,
    last_write: f64,
    /// Whether the head that has gone out is of an event stream.
    events: bool,
    inside_event: bool,
    /// Whether the last body bytes left a line open.
    inside_line: bool,
    /// When its half of the connection was first seen closed.
    ended_at: Option<f64>,
    /// How many signs it was given since (`sign`).
    signs: u32,
}

impl ClientSide {
    /// How long a client that does not read holds a write up.
    const WRITE_LIMIT: Duration = Duration::from_secs(600);
    /// The name in the `Server` field: who answered is worth seeing in a client's log.
    const SERVER: &'static str = "caravan-proxy";
    /// The most signs given to a client that has closed its half: one for each letter that every head begins with.
    const SIGNS: u32 = Reply::VERSION.len() as u32;

    /// The client on `stream`.
    pub fn new(stream: TcpStream, clock: Arc<dyn Clock>) -> Self {
        // Each token goes out when it comes: a lost setting costs milliseconds, not the answer, and has nobody to tell.
        drop(stream.set_nodelay(true));
        drop(stream.set_write_timeout(Some(Self::WRITE_LIMIT)));
        let last_write = clock.epoch();
        Self {
            peer: Peer::new(stream),
            clock,
            head_sent: false,
            last_write,
            events: false,
            inside_event: false,
            inside_line: false,
            ended_at: None,
            signs: 0,
        }
    }

    /// Whether the client has left. One that closed only its own half of the connection waits for its answer and has not: the two look the same until
    /// something is sent to them (issue #772).
    pub fn has_left(&mut self) -> bool {
        match self.peer.presence() {
            Presence::Here => false,
            Presence::Gone => true,
            // On Linux the refusal of a client on this machine is back by now; any other is seen at the next look.
            Presence::Ended => self.sign().is_err() || self.peer.presence() == Presence::Gone,
        }
    }

    /// Sends a client that has closed its half what changes nothing for one that reads on, and what one that has left refuses: the next letter of the head
    /// that is to come, or a comment in an event stream. Each sign is twice as long after the end as the one before it, so that one who leaves later is seen
    /// too. A whole answer on its way takes none: its own bytes tell.
    fn sign(&mut self) -> Result<(), Ending> {
        let now = self.clock.epoch();
        let ended_at = *self.ended_at.get_or_insert(now);
        if self.signs >= Self::SIGNS || now - ended_at < f64::from((1_u32 << self.signs) - 1) {
            return Ok(());
        }
        let sign: &[u8] = match (self.head_sent, self.inside_event) {
            (false, _) => Reply::VERSION.get(self.signs as usize..).and_then(|rest| rest.get(..1)).unwrap_or_default(),
            (true, _) if !self.events || self.inside_line => return Ok(()),
            (true, false) => b":\n\n",
            // An event is open: the comment goes between its lines, and no blank line ends it.
            (true, true) => b":\n",
        };
        self.signs += 1;
        self.put(sign)
    }

    /// Whether the status has gone out: after it, the only way to tell the client anything is an event in the stream.
    pub fn head_sent(&self) -> bool {
        self.head_sent
    }

    /// Whether what goes out after it are events.
    pub fn hears_events(&self) -> bool {
        self.events
    }

    /// Seconds since the client last got anything.
    pub fn idle_seconds(&self) -> f64 {
        self.clock.epoch() - self.last_write
    }

    /// A head with the fields every reply of this process carries.
    pub fn reply(&self, status: u16) -> Reply {
        Self::stamped(Reply::new(status), self.clock.epoch())
    }

    /// A relayed status under the upstream's own words.
    pub fn reply_with_reason(&self, status: u16, reason: &str) -> Reply {
        Self::stamped(Reply::with_reason(status, reason), self.clock.epoch())
    }

    fn stamped(reply: Reply, now: f64) -> Reply {
        reply.field("Server", Self::SERVER).field("Date", HttpDate::format(now as u64))
    }

    /// Sends a head, without the letters of it that have gone ahead as signs.
    pub fn send_head(&mut self, reply: &Reply) -> Result<(), Ending> {
        self.head_sent = true;
        self.events = reply.is_event_stream();
        // absent-ok: no head is shorter than what every head begins with, and no more of it has gone ahead.
        self.send(reply.head().get(self.signs as usize..).unwrap_or_default())
    }

    /// Opens an event stream, before anything else is known: a client's read timeout does not wait for a queue.
    pub fn open_stream(&mut self) -> Result<(), Ending> {
        let reply = self
            .reply(200)
            .field("Content-Type", "text/event-stream; charset=utf-8")
            .field("Cache-Control", "no-cache")
            .field("X-Accel-Buffering", "no")
            .field("Connection", "close");
        self.send_head(&reply)
    }

    /// Writes body bytes, and remembers whether they left an event or a line open.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), Ending> {
        self.send(bytes)?;
        self.inside_line = !bytes.ends_with(b"\n");
        self.inside_event = !(bytes == b"\n" || bytes == b"\r\n" || bytes.ends_with(b"\n\n"));
        Ok(())
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), Ending> {
        self.put(bytes)?;
        self.last_write = self.clock.epoch();
        Ok(())
    }

    fn put(&self, bytes: &[u8]) -> Result<(), Ending> {
        let mut socket = self.peer.stream();
        socket.write_all(bytes).map_err(|_| Ending::ClientGone)
    }

    /// One complete reply: status, type, length and `Connection: close`, with the failure's own fields beside them and the
    /// request's id, so that a client's log and the journal can be matched.
    pub fn send_told(&mut self, told: &Told, request_id: &str) -> Result<(), Ending> {
        let mut reply = self
            .reply(told.status)
            .field("Content-Type", "application/json")
            .field("Content-Length", told.body.len().to_string())
            .field("Connection", "close");
        for (name, value) in &told.headers {
            reply = reply.field(name, value.as_bytes());
        }
        reply = reply.field("X-Request-Id", request_id);
        self.send_head(&reply)?;
        self.write(&told.body)
    }

    /// One complete answer of this process's own: `200`, its JSON, and `Connection: close`.
    pub fn send_answer(&mut self, answer: &Value) -> Result<(), Ending> {
        let body = answer.to_string().into_bytes();
        let reply = self
            .reply(200)
            .field("Content-Type", "application/json")
            .field("Content-Length", body.len().to_string())
            .field("Connection", "close");
        self.send_head(&reply)?;
        self.write(&body)
    }

    /// A failure inside a stream that is open: an error event, then `[DONE]`. Without the terminator a client waits out its
    /// own read timeout instead of failing. A failure between an event's line and its blank line ends that event first: a parser
    /// would read the two as one event otherwise, the model's text and the error's.
    pub fn send_stream_error(&mut self, payload: &Value) -> Result<(), Ending> {
        let lead = if self.inside_event { "\n" } else { "" };
        self.write(format!("{lead}event: error\ndata: {payload}\n\ndata: [DONE]\n\n").as_bytes())
    }

    /// An event that keeps a waiting stream alive.
    pub fn keepalive(&mut self, model: &str) -> Result<(), Ending> {
        let bytes = Keepalive::bytes(model, self.clock.epoch() as i64);
        self.write(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::SystemClock;
    use serde_json::json;
    use std::io::Read;
    use std::net::{Shutdown, TcpListener};

    fn sockets() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (near, listener.accept().unwrap().0)
    }

    fn pair() -> (TcpStream, ClientSide) {
        let (near, far) = sockets();
        (near, ClientSide::new(far, Arc::new(SystemClock::new())))
    }

    fn read_to_end(mut near: TcpStream, client: ClientSide) -> String {
        drop(client);
        let mut got = String::new();
        near.read_to_string(&mut got).unwrap();
        got
    }

    #[test]
    fn an_error_between_an_event_s_line_and_its_blank_line_ends_that_event_first() {
        let (near, mut client) = pair();
        client.write(b"data: 1\n").unwrap();
        client.send_stream_error(&json!({"e": 1})).unwrap();
        assert_eq!(read_to_end(near, client), "data: 1\n\nevent: error\ndata: {\"e\":1}\n\ndata: [DONE]\n\n");
    }

    #[test]
    fn an_error_after_a_finished_event_adds_no_blank_line() {
        for sent in [&b"data: 1\n\n"[..], &b"\n"[..], &b"\r\n"[..]] {
            let (near, mut client) = pair();
            client.write(sent).unwrap();
            client.send_stream_error(&json!({"e": 1})).unwrap();
            let got = read_to_end(near, client);
            let after = &got[sent.len()..];
            assert!(after.starts_with("event: error"), "{got:?}");
        }
    }

    #[test]
    fn an_error_at_the_very_start_stands_alone() {
        let (near, mut client) = pair();
        client.send_stream_error(&json!({})).unwrap();
        assert!(read_to_end(near, client).starts_with("event: error"));
    }

    #[test]
    fn an_error_right_after_the_head_stands_alone() {
        let (near, mut client) = pair();
        client.open_stream().unwrap();
        client.send_stream_error(&json!({})).unwrap();
        assert!(read_to_end(near, client).contains("\r\n\r\nevent: error"));
    }

    #[test]
    fn a_stream_s_head_and_a_failure_s_head_say_what_a_client_needs() {
        let (near, mut client) = pair();
        client.open_stream().unwrap();
        assert!(client.head_sent());
        let got = read_to_end(near, client);
        for line in [
            "HTTP/1.1 200 OK\r\n",
            "Content-Type: text/event-stream; charset=utf-8\r\n",
            "X-Accel-Buffering: no\r\n",
            "Connection: close\r\n",
        ] {
            assert!(got.contains(line), "{line:?} in {got:?}");
        }
        let (near, mut client) = pair();
        let told = Told { status: 503, body: b"{}".to_vec(), headers: vec![("Retry-After", "30".to_string())] };
        client.send_told(&told, "the-id").unwrap();
        let got = read_to_end(near, client);
        for line in [
            "HTTP/1.1 503 Service Unavailable\r\n",
            "Content-Length: 2\r\n",
            "Retry-After: 30\r\n",
            "X-Request-Id: the-id\r\n",
            "Connection: close\r\n",
        ] {
            assert!(got.contains(line), "{line:?} in {got:?}");
        }
        assert!(got.ends_with("\r\n\r\n{}"));
    }

    /// A clock that goes when it is told to.
    #[derive(Default)]
    struct HandClock(std::sync::atomic::AtomicU32);

    impl Clock for HandClock {
        fn epoch(&self) -> f64 {
            1_800_000_000.0 + f64::from(self.0.load(std::sync::atomic::Ordering::SeqCst))
        }

        fn monotonic(&self) -> f64 {
            self.epoch()
        }

        fn thread_cpu(&self) -> Option<f64> {
            None
        }
    }

    impl HandClock {
        fn go(&self, seconds: u32) {
            self.0.fetch_add(seconds, std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// What a client is in the middle of when it closes its half: what was written to it, and what a sign to it is.
    type Phase = (&'static str, fn(&mut ClientSide) -> Result<(), Ending>, &'static str);

    const PHASES: [Phase; 5] = [
        ("before the head", |_| Ok(()), "HTTP/1.1 "),
        ("between two events", |client| client.open_stream().and_then(|()| client.write(b"data: 1\n\n")), ":\n\n"),
        ("inside an event", |client| client.open_stream().and_then(|()| client.write(b"event: a\n")), ":\n"),
        ("inside a line", |client| client.open_stream().and_then(|()| client.write(b"data: a piece of a long li")), ""),
        ("inside a whole answer", |client| client.send_head(&client.reply(200)).and_then(|()| client.write(b"{\n")), ""),
    ];

    /// Reads what has come so far: a socket closed over bytes it has not read says at once that nobody is there, and not every client leaves some.
    fn read_so_far(near: &mut TcpStream) {
        near.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        let read = near.read_to_end(&mut Vec::new());
        assert!(read.is_err_and(|error| crate::stop::Waited::is(&error)), "the answer goes on");
        near.set_read_timeout(None).unwrap();
    }

    /// Issue #772: a client may say all it has to say, close its half and wait for its answer. What it is asked by changes nothing of what it reads.
    #[test]
    fn a_client_that_closed_its_half_is_there_and_the_signs_it_gets_are_no_part_of_its_answer() {
        for (phase, begin, sign) in PHASES {
            let clock = Arc::new(HandClock::default());
            let (mut near, far) = sockets();
            let mut client = ClientSide::new(far, clock.clone());
            begin(&mut client).unwrap();
            read_so_far(&mut near);
            assert!(!client.has_left(), "{phase}");
            near.shutdown(Shutdown::Write).unwrap();
            std::thread::sleep(Duration::from_millis(50));
            let mut sent_at = Vec::new();
            for second in 0..600 {
                let signs = client.signs;
                assert!(!client.has_left(), "{phase}, second {second}");
                if client.signs != signs {
                    sent_at.push(second);
                }
                clock.go(1);
            }
            let said_at = if sign.is_empty() { vec![] } else { vec![0, 1, 3, 7, 15, 31, 63, 127, 255] };
            assert_eq!(sent_at, said_at, "{phase}");
            assert!(
                client.idle_seconds() >= 600.0,
                "{phase}: a sign is no answer, and what feeds the client's read timeout goes out as before"
            );
            if client.head_sent() {
                client.write(b"the end").unwrap();
            } else {
                client.send_answer(&json!({"a": 1})).unwrap();
            }
            let got = read_to_end(near, client);
            if phase == "before the head" {
                assert!(got.starts_with("HTTP/1.1 200 OK\r\nServer: ") && got.ends_with("\r\n\r\n{\"a\":1}"), "{got:?}");
            } else {
                assert_eq!(got, format!("{}the end", sign.repeat(sent_at.len())), "{phase}");
            }
        }
    }

    /// One that has left refuses the first sign, and the next look sees it. In the middle of a line or of a whole answer nothing can be said: the next piece
    /// of it tells.
    #[test]
    fn a_client_that_left_is_seen_wherever_something_can_be_said_to_it() {
        for (phase, begin, _) in PHASES.into_iter().filter(|(.., sign)| !sign.is_empty()) {
            let (mut near, mut client) = pair();
            begin(&mut client).unwrap();
            read_so_far(&mut near);
            drop(near);
            let seen = (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(50));
                client.has_left()
            });
            assert!(seen, "{phase}");
        }
    }

    #[test]
    fn a_write_to_a_client_that_left_says_so() {
        let (near, mut client) = pair();
        assert!(!client.has_left());
        drop(near);
        let mut last = Ok(());
        for _ in 0..100 {
            last = client.write(&[b'x'; 4096]);
            if last.is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(last, Err(Ending::ClientGone)), "{last:?}");
    }
}
