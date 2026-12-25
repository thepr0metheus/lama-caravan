//! Who asked the controller to do a thing, and what came of it (issue #488): the journal of actions.
//!
//! The agent's audit (`store/agent_access.rs`) already says what an agent's token did. A person at the board said nothing of themself:
//! whose model this is, who resumed it at night, who installed an engine on which machine and whether it worked — none of it stayed.
//! The controller's log is no source to keep an account by: a container keeps a while of it, and it says nothing of who asked.
//!
//! So the routes the caravan remembers by what they changed leave a record here — the two of a model's download and the ones of
//! engines, `web/journal.rs` is their list: who asked, when, which route, what the action was aimed at, how it ended. Plus one record
//! when a download job ends, which no route waits for. A request the guard refuses leaves none: it never reached a route, and nothing
//! of the caravan changed.
//!
//! Why a file of its own, and not one of the places that already keep things:
//! - not `state/admin.json`: that document is written whole by every change of a setting; a line for every click would rewrite the
//!   settings for the next ten years, and a setting lost in the same instant is a worse price than a second file;
//! - not the agent's audit: that one is the agent accounts' document — their grants, and the events of their tokens —, it is rewritten
//!   whole on a timer, and it has no word about an operator;
//! - one line per record, appended: a record is written once and never rewritten. The end of a download is a second record beside the
//!   one its start made, never an edit of it — a record that gets edited is a record a mistake could have eaten.
//!
//! This is no journal of the proxy's requests (`monitoring/token_counters.rs` and its days): those are tokens and bytes of traffic,
//! and a route the board called is not among them.

use crate::app::App;
use files::AtomicFile;
use plumbing::Log;
use rules::PythonJson;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::fs::FileExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// What one record of the journal says. Every record is made here and nowhere else, so the two places that write one cannot part.
pub struct Said<'a> {
    /// The moment of it.
    pub at: i64,
    /// What kind of record it is: `route` for one the board or an agent asked for, `download` for the end of a job.
    pub kind: &'a str,
    /// Which route asked for it; none where no route did — the end of a job is written by the job, not by a request.
    pub route: Option<&'a str>,
    /// Who asked, in the one shape of #390; none where nobody was proved, and never a name made up.
    pub author: Value,
    /// What the action was aimed at: the engine, the machine, the repository and its files.
    pub target: Value,
    /// How it ended: whether it went, and the words of it when it did not.
    pub outcome: Value,
}

/// What this process knows of the journal's file.
#[derive(Default)]
pub struct JournalMemory {
    /// The file's writer, with how many records it holds: none until the first write has counted them. One writer, so that two records
    /// of the same second are two whole lines and never one half of each, and so that a read never takes a line half-written.
    file: Mutex<Option<usize>>,
    /// Writes that did not happen: the journal never stops an action, so a failure goes to the log and to this count, and the board
    /// reads the count with the records — no silent hole in the trail (issue #488).
    failed: AtomicUsize,
}

/// One read under the file lock. A failed read keeps the complete records that preceded the failure.
#[derive(Default)]
pub struct Reading {
    /// Complete records in file order, newest first after filtering.
    pub records: Vec<Value>,
    /// Lines that could not be decoded.
    pub unreadable: usize,
    /// An I/O failure, distinct from an empty or not yet created journal.
    pub failed: bool,
}

impl Reading {
    fn from_file(path: &Path) -> Self {
        match std::fs::File::open(path) {
            Ok(file) => Self::from_reader(BufReader::new(file)),
            Err(error) => Self { failed: error.kind() != ErrorKind::NotFound, ..Self::default() },
        }
    }

    fn from_reader(reader: impl BufRead) -> Self {
        let mut page = Self::default();
        for line in reader.split(b'\n') {
            let Ok(bytes) = line else {
                page.failed = true;
                break;
            };
            if bytes.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(record) if record.is_object() => page.records.push(record),
                _ => page.unreadable += 1,
            }
        }
        page
    }
}

/// The journal of one controller.
pub struct Journal<'app> {
    app: &'app App,
}

impl<'app> Journal<'app> {
    /// The journal of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// How many records the file holds at most; the oldest of them go first when it is over. A record measures 300 to 350 bytes — every
    /// one of them is a human action or a finished download, and this caravan does not reach a hundred of those a day —, so the ceiling
    /// is months of history in some two megabytes, and a file the whole of which still reads in milliseconds.
    pub const KEPT: usize = 5_000;

