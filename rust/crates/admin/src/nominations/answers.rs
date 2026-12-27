//! What the models answered, shut. Anyone in the caravan may put an answer in; only the password the owner made up takes one out.
//!
//! A mark says whether a model solved a task and stands in the book for all to read. The text of its answer stands here, in a file of its own, so that no
//! page, agent, log or copy of the settings holds it in words. The caravan has no key that opens it: the password makes one, for as long as a request lasts.

use super::{Book, Judging, Verdicts};
use crate::app::App;
use crate::store::auth::AuthStore;
use crate::store::base::{CommitError, Document, Store};
use files::Unread;
use lock::Lock;
use plumbing::Log;
use rules::AppError;
use serde_json::{Map, Value, json};
use std::collections::HashSet;

mod file;
mod lock;
mod refusal;
mod unlocked;
pub(crate) use file::AnswerFile;
use file::Counting;
pub(crate) use refusal::Refusal;
pub(super) use unlocked::Unlocked;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The answers of the models, over their file. A text goes with its task, when the owner deletes that for good, or with the password. Nothing else takes
/// one: not a task put away, which comes back with its marks, and not a new mark. A line of the file names the question and not the number alone
/// (`Book::question`): under the same number another book asks something else.
pub(crate) struct Answers<'app> {
    app: &'app App,
}

/// What the check of the models calls: the next work of #778.
impl Answers<'_> {
    /// The room for all of them, in letters of the file. The file is written whole with each answer, and the program has it in memory.
    const ROOM: usize = 32 * 1024 * 1024;

    /// Whether an answer can be kept: the password is made up, and the file is read.
    pub(crate) fn ready(&self) -> bool {
        self.held().is_ok()
    }

    /// Shuts `text`, what `person` answered to `task`, in place of what it answered before. No password is asked for. `Err` is one word: `password` while
    /// none is made up, `unread` for a file that did not read, `task` for one the book does not ask, `full` when there is no room for more, `write` for a disk
    /// that did not take it. It writes a file: not under a lock of yours.
    pub(crate) fn keep(&self, person: &str, task: &str, text: &str) -> Result<(), &'static str> {
        self.put(person, task, text).map_err(|refusal| refusal.word())
    }

    fn put(&self, person: &str, task: &str, text: &str) -> Result<(), Refusal> {
        let lock = self.held()?;
        let question = self.question(task).ok_or(Refusal::Task)?;
        let sealed = lock.boxed(Self::ANSWER, &Self::words(person, &question, text))?;
        self.save(Some(&lock), |doc| {
            Self::line(doc, Self::TEXTS, person).insert(question.clone(), json!(sealed));
            let remarks = doc.get_mut(Self::REMARKED).and_then(|list| list.get_mut(person));
            if let Some(line) = remarks.and_then(Value::as_object_mut) {
                line.shift_remove(&question);
            }
            let taken: usize = Self::rows(doc).map(|(_, _, sealed)| sealed.len()).sum();
            if taken > Self::ROOM { Err(Refusal::Full) } else { Ok(()) }
        })
    }

    /// What goes into a box: the answer, with whose it is and to what. A line of the file moved to another name does not pass for that one's.
    fn words(person: &str, question: &str, text: &str) -> Value {
        let mut said = Self::kept_of(text);
        said["person"] = json!(person);
        said["question"] = json!(question);
        said
    }
}

/// What the judges' work calls: #779.
impl Answers<'_> {
    /// How much of one answer is kept, in bytes: half from its beginning and half from its end, where a model says what it came to.
    const MOST: usize = 32 * 1024;
    /// The longest answer somebody may hand over to be kept, in bytes. Twice what is kept: enough to look like a model's that went on for too long.
    pub(super) const LONGEST: usize = 2 * Self::MOST;

    /// What is kept of `text`: `{text}`, or `{text, tail, cut}` where its middle is left out. An answer spoiled on purpose is cut by the same rule, for a judge
    /// is not to tell the two apart by their length.
    pub(super) fn kept_of(text: &str) -> Value {
        if text.len() <= Self::MOST {
            return json!({"text": text});
        }
        let (head, rest) = text.split_at(text.floor_char_boundary(Self::MOST / 2));
        let (missing, tail) = rest.split_at(rest.ceil_char_boundary(rest.len() - Self::MOST / 2));
        json!({"text": head, "tail": tail, "cut": missing.chars().count()})
    }

    /// The name of the lock there is now, and none while an answer cannot be kept. It is another one after a password was forgotten and a new one made up,
    /// and the same one after a change of the password.
    pub(crate) fn name(&self) -> Option<String> {
        self.held().ok().map(|lock| lock.name())
    }

    /// `said` shut with the same key for `purpose`, a word of the caller's own: a line for the caller's file, which `Unlocked::read` gives back for that very
    /// purpose alone. No password is asked for. Whoever keeps such lines lets them go with the password: a new one does not open them.
    pub(crate) fn shut(&self, purpose: &'static str, said: &Value) -> Result<String, Refusal> {
        self.held()?.boxed(purpose, said)
    }
}

