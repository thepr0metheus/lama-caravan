//! The file of the shut answers, and the one password that is being counted over it.

use super::Refusal;
use crate::store::base::Store;
use os::clock::Clock;
#[cfg(test)]
use serde_json::{Map, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// The file of the shut answers, beside the book, and whether a password is being counted.
pub(crate) struct AnswerFile {
    pub(super) store: Store,
    counting: AtomicBool,
}

impl AnswerFile {
    pub(super) const NAME: &'static str = "nomination-answers.json";

    /// The file beside `book`, the nominations' own.
    pub(crate) fn beside(book: &Path, clock: &dyn Clock) -> Self {
        Self { store: Store::private(book.with_file_name(Self::NAME), clock), counting: AtomicBool::new(false) }
    }
}

#[cfg(test)]
impl AnswerFile {
    /// A lock made up and one shut answer of `person` to `question`, with no password counted: what a test plants that only looks at who is told.
    pub(crate) fn plant(&self, person: &str, question: &str) {
        let lock = json!({"open": net::Base64Std::encode(&[1; 32]), "shut": {"enc": "aes-256-gcm/scrypt"}});
        self.store.change(|doc| {
            *doc = Map::from_iter([("lock".to_string(), lock), ("texts".to_string(), json!({person: {question: "box"}}))])
        });
    }
}

/// The one password being counted. A count takes 32 MiB and up to a second, so a second one beside it is refused at once and waits for nothing. It is
/// over when this goes, whichever way out the request takes.
pub(super) struct Counting<'file>(&'file AtomicBool);

impl<'file> Counting<'file> {
    pub(super) fn begun(file: &'file AnswerFile) -> Result<Self, Refusal> {
        if file.counting.swap(true, Ordering::AcqRel) { Err(Refusal::Busy) } else { Ok(Self(&file.counting)) }
    }
}

impl Drop for Counting<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