    /// How far past the ceiling the file may stand before it is rewritten: the margin is what keeps the rewriting rare. It promises
    /// nothing about a rewriting that failed: `trim` answers the file's own length then, which is past the ceiling, so every record that
    /// follows reads the file whole and tries the rewriting again until the disk is mended. Those tries are said in the controller's log;
    /// `failed` counts the records that did not get written at all, not the files that were not trimmed.
    pub(crate) const MARGIN: usize = 500;

    /// The kinds of record the journal keeps, and what each of them is.
    pub const ROUTE: &'static str = "route";
    /// The end of a download job: written by the job, for no download waits on a route to finish.
    pub const DOWNLOAD: &'static str = "download";

    /// A write failure is counted and logged. The action can still proceed.
    pub fn record(&self, said: &Said<'_>) {
        let line = PythonJson::compact(&json!({
            "at": said.at,
            "kind": said.kind,
            "route": said.route,
            "author": said.author,
            "target": said.target,
            "outcome": said.outcome,
        }));
        self.appended(&format!("{line}\n"));
    }

    /// The records kept, the newest first. `kind` and `route` name which ones are asked for; none of them takes them all. A limit of
    /// none is the ceiling.
    pub fn read(&self, kind: Option<&str>, route: Option<&str>, limit: Option<usize>) -> Reading {
        let asked = limit.unwrap_or(Self::KEPT).clamp(1, Self::KEPT);
        let guard = self.app.journal.file.lock().unwrap_or_else(PoisonError::into_inner);
        let mut page = Reading::from_file(self.path());
        drop(guard);
        page.records.reverse();
        page.records.retain(|record| {
            kind.is_none_or(|kind| record.get("kind").and_then(Value::as_str) == Some(kind))
                && route.is_none_or(|route| record.get("route").and_then(Value::as_str) == Some(route))
        });
        page.records.truncate(asked);
        page
    }

    /// How many writes did not happen.
    pub fn failures(&self) -> usize {
        self.app.journal.failed.load(Ordering::Relaxed)
    }

    fn path(&self) -> &Path {
        &self.app.paths.action_journal_file
    }

    /// The line appended, the file rewritten when it has outgrown its ceiling.
    fn appended(&self, line: &str) {
        let path = self.path();
        let mut held = self.app.journal.file.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(parent) = path.parent() {
            drop(std::fs::create_dir_all(parent));
        }
        // The count is taken before the line goes in, so that the one which follows is counted once: a process which had not counted
        // yet reads the file it is about to grow, and already holds this line in what it reads.
        let count = held.or_else(|| {
            let page = Reading::from_file(path);
            (!page.failed).then_some(page.records.len())
        });
        let wrote = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .read(true)
            // Its owner alone: the records name accounts, repositories and the words of failures.
            .mode(0o600)
            .open(path)
            .and_then(|mut file| {
                // A partial write can leave even a single byte without a newline. Never join the next record to it.
                let len = file.metadata()?.len();
                if len > 0 {
                    let mut last = [0];
                    file.read_exact_at(&mut last, len - 1)?;
                    if last != *b"\n" {
                        file.write_all(b"\n")?;
                    }
                }
                file.write_all(line.as_bytes())
            });
        if let Err(error) = wrote {
            *held = None;
            self.app.journal.failed.fetch_add(1, Ordering::Relaxed);
            Log::line(&format!("journal: nothing written to {}: {error}", path.display()));
            return;
        }
        // The trimming answers how many lines the file holds after it, and that answer is the count: throw it away, and the file,
        // once past its ceiling, is read whole and rewritten again by every record that follows.
        *held = count.map(|old| if old >= Self::KEPT + Self::MARGIN { self.trim(old + 1) } else { old + 1 });
        drop(held);
    }

