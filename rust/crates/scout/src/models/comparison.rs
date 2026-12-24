//! A copy with no mark, or with another than the library's file has now: whether the two are the same file only their bytes say. The first of
//! them tell most other files apart, so those are compared at once; the rest is read exactly once per unchanged pair, when its turn comes,
//! without staging a second copy.
use super::pair::LibraryFile;
use super::wanted::{Grace, Wanted};
use super::{ModelFetcher, Patience};
use crate::http_client::{HttpAnswer, InTurns};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Default)]
pub(super) struct Comparisons {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Default)]
struct State {
    /// One reader for both shelves, at one copy at a time.
    running: Option<Running>,
    /// What each start and each request here waits for: a comparison nobody waits for ends (issue #763).
    waiting: Vec<Version>,
    /// What was found out of each pair, for as long as this scout runs: whoever asks again goes on from there.
    found: BTreeMap<PathBuf, (Version, Likeness)>,
}

impl State {
    fn known(&self, of: &Version) -> Option<Likeness> {
        self.found.get(&of.path).filter(|(version, _)| version == of).map(|(_, likeness)| *likeness)
    }

    fn remember(&mut self, of: &Version, likeness: Likeness) {
        if self.found.len() >= 4096 {
            self.found.pop_first();
        }
        self.found.insert(of.path.clone(), (of.clone(), likeness));
    }
}

/// How far a copy and the library's file are the same.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Likeness {
    /// Every byte.
    Same,
    /// The first bytes; nobody read the rest.
    BeginsTheSame,
    Different,
}

struct Running {
    of: Version,
    /// The copy's path on its shelf, and the shelf.
    file: String,
    shelf: &'static str,
    /// How many bytes of it were compared.
    done: u64,
    /// A request left at its deadline, to ask again: the comparison goes to its end for it.
    kept: bool,
}

/// A copy here and the library's file of its name and size, each as it is now.
#[derive(PartialEq, Eq, Clone)]
struct Version {
    path: PathBuf,
    local: Value,
    file: LibraryFile,
}

impl Comparisons {
    fn inner(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is compared now, for a page to show: the copy, and how far it came. Nothing while nothing is.
    pub(super) fn progress(&self) -> Value {
        self.inner().running.as_ref().map_or_else(
            || json!({}),
            |now| json!({"file": now.file, "shelf": now.shelf, "doneBytes": now.done, "bytes": now.of.file.bytes}),
        )
    }

    fn came_to(&self, version: &Version, done: u64) {
        if let Some(running) = self.inner().running.as_mut().filter(|running| running.of == *version) {
            running.done = done;
        }
    }

    fn needs(&self, version: &Version) -> bool {
        let state = self.inner();
        state.waiting.contains(version) || state.running.as_ref().is_some_and(|running| running.kept && running.of == *version)
    }
}

/// Whoever waits for a comparison, for as long as they do.
struct Waits<'a> {
    at: &'a Comparisons,
    of: Version,
}

impl<'a> Waits<'a> {
    fn new(at: &'a Comparisons, of: Version) -> Self {
        at.inner().waiting.push(of.clone());
        Self { at, of }
    }
}

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        let mut state = self.at.inner();
        if let Some(at) = state.waiting.iter().position(|version| *version == self.of) {
            state.waiting.swap_remove(at);
        }
    }
}

pub(super) struct Comparison {
    models: Arc<ModelFetcher>,
    of: Version,
}

impl Comparison {
    /// How long a person who asked waits for the answer. The entry of the home network ends any answer after 60 seconds, and they would read
    /// an error of the network: the words come before that, and the comparison goes on without them.
    pub(super) const RPC: f64 = 45.0;
    pub(super) const START: f64 = 10800.0;
    /// How much of a copy is compared before its turn comes. A GGUF begins with its tokens, up to 16 MiB that every quant of the model shares.
    const FIRST: u64 = if cfg!(test) { 2 } else { 32 << 20 };
    /// How much of the two is read at a time.
    const PIECE: usize = if cfg!(test) { 1000 } else { 1 << 20 };

    pub(super) fn new(models: Arc<ModelFetcher>, path: PathBuf, local: Value, file: LibraryFile) -> Self {
        Self { models, of: Version { path, local, file } }
    }

    /// What is known of the pair, or what its first bytes say; `None` when that was not found out.
    pub(super) fn begun(&self, go_on: &dyn Fn() -> bool) -> Option<Likeness> {
        let known = self.models.comparisons.inner().known(&self.of);
        if known.is_some() {
            return known;
        }
        let first = self.of.file.bytes.min(Self::FIRST);
        let likeness = match self.equal(first, go_on)? {
            true if first == self.of.file.bytes => Likeness::Same,
            true => Likeness::BeginsTheSame,
            false => Likeness::Different,
        };
        self.models.comparisons.inner().remember(&self.of, likeness);
        Some(likeness)
    }

