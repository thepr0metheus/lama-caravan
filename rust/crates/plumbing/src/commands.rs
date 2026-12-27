//! A question to the machine's tools. A parameter, so that a test answers it: a program under test must never reach for the machine.

use std::io::{self, Read};
use std::process::{Command, Stdio};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What a tool said.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ran {
    /// Its exit code; `None` when a signal ended it.
    pub code: Option<i32>,
    /// Its standard output.
    pub stdout: String,
    /// Its standard error.
    pub stderr: String,
}

impl Ran {
    /// Whether it exited with 0.
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// Its exit code in words: a signal has none to say.
    pub fn code_word(&self) -> String {
        self.code.map_or_else(|| "by a signal".to_string(), |code| code.to_string())
    }
}

/// The output of a tool that writes bytes, before text decoding.
pub struct RanBytes {
    /// Its exit code; none when a signal ended it.
    pub code: Option<i32>,
    /// Its standard output.
    pub stdout: Vec<u8>,
    /// Its standard error.
    pub stderr: String,
}

impl RanBytes {
    fn text(self) -> Ran {
        Ran { code: self.code, stdout: String::from_utf8_lossy(&self.stdout).into_owned(), stderr: self.stderr }
    }
}

/// Why a tool did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoAnswer {
    /// There is no such tool here.
    NotFound,
    /// It outlived its time, and was killed.
    TimedOut,
    /// It did not start, in the system's words.
    Failed(String),
}

impl NoAnswer {
    /// The words of why `tool` did not answer, as Python's error says them.
    pub fn words(&self, tool: &str) -> String {
        match self {
            Self::NotFound => format!("[Errno 2] No such file or directory: '{tool}'"),
            Self::TimedOut => format!("{tool} did not answer in time"),
            Self::Failed(words) => words.clone(),
        }
    }
}

/// Who answers the questions.
pub trait Commands: Send + Sync {
    /// Runs `argv`, for `timeout` at most: a question. One that is under way is cut when the program ends (`end`).
    fn run(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer>;

    /// Runs `argv` as `run` does, and the program's end does not cut it: what it does to the machine it does whole, or it has a limit of its own.
    fn run_through(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
        self.run(argv, timeout)
    }

    /// The program's last word to its tools, a moment before it ends: the questions under way are cut, and none is asked any more.
    fn end(&self) {}

    /// A binary read must be supported explicitly by the tool provider.
    fn run_bytes(&self, _argv: &[&str], _timeout: Duration) -> Result<RanBytes, NoAnswer> {
        Err(NoAnswer::Failed("this command provider does not read binary output".to_string()))
    }
}

/// The machine's own tools.
#[derive(Default)]
pub struct SystemCommands {
    asked: Mutex<Asked>,
    /// A question is over.
    fewer: Condvar,
}

/// The questions to the tools (`Commands::run`).
#[derive(Default)]
struct Asked {
    /// How many are under way.
    now: usize,
    /// The program ends: none is asked any more.
    over: bool,
}

/// A question under way: counted until its tool is gone.
struct Question<'a>(&'a SystemCommands);

impl Drop for Question<'_> {
    fn drop(&mut self) {
        self.0.asked().now -= 1;
        self.0.fewer.notify_all();
    }
}

impl SystemCommands {
    const TURN: Duration = Duration::from_millis(20);
    /// How long the program's end waits for the tools it cut: one the kernel holds may not go at all.
    const LAST: Duration = Duration::from_secs(1);

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn question(&self) -> Question<'_> {
        let mut asked = self.asked();
        if asked.over {
            drop(asked);
            Self::unanswered();
        }
        asked.now += 1;
        Question(self)
    }

    /// Whoever asks a tool as the program ends hears nothing until it has: an answer that was cut would be taken for the machine's — "no such process", "nothing
    /// listens" — and be acted on.
    fn unanswered() -> ! {
        loop {
            std::thread::park();
        }
    }

    /// Runs `argv` for `timeout` at most, or until it is `cut`.
    fn ran(argv: &[&str], timeout: Duration, cut: &dyn Fn() -> bool) -> Result<RanBytes, NoAnswer> {
        let (program, rest) = argv.split_first().ok_or_else(|| NoAnswer::Failed("nothing to run".to_string()))?;
        let mut child =
            Command::new(program).args(rest).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(
                |error| match error.kind() {
                    io::ErrorKind::NotFound => NoAnswer::NotFound,
                    _ => NoAnswer::Failed(error.to_string()),
                },
            )?;
        let (out, err) = (Self::collected(child.stdout.take()), Self::collected(child.stderr.take()));
        let mut spent = Duration::ZERO;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if spent >= timeout || cut() => {
                    // It is ending either way: one already gone has nothing to kill.
                    drop(child.kill());
                    drop(child.wait());
                    return Err(NoAnswer::TimedOut);
                }
                Ok(None) => {
                    std::thread::sleep(Self::TURN);
                    spent += Self::TURN;
                }
                Err(error) => return Err(NoAnswer::Failed(error.to_string())),
            }
        };
        // absent-ok: a reader that panicked read nothing.
        Ok(RanBytes { code: status.code(), stdout: out.join().unwrap_or_default(), stderr: Self::text(err) })
    }

    fn collected(pipe: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(mut pipe) = pipe {
                // What came before a read failed is what it said.
                drop(pipe.read_to_end(&mut out));
            }
            out
        })
    }

    fn text(reader: std::thread::JoinHandle<Vec<u8>>) -> String {
        // absent-ok: a reader that panicked read nothing, and a tool that said nothing is a known answer.
        String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned()
    }
}

impl Commands for SystemCommands {
    fn run(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
        self.run_bytes(argv, timeout).map(RanBytes::text)
    }

    fn run_through(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
        Self::ran(argv, timeout, &|| false).map(RanBytes::text)
    }

    fn run_bytes(&self, argv: &[&str], timeout: Duration) -> Result<RanBytes, NoAnswer> {
        let question = self.question();
        let ran = Self::ran(argv, timeout, &|| self.asked().over);
        drop(question);
        if self.asked().over {
            Self::unanswered();
        }
        ran
    }

    fn end(&self) {
        let mut asked = self.asked();
        asked.over = true;
        // Whether they all went or not, the program ends now.
        drop(self.fewer.wait_timeout_while(asked, Self::LAST, |asked| asked.now > 0));
    }
}

#[cfg(test)]
mod tests;
