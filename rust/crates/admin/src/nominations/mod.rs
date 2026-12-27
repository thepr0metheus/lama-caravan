//! Local questions and marks. The book owns no build configuration or generated answers.
#![allow(clippy::indexing_slicing, reason = "JSON object keys, writes target validated maps")]
use crate::store::base::{CommitError, Document, Store};
use judging::Verdicts;
use rules::AppError;
use serde_json::{Value, json};
mod scores;
use scores::Scores;

pub(crate) struct Book;

impl Book {
    /// The first categories: the number of each, the site whose numbers it has, its emoji (#792), its name and its meaning.
    const START: [(&str, &str, &str, &str, &str); 12] = [
        ("all", "aa_index", "🧠", "Overall intelligence", "Includes the tasks of all other categories."),
        ("count", "critpt", "🧮", "Arithmetic", "Calculates accurately."),
        ("logic", "livebench_reasoning", "🧩", "Logic", "Draws conclusions from given conditions."),
        ("code", "livebench_coding", "💻", "Code", "Reads a program and predicts its output."),
        ("front", "arena_webdev", "🎨", "Frontend", "Builds usable pages and apps."),
        ("back", "terminal41", "⚙️", "Backend", "Writes and fixes server code."),
        ("boss", "automation", "👔", "Manager", "Plans work and assigns tasks."),
        ("review", "kodus", "🐞", "Review", "Finds bugs in existing code."),
        ("computer", "livebench_browser", "👆", "Computer use", "Uses apps and a browser."),
        ("finish", "livebench_agentic", "🏁", "Finishes tasks", "Completes multi-step tasks."),
        ("honest", "omniscience", "😇", "Avoids fabrication", "Admits when it does not know."),
        ("research", "livebench_research", "📚", "Research", "Finds information and checks sources."),
    ];

    fn initial() -> Value {
        let mut book = json!({"revision":0,"nominations":{},"tasks":{},"participants":{},"results":{},"changes":[]});
        for (order, (id, source, ..)) in Self::START.into_iter().enumerate() {
            book["nominations"][id] = json!({"id":id,"source":source,"order":order});
        }
        book
    }

    fn rows(v: &Value) -> impl Iterator<Item = &Value> + Clone {
        v.as_object().into_iter().flat_map(|o| o.values())
    }

    fn unavailable() -> AppError {
        AppError::with_status("Cannot read or save nominations", 503).said("nominationUnavailable", [] as [(&str, &str); 0])
    }

    fn load(doc: &Document, exists: bool) -> Result<Value, AppError> {
        if !exists && doc.is_empty() {
            return Ok(Self::initial());
        }
        let b = doc.get("book").ok_or_else(Self::unavailable)?;
        if !b["revision"].is_u64()
            || !b["changes"].is_array()
            || ["nominations", "tasks", "participants", "results"]
                .iter()
                .any(|k| !b[*k].is_object() || Self::rows(&b[*k]).any(|row| !row.is_object()))
        {
            return Err(Self::unavailable());
        }
        Ok(b.clone())
    }

    pub(crate) fn read(store: &Store) -> Result<Value, AppError> {
        if store.unread().is_some() {
            return Err(Self::unavailable());
        }
        let exists = store.has_file();
        store.read(|doc| Self::load(doc, exists))
    }

    pub(crate) fn edit(store: &Store, edit: impl FnOnce(&mut Value) -> Result<Value, AppError>) -> Result<Value, AppError> {
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        if store.unread().is_some() {
            return Err(Self::unavailable());
        }
        let exists = store.has_file();
        store
            .commit(
                |doc| {
                    let mut book = Self::load(doc, exists)?;
                    let answer = edit(&mut book)?;
                    doc.insert("book".into(), book);
                    Ok(answer)
                },
                |_| {},
                |_| {},
            )
            .map_err(|e| match e {
                CommitError::Rejected(error) => error,
                CommitError::Write(_) => Self::unavailable(),
            })
    }
}

mod answers;
mod builds;
mod change;
mod emoji;
mod history;
mod judged;
mod judging;
mod places;
mod spoiled;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
#[cfg(test)]
use crate::domain::author::Author;
pub(crate) use answers::{AnswerFile, Answers, Refusal};
pub(crate) use builds::Builds;
pub(crate) use change::Change;
pub(crate) use judging::{Desk, JudgeFile, Judging, Order};
pub(crate) use places::Places;
pub(crate) use spoiled::Spoiled;
pub(crate) mod checks;
mod page;
mod variant;