    /// Whether the two are the same to their last byte; `None` when that was not found out. A single reader for both shelves. On a slow link the
    /// HTTP caller may leave first: the reader can finish only the comparison, never an abandoned admission or deletion.
    pub(super) fn verified(self, patience: &Patience<'_>) -> Result<Option<bool>, String> {
        let shared = Arc::clone(&self.models.comparisons);
        let clock = Arc::clone(&self.models.clock);
        let waits = Waits::new(&shared, self.of.clone());
        let mut job = Some(self);
        loop {
            // Asked with nothing locked: whoever answers may lock what they keep.
            let lasts = patience.lasts(clock.as_ref());
            let mut state = shared.inner();
            if let Some(whole) = state.known(&waits.of).filter(|found| *found != Likeness::BeginsTheSame) {
                return Ok(Some(whole == Likeness::Same));
            }
            if let Err(words) = lasts {
                if let Some(running) = state.running.as_mut().filter(|running| running.of == waits.of) {
                    running.kept |= patience.is_over(clock.as_ref());
                }
                return Err(words);
            }
            if state.running.is_none() {
                let Some(check) = job.take() else { return Ok(None) };
                state.running = Some(check.running());
                if std::thread::Builder::new().name("model-comparison".into()).spawn(move || check.run()).is_err() {
                    state.running = None;
                    return Ok(None);
                }
            }
            drop(shared.ready.wait_timeout(state, Wanted::LOOK));
        }
    }

    fn running(&self) -> Running {
        let Self { models, of } = self;
        let file = of.path.strip_prefix(models.cache_dir()).unwrap_or(&of.path).display().to_string();
        Running { of: of.clone(), file, shelf: models.shelf.word, done: 0, kept: false }
    }

    fn run(self) {
        let grace = Grace::default();
        let needed = || grace.goes_on(self.models.clock.as_ref(), || self.models.comparisons.needs(&self.of));
        let same = self.equal(self.of.file.bytes, &needed);
        let shared = &self.models.comparisons;
        let mut state = shared.inner();
        if let Some(same) = same {
            state.remember(&self.of, if same { Likeness::Same } else { Likeness::Different });
        }
        state.running = None;
        shared.ready.notify_all();
    }

    /// The library's file, its first `bytes`: the whole of it, or the part that was asked for and no other.
    fn served<'a>(&self, bytes: u64, go_on: &'a dyn Fn() -> bool) -> Option<HttpAnswer<InTurns<'a>>> {
        const SILENCE: Duration = Duration::from_secs(30);
        let file = &self.of.file;
        let mut fields = self.models.token_fields();
        if bytes < file.bytes {
            fields.push(("Range", format!("bytes=0-{}", bytes - 1)));
        }
        let answer = self.models.http.get_in_turns(&file.url, &fields, Wanted::turns(SILENCE, go_on)).ok()?;
        let said = |field: &str| answer.head.headers.get(field);
        let from_its_first_byte = match answer.head.status {
            200 => said("Content-Length")? == file.bytes.to_string(),
            206 => said("Content-Range")? == format!("bytes 0-{}/{}", bytes - 1, file.bytes),
            _ => false,
        };
        (from_its_first_byte && said("X-Caravan-Source")? == file.mark).then_some(answer)
    }

    /// Whether the first `bytes` of the two are the same; `None` when that was not found out: one of them changed, or nobody waits any more.
    fn equal(&self, bytes: u64, go_on: &dyn Fn() -> bool) -> Option<bool> {
        let mut file = fs::File::open(&self.of.path).ok()?;
        if ModelFetcher::stamp(&file.metadata().ok()?)? != self.of.local {
            return None;
        }
        let mut answer = self.served(bytes, go_on)?;
        let mut source = vec![0; Self::PIECE];
        let mut local = vec![0; source.len()];
        let mut left = bytes;
        let until = self.models.clock.monotonic() + Self::START;
        while left != 0 {
            if self.models.clock.monotonic() >= until {
                return None;
            }
            let n = left.min(local.len() as u64) as usize;
            file.read_exact(local.get_mut(..n)?).ok()?;
            answer.body.read_exact(source.get_mut(..n)?).ok()?;
            if local.get(..n)? != source.get(..n)? {
                return Some(false);
            }
            left -= n as u64;
            self.models.comparisons.came_to(&self.of, bytes - left);
        }
        (ModelFetcher::stamp(&file.metadata().ok()?)? == self.of.local && ModelFetcher::identity(&self.of.path)? == self.of.local)
            .then_some(true)
    }
}
