//! How a process is launched and how it ends: what `CellProcess` does outside its own state.

use crate::process::cell_process::ProcessParts;
use crate::process::host::HostProcesses;
use crate::process::log::{CellLog, FileTimes};
use os::Signals;
use rules::{Coerce, ScopeBound, ScopeSizing};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// The log of a run about to start.
pub struct RunLog {
    opened: Option<Box<dyn FnOnce(fs::File) + Send>>,
    /// Where it is written.
    pub(super) path: PathBuf,
    /// What the scout has to say of the run, a line each.
    pub(super) first: Vec<String>,
    quiet: bool,
}

impl RunLog {
    /// A log at `path`, with these words of the scout at its head.
    pub fn new(path: &Path, first: Vec<String>) -> Self {
        Self { path: path.to_path_buf(), first, opened: None, quiet: false }
    }

    /// The same open file remains this run's even after rotation.
    pub(crate) fn when_open(mut self, action: impl FnOnce(fs::File) + Send + 'static) -> Self {
        self.opened = Some(Box::new(action));
        self
    }

    pub(crate) const QUIET: &'static str = "quietCheck";
    pub(super) const NOTICE: &'static str =
        "Model check. Engine output is not logged for this run. Use a normal start to diagnose a failed load.";

    /// Keep the run visible in the log history, without handing its file to the engine.
    pub(crate) fn for_check(mut self, quiet: bool) -> Self {
        if quiet {
            self.first = vec![Self::NOTICE.to_owned()];
            self.quiet = true;
        }
        self
    }
}

/// A launch.
pub(super) struct Launcher<'a> {
    parts: &'a ProcessParts,
}

impl<'a> Launcher<'a> {
    pub(super) fn new(parts: &'a ProcessParts) -> Self {
        Self { parts }
    }

    /// A launch. The `bound` is this machine's room for one more cell — its memory and what stood resident in it as this start
    /// read it, what the cell's own previous scope still holds of that, and what the cell's neighbours promise — and the scope
    /// the launch runs under is sized by `sizing`: the need inside that bound (issue #203) and the ceiling the cell's operator
    /// wrote for it, where they wrote one (issue #192). `mark` is the name of its cell and the port its run holds, whose it is.
    /// Nothing a start carries can take a mark away.
    pub(super) fn spawned(
        &self,
        argv: &[String],
        mark: (&str, Option<&Value>),
        extra: &Map<String, Value>,
        log: Option<&mut RunLog>,
        sizing: &ScopeSizing,
        bound: &ScopeBound,
    ) -> Result<Child, String> {
        let wrapped = self.parts.scope.wrap(argv, sizing, bound);
        let (program, rest) = wrapped.split_first().ok_or_else(|| "nothing to run".to_string())?;
        // absent-ok: a run of no log has nowhere to say it.
        let first = log.as_ref().map_or(&[][..], |log| log.first.as_slice());
        let output = CellLog::new(log.as_ref().map(|log| log.path.clone()), Arc::clone(&self.parts.patterns))
            .open_new(self.parts.clock.epoch() as i64, first)
            .map_err(|error| error.to_string())?;
        let (cell, port) = mark;
        let mut command = Command::new(program);
        command.args(rest).stdin(Stdio::null()).env(HostProcesses::CELL_ENV, cell).env(HostProcesses::HOME_ENV, &self.parts.home);
        if let Some(port) = port.filter(|port| !port.is_null()) {
            command.env(HostProcesses::PORT_ENV, Coerce::text(Some(port)));
        }
        for (name, value) in extra.iter().filter(|(name, _)| !HostProcesses::MARKS.contains(&name.as_str())) {
            command.env(name, Coerce::text(Some(value)));
        }
        match output.filter(|_| !log.as_ref().is_some_and(|run| run.quiet)) {
            Some(file) => {
                if let Some(opened) = log.and_then(|log| log.opened.take())
                    && let Ok(copy) = file.try_clone()
                {
                    opened(copy);
                }
                let errors = file.try_clone().map_err(|error| error.to_string())?;
                command.stdout(file).stderr(errors);
            }
            None => {
                command.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        command.spawn().map_err(|error| error.to_string())
    }

    /// What a launch remembers of itself, so a restart after a crash repeats it: the words, the environment, the log, and the
    /// memory the run was given room for — the sizing its scope was drawn from, which is what `ScopeSizing::kept` writes and
    /// `ScopeSizing::repeated` reads back (issue #189 sized it by the need, #192 added the figure the operator named).
    pub(super) fn spec_of(argv: &[String], extra: &Map<String, Value>, log: Option<&RunLog>, sizing: &ScopeSizing) -> Value {
        let mut spec =
            json!({"argv": argv, "extraEnv": extra, "log": log.map_or_else(String::new, |run| run.path.display().to_string())});
        let Some(fields) = spec.as_object_mut() else {
            return spec;
        };
        if log.is_some_and(|run| run.quiet) {
            fields.insert(RunLog::QUIET.to_owned(), Value::Bool(true));
        }
        fields.extend(sizing.kept());
        spec
    }

    pub(super) fn expanded(path: &str) -> PathBuf {
        match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
            _ => PathBuf::from(path),
        }
    }
}

/// The end of a process.
pub(super) struct Stopping;

impl Stopping {
    const PATIENCE: Duration = Duration::from_secs(10);
    const TURN: Duration = Duration::from_millis(300);
    const KILL_PATIENCE: Duration = Duration::from_secs(5);

