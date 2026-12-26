//! The answers after the password was counted: whoever holds this reads them, and nobody else does.

use super::lock::Lock;
use super::{Answers, Refusal};
use crate::store::base::Document;
use crypto_box::SecretKey;
use serde_json::{Map, Value, json};

/// The answers with their lock opened, in the hands of one request. The key goes when this does.
pub(crate) struct Unlocked<'app> {
    pub(super) of: Answers<'app>,
    pub(super) name: String,
    pub(super) key: SecretKey,
}

/// What the judges' work calls: #779.
#[cfg(test)]
impl Unlocked<'_> {
    /// A line `Answers::shut` made for `purpose`. None for a line of another purpose or another lock, and for one somebody changed.
    pub(crate) fn read(&self, purpose: &'static str, line: &str) -> Option<Value> {
        Lock::unboxed(&self.key, purpose, line)
    }
}

impl Unlocked<'_> {
    /// What was answered to `task`, by one participant or by all: `{participant: {"text": …}}`. An answer longer than `MOST` has a `tail` too, and `cut` says how
    /// many letters are missing between the two. `remarked` is there when somebody put the mark anew since. A box that does not open, or that holds
    /// another's answer, is `{"broken": true}`. No box, no line: so it is with an answer to what another book asked under this number.
    pub(crate) fn answers(&self, task: &str, person: Option<&str>) -> Result<Value, Refusal> {
        let Some(question) = self.of.question(task) else { return Ok(json!({})) };
        let boxes = self.of.file().store.read(|doc| self.boxes(doc, &question, person))?;
        let opened = boxes.into_iter().map(|(person, sealed, remarked)| {
            let mut said = self.answer(&person, &question, &sealed);
            if remarked {
                said["remarked"] = json!(true);
            }
            (person, said)
        });
        Ok(opened.collect::<Map<_, _>>().into())
    }

    /// The boxes as they stand, of this very lock: another window may have forgotten the password after the count, and made up a new one.
    fn boxes(&self, doc: &Document, question: &str, person: Option<&str>) -> Result<Vec<(String, String, bool)>, Refusal> {
        Answers::lock_in(doc)?.filter(|lock| lock.name() == self.name).ok_or(Refusal::NoPassword)?;
        let asked = Answers::rows(doc).filter(|(whose, to, _)| *to == question && person.is_none_or(|one| one == *whose));
        Ok(asked
            .map(|(whose, _, sealed)| (whose.to_string(), sealed.to_string(), Answers::remarked(doc, whose, question)))
            .collect())
    }

    fn answer(&self, person: &str, question: &str, sealed: &str) -> Value {
        let said = Lock::unboxed(&self.key, Answers::ANSWER, sealed)
            .filter(|said| said["person"] == person && said["question"] == question);
        let Some(Value::Object(mut fields)) = said else {
            return json!({"broken": true});
        };
        fields.retain(|name, _| matches!(name.as_str(), "text" | "tail" | "cut"));
        fields.into()
    }
}
