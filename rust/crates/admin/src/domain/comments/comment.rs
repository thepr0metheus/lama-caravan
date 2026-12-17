//! One comment of a feed (issue #226) as the controller keeps it: who wrote it and when, its words, what it is about beside its
//! subject, and whether it is pinned. A kept comment is read strictly: one this version cannot read whole is refused, never rewritten
//! without what it did not know.

use crate::models::notes::ModelNotes;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// A comment's id: `cmt-` and eight hex digits, of the system's randomness, drawn by whoever makes the comment.
pub struct CommentId;

impl CommentId {
    const LEAD: &'static str = "cmt-";
    const DIGITS: usize = 8;

    /// A new id of the first four of `random`'s bytes; `None` for fewer than four. The caller draws the bytes, and draws again for an
    /// id its feed already holds.
    pub fn fresh(random: &[u8]) -> Option<String> {
        let four = random.get(..4)?;
        Some(four.iter().fold(String::from(Self::LEAD), |mut id, byte| {
            id.push_str(&format!("{byte:02x}"));
            id
        }))
    }

    /// Whether `said` is a comment's id as `fresh` makes one.
    pub fn is_one(said: &str) -> bool {
        said.strip_prefix(Self::LEAD).is_some_and(|hex| {
            hex.len() == Self::DIGITS && hex.chars().all(|letter| letter.is_ascii_digit() || ('a'..='f').contains(&letter))
        })
    }
}

/// What a body says of one label: nothing, that it goes, or its text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stated {
    Unsaid,
    Cleared,
    Said(String),
}

/// What a request's body says of a comment's labels, read before anything is looked up, so a label it cannot take refuses the request
/// before the feed is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelsAsked {
    each: Vec<(&'static str, Stated)>,
}

impl LabelsAsked {
    /// The labels `body` says, or the refusal of the first it cannot take.
    pub fn of(body: &Value) -> Result<Self, AppError> {
        let each = CommentLabels::NAMES
            .into_iter()
            .map(|name| CommentLabels::stated(name, body.get(name)).map(|stated| (name, stated)))
            .collect::<Result<_, _>>()?;
        Ok(Self { each })
    }

    /// Whether it says any label at all, a text or that it goes.
    pub fn says_any(&self) -> bool {
        self.each.iter().any(|(_, stated)| *stated != Stated::Unsaid)
    }
}

/// What a comment is about beside its subject (issue #226): «about version N», «about machine X». The page it is written from says
/// them; each is one short line, and a label not said is no key, never an empty text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommentLabels {
    said: Vec<(&'static str, String)>,
}

impl CommentLabels {
    /// The labels there are, in the order a comment says them: the version of the subject it is about, and the machine, by the id the
    /// board knows it by.
    pub const NAMES: [&'static str; 2] = ["version", "machine"];
    /// A label's longest text, in characters: a tag, a commit, a machine's id — one line, not a sentence.
    pub const LIMIT: usize = 80;

    /// A label's one reading rule: text, stripped, one line and bounded. Null or nothing says nothing, "" says it goes; anything but
    /// text is a refusal, not a guess.
    fn stated(name: &'static str, value: Option<&Value>) -> Result<Stated, AppError> {
        let text = match value {
            None | Some(Value::Null) => return Ok(Stated::Unsaid),
            Some(Value::String(text)) => Coerce::strip(text),
            Some(_) => return Err(AppError::new(format!("{name} must be text"))),
        };
        if text.is_empty() {
            return Ok(Stated::Cleared);
        }
        if text.chars().count() > Self::LIMIT || text.chars().any(char::is_control) {
            return Err(AppError::new(format!("{name} must be one line of at most {} characters", Self::LIMIT)));
        }
        Ok(Stated::Said(text.to_string()))
    }

    /// These labels with what a body says laid over them: a label it does not say stays, one it clears goes, a text replaces it. A new
    /// comment's labels are what its body says over none.
    pub fn with(&self, asked: &LabelsAsked) -> Self {
        let said = asked
            .each
            .iter()
            .filter_map(|(name, stated)| match stated {
                Stated::Unsaid => self.get(name).map(|text| (*name, text.to_string())),
                Stated::Cleared => None,
                Stated::Said(text) => Some((*name, text.clone())),
            })
            .collect();
        Self { said }
    }

    /// The text of label `name`, when the comment has it.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.said.iter().find(|(said, _)| *said == name).map(|(_, text)| text.as_str())
    }

    /// The labels a kept comment holds, read strictly: each is the clean line its reading rule keeps.
    fn kept(fields: &Map<String, Value>) -> Result<Self, AppError> {
        let mut said = Vec::new();
        for name in Self::NAMES {
            let Some(value) = fields.get(name) else {
                continue;
            };
            match Self::stated(name, Some(value)) {
                Ok(Stated::Said(text)) if value.as_str() == Some(text.as_str()) => said.push((name, text)),
                _ => return Err(AppError::new(format!("its {name} is no clean line"))),
            }
        }
        Ok(Self { said })
    }

    /// The labels into a comment's fields, in their order.
    fn put(&self, fields: &mut Map<String, Value>) {
        for (name, text) in &self.said {
            fields.insert((*name).to_string(), json!(text));
        }
    }
}

/// One comment, read and written whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    id: String,
    author: String,
    created_at: i64,
    edited_at: Option<i64>,
    text: String,
    labels: CommentLabels,
    pinned: bool,
}