    pub(super) fn adopted(pid: i64) -> Value {
        if Signals::alive(pid) {
            if let Err(error) = Signals::terminate(pid) {
                return json!({"ok": false, "error": error.to_string()});
            }
            let mut spent = Duration::ZERO;
            while spent < Self::PATIENCE && Signals::alive(pid) {
                std::thread::sleep(Self::TURN);
                spent += Self::TURN;
            }
            if Signals::alive(pid)
                && let Err(error) = Signals::kill(pid)
            {
                return json!({"ok": false, "error": error.to_string()});
            }
        }
        json!({"ok": true, "adopted": true})
    }

    pub(super) fn child(child: &mut Child) -> Value {
        if let Err(error) = Signals::terminate(i64::from(child.id())) {
            return json!({"ok": false, "error": error.to_string()});
        }
        if !Self::waited(child, Self::PATIENCE) {
            if let Err(error) = child.kill() {
                return json!({"ok": false, "error": error.to_string()});
            }
            if !Self::waited(child, Self::KILL_PATIENCE) {
                return json!({"ok": false, "error": "the process did not end after SIGKILL"});
            }
        }
        json!({"ok": true})
    }

    fn waited(child: &mut Child, patience: Duration) -> bool {
        const TURN: Duration = Duration::from_millis(50);
        let mut spent = Duration::ZERO;
        while spent < patience {
            if !matches!(child.try_wait(), Ok(None)) {
                return true;
            }
            std::thread::sleep(TURN);
            spent += TURN;
        }
        false
    }
}

/// The times of the files a launch holds.
pub(super) struct LaunchFiles;

impl LaunchFiles {
    /// The file's time; for a folder, its newest file's, or its own when it is empty. 0 when it cannot be read.
    pub(super) fn newest_mtime(path: &str) -> i64 {
        let target = Launcher::expanded(path);
        let Ok(meta) = fs::metadata(&target) else {
            return 0;
        };
        if !meta.is_dir() {
            return FileTimes::modified(&meta);
        }
        let Ok(entries) = fs::read_dir(&target) else {
            return 0;
        };
        let newest = entries
            .flatten()
            .filter_map(|entry| entry.metadata().ok().filter(fs::Metadata::is_file))
            .map(|file| FileTimes::modified(&file))
            .max();
        // absent-ok: an empty folder is as old as itself.
        newest.unwrap_or_else(|| FileTimes::modified(&meta))
    }
}
