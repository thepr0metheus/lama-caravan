//! What a comment is on (issue #226): a kind of subject and the subject's permanent id, the key its feed is kept under. One kind now,
//! the engine; a model's feed joins by the owner's word as a second variant here — the store, the routes and the rights stay one.

use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::Value;

/// The kinds of subject a feed is kept on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubjectKind {
    /// An engine of the caravan, by the id of its catalog row: a registered runner's or a group of the owner's.
    Engine,
}

impl SubjectKind {
    /// Every kind, in the order a refusal names them.
    const ALL: [Self; 1] = [Self::Engine];

    /// The word a request and the stored section say the kind by.
    pub fn word(self) -> &'static str {
        match self {
            Self::Engine => "engine",
        }
    }

    /// The kind a request names, or a refusal that lists the kinds there are: nothing is guessed into a kind.
    pub fn of(word: &str) -> Result<Self, AppError> {
        let word = Coerce::strip(word);
        Self::ALL.into_iter().find(|kind| kind.word() == word).ok_or_else(|| {
            let kinds = Self::ALL.map(Self::word).join(", ");
            if word.is_empty() {
                AppError::new(format!("kind is required: one of {kinds}"))
            } else {
                AppError::new(format!("kind {word:?} is no kind of subject: one of {kinds}"))
            }
        })
    }

    /// The subject's id as this kind keeps it, or this kind's own refusal of it: an engine's id is read by the catalog's one rule.
    fn identity(self, id: &str) -> Result<String, AppError> {
        let kept = match self {
            Self::Engine => EngineCatalog::identity(id),
        };
        kept.map_err(|refused| AppError::new(format!("subject is no {} id: {}", self.word(), refused.message)))
    }

    /// Whether the caravan knows subject `id` now. A new comment goes only to a subject it knows; the kept ones are read whether it
    /// does or not, so an engine taken out of the catalog keeps its feed.
    fn knows(self, doc: &Document, registry: &RunnerRegistry, id: &str) -> Result<bool, AppError> {
        match self {
            Self::Engine => EngineCatalog::knows(doc, registry, id),
        }
    }
}

/// One subject: its kind and its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    kind: SubjectKind,
    id: String,
}

impl Subject {
    /// The subject `kind` and `id` name, each read by its own rule; the refusal says which of the two is wrong.
    pub fn of(kind: &str, id: &str) -> Result<Self, AppError> {
        let kind = SubjectKind::of(kind)?;
        let id = kind.identity(id)?;
        Ok(Self { kind, id })
    }

    /// The subject a request's body names by its `kind` and `subject` fields. A field that is not text names nothing, and is refused
    /// as missing.
    pub fn asked(body: &Value) -> Result<Self, AppError> {
        let field = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or("").to_string();
        Self::of(&field("kind"), &field("subject"))
    }

    /// Its kind.
    pub fn kind(&self) -> SubjectKind {
        self.kind
    }

    /// Its id, as its kind keeps it.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether the caravan knows it now (`SubjectKind::knows`).
    pub fn knows(&self, doc: &Document, registry: &RunnerRegistry) -> Result<bool, AppError> {
        self.kind.knows(doc, registry, &self.id)
    }

    /// How a refusal names it: `engine "vortex"`.
    pub fn named(&self) -> String {
        format!("{} {:?}", self.kind.word(), self.id)
    }
}