    /// The file rewritten with its newest records, and how many it holds now. Called with the file's lock already held. Where the
    /// rewriting fails the answer is the file's own length: the file is not counted smaller than it stands, and the next record tries
    /// again, as `MARGIN` says.
    fn trim(&self, written: usize) -> usize {
        let path = self.path();
        let page = Reading::from_file(path);
        if page.failed {
            // Never replace a whole file with only the prefix that could be read.
            Log::line("journal: trim skipped after read failure");
            return written;
        }
        let records = page.records;
        let (kept, newest) = records.split_at(records.len().saturating_sub(Self::KEPT));
        if kept.is_empty() {
            return records.len();
        }
        let text: String = newest.iter().map(|record| format!("{}\n", PythonJson::compact(record))).collect();
        match AtomicFile::write_private(path, text.as_bytes()) {
            Ok(()) => newest.len(),
            Err(error) => {
                Log::line(&format!("journal: {} is not trimmed: {error}", path.display()));
                records.len()
            }
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use std::sync::Arc;

    /// A controller over a folder of its own, its clock in the test's hand. The folder is named for this module and not for the journal
    /// alone: `TestFolder` makes one folder per name and removes it when a test ends, so a test of the journal's routes of the same name
    /// would take this folder away while that one stands between its two controllers — and its answer said only that the trail was empty
    /// (issue #488).
    fn controller(name: &str) -> (TestFolder, Arc<App>) {
        let folder = TestFolder::new(&format!("journal-store-{name}"));
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        (folder, app)
    }

    fn said<'a>(at: i64, route: &'a str) -> Said<'a> {
        Said {
            at,
            kind: Journal::ROUTE,
            route: Some(route),
            author: json!(null),
            target: json!({"engine": "llama-server"}),
            outcome: json!({"ok": true}),
        }
    }

    #[test]
    fn a_record_is_kept_and_read_back_the_newest_first() {
        let (_folder, app) = controller("kept");
        let journal = Journal::of(&app);
        journal.record(&said(1_000, "/api/engines/install"));
        journal.record(&said(1_001, "/api/engines/start"));
        let records = journal.read(None, None, None).records;
        assert_eq!(records.len(), 2, "{records:?}");
        assert_eq!(records[0]["route"], "/api/engines/start", "the newest first");
        assert_eq!(records[1]["route"], "/api/engines/install");
        assert_eq!(records[1]["at"], json!(1_000));
        assert_eq!(records[1]["outcome"], json!({"ok": true}));
        assert_eq!(journal.failures(), 0, "nothing failed to be written");
        assert_eq!(journal.read(None, None, None).unreadable, 0);

        let only = journal.read(Some("route"), Some("/api/engines/install"), None).records;
        assert_eq!(only.len(), 1, "a route asked for, and only it: {only:?}");
        assert!(journal.read(Some("download"), None, None).records.is_empty(), "a kind nothing wrote has nothing");
        assert_eq!(journal.read(None, None, Some(1)).records.len(), 1, "the newest, and only it");
    }

    #[test]
    fn two_records_of_the_same_second_are_two_whole_lines() {
        let (_folder, app) = controller("same-instant");
        let journal = Journal::of(&app);
        std::thread::scope(|where_two| {
            for _ in 0..8 {
                where_two.spawn(|| journal.record(&said(1_000, "/api/engines/stop")));
            }
        });
        let text = std::fs::read_to_string(&app.paths.action_journal_file).unwrap();
        assert_eq!(text.lines().count(), 8, "every record left its line");
        assert!(text.lines().all(|line| line.ends_with('}')), "no line was cut short: {text}");
        assert_eq!(Journal::of(&app).read(None, None, None).records.len(), 8);
    }

    #[test]
    fn the_oldest_records_go_when_the_file_is_full() {
        let (_folder, app) = controller("full");
        let journal = Journal::of(&app);
        let written = Journal::KEPT + Journal::MARGIN + 10;
        for number in 0..written {
            journal.record(&said(1_000, &format!("/api/engines/act-{number}")));
        }
        let records = journal.read(None, None, None).records;
        assert_eq!(records.len(), Journal::KEPT, "the ceiling holds: {}", records.len());
        assert_eq!(records[0]["route"], format!("/api/engines/act-{}", written - 1), "the newest");
        let first_kept = written - Journal::KEPT;
        assert_eq!(records[records.len() - 1]["route"], format!("/api/engines/act-{first_kept}"), "the oldest kept");
        assert!(journal.read(None, Some("/api/engines/act-7"), None).records.is_empty(), "negative: the first of them went");
    }