impl Comment {
    /// A comment's longest text, in characters: the longest owner text the caravan keeps (a model's recommended launch parameters) —
    /// room for a command line or a few lines of a log, which a note's 1000 do not hold — and still one screen.
    pub const LIMIT: usize = 4000;
    /// The fields of its own a kept comment may hold, beside its labels: one with any other is a later version's, and is refused rather
    /// than rewritten without it.
    const OWN: [&'static str; 6] = ["id", "author", "createdAt", "editedAt", "text", "pinned"];

    /// A new comment: not edited, not pinned.
    pub fn new(id: String, author: String, created_at: i64, text: String, labels: CommentLabels) -> Self {
        Self { id, author, created_at, edited_at: None, text, labels, pinned: false }
    }

    /// The words a request says for a comment: text, its line ends and edges as every owner text has them (`ModelNotes::cleaned`), at
    /// most `LIMIT` characters, and not empty — a comment without words is none.
    pub fn words(value: Option<&Value>) -> Result<String, AppError> {
        let Some(Value::String(text)) = value else {
            return Err(AppError::new("text must be the comment's words"));
        };
        let text = ModelNotes::cleaned(text, Self::LIMIT)?;
        if text.is_empty() {
            return Err(AppError::new("a comment needs words: its text is empty"));
        }
        Ok(text)
    }

    /// Whether `text` is words as `words` keeps them.
    fn clean(text: &str) -> bool {
        !text.is_empty() && ModelNotes::cleaned(text, Self::LIMIT).is_ok_and(|cleaned| cleaned == text)
    }

    /// A kept comment, read strictly; the refusal says what in it cannot be read.
    pub fn read(value: &Value) -> Result<Self, AppError> {
        let fields = value.as_object().ok_or_else(|| AppError::new("a comment is no map"))?;
        let known = |key: &str| Self::OWN.contains(&key) || CommentLabels::NAMES.contains(&key);
        if let Some(stranger) = fields.keys().find(|key| !known(key)) {
            return Err(AppError::new(format!("a comment holds {stranger:?}, a field this version does not know")));
        }
        let id = fields.get("id").and_then(Value::as_str).filter(|id| CommentId::is_one(id));
        let id = id.ok_or_else(|| AppError::new("a comment has no id"))?;
        let unreadable = |what: &str| AppError::new(format!("comment {id} has no {what}"));
        let author = fields.get("author").and_then(Value::as_str).filter(|name| !name.is_empty());
        let created_at = fields.get("createdAt").and_then(Value::as_i64);
        let edited_at = match fields.get("editedAt") {
            None => None,
            Some(at) => Some(at.as_i64().ok_or_else(|| unreadable("whole moment of its edit"))?),
        };
        let text = fields.get("text").and_then(Value::as_str).filter(|text| Self::clean(text));
        let labels =
            CommentLabels::kept(fields).map_err(|refused| AppError::new(format!("comment {id}: {}", refused.message)))?;
        Ok(Self {
            id: id.to_string(),
            author: author.ok_or_else(|| unreadable("author"))?.to_string(),
            created_at: created_at.ok_or_else(|| unreadable("whole moment it was written"))?,
            edited_at,
            text: text.ok_or_else(|| unreadable("clean words"))?.to_string(),
            labels,
            pinned: fields.get("pinned").and_then(Value::as_bool).ok_or_else(|| unreadable("pin of true or false"))?,
        })
    }

    /// The comment as its feed keeps it, its fields in their order; an edit or a label it does not have is no key.
    pub fn value(&self) -> Value {
        let mut fields = Map::new();
        fields.insert("id".to_string(), json!(self.id));
        fields.insert("author".to_string(), json!(self.author));
        fields.insert("createdAt".to_string(), json!(self.created_at));
        if let Some(at) = self.edited_at {
            fields.insert("editedAt".to_string(), json!(at));
        }
        fields.insert("text".to_string(), json!(self.text));
        self.labels.put(&mut fields);
        fields.insert("pinned".to_string(), json!(self.pinned));
        Value::Object(fields)
    }

    /// The comment as a reader of its feed is told it: as kept, and whether this reader may change it.
    pub fn said(&self, may_change: bool) -> Value {
        let mut said = self.value();
        Coerce::put(&mut said, "mayChange", json!(may_change));
        said
    }

    /// An edit taken: the words it says (none keeps them) and the labels as laid over; whether anything changed. Only a change is an
    /// edit, and only an edit says when it was made.
    pub fn edit(&mut self, text: Option<String>, labels: CommentLabels, now: i64) -> bool {
        let text = text.unwrap_or_else(|| self.text.clone());
        if text == self.text && labels == self.labels {
            return false;
        }
        self.text = text;
        self.labels = labels;
        self.edited_at = Some(now);
        true
    }

    /// Pins it or takes its pin away; whether that changed it. A pin is no edit: it says no new moment.
    pub fn pin(&mut self, pinned: bool) -> bool {
        let changed = self.pinned != pinned;
        self.pinned = pinned;
        changed
    }

    /// Its id.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The account that wrote it.
    pub fn author(&self) -> &str {
        &self.author
    }

    /// Its labels.
    pub fn labels(&self) -> &CommentLabels {
        &self.labels
    }
}
