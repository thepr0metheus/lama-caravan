//! A long job the scout runs in the background — a `llama.cpp` build, a vLLM install, an engine's install — and the one record of how it goes.

use crate::errors::AppError;
use os::clock::Clock;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A job's record: the job's own thread writes it under the lock, and the board reads it.
#[derive(Debug, Default)]
struct JobRecord {
    running: bool,
    started_at: i64,
    tag: String,
    lines: Vec<String>,
    /// How many lines this job has kept since it started, the ring's dropped ones too: where a reader of `status_since` stands.
    count: u64,
    done: bool,
    rc: Option<i64>,
    error: String,
}

/// How a job's work ended: its code, 0 for done, and why it did not, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobEnd {
    /// The code.
    pub rc: i64,
    /// Why it did not end with 0; empty when it did, or when the code says it all.
    pub error: String,
}

impl JobEnd {
    /// Ended as a command ends: by its code.
    pub fn ran(rc: i64) -> Self {
        Self { rc, error: String::new() }
    }

    /// Did not end with 0, and here is why.
    pub fn failed(rc: i64, error: impl Into<String>) -> Self {
        Self { rc, error: error.into() }
    }
}

/// What a job does on its own thread: one command, or the steps of an engine's install, which run commands and check what they left.
pub trait JobWork: Send + 'static {
    /// Does it, every line through `out`.
    fn work(self: Box<Self>, out: &JobOutput<'_>) -> JobEnd;
}

/// A job's output while it works: its own words, and the lines of the commands it runs, both streams as they come.
pub struct JobOutput<'a> {
    record: &'a Mutex<JobRecord>,
}

impl JobOutput<'_> {
    /// A line of the job's own.
    pub fn say(&self, line: &str) {
        BackgroundJob::keep_line(self.record, line.as_bytes());
    }

    /// Every line of `stream` into the record, as it comes, until the stream ends: the output of a process the job keeps running beside
    /// its own work (an engine's trial, #223), read on a thread of the job's.
    pub fn keep_stream(&self, stream: impl Read) {
        BackgroundJob::keep_lines(self.record, stream);
    }

    /// The last `count` lines the record keeps, the oldest first.
    pub fn last_lines(&self, count: usize) -> Vec<String> {
        let job = BackgroundJob::record_of(self.record);
        let (_, last) = job.lines.split_at(job.lines.len().saturating_sub(count));
        last.to_vec()
    }

    /// Runs `argv` in `folder` (the scout's own when none) with exactly `environment`, its lines into the record; its code, a signal as
    /// its negative number.
    pub fn run(&self, argv: &[String], folder: Option<&Path>, environment: &BTreeMap<String, String>) -> std::io::Result<i64> {
        let (program, args) = argv.split_first().ok_or_else(|| std::io::Error::other("no command"))?;
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(environment).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(folder) = folder {
            command.current_dir(folder);
        }
        let mut child = command.spawn()?;
        // Both streams in one record, as they come, as `stderr=STDOUT` has it.
        let error_side = child.stderr.take();
        let output_side = child.stdout.take();
        let record = self.record;
        std::thread::scope(|scope| {
            if let Some(stream) = error_side {
                scope.spawn(move || BackgroundJob::keep_lines(record, stream));
            }
            if let Some(stream) = output_side {
                BackgroundJob::keep_lines(record, stream);
            }
        });
        let status = child.wait()?;
        use std::os::unix::process::ExitStatusExt;
        Ok(status.code().or_else(|| status.signal().map(|signal| -signal)).map_or(-1, i64::from))
    }
}

/// The environment a build runs in: the scout's own, the CUDA compiler's folder first on the `PATH`, where NVIDIA's toolkit puts it. The
/// `llama.cpp` build and an engine's install read it here.
pub struct BuildPath;

impl BuildPath {
    const CUDA_BIN: &'static str = "/usr/local/cuda/bin";

    /// `environment` with the CUDA folder first on its `PATH`; a `PATH` not said is the system's least.
    pub fn of(mut environment: BTreeMap<String, String>) -> BTreeMap<String, String> {
        let path = environment.get("PATH").map_or("/usr/bin:/bin", String::as_str);
        let path = format!("{}:{path}", Self::CUDA_BIN);
        environment.insert("PATH".to_string(), path);
        environment
    }
}

/// One command with exactly its environment: what the `llama.cpp` build, the vLLM install and the driver's install run.
struct CommandWork {
    argv: Vec<String>,
    environment: BTreeMap<String, String>,
}

impl JobWork for CommandWork {
    fn work(self: Box<Self>, out: &JobOutput<'_>) -> JobEnd {
        match out.run(&self.argv, None, &self.environment) {
            Ok(rc) => JobEnd::ran(rc),
            Err(error) => JobEnd::failed(-1, error.to_string()),
        }
    }
}

/// One job at a time, its output kept in a ring. A second start while one runs is refused with `busy`, and the running job is left as it was.
pub struct BackgroundJob {
    thread_name: &'static str,
    busy: &'static str,
    clock: Arc<dyn Clock>,
    record: Arc<Mutex<JobRecord>>,
}

impl BackgroundJob {
    /// The ring: past this many lines the oldest `DROP_LINES` go.
    const KEEP_LINES: usize = 500;
    const DROP_LINES: usize = 100;
    /// How many of the last lines a status carries.
    const STATUS_LINES: usize = 200;

