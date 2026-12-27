//! The cards the page's models are named by (#776). They are read behind the page, before its sources, and kept in memory as the scores are:
//! the page's answer looks at what is kept and waits for nobody. What came outlives the controller (`kept.rs`).
//!
//! A silent hub costs the sources one pass at the most (`Pace`), whatever the number of the models. A card that did not come is no card
//! without a label: only a successful read establishes a name, and retries respect the failure pause. A page that is not there, or is closed to the
//! caravan's token, is the hub's answer: it stands as long as a card does (#787).

use super::attempt::Attempt;
use super::kept::KeptReadings;
use super::naming::Naming;
use super::ours::OurModel;
use crate::app::App;
use crate::models::hf::{CardBase, HubBrowser};
use crate::models::hub::HubAccess;
use plumbing::Log;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What a card said the last time it came.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Said {
    /// Its word of the model's base.
    pub base: CardBase,
    /// When it came.
    pub at: f64,
    /// The day it was last asked for, whatever came of that (`Said::day`).
    pub asked: f64,
}

impl Said {
    /// The day of `at`, counted from 1970.
    pub fn day(at: f64) -> f64 {
        (at / 86400.0).floor()
    }
}

/// The hub asked for a card.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Question {
    /// The last time, and what came of it.
    pub last: Attempt,
    /// It is out: nobody knows yet what comes of it.
    pub out: bool,
}

/// One card as last read.
#[derive(Default)]
struct KeptCard {
    /// A failure does not take it away.
    said: Option<Said>,
    question: Question,
}

/// The cards kept, by their repositories. The lock is held for a look and for a word put down, never while the hub is asked.
#[derive(Default)]
pub struct CardMemory {
    kept: Mutex<HashMap<String, KeptCard>>,
}

impl CardMemory {
    fn held(&self) -> MutexGuard<'_, HashMap<String, KeptCard>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What each card said, of those that came.
    pub(super) fn said(&self) -> HashMap<String, CardBase> {
        self.held().iter().filter_map(|(repo, card)| Some((repo.clone(), card.said.as_ref()?.base.clone()))).collect()
    }

    /// How it stands with the question for each card that was asked for and never came. One that did come back brought the word that there is no page.
    pub(super) fn unsaid(&self) -> HashMap<String, Question> {
        self.held().iter().filter(|(_, card)| card.said.is_none()).map(|(repo, card)| (repo.clone(), card.question)).collect()
    }

    /// What those that came said and when, in the order of their repositories.
    pub(super) fn dated(&self) -> BTreeMap<String, Said> {
        self.held().iter().filter_map(|(repo, card)| Some((repo.clone(), card.said.clone()?))).collect()
    }

    /// Puts down what cards said to the controller before this one, before this one asks for any.
    pub(super) fn recall(&self, cards: BTreeMap<String, Said>) {
        let kept = |said: Said| KeptCard { question: Question { last: Attempt::Came(said.at), out: false }, said: Some(said) };
        self.held().extend(cards.into_iter().map(|(repo, said)| (repo, kept(said))));
    }

    /// Those of `repos` whose last time is as `wanted` says, each once.
    fn those(&self, repos: impl IntoIterator<Item = String>, wanted: impl Fn(Attempt) -> bool) -> BTreeSet<String> {
        let held = self.held();
        repos.into_iter().filter(|repo| wanted(held.get(repo).map_or(Attempt::Never, |card| card.question.last))).collect()
    }

    /// The hub is asked for `repo` now. Until it comes it did not.
    fn asks(&self, repo: &str, now: f64) {
        let mut held = self.held();
        let card = held.entry(repo.to_string()).or_default();
        card.question = Question { last: Attempt::Failed(now), out: true };
        if let Some(said) = &mut card.said {
            said.asked = Said::day(now);
        }
    }

    /// The question came back with no card.
    fn failed(&self, repo: &str) {
        if let Some(card) = self.held().get_mut(repo) {
            card.question.out = false;
        }
    }

    /// The question came back with the hub's word that it has no such page, or keeps it closed for the token it was asked with. That of a question
    /// `forget` has put away since is nobody's.
    fn no_page(&self, repo: &str, now: f64) {
        if let Some(card) = self.held().get_mut(repo).filter(|card| card.question.out) {
            card.question = Question { last: Attempt::Came(now), out: false };
        }
    }

    /// The caravan has another token for the hub, which may show it what the one before was not shown: whatever did not come is asked for again at once.
    pub(crate) fn forget(&self) {
        for card in self.held().values_mut().filter(|card| card.said.is_none()) {
            card.question = Question::default();
        }
    }

    fn came(&self, repo: &str, base: CardBase, now: f64) {
        let said = Some(Said { base, at: now, asked: Said::day(now) });
        self.held().insert(repo.to_string(), KeptCard { said, question: Question { last: Attempt::Came(now), out: false } });
    }
}

