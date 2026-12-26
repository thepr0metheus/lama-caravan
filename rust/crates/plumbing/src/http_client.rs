//! A program asking over HTTP: the controller, a scout, a cell, an engine, the hub. One request on one connection.

use net::{Dial, Stream, TrustedRoots};
use rules::BaseUrl;
use serde_json::Value;
use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::time::Duration;
use wire::{AnswerBody, AnswerHead, AnswerHeadReader};

/// Why a request came to nothing.
#[derive(Debug)]
pub enum HttpError {
    /// The address does not read.
    BadAddress(String),
    /// The connection failed, in the system's words.
    Io(io::Error),
    /// It answered, with a status of 400 or more; the words are its body's head.
    Status(u16, String),
}

impl HttpError {
    /// No answer came at all: the network's fault, not the endpoint's. An answer that is no JSON is an answer.
    pub fn is_silence(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() != io::ErrorKind::InvalidData)
    }
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // Never the address itself: a password or a key may stand in it, and these words are read by more people than the address is.
            Self::BadAddress(_) => write!(out, "the address does not read"),
            Self::Io(error) => write!(out, "{error}"),
            Self::Status(status, _) => write!(out, "HTTP Error {status}: {}", wire::Reply::reason_of(*status)),
        }
    }
}

impl From<io::Error> for HttpError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// How whoever may change their mind waits for an answer: in short waits, looking around after each that came back empty (issue #763).
pub struct Turns<'a> {
    /// How long one wait takes.
    pub turn: Duration,
    /// How long the other side may stay silent: while the connection is made, its handshake with it, and before each piece of its answer.
    pub limit: Duration,
    /// Whether to go on.
    pub go_on: &'a dyn Fn() -> bool,
}

impl Turns<'_> {
    /// A connection asked for anew says its first word anew: one given less than this would never hear a slow network's answer.
    const CONNECT: Duration = Duration::from_secs(1);

    /// One more wait for a piece came back empty. No clock here: the waits count the time.
    fn went_by(&self, spent: &mut Duration) -> io::Result<()> {
        *spent += self.turn;
        if *spent >= self.limit { Err(io::Error::new(io::ErrorKind::TimedOut, "the answer timed out")) } else { self.look() }
    }

    fn look(&self) -> io::Result<()> {
        if (self.go_on)() {
            return Ok(());
        }
        Err(io::Error::new(io::ErrorKind::ConnectionAborted, "nobody waits for the answer any more"))
    }
}

/// A connection whose reader looks around before each piece, and each time a wait for one came back empty.
pub struct InTurns<'a, S = Stream> {
    stream: S,
    turns: Turns<'a>,
}

impl<S: Read> Read for InTurns<'_, S> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.turns.look()?;
        let mut spent = Duration::ZERO;
        loop {
            match self.stream.read(out) {
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                    self.turns.went_by(&mut spent)?;
                }
                read => return read,
            }
        }
    }
}

/// A request sent whole, its answer still to come.
pub struct HttpAsked<S = Stream> {
    stream: S,
    method: String,
}

impl<S: Read> HttpAsked<S> {
    /// The answer, once its head came.
    pub fn answer(self) -> Result<HttpAnswer<S>, HttpError> {
        let mut source = BufReader::new(self.stream);
        let head = AnswerHeadReader::new().read(&mut source)?;
        let body = AnswerBody::new(source, &head, &self.method);
        Ok(HttpAnswer { head, body })
    }
}

/// An answer on its way: the head read, the body still to come.
pub struct HttpAnswer<S = Stream> {
    /// Its head.
    pub head: AnswerHead,
    /// Its body.
    pub body: AnswerBody<S>,
}

impl<S: Read> HttpAnswer<S> {
    /// The whole body, up to `most` bytes.
    pub fn text(mut self, most: u64) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        (&mut self.body).take(most).read_to_end(&mut out)?;
        Ok(out)
    }

    /// The body as the JSON it is; one that is no JSON is an error of its own words.
    pub fn json(self) -> Result<Value, HttpError> {
        const MOST: u64 = 64 << 20;
        serde_json::from_slice(&self.text(MOST)?)
            .map_err(|error| HttpError::Io(io::Error::new(io::ErrorKind::InvalidData, error)))
    }
}

