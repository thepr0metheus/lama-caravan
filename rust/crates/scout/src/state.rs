//! The scout's `state.json`: what it keeps across restarts.

use crate::errors::{AppError, OsWords};
use crate::log::Log;
use files::AtomicFile;
use os::clock::Clock;
use plumbing::Seldom;
use serde_json::{Map, Value, json};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[cfg(test)]
mod tests;

/// The disk the state lies on, as its reading asks it.
trait StateDisk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// Gives the file another name, which nothing has.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
}

/// The machine's own.
struct SystemDisk;

impl StateDisk for SystemDisk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
}

/// What the log hears of the saves the disk refuses: the first of a row, and that one was taken after it. A scout with a file or two left has a
/// save refused and the next one taken, over and over, so no two of these lines stand closer than a minute, and the last of them comes true
/// with a save later than that.
#[derive(Debug, Default)]
struct Refusals {
    /// Refused since the log heard of a save that was taken.
    count: u64,
    /// Whether the last the log heard is that a save was refused.
    is_told: bool,
    /// When it heard of either last, on a clock that only goes forward.
    said_at: Option<f64>,
}

impl Refusals {
    /// What the log hears of one more save, on `now` of that clock.
    fn words(&mut self, outcome: &io::Result<()>, now: f64) -> Option<String> {
        self.count += u64::from(outcome.is_err());
        let is_news = outcome.is_err() != self.is_told;
        if !is_news || self.said_at.is_some_and(|at| now - at < Seldom::EVERY) {
            return None;
        }
        (self.is_told, self.said_at) = (outcome.is_err(), Some(now));
        Some(match outcome {
            Err(error) => format!("[state] not saved: {error} — it is kept in memory until a save is taken"),
            Ok(()) => format!("[state] saved, after {} saves that were refused", std::mem::take(&mut self.count)),
        })
    }
}

/// `state.json` as the document it is: the heartbeat's last outcome, when the scout started, and the `cells` registry the next start
/// takes back. One lock for all who read or write it, and a save that leaves the old file or the new one.
pub struct ScoutState {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    doc: Mutex<Map<String, Value>>,
    /// Whether the file at `path` is this state's to write. One that did not read and could not be put aside is not: it may yet read, and the run keeps its
    /// state in memory alone.
    is_written: bool,
    refusals: Mutex<Refusals>,
    /// How many times the document was held since the load: how a test says how many readings one decision took (the review's I5 on
    /// 03f2ef762). Two readings of one decision can take the list of one answer and the mark of the next, and nothing but their count
    /// tells them apart without a race of time.
    #[cfg(test)]
    holds: std::sync::atomic::AtomicUsize,
}