    /// The count keeps what the trimming left, and not what it was before: a count that only grows reads the whole file and writes
    /// it again on every record after the first trimming.
    #[test]
    fn the_file_is_trimmed_once_and_the_count_knows_it() {
        let (_folder, app) = controller("trimmed");
        let journal = Journal::of(&app);
        let written = Journal::KEPT + Journal::MARGIN + 10;
        for number in 0..written {
            journal.record(&said(1_000, &format!("/api/engines/act-{number}")));
        }
        let text = std::fs::read_to_string(&app.paths.action_journal_file).unwrap();
        assert_eq!(text.lines().count(), Journal::KEPT + 9, "one trimming, and the nine records that came after it");
    }

    #[test]
    fn a_torn_line_is_said_and_the_records_it_holds_are_read() {
        let (_folder, app) = controller("torn");
        let journal = Journal::of(&app);
        journal.record(&said(1_000, "/api/engines/uninstall"));
        std::fs::OpenOptions::new()
            .append(true)
            .open(&app.paths.action_journal_file)
            .unwrap()
            .write_all(b"{\"at\": 1\n")
            .unwrap();
        journal.record(&said(1_001, "/api/engines/uninstall"));
        assert_eq!(journal.read(None, None, None).unreadable, 1, "the torn line is counted, not swallowed");
        assert_eq!(journal.read(None, None, None).records.len(), 2);
    }

    #[test]
    fn a_partial_tail_cannot_take_the_next_record_with_it() {
        let (_folder, app) = controller("tail");
        let journal = Journal::of(&app);
        journal.record(&said(1, "/first"));
        std::fs::OpenOptions::new().append(true).open(journal.path()).unwrap().write_all(b"{").unwrap();
        journal.record(&said(2, "/second"));
        assert_eq!(journal.read(None, None, None).records.len(), 2);
        assert_eq!(journal.read(None, None, None).unreadable, 1);
    }

    #[test]
    fn bad_bytes_do_not_hide_the_history_on_either_side() {
        let (_folder, app) = controller("bad-bytes");
        let journal = Journal::of(&app);
        journal.record(&said(1, "/first"));
        std::fs::OpenOptions::new().append(true).open(journal.path()).unwrap().write_all(b"\xe2\x82\n").unwrap();
        journal.record(&said(2, "/second"));
        assert_eq!(journal.read(None, None, None).records.len(), 2);
        assert_eq!(journal.read(None, None, None).unreadable, 1);
    }

    #[test]
    fn a_read_error_is_not_an_empty_journal() {
        let (folder, app) = controller("read-error");
        let journal = Journal::of(&app);
        assert!(!journal.read(None, None, None).failed);
        journal.record(&said(1, "/first"));
        let prefix = std::fs::read(journal.path()).unwrap();
        let page = Reading::from_reader(std::io::Read::chain(
            prefix.as_slice(),
            BufReader::new(std::fs::File::open(&folder.path).unwrap()),
        ));
        assert!(page.failed);
        assert_eq!(page.records.len(), 1);
        assert_eq!(page.unreadable, 0);
    }

    #[test]
    fn a_complete_tail_without_newline_survives_restart() {
        let (folder, app) = controller("no-newline");
        let journal = Journal::of(&app);
        journal.record(&said(1, "/first"));
        let bytes = std::fs::read(journal.path()).unwrap();
        std::fs::write(journal.path(), bytes.strip_suffix(b"\n").unwrap()).unwrap();
        drop(app);
        let again = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
        let journal = Journal::of(&again);
        journal.record(&said(2, "/second"));
        let page = journal.read(None, None, None);
        assert_eq!(page.records.len(), 2);
        assert_eq!(page.unreadable, 0);
    }

    /// The whole of what the journal is for: the operator's action of yesterday, read by the controller of today.
    #[test]
    fn a_record_outlives_the_controller() {
        let (folder, app) = controller("restart");
        Journal::of(&app).record(&said(1_000, "/api/hf/download"));
        drop(app);
        let again = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
        let records = Journal::of(&again).read(None, None, None).records;
        assert_eq!(records.len(), 1, "{records:?}");
        assert_eq!(records[0]["route"], "/api/hf/download");
        assert_eq!(Journal::of(&again).failures(), 0, "a controller starting over counts nothing of the last one's failures");
    }
}