/// The asking side: its roots of trust, read once.
pub struct HttpClient {
    roots: Result<TrustedRoots, String>,
    /// Asked in place of every `https://` address (`outside_at`); `None` asks the address itself.
    outside: Option<String>,
}

impl HttpClient {
    /// The client, trusting `SSL_CERT_FILE` or the system's certificates.
    pub fn new() -> Self {
        let file = std::env::var_os("SSL_CERT_FILE").map(PathBuf::from);
        Self { roots: TrustedRoots::read(file).map_err(|error| error.0), outside: None }
    }

    /// The same client with the internet stood in for: `https://a.example/b` is asked at `{stand_in}/a.example/b`. The fleet's own addresses
    /// are `http://` and are asked as they are. A test's way to ask nothing outside its machine (#654): there is no other reason to use it.
    pub fn outside_at(self, stand_in: Option<&str>) -> Self {
        Self { outside: stand_in.map(|at| at.trim_end_matches('/').to_string()), ..self }
    }

    /// One request. `timeout` holds for the connection and for each read after it. An answer of 400 or more is an error, as `urlopen` has it.
    pub fn ask(
        &self,
        method: &str,
        url: &str,
        fields: &[(&str, String)],
        body: &[u8],
        timeout: Duration,
    ) -> Result<HttpAnswer, HttpError> {
        Self::refused_from(self.answer(method, url, fields, body, timeout)?, 400)
    }

    /// An answer of `from` or more as the error it is, its body's head for words.
    pub fn refused_from<S: Read>(answer: HttpAnswer<S>, from: u16) -> Result<HttpAnswer<S>, HttpError> {
        if answer.head.status >= from {
            let status = answer.head.status;
            // absent-ok: an error's body that did not come says nothing; the status is the error.
            let said = answer.text(4096).unwrap_or_default();
            return Err(HttpError::Status(status, String::from_utf8_lossy(&said).into_owned()));
        }
        Ok(answer)
    }

    /// One request, whatever its answer's status.
    pub fn answer(
        &self,
        method: &str,
        url: &str,
        fields: &[(&str, String)],
        body: &[u8],
        timeout: Duration,
    ) -> Result<HttpAnswer, HttpError> {
        self.send(method, url, fields, body, timeout)?.answer()
    }

    /// One request sent, its answer not waited for: whoever asked with a large body lets it go before an answer that takes minutes
    /// (issue #746).
    pub fn send(
        &self,
        method: &str,
        url: &str,
        fields: &[(&str, String)],
        body: &[u8],
        timeout: Duration,
    ) -> Result<HttpAsked, HttpError> {
        let turns = Turns { turn: timeout, limit: timeout, go_on: &|| true };
        Ok(HttpAsked { stream: self.sent(method, url, fields, body, &turns)?, method: method.to_string() })
    }

    /// A JSON answer to a GET of one that may think it over: `timeout` holds for the connection, as in `ask`, and `patience` for the answer.
    /// Nobody there is known at once, and somebody busy is heard out (issue #772).
    pub fn json_patiently(
        &self,
        url: &str,
        fields: &[(&str, String)],
        timeout: Duration,
        patience: Duration,
    ) -> Result<Value, HttpError> {
        let asked = self.send("GET", url, fields, &[], timeout)?;
        asked.stream.set_read_timeout(Some(patience))?;
        Self::refused_from(asked.answer()?, 400)?.json()
    }

