//! The connections to this scout as they come: each taken, counted, and answered on a thread of its own, for good.
//!
//! An accept may fail, and fails again at once for as long as its cause stands: a process with no file left gets the error on Linux even while
//! nobody asks for it. So the loop rests after each failure and says it once a minute: a scout whose files are gone does not spend a processor
//! on that and does not fill its log. What came meanwhile waits in the socket's queue, and is taken as soon as a file is free (issue #781).

use crate::api::answering::UnderWay;
use crate::log::Log;
use os::KeepAlive;
use os::clock::Clock;
use plumbing::Seldom;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

/// Where connections come from: the listening socket, and a test's stand-in for it.
pub trait Arrivals {
    /// The next connection and whose it is, waited for.
    fn next(&self) -> io::Result<(TcpStream, SocketAddr)>;
}

impl Arrivals for TcpListener {
    fn next(&self) -> io::Result<(TcpStream, SocketAddr)> {
        self.accept()
    }
}

/// What is done with a connection, on its own thread.
pub type Answer = dyn Fn(TcpStream, SocketAddr) + Send + Sync;

/// The loop that takes them.
pub struct Reception {
    connections: Arc<UnderWay>,
    clock: Arc<dyn Clock>,
    /// Where its words go: the log, and a test's ear.
    say: Box<dyn Fn(&str) + Send + Sync>,
}

impl Reception {
    /// How long the loop rests after an accept that failed.
    const REST: Duration = Duration::from_millis(100);
    /// A client gone with no goodbye, its machine off or its cable out, is let go five minutes after its last word. No sooner: a router that
    /// starts again takes two or three, and whoever waits behind it for a long answer is to have it.
    pub const ASKING: KeepAlive = KeepAlive { after: Duration::from_secs(120), every: Duration::from_secs(30), times: 6 };

    /// A loop that counts what it takes in `connections`.
    pub fn new(connections: Arc<UnderWay>, clock: Arc<dyn Clock>) -> Self {
        Self { connections, clock, say: Box::new(Log::line) }
    }

    /// Takes connections for good. Each is counted from here to its close: a release in place ends this process only once none is left
    /// (own_release.rs).
    pub fn serve(&self, arrivals: &dyn Arrivals, answer: &Arc<Answer>) -> ! {
        let (mut refused, mut unanswered) = (Seldom::default(), Seldom::default());
        loop {
            match arrivals.next() {
                Ok((stream, peer)) => {
                    // absent-ok: a connection the system will not ask after is answered as any other; it only may outlive its client.
                    drop(Self::ASKING.set(&stream));
                    let (answer, counted) = (Arc::clone(answer), self.connections.begin());
                    let started = std::thread::Builder::new().name("request".to_string()).spawn(move || {
                        let _counted = counted;
                        answer(stream, peer);
                    });
                    if let Err(error) = started {
                        self.says(&mut unanswered, &format!("a connection not answered: {error}"));
                    }
                }
                Err(error) => {
                    self.says(&mut refused, &format!("accept: {error}"));
                    self.clock.sleep(Self::REST);
                }
            }
        }
    }

    fn says(&self, line: &mut Seldom, words: &str) {
        if let Some(words) = line.words(words, self.clock.monotonic()) {
            (self.say)(&words);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, Soon};
    use std::collections::VecDeque;
    use std::io::{Read, Write};
    use std::sync::Mutex;

    /// Gives what the test says, in its order, and nothing more.
    struct Script(Mutex<VecDeque<io::Result<(TcpStream, SocketAddr)>>>);

    impl Arrivals for Script {
        fn next(&self) -> io::Result<(TcpStream, SocketAddr)> {
            let said = self.0.lock().unwrap().pop_front();
            said.unwrap_or_else(|| {
                loop {
                    std::thread::park();
                }
            })
        }
    }

    /// What Linux does to a process with no file left: every accept fails at once, whether anybody asks or not. A Mac waits in the accept, so
    /// the loop's rest cannot be seen there with a real socket.
    #[test]
    fn a_scout_with_no_file_left_rests_says_so_once_a_minute_and_answers_once_there_is_one() {
        const FAILURES: usize = 1_500;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        // EMFILE has one number on both systems: too many open files.
        let mut script: VecDeque<_> = (0..FAILURES).map(|_| Err(io::Error::from_raw_os_error(24))).collect();
        script.push_back(listener.accept());
        let (clock, said) = (HandClock::at(1_000), Arc::new(Mutex::new(Vec::new())));
        let (connections, heard) = (Arc::new(UnderWay::default()), Arc::clone(&said));
        let reception = Reception {
            connections: Arc::clone(&connections),
            clock: Arc::clone(&clock) as Arc<dyn Clock>,
            say: Box::new(move |words| heard.lock().unwrap().push(words.to_string())),
        };
        let counted = Arc::clone(&connections);
        let answer: Arc<Answer> = Arc::new(move |mut stream, _| {
            assert_eq!(KeepAlive::of(&stream).unwrap(), Some(Reception::ASKING), "the system asks after every client");
            assert_eq!(counted.now(), 1, "a release in place waits for it while it is answered");
            stream.write_all(b"here").unwrap();
        });
        std::thread::spawn(move || reception.serve(&Script(Mutex::new(script)), &answer));
        let mut answered = String::new();
        client.read_to_string(&mut answered).unwrap();
        assert_eq!(answered, "here", "the first connection after them is answered");
        Soon::until("the connection's count ends", || connections.now() == 0);
        assert_eq!(clock.epoch(), 1_150.0, "a tenth of a second of rest after each failure");
        let said = said.lock().unwrap();
        let lines: Vec<&str> = said.iter().map(String::as_str).collect();
        let [first, second, third] = lines[..] else { panic!("one line a minute of two and a half: {lines:?}") };
        assert!(first.starts_with("accept: Too many open files") && !first.contains("more"), "{first}");
        for later in [second, third] {
            assert!(later.contains("(and 599 more since this was last said)"), "{later}");
        }
    }
}
