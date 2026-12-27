//! What one program knows of the accounts' sign-ins and the document does not say: a new one that could not be written yet, why an asker was refused lately,
//! and which renewals came to nothing. Nothing of it outlives the program, and no other program sees it. The others see that the account's lock is held.

use super::sign_in::SignIn;
use os::FileLock;
use rules::Coerce;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Why a sign-in is not renewed. Its provider was not asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obstacle {
    /// A new one could not be kept, and why.
    NoRoom(String),
    /// Its turn is another's: somebody asks for a new one now, or holds one that cannot be written.
    Held,
}

impl fmt::Display for Obstacle {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRoom(why) => write!(to, "there is nowhere to keep a new one ({why})"),
            Self::Held => {
                to.write_str("it is being renewed in another place of the caravan, or a new one waits there to be written")
            }
        }
    }
}

/// A new sign-in that is not in the document yet.
#[derive(Debug, Clone)]
pub(super) struct Unsaved {
    pub(super) given: SignIn,
    /// The one it follows, which its provider has spent. While the document holds that one, `given` is the one to go by.
    pub(super) spent: SignIn,
}

impl Unsaved {
    /// Puts it into an account's entry of the document in the place of the one it follows. Whether that one was there: another sign-in stays.
    pub(super) fn put_into(&self, entry: &mut Value) -> bool {
        if !SignIn::of(Some(entry)).is(&self.spent) {
            return false;
        }
        Coerce::put(entry, "oauth", Value::Object(self.given.clone().into_fields()));
        true
    }
}

/// The same with the account's lock: while it waits here, no other program asks the provider with the spent one.
#[derive(Debug)]
struct Waiting {
    unsaved: Unsaved,
    _turn: FileLock,
}

/// Why askers of an account are refused, and when they are refused for it at once.
#[derive(Debug)]
struct Refusal {
    why: Obstacle,
    seconds: Range<i64>,
}

/// The renewals of an account whose provider was asked and gave no new sign-in.
#[derive(Debug)]
struct Failures {
    count: u64,
    /// Why the last one came to nothing.
    kind: io::ErrorKind,
    words: String,
}

#[derive(Debug, Default)]
struct Book {
    waiting: BTreeMap<String, Waiting>,
    refused: BTreeMap<String, Refusal>,
    failed: BTreeMap<String, Failures>,
}

/// The memory of one program. Its lock is held for a look or a note, never over a file or a question.
#[derive(Debug, Default)]
pub(super) struct Memory {
    book: Mutex<Book>,
}

impl Memory {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The new sign-in of `account` that waits to be written.
    pub(super) fn unsaved(&self, account: &str) -> Option<Unsaved> {
        self.book().waiting.get(account).map(|waiting| waiting.unsaved.clone())
    }

    /// All that wait, by their accounts.
    pub(super) fn all_unsaved(&self) -> Vec<(String, Unsaved)> {
        self.book().waiting.iter().map(|(account, waiting)| (account.clone(), waiting.unsaved.clone())).collect()
    }

    /// Keeps `unsaved` until it is written, and the account's lock with it.
    pub(super) fn keep(&self, account: &str, unsaved: Unsaved, turn: FileLock) {
        self.book().waiting.insert(account.to_string(), Waiting { unsaved, _turn: turn });
    }

    /// Lets `given` of `account` go, and the lock with it. Whether it was here: of two who let it go at once the first did.
    pub(super) fn let_go(&self, account: &str, given: &SignIn) -> bool {
        let mut book = self.book();
        let is_it = book.waiting.get(account).is_some_and(|waiting| waiting.unsaved.given.is(given));
        let gone = if is_it { book.waiting.remove(account) } else { None };
        drop(book);
        gone.is_some()
    }

    /// Notes that an asker of `account` was refused because of `why`, and in which seconds the next one is refused at once. Whether that is news.
    pub(super) fn refuse(&self, account: &str, why: Obstacle, seconds: Range<i64>) -> bool {
        let before = self.book().refused.insert(account.to_string(), Refusal { why: why.clone(), seconds });
        before.is_none_or(|before| before.why != why)
    }

    /// Why an asker of `account` is refused at once at `now`.
    pub(super) fn refusal(&self, account: &str, now: i64) -> Option<Obstacle> {
        self.book().refused.get(account).filter(|refusal| refusal.seconds.contains(&now)).map(|refusal| refusal.why.clone())
    }

    /// Notes that the provider of `account` was asked and gave no new sign-in, and `why`.
    pub(super) fn fail(&self, account: &str, why: &io::Error) {
        let mut book = self.book();
        // absent-ok: the first of an account's failures follows none.
        let count = book.failed.get(account).map_or(0, |failed| failed.count) + 1;
        book.failed.insert(account.to_string(), Failures { count, kind: why.kind(), words: why.to_string() });
    }

    /// How many renewals of `account` came to nothing until now: what `failed_since` is asked by.
    pub(super) fn failures(&self, account: &str) -> u64 {
        // absent-ok: an account nobody noted a failure of has none.
        self.book().failed.get(account).map_or(0, |failed| failed.count)
    }

    /// Why the last renewal of `account` came to nothing, where there was one after the first `count`.
    pub(super) fn failed_since(&self, account: &str, count: u64) -> Option<io::Error> {
        let book = self.book();
        let failed = book.failed.get(account).filter(|failed| failed.count > count)?;
        Some(io::Error::new(failed.kind, failed.words.clone()))
    }

    /// Notes that `account` has a sign-in that needs no renewal. Whether askers of it had been refused.
    pub(super) fn is_well(&self, account: &str) -> bool {
        self.book().refused.remove(account).is_some()
    }
}
