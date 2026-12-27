//! Judges for the answers nothing can be compared with: a tale, a review of code, the look of a page (#779). Several agents score them, and none of them knows
//! whose an answer is.
//!
//! The owner opens the answers with the password and deals them (`dealing`): each judge gets a key of its own, and the same answers under numbers in an order
//! of its own. What a judge has to say comes in by that key (`desk`). Until the last of them is done nobody reads a score or learns whose a number is, neither
//! the owner nor whoever holds the file: both stand in it shut with the lock of the answers. At the end the password opens them (`opening`), and the book gets
//! the scores.
//!
//! No lock is held over another here but one: what a change needs of the book or of the answers is read before it. The one is the turn of a deal, and of who takes
//! answers out of the book meanwhile (`Judging::turn`): it comes before any of the others.

use super::{Answers, Book, Change, Refusal, Spoiled};
use crate::app::App;
use crate::domain::author::Author;
use crate::store::base::{CommitError, Document, Store};
use deck::Decks;
use files::Unread;
use os::clock::Clock;
use plumbing::{Log, Ticking};
use refused::Refused;
use round::{Round, State};
use rules::AppError;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

mod brief;
mod chance;
mod closed;
mod dealing;
mod deck;
mod desk;
mod key;
mod names;
mod opening;
mod origin;
mod refused;
mod round;
mod unnamed;
mod verdicts;

use dealing::Kind;
pub(crate) use dealing::Order;
pub(crate) use desk::Desk;
pub(super) use opening::Judged;
#[cfg(test)]
pub(super) use opening::Scored;
pub(super) use unnamed::Unnamed;
pub(super) use verdicts::Verdicts;

/// The file of the rounds, beside the book, and the folder of what their judges read.
pub(crate) struct JudgeFile {
    store: Store,
    decks: Decks,
    /// Whose turn it is (`Judging::turn`).
    turn: Mutex<()>,
}

impl JudgeFile {
    const NAME: &'static str = "nomination-judging.json";
    const DECKS: &'static str = "nomination-judging";

    /// The file beside `book`, the nominations' own.
    pub(crate) fn beside(book: &Path, clock: &dyn Clock) -> Self {
        let decks = Decks::at(book.with_file_name(Self::DECKS));
        Self { store: Store::private(book.with_file_name(Self::NAME), clock), decks, turn: Mutex::default() }
    }
}

#[cfg(test)]
impl JudgeFile {
    /// `round` as the only one of the file: what a test plants that only looks at who is told.
    pub(crate) fn plant(&self, round: Value) {
        let doc = Map::from_iter([("last".to_string(), json!(1)), ("rounds".to_string(), json!([round]))]);
        self.store.change(|held| *held = doc);
    }
}

/// The rounds in the hands of one change.
struct Held {
    /// The number of the last round given. No number is given twice: a score in the book says by it which round it is of.
    last: u64,
    rounds: Vec<Value>,
}

impl Held {
    /// Takes `round` in under the next number, and tells the number.
    fn add(&mut self, mut round: Value) -> u64 {
        self.last += 1;
        round["id"] = json!(self.last);
        self.rounds.push(round);
        self.last
    }
}

/// The rounds of judging, over their file.
pub(crate) struct Judging<'app> {
    app: &'app App,
}

impl<'app> Judging<'app> {
    const ROUNDS: &'static str = "rounds";
    const LAST: &'static str = "last";