impl ScoutState {
    /// What 1.x kept about the agents on its machine. Nothing reads it now.
    const STALE_1X: [&'static str; 2] = ["assignments", "applyStatus"];

    /// How long a file that a disk does not give is asked for again, all the tries together, in seconds.
    const TRIED_FOR: f64 = 10.0;
    /// How long one try waits for the next.
    const REST: Duration = Duration::from_secs(2);

    /// The state at `path`. A missing file is an empty one: a scout's first start. One that does not read is put aside and an empty one begins: a bad state is a
    /// bad start, not a dead scout.
    pub fn open(path: &Path, clock: Arc<dyn Clock>) -> Self {
        Self::open_on(&SystemDisk, path, clock)
    }

    /// The state a test keeps at `path`, at `now`.
    #[cfg(test)]
    pub fn load(path: &Path, now: u64) -> Self {
        Self::open(path, crate::tests::HandClock::at(now))
    }

    fn open_on(disk: &dyn StateDisk, path: &Path, clock: Arc<dyn Clock>) -> Self {
        // The cells' start requests and keys are in it.
        AtomicFile::narrow(path);
        let (mut doc, is_written) = match Self::fields(disk, path, clock.as_ref()) {
            Ok(Some(fields)) => (fields, true),
            Ok(None) => (Map::new(), true),
            Err(why) => (Map::new(), Self::is_put_aside(disk, path, &why)),
        };
        doc.entry("startedAt".to_string()).or_insert_with(|| json!(clock.epoch() as i64));
        doc.entry("heartbeat".to_string()).or_insert_with(|| json!({"state": "pending"}));
        let stale: Vec<&str> = Self::STALE_1X.iter().copied().filter(|key| doc.contains_key(*key)).collect();
        for key in &stale {
            doc.remove(*key);
        }
        let state = Self {
            path: path.to_path_buf(),
            clock,
            doc: Mutex::new(doc),
            is_written,
            refusals: Mutex::default(),
            #[cfg(test)]
            holds: std::sync::atomic::AtomicUsize::new(0),
        };
        if !stale.is_empty() {
            Log::line(&format!("[state] dropped what 1.x kept about agents: {}", stale.join(", ")));
            state.save(&state.doc());
        }
        state
    }

    /// What the file says; `None`: there is none. A disk may fail for a moment, so a read that fails is tried again; what it gives and nobody can read is told
    /// at once.
    fn fields(disk: &dyn StateDisk, path: &Path, clock: &dyn Clock) -> Result<Option<Map<String, Value>>, String> {
        let since = clock.monotonic();
        let is_time_out = || clock.monotonic() - since + Self::REST.as_secs_f64() > Self::TRIED_FOR;
        let text = loop {
            match disk.read(path) {
                Ok(text) => break text,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(error) if is_time_out() => return Err(error.to_string()),
                Err(_) => clock.sleep(Self::REST),
            }
        };
        match serde_json::from_slice(&text) {
            Ok(Value::Object(fields)) => Ok(Some(fields)),
            Ok(_) => Err("it is no JSON object".to_string()),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Gives the file that did not read a name of its own beside the old one: the runs of the cells are in it, and a person may read them yet. Files put aside
    /// before stay as they are. False: it could not be, and stays where it is.
    fn is_put_aside(disk: &dyn StateDisk, path: &Path, why: &str) -> bool {
        const MOST: u32 = 1000;
        // absent-ok: the state's own path ends with a file's name.
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let place = |at: u32| path.with_file_name(if at == 1 { format!("{name}.unread") } else { format!("{name}.unread-{at}") });
        let is_free = |place: &PathBuf| place.symlink_metadata().is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
        let free = (1..=MOST).map(place).find(is_free).ok_or_else(|| io::Error::other("no name is free beside it"));
        let aside = free.and_then(|place| disk.rename(path, &place).map(|()| place));
        let rest = match &aside {
            Ok(place) => format!("it is kept as {}, and this scout starts with an empty state", place.display()),
            Err(error) => {
                format!("it could not be put aside ({error}): it stays as it is, and this run keeps its state in memory alone")
            }
        };
        Log::line(&format!("[state] {} does not read: {why} — {rest}", path.display()));
        aside.is_ok()
    }

    fn doc(&self) -> MutexGuard<'_, Map<String, Value>> {
        #[cfg(test)]
        self.holds.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.doc.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many times the document was held since the load (`holds`).
    #[cfg(test)]
    pub(crate) fn holds(&self) -> usize {
        self.holds.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Where it is kept: what stands beside it (the saved configs, the engines' logs) is found from here.
    pub fn folder(&self) -> &Path {
        // A bare name has an empty parent: the folder the scout runs in, by a name that opens.
        self.path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."))
    }

    /// The file as it is on disk, copied beside it as `<name>.<suffix>` with its own permissions — it holds the cells' start requests:
    /// the way back past a move of what it keeps. Where the copy is.
    pub fn keep_copy(&self, suffix: &str) -> std::io::Result<PathBuf> {
        let name = self.path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let copy = self.path.with_file_name(format!("{name}.{suffix}"));
        std::fs::copy(&self.path, &copy)?;
        Ok(copy)
    }

    /// Reads under the lock.
    pub fn read<T>(&self, reader: impl FnOnce(&Map<String, Value>) -> T) -> T {
        reader(&self.doc())
    }

    /// Changes under the lock, and saves.
    pub fn change<T>(&self, change: impl FnOnce(&mut Map<String, Value>) -> T) -> T {
        let mut doc = self.doc();
        let out = change(&mut doc);
        self.save(&doc);
        out
    }

    /// The same for what more than a run leans on: where the copies of models lie (#770). It is changed only when the disk has it, and will after the power is cut; else nothing is, and the answer
    /// says why. The next scout knows no more than the file says.
    pub fn settle(&self, change: impl FnOnce(&mut Map<String, Value>)) -> Result<(), AppError> {
        let refused = |why: String| {
            let at = self.path.display();
            AppError::with_status(
                format!("the scout could not write down where its models lie: {at}: {why} — nothing was changed"),
                500,
            )
        };
        if !self.is_written {
            return Err(refused("this run keeps its state in memory alone, for the file did not read".to_string()));
        }
        let mut doc = self.doc();
        let mut next = doc.clone();
        change(&mut next);
        let written = self.write(&next).and_then(|()| Self::outlives_a_cut(&self.path));
        if let Err(error) = written.and_then(|()| Self::outlives_a_cut(self.folder())) {
            // The file may hold the new one by now, and this run goes on with the old.
            self.save(&doc);
            return Err(refused(OsWords::of(&error)));
        }
        *doc = next;
        Ok(())
    }

    /// Has what lies at `at` reach the disk itself. A file system that knows no such request has no more to promise, and that is no failure.
    fn outlives_a_cut(at: &Path) -> io::Result<()> {
        match std::fs::File::open(at).and_then(|file| file.sync_all()) {
            Err(error) if matches!(error.kind(), io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput) => Ok(()),
            said => said,
        }
    }

    /// The top-level value of `key`.
    pub fn get(&self, key: &str) -> Option<Value> {
        self.read(|doc| doc.get(key).cloned())
    }

    /// 0600: the cells' start requests and launches are in it, and with them their keys. A disk that refuses, or a process with no file left, is said,
    /// and the run goes on: a save writes the whole document, so the next one that is taken makes good for those that were not.
    fn save(&self, doc: &Map<String, Value>) {
        if !self.is_written {
            return;
        }
        let outcome = self.write(doc);
        let mut refusals = self.refusals.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(words) = refusals.words(&outcome, self.clock.monotonic()) {
            Log::line(&words);
        }
    }

    fn write(&self, doc: &Map<String, Value>) -> io::Result<()> {
        let text = serde_json::to_string_pretty(doc).map_err(io::Error::other)?;
        AtomicFile::write_private(&self.path, text.as_bytes())
    }
}