    /// A GET whose asker may change their mind while it waits: it ends at the first look that says not to go on, with the answer half way or
    /// not begun, and as `ask` does otherwise. A name's look-up is the one wait it cannot break off.
    pub fn get_in_turns<'a>(
        &self,
        url: &str,
        fields: &[(&str, String)],
        turns: Turns<'a>,
    ) -> Result<HttpAnswer<InTurns<'a>>, HttpError> {
        let stream = InTurns { stream: self.sent("GET", url, fields, &[], &turns)?, turns };
        Self::refused_from(HttpAsked { stream, method: "GET".to_string() }.answer()?, 400)
    }

    /// Send the question first. The caller starts its answer clock after this returns.
    pub fn post_in_turns<'a>(
        &self,
        url: &str,
        fields: &[(&str, String)],
        body: &[u8],
        turns: Turns<'a>,
    ) -> Result<HttpAsked<InTurns<'a>>, HttpError> {
        let stream = InTurns { stream: self.sent("POST", url, fields, body, &turns)?, turns };
        Ok(HttpAsked { stream, method: "POST".to_string() })
    }

    /// A connection with the whole request sent on it.
    fn sent(
        &self,
        method: &str,
        url: &str,
        fields: &[(&str, String)],
        body: &[u8],
        turns: &Turns<'_>,
    ) -> Result<Stream, HttpError> {
        let stood_in = self.outside.as_ref().zip(url.strip_prefix("https://")).map(|(at, rest)| format!("{at}/{rest}"));
        let url = stood_in.as_deref().unwrap_or(url);
        let place = BaseUrl::read(url).ok_or_else(|| HttpError::BadAddress(url.to_string()))?;
        let dial = Dial { turn: turns.turn.max(Turns::CONNECT).min(turns.limit), limit: turns.limit };
        let mut look_around = || turns.look();
        let mut stream = if place.tls {
            let roots = self.roots.as_ref().map_err(|words| io::Error::new(io::ErrorKind::NotFound, words.clone()))?;
            dial.secured::<io::Error>(roots, &place.host, place.port, &mut look_around)?
        } else {
            Stream::Plain(dial.open::<io::Error>(&place.host, place.port, &mut look_around)?)
        };
        stream.set_read_timeout(Some(turns.turn))?;
        stream.set_write_timeout(Some(turns.limit))?;
        let query = url.split_once('?').map_or(String::new(), |(_, query)| format!("?{query}"));
        let path = if place.path.is_empty() { "/" } else { place.path.as_str() };
        let mut head = format!(
            "{method} {path}{query} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept-Encoding: identity\r\n",
            place.netloc
        );
        for (name, value) in fields {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if !body.is_empty() || method == "POST" {
            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes())?;
        stream.write_all(body)?;
        stream.flush()?;
        Ok(stream)
    }

    /// A GET that follows redirects, as `urlopen` does: a release's file is served from another host.
    pub fn following(&self, url: &str, timeout: Duration) -> Result<HttpAnswer, HttpError> {
        self.following_with(url, &[], timeout)
    }

    /// The same with fields of its own, which go along to where it is sent, as `urlopen` has it. A `Location` may be relative: the hub sends an
    /// ordinary file of a repository to `/api/resolve-cache/…`.
    pub fn following_with(&self, url: &str, fields: &[(&str, String)], timeout: Duration) -> Result<HttpAnswer, HttpError> {
        const MOST: usize = 10;
        let mut at = url.to_string();
        for _ in 0..MOST {
            let answer = self.answer("GET", &at, fields, &[], timeout)?;
            let next = answer.head.headers.get("Location").filter(|_| matches!(answer.head.status, 301 | 302 | 303 | 307 | 308));
            let Some(next) = next else {
                // A redirect with nowhere to go is no answer either: its body is not what was asked for, and a download would land it as the file.
                return Self::refused_from(answer, 300);
            };
            at = BaseUrl::joined(&at, &next).ok_or(HttpError::BadAddress(next))?;
        }
        Err(HttpError::Status(310, "too many redirects".to_string()))
    }

    /// A JSON answer to a GET that follows redirects: a renamed repository answers at its new name.
    pub fn json_following(&self, url: &str, fields: &[(&str, String)], timeout: Duration) -> Result<Value, HttpError> {
        self.following_with(url, fields, timeout)?.json()
    }

    /// A JSON answer; a body that is no JSON is an error of its own words.
    pub fn json(
        &self,
        method: &str,
        url: &str,
        fields: &[(&str, String)],
        body: &[u8],
        timeout: Duration,
    ) -> Result<Value, HttpError> {
        self.ask(method, url, fields, body, timeout)?.json()
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};

    /// A path, its status, its fields, its body.
    type Row = (&'static str, &'static str, &'static str, &'static str);

    /// A server of one answer per path; what it was asked comes out of the receiver, the whole head of each request.
    fn stand_in(table: &'static [Row]) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (told, asked) = channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut head = vec![0u8; 8192];
                let read = stream.read(&mut head).unwrap();
                let head = String::from_utf8_lossy(head.get(..read).unwrap()).into_owned();
                let path = head.split_whitespace().nth(1).unwrap().to_string();
                told.send(head).unwrap();
                let (status, fields, body) = table
                    .iter()
                    .find(|row| row.0 == path)
                    .map_or(("404 Not Found", "", "nothing here"), |row| (row.1, row.2, row.3));
                let answer =
                    format!("HTTP/1.1 {status}\r\n{fields}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        (address, asked)
    }

    const TIMEOUT: Duration = Duration::from_secs(5);

    #[test]
    fn a_relative_location_is_followed_with_the_fields_kept() {
        const TABLE: &[Row] = &[
            (
                "/org/repo/resolve/main/config.json",
                "307 Temporary Redirect",
                "Location: /api/resolve-cache/abc/config.json?x=1\r\n",
                "Temporary Redirect",
            ),
            ("/api/resolve-cache/abc/config.json?x=1", "200 OK", "", "{\"dtype\": \"bfloat16\"}"),
        ];
        let (address, asked) = stand_in(TABLE);
        let fields = [("Authorization", "Bearer t".to_string()), ("Range", "bytes=5-".to_string())];
        let url = format!("{address}/org/repo/resolve/main/config.json");
        let said = HttpClient::new().json_following(&url, &fields, TIMEOUT).unwrap();
        assert_eq!(said, serde_json::json!({"dtype": "bfloat16"}));
        asked.recv().unwrap();
        let second = asked.recv().unwrap();
        assert!(second.starts_with("GET /api/resolve-cache/abc/config.json?x=1 HTTP/1.1"), "{second}");
        assert!(
            second.contains("Authorization: Bearer t\r\n") && second.contains("Range: bytes=5-\r\n"),
            "the fields travel: {second}"
        );
    }

    #[test]
    fn an_error_at_the_end_of_a_redirect_is_the_error_with_its_words() {
        const TABLE: &[Row] = &[("/a", "302 Found", "Location: /b\r\n", ""), ("/b", "403 Forbidden", "", "the door is shut")];
        let (address, _asked) = stand_in(TABLE);
        let Err(HttpError::Status(403, words)) = HttpClient::new().following_with(&format!("{address}/a"), &[], TIMEOUT) else {
            panic!("no 403");
        };
        assert_eq!(words, "the door is shut");
    }

    #[test]
    fn a_redirect_that_goes_round_ends_and_one_out_of_the_web_is_refused() {
        const TABLE: &[Row] =
            &[("/round", "302 Found", "Location: /round\r\n", ""), ("/out", "302 Found", "Location: file:///etc/passwd\r\n", "")];
        let (address, _asked) = stand_in(TABLE);
        let client = HttpClient::new();
        assert!(matches!(client.following(&format!("{address}/round"), TIMEOUT), Err(HttpError::Status(310, _))));
        assert!(matches!(client.following(&format!("{address}/out"), TIMEOUT), Err(HttpError::BadAddress(_))));
    }

    /// An address with a slash in its password: what stands before the slash is no host.
    #[test]
    fn an_address_that_does_not_read_is_not_said_in_the_words_of_its_failure() {
        for address in ["http://me:pass/word@host/v1", "http://host:word/v1", "http:///word", "word"] {
            let Err(error) = HttpClient::new().ask("GET", address, &[], b"", TIMEOUT) else {
                panic!("{address} was asked");
            };
            assert!(matches!(&error, HttpError::BadAddress(said) if said == address), "{address}");
            assert_eq!(error.to_string(), "the address does not read", "{address}");
        }
    }

    #[test]
    fn a_redirect_with_nowhere_to_go_is_an_error_and_not_its_body() {
        const TABLE: &[Row] = &[("/moved", "302 Found", "", "moved"), ("/same", "304 Not Modified", "", "")];
        let (address, _asked) = stand_in(TABLE);
        let client = HttpClient::new();
        let Err(HttpError::Status(302, words)) = client.following(&format!("{address}/moved"), TIMEOUT) else {
            panic!("no error");
        };
        assert_eq!(words, "moved");
        assert!(matches!(client.following(&format!("{address}/same"), TIMEOUT), Err(HttpError::Status(304, _))));
    }

    /// The answer of a model takes minutes, and what was asked of it is let go meanwhile (issue #746).
    #[test]
    fn a_request_is_sent_whole_before_its_answer_is_waited_for() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/chat", listener.local_addr().unwrap());
        let ((told, asked), (go, let_go)) = (channel(), channel::<()>());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"the end") {
                let mut part = [0u8; 65_536];
                let read = stream.read(&mut part).unwrap();
                request.extend_from_slice(&part[..read]);
            }
            told.send(request.len()).unwrap();
            let_go.recv().unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nHello").unwrap();
        });
        let body = [vec![b'a'; 4 << 20], b"the end".to_vec()].concat();
        let sent = HttpClient::new().send("POST", &url, &[], &body, TIMEOUT).unwrap();
        assert!(
            asked.recv_timeout(TIMEOUT).unwrap() > body.len(),
            "it reached the other side with its head, and nothing was answered yet"
        );
        drop(body);
        go.send(()).unwrap();
        assert_eq!(sent.answer().unwrap().text(100).unwrap(), b"Hello");
    }

    #[test]
    fn an_address_of_the_internet_is_asked_at_its_stand_in_and_one_of_the_fleet_as_it_is() {
        const TABLE: &[Row] = &[
            ("/registry.example.org/@a/b/latest?x=1", "302 Found", "Location: /elsewhere\r\n", ""),
            ("/registry.example.org/elsewhere", "200 OK", "", "\"outside\""),
            ("/health", "200 OK", "", "\"fleet\""),
        ];
        let (address, _asked) = stand_in(TABLE);
        let client = HttpClient::new().outside_at(Some(&format!("{address}/")));
        let outside = client.json_following("https://registry.example.org/@a/b/latest?x=1", &[], TIMEOUT).unwrap();
        assert_eq!(outside, "outside", "a redirect of the outside stays with the stand-in");
        assert_eq!(client.json("GET", &format!("{address}/health"), &[], b"", TIMEOUT).unwrap(), "fleet");
    }

    /// A server of one request that says `said` and then nothing, until the asker hangs up: whether it did comes out of the receiver.
    fn quiet_after(said: &'static str) -> (String, Receiver<bool>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let (told, left) = channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert!(stream.read(&mut [0u8; 8192]).unwrap() > 0, "a request");
            stream.write_all(said.as_bytes()).unwrap();
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            told.send(stream.read(&mut [0u8; 1]).is_ok_and(|came| came == 0)).unwrap();
        });
        (url, left)
    }

    const TURN: Duration = Duration::from_millis(5);

    /// What a connection has for each wait: a piece, or nothing.
    struct Waits(VecDeque<Option<&'static str>>);

    impl Read for Waits {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            match self.0.pop_front() {
                Some(Some(piece)) => piece.as_bytes().read(out),
                Some(None) => Err(io::ErrorKind::WouldBlock.into()),
                None => Ok(0),
            }
        }
    }

    #[test]
    fn the_limit_is_of_one_silence_and_not_of_the_whole_answer() {
        let silent = |waits: usize| std::iter::repeat_n(None, waits);
        let read = |waits: VecDeque<Option<&'static str>>| {
            let turns = Turns { turn: TURN, limit: TURN * 4, go_on: &|| true };
            let mut said = String::new();
            InTurns { stream: Waits(waits), turns }.read_to_string(&mut said).map(|_| said).map_err(|error| error.kind())
        };
        assert_eq!(read(silent(3).chain([Some("a")]).chain(silent(3)).chain([Some("b")]).collect()).unwrap(), "ab");
        assert_eq!(
            read([Some("a")].into_iter().chain(silent(4)).chain([Some("b")]).collect()).unwrap_err(),
            io::ErrorKind::TimedOut
        );
    }

    /// A copy at the disk's full speed never waits for its next piece.
    #[test]
    fn an_answer_that_never_pauses_is_left_too() {
        let looks = std::cell::Cell::new(0);
        let go_on = || {
            looks.set(looks.get() + 1);
            looks.get() < 3
        };
        let turns = Turns { turn: TURN, limit: TURN, go_on: &go_on };
        let mut answer = InTurns { stream: Waits(["a", "b", "c", "d"].map(Some).into()), turns };
        let mut said = Vec::new();
        assert_eq!(answer.read_to_end(&mut said).unwrap_err().kind(), io::ErrorKind::ConnectionAborted);
        assert_eq!(said, b"ab");
        assert_eq!(answer.stream.0.len(), 2, "the next piece is not taken");
    }

    /// Whoever asked may stop wanting the answer before its first word and in the middle of it (issue #763).
    #[test]
    fn a_silent_answer_is_left_at_the_first_look_that_says_so() {
        for said in ["", "HTTP/1.1 200 OK\r\nContent-Le", "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhalf"] {
            let (url, left) = quiet_after(said);
            let looks = std::cell::Cell::new(0);
            let go_on = || {
                looks.set(looks.get() + 1);
                looks.get() < 20
            };
            let turns = Turns { turn: TURN, limit: Duration::from_secs(3600), go_on: &go_on };
            let failed = match HttpClient::new().get_in_turns(&url, &[], turns) {
                Ok(answer) => answer.text(100).unwrap_err(),
                Err(HttpError::Io(error)) => error,
                Err(other) => panic!("{said:?}: {other}"),
            };
            assert_eq!(failed.kind(), io::ErrorKind::ConnectionAborted, "{said:?}: {failed}");
            assert_eq!(looks.get(), 20, "{said:?}: not asked again after the word to stop");
            assert!(left.recv().unwrap(), "{said:?}: the connection is let go of");
        }
    }

    #[test]
    fn an_answer_slower_than_its_turns_comes_whole_and_one_silent_past_the_limit_does_not() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert!(stream.read(&mut [0u8; 8192]).unwrap() > 0, "a request");
            for piece in ["HTTP/1.1 200 OK\r\nCont", "ent-Length: 8\r\n\r\nsl", "ow", "ly", "!!"] {
                std::thread::sleep(TURN * 6);
                stream.write_all(piece.as_bytes()).unwrap();
            }
        });
        let turns = |limit| Turns { turn: TURN, limit, go_on: &|| true };
        let answer = HttpClient::new().get_in_turns(&url, &[], turns(TIMEOUT)).unwrap();
        assert_eq!(answer.text(100).unwrap(), b"slowly!!");
        let (url, _left) = quiet_after("");
        let Err(HttpError::Io(late)) = HttpClient::new().get_in_turns(&url, &[], turns(TURN * 10)) else { panic!("an answer") };
        assert_eq!((late.kind(), late.to_string().as_str()), (io::ErrorKind::TimedOut, "the answer timed out"));
    }

    /// Whoever takes the connection and says nothing of the handshake keeps nobody who has changed their mind.
    #[test]
    fn a_get_in_turns_is_left_in_the_middle_of_a_handshake() {
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/file", silent.local_addr().unwrap());
        let turns = Turns { turn: Duration::from_millis(5), limit: Duration::from_secs(3), go_on: &|| false };
        let left = HttpClient::new().get_in_turns(&url, &[], turns).err().unwrap().to_string();
        assert!(left.contains("nobody waits for the answer any more"), "{left}");
    }

    #[test]
    fn a_get_in_turns_hears_a_refusal_and_its_words_as_an_ask_does() {
        const TABLE: &[Row] = &[("/a", "404 Not Found", "", "{\"gone\": true}"), ("/b", "200 OK", "", "{\"files\": []}")];
        let (address, asked) = stand_in(TABLE);
        let turns = || Turns { turn: TURN, limit: TIMEOUT, go_on: &|| true };
        let fields = [("Range", "bytes=0-0".to_string())];
        let refused = HttpClient::new().get_in_turns(&format!("{address}/a"), &fields, turns());
        let Err(HttpError::Status(404, words)) = refused else { panic!("no refusal") };
        assert_eq!(words, "{\"gone\": true}");
        assert!(asked.recv().unwrap().contains("Range: bytes=0-0\r\n"));
        let listed = HttpClient::new().get_in_turns(&format!("{address}/b"), &fields, turns()).unwrap().json().unwrap();
        assert_eq!(listed, serde_json::json!({"files": []}));
    }

    #[test]
    fn a_plain_ask_does_not_follow() {
        const TABLE: &[Row] = &[("/a", "307 Temporary Redirect", "Location: /b\r\n", "")];
        let (address, _asked) = stand_in(TABLE);
        let answer = HttpClient::new().ask("GET", &format!("{address}/a"), &[], b"", TIMEOUT).unwrap();
        assert_eq!(answer.head.status, 307);
    }
}