/// How long the hub is waited for.
#[derive(Clone, Copy)]
pub(super) struct Pace {
    /// One question.
    pub question: Duration,
    /// All of them: what the sources wait at the most.
    pub pass: Duration,
}

impl Pace {
    /// The caravan's own.
    pub const OWN: Self = Self { question: Duration::from_secs(12), pass: Duration::from_secs(30) };
}

/// One reading of the cards.
pub(super) struct CardPass<'app> {
    /// The controller.
    pub app: &'app Arc<App>,
    /// How long it may take.
    pub pace: Pace,
}

impl CardPass<'_> {
    /// How many questions are out at once.
    const AT_ONCE: usize = 8;

    /// The cards the names of `models` are read from, as far as those that came lead.
    fn looked_for(app: &App, models: &[OurModel]) -> Vec<String> {
        let cards = app.bench_page.cards.said();
        let naming = Naming { memory: &app.bench, cards: &cards };
        models.iter().flat_map(|model| model.way(&naming).cards).collect()
    }

    /// Whether a page that opens has cards read: one that a name waits for was never read, no longer stands, or did not come a while ago.
    pub fn due(app: &App, models: &[OurModel], now: f64) -> bool {
        let looked_for = Self::looked_for(app, models);
        !app.bench_page.cards.those(looked_for, |tried| tried.due(now)).is_empty()
    }

    /// Asks for every card the names of `models` wait for and that no longer stands: the folders' own first, then those of the bases they
    /// name. Ends when nothing is waited for, or with the pass's time.
    pub fn read(&self, models: &[OurModel]) {
        let (app, clock) = (self.app, &self.app.clock);
        let until = clock.monotonic() + self.pace.pass.as_secs_f64();
        let mut asked = BTreeSet::new();
        let mut silence = None;
        while clock.monotonic() < until {
            let now = app.now();
            let mut wanted = app.bench_page.cards.those(Self::looked_for(app, models), |tried| tried.due(now));
            wanted.retain(|repo| !asked.contains(repo));
            if wanted.is_empty() {
                break;
            }
            asked.extend(wanted.iter().cloned());
            silence = self.ask(wanted, until).or(silence);
        }
        if let Some(words) = silence {
            Log::line(&format!("benchmarks page: a model's card did not come: {words}"));
        }
    }

    /// Asks the hub for `repos`, `AT_ONCE` at a time, and waits for the answers until `until`; gives the words of a card that did not come.
    /// A question that lasts longer is left behind: what it brings is put down when it comes, and nobody waits for it.
    fn ask(&self, repos: BTreeSet<String>, until: f64) -> Option<String> {
        let clock = &self.app.clock;
        let (tell, heard) = channel();
        let workers = Self::AT_ONCE.min(repos.len());
        let queue = Arc::new(Mutex::new(repos.into_iter()));
        for _ in 0..workers {
            let (app, queue, tell, question) = (Arc::clone(self.app), Arc::clone(&queue), tell.clone(), self.pace.question);
            let work = move || Self::work(&app, &queue, &tell, question, until);
            if let Err(error) = std::thread::Builder::new().name("bench-card-read".to_string()).spawn(work) {
                Log::line(&format!("benchmarks page: a reader of cards did not start: {error}"));
            }
        }
        drop(tell);
        let mut silence = None;
        // The channel closes when the last worker is done.
        while let Ok(words) = heard.recv_timeout(Duration::from_secs_f64((until - clock.monotonic()).max(0.0))) {
            silence = Some(words);
        }
        silence
    }

    /// One worker: the next repository, until none is left or the pass's time is over.
    fn work(app: &App, queue: &Mutex<impl Iterator<Item = String>>, tell: &Sender<String>, question: Duration, until: f64) {
        loop {
            let left = until - app.clock.monotonic();
            if left <= 0.0 {
                return;
            }
            let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
            let Some(repo) = next else {
                return;
            };
            let cards = &app.bench_page.cards;
            cards.asks(&repo, app.now());
            match HubBrowser::of(app).card_base(&repo, question.min(Duration::from_secs_f64(left))) {
                Ok(said) => {
                    cards.came(&repo, said, app.now());
                    // The pass is over and writes no more: a card that comes late is written by whoever brought it.
                    if app.clock.monotonic() >= until {
                        KeptReadings::of(app).save();
                    }
                }
                Err(error) => {
                    if HubAccess::no_page(&error) {
                        cards.no_page(&repo, app.now());
                    } else {
                        cards.failed(&repo);
                    }
                    // The pass is over and hears no more: the words are nobody's then.
                    drop(tell.send(format!("{repo}: {error}")));
                }
            }
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
