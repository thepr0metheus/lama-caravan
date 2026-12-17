//! A legacy download has no source validator. Compare the two streams exactly once per
//! unchanged pair, without staging a second copy or writing a receipt on a preview.
use super::ModelFetcher;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

#[derive(Default)]
pub(super) struct Comparisons {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Default)]
struct State {
    running: bool,
    checked: BTreeMap<PathBuf, (Version, bool)>,
}

#[derive(PartialEq, Eq, Clone)]
struct Version {
    local: Value,
    url: String,
    source: String,
}

pub(super) struct Comparison {
    models: Arc<ModelFetcher>,
    path: PathBuf,
    version: Version,
}

impl Comparison {
    /// A controller RPC lasts 120 seconds. Leave time for planning and final probes.
    pub(super) const RPC: f64 = 60.0;
    pub(super) const START: f64 = 10800.0;

    pub(super) fn new(models: Arc<ModelFetcher>, path: PathBuf, local: Value, url: String, source: String) -> Self {
        Self { models, path, version: Version { local, url, source } }
    }

    /// A single reader for both shelves. On a slow link the HTTP caller may leave first.
    /// The reader can finish only the comparison, never an abandoned admission or deletion.
    pub(super) fn verified(self, until: f64) -> Result<bool, String> {
        let shared = Arc::clone(&self.models.comparisons);
        let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        let path = self.path.clone();
        let key = self.version.clone();
        let clock = Arc::clone(&self.models.clock);
        let mut job = Some(self);
        loop {
            if let Some((version, same)) = state.checked.get(&path)
                && *version == key
            {
                return Ok(*same);
            }
            let remaining = until - clock.monotonic();
            if remaining <= 0.0 {
                return Err("model comparison in progress, check again".into());
            };
            if !state.running {
                let Some(check) = job.take() else { return Ok(false) };
                state.running = true;
                if std::thread::Builder::new().name("model-comparison".into()).spawn(move || check.run()).is_err() {
                    state.running = false;
                    return Ok(false);
                }
            }
            let wait = Duration::from_secs_f64(remaining.min(Self::START));
            let (next, timeout) = shared.ready.wait_timeout(state, wait).unwrap_or_else(PoisonError::into_inner);
            if timeout.timed_out() {
                return Err("model comparison in progress, check again".into());
            }
            state = next;
        }
    }

    fn run(self) {
        let same = self.equal();
        let shared = &self.models.comparisons;
        let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(same) = same {
            if state.checked.len() >= 4096 {
                state.checked.pop_first();
            }
            state.checked.insert(self.path, (self.version, same));
        }
        state.running = false;
        shared.ready.notify_all();
    }

    fn equal(&self) -> Option<bool> {
        let mut file = fs::File::open(&self.path).ok()?;
        let meta = file.metadata().ok()?;
        if ModelFetcher::stamp(&meta)? != self.version.local {
            return None;
        }
        let mut answer =
            self.models.http.ask("GET", &self.version.url, &self.models.token_fields(), &[], Duration::from_secs(30)).ok()?;
        if answer.head.status != 200
            || answer.head.headers.get("X-Caravan-Source")? != self.version.source
            || answer.head.headers.get("Content-Length")?.parse::<u64>().ok()? != meta.len()
        {
            return None;
        }
        let mut source = vec![0; 1 << 20];
        let mut local = vec![0; source.len()];
        let mut left = meta.len();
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
        }
        (ModelFetcher::stamp(&file.metadata().ok()?)? == self.version.local
            && ModelFetcher::identity(&self.path)? == self.version.local)
            .then_some(true)
    }
}
