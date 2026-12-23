//! The engine a trial started (#223): one process group of its own, so that its stop reaches the launcher's shell, the server and what that
//! started, and nothing else. It carries no cell's mark — no reconcile adopts it, no board draws it — but a mark of its own
//! (`TrialEngine::MARK`), by which a scout that started again ends what a trial of the scout before it left running. What it writes goes
//! to a file, as a cell's does, and the trial reads the file's new lines on its own turns (`TrialLog`): a server that left a child of its
//! own holding the output open keeps nothing of the trial waiting.

use crate::process::HostProcesses;
use os::Signals;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::net::TcpListener;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// The engine, running or ended.
pub struct TrialEngine {
    child: Child,
    /// Its pid: the shell that execs the server, the root of its tree and the id of its group.
    pub pid: i64,
}

impl TrialEngine {
    /// The mark its environment carries: the trial's `engine@version`.
    pub const MARK: &'static str = "CARAVAN_SCOUT_TRIAL";
    const PATIENCE: Duration = Duration::from_secs(15);
    const KILL_PATIENCE: Duration = Duration::from_secs(5);
    const TURN: Duration = Duration::from_millis(100);

    /// `argv` — `bash -lc` and the start line, inside a cell's memory scope where the machine makes one — in `folder`, with exactly
    /// `environment` — the scout's own with the start's over it —, marked with `tag` and the scout of `scout_home`, both its streams into
    /// `log`, which it starts empty. Keep the port reserved through preparation and give it up exactly before spawn: the engine
    /// takes its own socket, so even here a different process can bind first, and the trial starts it again (`TrialWork::run_engine`).
    pub fn start(
        argv: &[String],
        environment: &BTreeMap<String, String>,
        folder: &Path,
        (tag, scout_home): (&str, &str),
        log: &Path,
        reservation: TcpListener,
    ) -> std::io::Result<Self> {
        let (program, rest) = argv.split_first().ok_or_else(|| std::io::Error::other("nothing to run"))?;
        let output = File::create(log)?;
        let errors = output.try_clone()?;
        let mut command = Command::new(program);
        command
            .args(rest)
            .current_dir(folder)
            .env_clear()
            .envs(environment)
            .env(Self::MARK, tag)
            .env(HostProcesses::HOME_ENV, scout_home)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            .process_group(0);
        drop(reservation);
        let child = command.spawn()?;
        let pid = i64::from(child.id());
        Ok(Self { child, pid })
    }

    /// How it ended, once it has: its code, a signal as its negative number; none while it runs.
    pub fn ended(&mut self) -> Option<i64> {
        let status = self.child.try_wait().ok().flatten()?;
        Some(status.code().or_else(|| status.signal().map(|signal| -signal)).map_or(-1, i64::from))
    }

    /// Ends its group, whatever of it still runs — a server its launcher left behind too: SIGTERM, then SIGKILL past `PATIENCE`. What it
    /// says: how it went, in words, for the trial's lines.
    pub fn stop(&mut self) -> String {
        if self.gone() {
            return "the engine had ended by itself".to_string();
        }
        if let Err(error) = Signals::terminate(-self.pid) {
            return format!("the engine's group could not be asked to end: {error}");
        }
        if self.gone_within(Self::PATIENCE) {
            return "the engine ended on SIGTERM".to_string();
        }
        drop(Signals::kill(-self.pid));
        if self.gone_within(Self::KILL_PATIENCE) {
            "the engine did not end on SIGTERM in 15 s and was killed".to_string()
        } else {
            "the engine did not end even on SIGKILL".to_string()
        }
    }

    /// Whether no process of its group is left: its root reaped first, which would stand as a zombie otherwise.
    pub(super) fn gone(&mut self) -> bool {
        let ended = self.ended().is_some();
        ended && !Signals::alive(-self.pid)
    }

    fn gone_within(&mut self, patience: Duration) -> bool {
        let mut spent = Duration::ZERO;
        while spent < patience {
            if self.gone() {
                return true;
            }
            std::thread::sleep(Self::TURN);
            spent += Self::TURN;
        }
        false
    }
}

/// The engine's output file, read on the trial's turns: each read gives the whole lines written since the last one.
pub struct TrialLog {
    file: Option<File>,
    rest: Vec<u8>,
}

impl TrialLog {
    /// The reader of `path`, from its start.
    pub fn of(path: &Path) -> Self {
        Self { file: File::open(path).ok(), rest: Vec::new() }
    }

    /// The whole lines written since the last read; with `last`, what is left after the last line too.
    pub fn lines(&mut self, last: bool) -> Vec<String> {
        if let Some(file) = self.file.as_mut() {
            // A read that fails leaves the lines for the next turn: the file is the engine's, and it writes on.
            drop(file.read_to_end(&mut self.rest));
        }
        let mut lines = Vec::new();
        while let Some(end) = self.rest.iter().position(|byte| matches!(*byte, b'\n' | b'\r')) {
            let line: Vec<u8> = self.rest.drain(..=end).collect();
            let text = String::from_utf8_lossy(&line).trim_end().to_string();
            if !text.is_empty() {
                lines.push(text);
            }
        }
        if last && !self.rest.is_empty() {
            lines.push(String::from_utf8_lossy(&std::mem::take(&mut self.rest)).trim_end().to_string());
        }
        lines
    }
}