    pub(crate) fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn file(&self) -> &'app JudgeFile {
        &self.app.judging
    }

    /// The turn of who deals answers to judges, or takes them out of the book: an undo, or a deletion (#793). A deal reads the book, makes a round up of what it found, and
    /// writes that into another file. An answer that left the book in between would be judged for nothing: the undo saw no round yet, and the round saw no undo.
    pub(crate) fn turn(&self) -> MutexGuard<'app, ()> {
        #[cfg(test)]
        {
            crate::tests::DocumentHeld::forbid("JudgeFile.turn");
            crate::tests::Meanwhile::comes();
        }
        self.file().turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The lock the answers have now. A round of another one is over for good: its password is forgotten, and nothing opens what it holds.
    fn lock(&self) -> Option<String> {
        Answers::of(self.app).name()
    }

    /// The rounds a document holds, none where it is not what this program writes: such a file is not read as an empty one.
    fn rows(doc: &Document) -> Option<&[Value]> {
        match doc.get(Self::ROUNDS) {
            None => doc.is_empty().then_some(&[]),
            Some(rounds) => rounds.as_array().filter(|rows| rows.iter().all(Round::whole)).map(Vec::as_slice),
        }
    }

    /// Why nobody can tell the rounds now: their file did not read, or that of the answers, on whose lock every round hangs. None when both did.
    fn unread(&self) -> Option<AppError> {
        if let Some(Unread { why, .. }) = self.file().store.unread() {
            return Some(Refused::Unread(why).told());
        }
        let answers = Answers::of(self.app);
        if answers.name().is_some() {
            return None;
        }
        // A file without a password has no name of a lock, and one that did not read has none either: the page tells the two apart.
        let why = answers.page(&Value::Null)["refused"]["params"]["why"].take();
        why.as_str().map(|why| Refusal::Unread(why.to_string()).told())
    }

    /// A look at the rounds of the lock that is now.
    fn look<R>(&self, look: impl FnOnce(&[Round<'_>]) -> R) -> Result<R, AppError> {
        if let Some(refused) = self.unread() {
            return Err(refused);
        }
        let lock = self.lock();
        let seen = |doc: &Document| {
            let rounds =
                Self::rows(doc)?.iter().map(Round).filter(|round| lock.as_deref().is_some_and(|lock| round.is_under(lock)));
            Some(look(&rounds.collect::<Vec<_>>()))
        };
        self.file().store.read(seen).ok_or_else(|| Refused::Unread("it holds no rounds of judging".to_string()).told())
    }

    /// One change of the rounds, on the disk before this returns. Whatever it is about, it leaves nothing behind that nobody may use any more: neither the
    /// key of a judge whose time is over, nor a round of a password that is forgotten, nor the answers of a round all judges are done with.
    fn change<R>(&self, now: i64, edit: impl FnOnce(&mut Held) -> Result<R, AppError>) -> Result<R, AppError> {
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        if let Some(refused) = self.unread() {
            return Err(refused);
        }
        let lock = self.lock();
        let edited = |doc: &mut Document| {
            let rows = Self::rows(doc).ok_or_else(|| Refused::Unread("it holds no rounds of judging".to_string()).told())?;
            let rounds = rows.iter().filter(|round| lock.as_deref().is_some_and(|lock| Round(round).is_under(lock)));
            // absent-ok: a file without the number has no round yet, and the first is 1.
            let last = doc.get(Self::LAST).and_then(Value::as_u64).unwrap_or(0);
            let mut held = Held { last, rounds: rounds.cloned().collect() };
            let done = edit(&mut held)?;
            for round in &mut held.rounds {
                Round::tidy(round, now);
            }
            *doc = Map::from_iter([
                (Self::LAST.to_string(), json!(held.last)),
                (Self::ROUNDS.to_string(), Value::Array(held.rounds)),
            ]);
            Ok(done)
        };
        let saved = self.file().store.commit(edited, |_| {}, |_| {});
        let done = saved.map_err(|error| match error {
            CommitError::Rejected(error) => error,
            CommitError::Write(why) => Refused::Write(why.to_string()).told(),
        })?;
        self.sweep_decks(now);
        Ok(done)
    }

    /// The files of the answers nobody has to read any more, gone from the disk.
    fn sweep_decks(&self, now: i64) {
        self.file().decks.sweep(|| {
            let on = |rounds: &[Round<'_>]| rounds.iter().filter(|round| round.state(now) == State::On).map(Round::id).collect();
            self.look(on).ok()
        });
    }

    /// Once a minute what time alone has ended is taken from the disk.
    pub(crate) fn watch(app: &Arc<App>) {
        let app = Arc::clone(app);
        Ticking::in_background("judges", Duration::from_secs(60), move || {
            if let Err(refused) = Judging::of(&app).sweep(app.now_whole()) {
                Log::line(&format!("nominations: the keys that are over stay in {}: {}", JudgeFile::NAME, refused.message));
            }
        });
    }

    /// Takes away the keys of judges who were not done within their day. A file that did not read is said where the page is drawn, not here every minute.
    pub(crate) fn sweep(&self, now: i64) -> Result<(), AppError> {
        if self.unread().is_some() {
            return Ok(());
        }
        if self.look(|rounds| rounds.iter().any(|round| round.stale(now)))? {
            self.change(now, |_| Ok(()))?;
        }
        Ok(())
    }

    /// Refuses where the rounds or the book do not read, and so could not hear of a forgotten password. Asked before the texts go: nothing brings them back.
    pub(crate) fn hears(&self) -> Result<(), AppError> {
        Book::read(&self.app.nominations)?;
        self.look(|_| ())
    }

    /// Lets every round go with a forgotten password, and with them the marks that waited for judges: there is no answer behind them any more, so the models
    /// are to be asked again. The answers somebody spoiled on purpose go too, for they were shut with the same lock.
    pub(crate) fn forgotten(&self, by: Author<'_>, now: i64) -> Result<(), AppError> {
        self.change(now, |_| Ok(()))?;
        Book::edit(&self.app.nominations, |book| Change::unanswered(book, by, now)).map(drop)
    }

    /// The tasks whose names a round has closed again: their scores are not told until its judges are done. `None` where the file did not read, and then
    /// nobody can say which these are.
    fn shut(&self, book: &Value, now: i64) -> Option<BTreeSet<String>> {
        let tasks = |rounds: &[Round<'_>]| {
            rounds.iter().filter(|round| round.shuts(now)).flat_map(|round| round.tasks(book)).map(str::to_string).collect()
        };
        self.look(tasks).ok()
    }

    /// The book as its readers see it: with the judges' scores made into marks. An agent is told the mark alone: it may be a judge tomorrow, and a judge knows
    /// no other's score.
    pub(crate) fn seen(&self, mut book: Value, agent: bool, now: i64) -> Value {
        let shut = self.shut(&book, now);
        let mut results = Verdicts::applied(&book["results"], |task| shut.as_ref().is_none_or(|shut| shut.contains(task)));
        if agent {
            Verdicts::bare(&mut results);
        }
        book["results"] = results;
        book
    }

    /// What a page says of the judges, by category: how many answers wait, how the round goes and whether there are names to open. The owner (`whole`) is told
    /// besides what each kind of round would deal, the spoiled answers among them, who the judges are, and the tasks whose texts a round holds closed; a viewer
    /// hears of none of it. No score is in it, and no name of a participant.
    pub(crate) fn page(&self, book: &Value, seen: &Value, people: &Value, whole: bool, now: i64) -> Value {
        let (texts, lock) = (Answers::of(self.app), self.lock());
        let mut told = Map::new();
        for (id, _) in book["nominations"].as_object().into_iter().flatten().filter(|(id, _)| *id != "all") {
            let answers = Waiting { book, seen, people, texts: &texts, lock: lock.as_deref(), category: id };
            let line = answers.told(whole);
            if !line.is_empty() {
                told.insert(id.clone(), Value::Object(line));
            }
        }
        let lines = |rounds: &[Round<'_>]| {
            let own = rounds.iter().filter(|round| round.is_of(book));
            own.map(|round| (round.nomination().to_string(), round.told(whole, now))).collect::<Vec<_>>()
        };
        let mut page = match self.look(lines) {
            Err(refused) => json!({"refused": refused.answer()}),
            Ok(rounds) => {
                for (id, (field, line)) in rounds {
                    if let Value::Object(fields) = told.entry(id).or_insert_with(|| json!({})) {
                        fields.insert(field.to_string(), line);
                    }
                }
                json!({"of": told})
            }
        };
        let closed = if whole { self.closed(now).texts(book) } else { Vec::new() };
        if !closed.is_empty() {
            page["closed"] = json!(closed);
        }
        page
    }
}

/// The answers of one category, counted for whoever chooses the judges.
struct Waiting<'page> {
    book: &'page Value,
    seen: &'page Value,
    people: &'page Value,
    texts: &'page Answers<'page>,
    /// The lock of the answers now, none while there is no password.
    lock: Option<&'page str>,
    category: &'page str,
}

/// What a round of one kind would find among them.
#[derive(Default)]
struct Found {
    /// The models' answers it would deal, and the spoiled ones beside them.
    answers: usize,
    spoiled: usize,
    /// How many it is about and cannot deal: their texts are gone, or are of the mark before.
    lost: usize,
    /// How many have scores of an earlier round and are not dealt, for one of these reasons or because the participant is hidden. Where all is judged anew the
    /// old scores go, and these answers get no new ones.
    stripped: usize,
}

impl Waiting<'_> {
    fn found(&self, kind: Kind) -> Found {
        let mut found = Found::default();
        for task in Book::rows(&self.book["tasks"]).filter(|task| Kind::asks(task, self.category)) {
            let Some(id) = task["id"].as_str() else { continue };
            let marks = || self.book["results"].as_object().into_iter().flatten().map(|(person, marks)| (person, &marks[id]));
            let people = marks().filter(|(person, mark)| {
                Kind::shown(&self.people[*person]) && kind.takes(mark, &self.seen["results"][*person][id])
            });
            let (with, without): (Vec<_>, Vec<_>) = people.partition(|(person, _)| self.texts.current(self.book, person, id));
            found.lost += without.len();
            // A task nobody can be asked about stays out of the round, and its scores stay as they are.
            if !with.is_empty() {
                found.answers += with.len();
                found.spoiled += Spoiled::boxes(task, self.lock).count();
                let scored = marks().filter(|(_, mark)| mark["said"].as_array().is_some_and(|said| !said.is_empty()));
                found.stripped += scored.filter(|(person, _)| !with.iter().any(|(one, _)| one == person)).count();
            }
        }
        found
    }

    fn told(&self, whole: bool) -> Map<String, Value> {
        let Found { answers: waiting, lost, .. } = self.found(Kind::Waiting);
        let mut line = Map::new();
        for (field, count) in [("waiting", waiting), ("lost", lost)].into_iter().filter(|(_, count)| *count > 0) {
            line.insert(field.to_string(), json!(count));
        }
        if whole {
            let mut deals = Map::new();
            for kind in [Kind::Waiting, Kind::Again, Kind::More] {
                let Found { answers, spoiled, stripped, .. } = self.found(kind);
                if answers == 0 {
                    continue;
                }
                let mut deal = json!({"answers": answers, "spoiled": spoiled});
                if kind == Kind::Again && stripped > 0 {
                    deal["stripped"] = json!(stripped);
                }
                deals.insert(kind.word().to_string(), deal);
            }
            if !deals.is_empty() {
                line.insert("deals".to_string(), Value::Object(deals));
            }
        }
        line
    }
}