    /// A job not started yet.
    pub fn new(thread_name: &'static str, busy: &'static str, clock: Arc<dyn Clock>) -> Self {
        Self { thread_name, busy, clock, record: Arc::new(Mutex::new(JobRecord::default())) }
    }

    fn record_of(record: &Mutex<JobRecord>) -> MutexGuard<'_, JobRecord> {
        record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The whole status.
    pub fn status(&self) -> Value {
        let job = Self::record_of(&self.record);
        let (_, last) = job.lines.split_at(job.lines.len().saturating_sub(Self::STATUS_LINES));
        json!({"running": job.running, "startedAt": job.started_at, "tag": job.tag, "done": job.done, "rc": job.rc, "error": job.error, "lines": last})
    }

    /// What rides every heartbeat.
    pub fn status_slim(&self) -> Value {
        let job = Self::record_of(&self.record);
        json!({"running": job.running, "done": job.done, "rc": job.rc, "startedAt": job.started_at, "tag": job.tag, "lastLine": job.lines.last().map_or("", String::as_str)})
    }

    /// The status with the lines kept after the first `since` of them, and where the next read starts (`next`). `dropped` says how many
    /// lines between `since` and the oldest kept the ring let go, so a reader that fell behind knows it missed them. A new job counts its
    /// lines from 0 again: a reader that sees another `startedAt` reads from 0.
    pub fn status_since(&self, since: u64) -> Value {
        let job = Self::record_of(&self.record);
        let first = job.count.saturating_sub(job.lines.len() as u64);
        let skip = usize::try_from(since.saturating_sub(first)).unwrap_or(usize::MAX);
        let after: Vec<&String> = job.lines.iter().skip(skip).collect();
        json!({
            "running": job.running, "startedAt": job.started_at, "tag": job.tag, "done": job.done, "rc": job.rc, "error": job.error,
            "lines": after, "next": job.count, "dropped": first.saturating_sub(since),
        })
    }

    /// The tag of the job that runs now; none while none runs.
    pub fn running_tag(&self) -> Option<String> {
        let job = Self::record_of(&self.record);
        job.running.then(|| job.tag.clone())
    }

    /// Runs `argv` in the background under `tag`, with exactly this environment; the status right away.
    pub fn start(&self, argv: Vec<String>, tag: &str, environment: BTreeMap<String, String>) -> Result<Value, AppError> {
        self.start_work(Box::new(CommandWork { argv, environment }), tag)
    }

    /// Does `work` in the background under `tag`; the status right away.
    pub fn start_work(&self, work: Box<dyn JobWork>, tag: &str) -> Result<Value, AppError> {
        {
            let mut job = Self::record_of(&self.record);
            if job.running {
                return Err(AppError::with_status(self.busy, 409));
            }
            *job =
                JobRecord { running: true, started_at: self.clock.epoch() as i64, tag: tag.to_string(), ..JobRecord::default() };
        }
        let record = Arc::clone(&self.record);
        let started = std::thread::Builder::new().name(self.thread_name.to_string()).spawn(move || Self::run(&record, work));
        if let Err(error) = started {
            let mut job = Self::record_of(&self.record);
            *job = JobRecord { done: true, rc: Some(-1), error: error.to_string(), ..JobRecord::default() };
        }
        Ok(self.status())
    }

    fn run(record: &Mutex<JobRecord>, work: Box<dyn JobWork>) {
        let end = work.work(&JobOutput { record });
        let mut job = Self::record_of(record);
        job.running = false;
        job.done = true;
        job.rc = Some(end.rc);
        job.error = end.error;
    }

    /// Every line of a stream, its colours taken off. A progress bar's `\r` ends a line too, as Python's text mode has it.
    fn keep_lines(record: &Mutex<JobRecord>, stream: impl Read) {
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        let mut chunk = [0u8; 4096];
        while let Ok(count) = reader.read(&mut chunk) {
            if count == 0 {
                break;
            }
            for byte in chunk.iter().take(count) {
                if matches!(*byte, b'\n' | b'\r') {
                    Self::keep_line(record, &line);
                    line.clear();
                } else {
                    line.push(*byte);
                }
            }
        }
        if !line.is_empty() {
            Self::keep_line(record, &line);
        }
    }

    fn keep_line(record: &Mutex<JobRecord>, raw: &[u8]) {
        let text = String::from_utf8_lossy(raw);
        let clean = Self::without_colours(text.trim_end());
        let mut job = Self::record_of(record);
        job.lines.push(clean);
        job.count += 1;
        if job.lines.len() > Self::KEEP_LINES {
            job.lines.drain(..Self::DROP_LINES);
        }
    }

    /// Colour codes only: an erase-line sequence stays as it came.
    fn without_colours(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("\u{1b}[") {
            let (head, tail) = rest.split_at(at);
            out.push_str(head);
            let codes = tail.strip_prefix("\u{1b}[").unwrap_or(tail);
            let length = codes.find(|letter: char| !(letter.is_ascii_digit() || letter == ';')).unwrap_or(codes.len());
            let (_, after) = codes.split_at(length);
            if let Some(past) = after.strip_prefix('m') {
                rest = past;
            } else {
                out.push_str("\u{1b}[");
                rest = codes;
            }
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests;