impl<'app> Answers<'app> {
    const LOCK: &'static str = "lock";
    /// The boxes, `{participant: {question: box}}`.
    const TEXTS: &'static str = "texts";
    /// The texts whose mark somebody put anew or took back since, `{participant: {question: true}}`.
    const REMARKED: &'static str = "remarked";
    /// What a model's answer is shut for. Every other box has a purpose of its own (`shut`).
    const ANSWER: &'static str = "answer";

    pub(crate) fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn file(&self) -> &'app AnswerFile {
        &self.app.answers
    }

    /// The question the book asks under the number `task` now. None for a number it does not know, and for a book that does not read.
    fn question(&self, task: &str) -> Option<String> {
        Book::asked(&Book::read(&self.app.nominations).ok()?, task)
    }

    /// Makes up the password: a new lock, and no answer in it.
    pub(crate) fn make(&self, password: &str) -> Result<(), Refusal> {
        Self::long_enough(password)?;
        let counting = Counting::begun(self.file())?;
        if self.lock()?.is_some() {
            return Err(Refusal::Made);
        }
        let made = Lock::made(password)?;
        let saved = self.save(None, |doc| {
            *doc = Map::from_iter([(Self::LOCK.to_string(), made.json())]);
            Ok(())
        });
        drop(counting);
        saved
    }

    fn long_enough(password: &str) -> Result<(), Refusal> {
        if AuthStore::short(password) { Err(Refusal::Short) } else { Ok(()) }
    }

    /// Puts `next` in place of the password. Only the key is locked anew: the answers stay as they are.
    pub(crate) fn change(&self, password: &str, next: &str) -> Result<(), Refusal> {
        Self::long_enough(next)?;
        let counting = Counting::begun(self.file())?;
        let lock = self.held()?;
        let anew = Lock::around(&lock.key(password)?, next)?;
        let saved = self.save(Some(&lock), |doc| {
            doc.insert(Self::LOCK.to_string(), anew.json());
            Ok(())
        });
        drop(counting);
        saved
    }

    /// Lets the password go, and every text with it: nothing opens them any more. `lock` is the one the person saw (`Lock::name`): a password another window
    /// has made up since is not what they asked to forget.
    pub(crate) fn forget(&self, lock: &str) -> Result<(), Refusal> {
        let held = self.held()?;
        if held.name() != lock {
            return Err(Refusal::Made);
        }
        self.save(Some(&held), |doc| {
            doc.clear();
            Ok(())
        })
    }

    /// The lock opened by the password, for as many answers as one request needs: the count is over when this returns, and no lock is held after it.
    pub(crate) fn unlock(&self, password: &str) -> Result<Unlocked<'app>, Refusal> {
        let counting = Counting::begun(self.file())?;
        let lock = self.held()?;
        let key = lock.key(password)?;
        if !lock.marked {
            // Still within the count: a change of the password needs one too, so the lock written is the one the file holds.
            self.mark(&lock);
        }
        drop(counting);
        Ok(Unlocked { of: Self::of(self.app), name: lock.name(), key })
    }

    /// Writes down that the two halves of `lock` are a pair, as a password has just shown: from here on every reading of the file asks it. The answers open
    /// without it too, so a disk that did not take it is left for the next time.
    fn mark(&self, lock: &Lock) {
        let saved = self.save(Some(lock), |doc| {
            doc.insert(Self::LOCK.to_string(), lock.json());
            Ok(())
        });
        if let Err(refusal) = saved {
            Log::line(&format!("nominations: {} has no mark of its lock yet: {}", AnswerFile::NAME, refusal.word()));
        }
    }

    /// What a person is shown of the answers to `task`: `Unlocked::answers`, without those that wait for their judges. Until the judges are done nobody is told
    /// whose answer they read, the owner no more than anyone. The book is read last: a mark put since the page was drawn counts too, and so does a round that has
    /// closed the names again (`Judging::seen`). The texts of a round are closed whatever the mark (`Judging::closed`).
    pub(crate) fn shown(&self, password: &str, task: &str, person: Option<&str>) -> Result<Value, AppError> {
        let opened = self.unlock(password).and_then(|unlocked| unlocked.answers(task, person));
        let mut answers = opened.map_err(|refusal| refusal.told())?;
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        let (judging, now) = (Judging::of(self.app), self.app.now_whole());
        let book = judging.seen(Book::read(&self.app.nominations)?, false, now);
        let closed = judging.closed(now).texts(&book).contains(&task);
        for (whose, said) in answers.as_object_mut().into_iter().flatten() {
            if closed || Verdicts::waits(&book["results"][whose][task]) {
                if person.is_some() {
                    return Err(Refusal::Pending.told());
                }
                *said = json!({"pending": true});
            }
        }
        Ok(answers)
    }

    /// The lock, where a password is made up.
    fn held(&self) -> Result<Lock, Refusal> {
        self.lock()?.ok_or(Refusal::NoPassword)
    }

    /// The lock the file holds, none before a password is made up. A file that is not what this program writes is not read as an empty one.
    fn lock(&self) -> Result<Option<Lock>, Refusal> {
        if let Some(Unread { why, .. }) = self.file().store.unread() {
            return Err(Refusal::Unread(why));
        }
        self.file().store.read(Self::lock_in)
    }

    fn lock_in(doc: &Document) -> Result<Option<Lock>, Refusal> {
        if doc.is_empty() {
            return Ok(None);
        }
        let refused = |why: &str| Err(Refusal::Unread(why.to_string()));
        if !Self::whole(doc, Self::TEXTS, Value::is_string) || !Self::whole(doc, Self::REMARKED, Value::is_boolean) {
            return refused("its lists are not what the caravan writes there");
        }
        // absent-ok: a file with texts and no lock is refused as one whose lock is no lock.
        Lock::read(doc.get(Self::LOCK).unwrap_or(&Value::Null)).map(Some).or_else(refused)
    }

    /// Whether the list `name` is `{participant: {question: …}}` with each thing in it what `is` says, or is not there at all.
    fn whole(doc: &Document, name: &str, is: fn(&Value) -> bool) -> bool {
        let line = |said: &Value| said.as_object().is_some_and(|line| line.values().all(is));
        doc.get(name).is_none_or(|said| said.as_object().is_some_and(|rows| rows.values().all(line)))
    }

    /// What the page of `book` is told: the name of the lock, none before a password is made up, which answers are kept, `{participant: [task]}`, and how many
    /// texts there are, of a book that was here before too. No text, open or shut. A file that did not read says so in `refused`, with the words every change
    /// of it meets.
    pub(crate) fn page(&self, book: &Value) -> Value {
        let lock = match self.lock() {
            Ok(lock) => lock.map(|lock| lock.name()),
            Err(refusal) => return json!({"lock": null, "kept": {}, "refused": refusal.told().answer()}),
        };
        self.file().store.read(|doc| json!({"lock": lock, "kept": Self::kept(doc, book), "texts": Self::rows(doc).count()}))
    }

    /// Whether the pending mark has its own answer. A text left from a previous mark cannot go to the judges.
    pub(super) fn current(&self, book: &Value, person: &str, task: &str) -> bool {
        let Some(question) = Book::asked(book, task) else { return false };
        self.file().store.read(|doc| {
            doc.get(Self::TEXTS).is_some_and(|rows| rows[person][&question].is_string())
                && !Self::remarked(doc, person, &question)
        })
    }

    fn kept(doc: &Document, book: &Value) -> Value {
        let mut kept = Map::new();
        for (person, question, _) in Self::rows(doc) {
            let Some(task) = Book::number(book, question) else { continue };
            if let Value::Array(tasks) = kept.entry(person).or_insert_with(|| json!([])) {
                tasks.push(json!(task));
            }
        }
        kept.into()
    }

    /// Every answer of the file: whose it is, to what, and its box.
    fn rows(doc: &Document) -> impl Iterator<Item = (&str, &str, &str)> {
        let texts = doc.get(Self::TEXTS).and_then(Value::as_object).into_iter().flatten();
        texts.flat_map(|(person, own)| {
            let own = own.as_object().into_iter().flatten();
            own.filter_map(|(question, sealed)| Some((person.as_str(), question.as_str(), sealed.as_str()?)))
        })
    }

    /// The line of `person` in the list `name`, made where there was none.
    fn line<'doc>(doc: &'doc mut Document, name: &str, person: &str) -> &'doc mut Document {
        Store::section(Store::section(doc, name, &[person]), person, &[])
    }

    fn remarked(doc: &Document, person: &str, question: &str) -> bool {
        doc.get(Self::REMARKED).is_some_and(|list| list[person][question] == true)
    }

    /// Takes the questions in `gone` out of the file, and the lines nobody is left in.
    fn sweep(doc: &mut Document, gone: &HashSet<String>) {
        for list in [Self::TEXTS, Self::REMARKED] {
            if let Some(people) = doc.get_mut(list).and_then(Value::as_object_mut) {
                people.retain(|_, line| {
                    line.as_object_mut().is_some_and(|line| {
                        line.retain(|question, _| !gone.contains(question));
                        !line.is_empty()
                    })
                });
            }
        }
    }

    /// Brings the texts after a change of the book; `said` is what the change answered. Those of a task the book says it deleted for good go. Those whose mark
    /// the change put anew or took back stay, and say so when they are opened: they do not stand behind the mark there is now. Where the disk does not take
    /// the file the log says it, and the next write brings it all. A file that is not what this program writes stays to a byte as it is, as every other change
    /// leaves it: what a line of another shape was for nobody here can say, and there may be an answer in it.
    pub(crate) fn follow(&self, said: &Value) {
        if self.lock().is_err() {
            return;
        }
        let change = said["change"].get("id").unwrap_or(&said["revision"]);
        let Ok(book) = Book::read(&self.app.nominations) else { return };
        let gone = Book::erased(&book);
        let store = &self.file().store;
        let remarked = |doc: &Document| -> Vec<(String, String)> {
            let marked = |person: &str, question: &str| {
                Book::number(&book, question).is_some_and(|task| {
                    if let Some(pair) = said.get("checked") {
                        pair[0] == person && pair[1] == task
                    } else {
                        Book::marked(&book, change, person, task)
                    }
                })
            };
            let new = Self::rows(doc)
                .filter(|(person, question, _)| marked(person, question) && !Self::remarked(doc, person, question));
            new.map(|(person, question, _)| (person.to_string(), question.to_string())).collect()
        };
        if store.read(|doc| remarked(doc).is_empty() && !Self::rows(doc).any(|(_, question, _)| gone.contains(question))) {
            return;
        }
        store.change(|doc| {
            for (person, question) in remarked(doc) {
                Self::line(doc, Self::REMARKED, &person).insert(question, json!(true));
            }
            Self::sweep(doc, &gone);
        });
        if let Err(error) = store.keep(|_| {}) {
            Log::line(&format!("nominations: {} does not hold the last change until its next write: {error}", AnswerFile::NAME));
        }
    }

    /// One change of the file, made only over the lock it began with: a password is counted and a box is shut before the file's turn, and meanwhile another
    /// window may have forgotten the password. The texts of deleted tasks go with it: the caravan may have been stopped between the book and this file.
    fn save(&self, began: Option<&Lock>, edit: impl FnOnce(&mut Document) -> Result<(), Refusal>) -> Result<(), Refusal> {
        // absent-ok: a book that does not read names no deleted task, and no text goes.
        let gone = Book::read(&self.app.nominations).map(|book| Book::erased(&book)).unwrap_or_default();
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        let other = if began.is_some() { Refusal::NoPassword } else { Refusal::Made };
        let same = |doc: &Document| Self::lock_in(doc).is_ok_and(|held| held.map(|lock| lock.name()) == began.map(Lock::name));
        // The store takes one kind of refusal, a page's. Ours waits here for the way out.
        let mut why = None;
        let saved = self.file().store.commit(
            |doc| {
                Self::sweep(doc, &gone);
                let done = if same(doc) { edit(doc) } else { Err(other) };
                done.map_err(|refusal| why.insert(refusal).told())
            },
            |_| {},
            |()| {},
        );
        saved.map_err(|error| match (why, error) {
            (Some(refusal), _) => refusal,
            (None, CommitError::Rejected(error)) => Refusal::Write(error.message),
            (None, CommitError::Write(error)) => Refusal::Write(error.to_string()),
        })
    }
}
