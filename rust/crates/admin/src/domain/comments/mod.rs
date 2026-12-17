//! Comments on the caravan's subjects (issue #226): a feed of what people say about an engine — who, when, the words, what it is about,
//! a pin — kept by the controller under the subject's permanent id. One part for every kind of subject: an engine now, a model's feed
//! later by the owner's word, as a variant of `SubjectKind`, never a second store.
//!
//! The home is the admin document, `comments.<kind>.<subject id>`, a list oldest first. The owner's other texts live there (the models'
//! notes and comments, the engines' notes), a settings export carries them together, and the document goes to its file whole through a
//! temporary one (`Store::keep`), so a write is never half done. Nothing that removes or reinstalls an engine touches the section: an
//! engine taken out of the catalog keeps its comments, and they are read again under the same id when it comes back.
//!
//! A list that shows a count beside a subject reads it here too (`CommentFeeds::tally`), so the number a row draws and the feed it
//! stands for are the same reading of the same bytes: a row never counts records another way than the page of the feed reads them.

pub mod comment;
pub mod subject;

#[cfg(test)]
mod tests;

use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use comment::{Comment, CommentId, CommentLabels, LabelsAsked};
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use subject::{Subject, SubjectKind};

/// Who reads or writes a feed, as the request's session names them: a new comment's author is this account, never a body's word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader {
    user: String,
    admin: bool,
    writes: bool,
}

impl Reader {
    /// The account `user`; whether it is an admin; whether it may write at all — the guard's word for its role (`RouteAccess`), read by
    /// the caller and not said again here.
    pub fn new(user: String, admin: bool, writes: bool) -> Self {
        Self { user, admin, writes }
    }

    /// Whether this reader may change `comment`: an account that writes, and its author or an admin.
    fn may_change(&self, comment: &Comment) -> bool {
        self.writes && (self.admin || self.user == comment.author())
    }

    /// Nothing when this reader may change `comment`; the refusal, in words, when it may not.
    fn change_allowed(&self, comment: &Comment) -> Result<(), AppError> {
        if self.may_change(comment) {
            return Ok(());
        }
        let words = if self.writes {
            format!("only its author or an admin may change a comment: {} is {:?}'s", comment.id(), comment.author())
        } else {
            "a read-only account changes no comments".to_string()
        };
        Err(AppError::with_status(words, 403))
    }
}

/// How many comments each subject of a list has: the numbers this version read, and the words of a feed it could not read. A list of
/// subjects draws its marks of comments from this, so a row's number is `CommentFeeds::feed`'s reading of the same bytes and never a
/// counting of records of its own (#339).
#[derive(Debug, Default)]
pub struct Tally {
    counts: HashMap<String, i64>,
    unreadable: HashMap<String, String>,
}

impl Tally {
    /// Says on `row` how many comments `id` has, in the words the list's answer keeps for it: `comments`, the number — and 0 is a
    /// number the row says out loud, for an engine nobody commented on is a fact, not a gap. Where its feed did not read, no number
    /// goes on the row (a nought there would be drawn as a quiet engine) and `commentsUnreadable` says why, in words. An id that is
    /// no subject of this kind has no feed at all, and the row of it says nothing of comments.
    pub fn tell(&self, id: &str, row: &mut Value) {
        if let Some(count) = self.counts.get(id) {
            Coerce::put(row, "comments", json!(count));
            return;
        }
        if let Some(words) = self.unreadable.get(id) {
            Coerce::put(row, "commentsUnreadable", json!(words));
        }
    }
}

/// The feeds of every subject: one reading of the admin document's section that holds them, under its lock.
pub struct CommentFeeds;

impl CommentFeeds {
    /// The admin document's section.
    const SECTION: &'static str = "comments";
    /// The most comments one subject keeps: a feed is notes on an engine, not a forum. The section rides in the admin document, written
    /// whole at each change, so this times `Comment::LIMIT` bounds what one subject can add to it.
    pub const MOST: usize = 100;
    /// How many ids are drawn for a new comment before the add is refused.
    const DRAWS: usize = 8;

    /// How a refusal names a feed this version cannot read: the controller's own document, so 500, not the request's fault.
    fn unreadable(subject: &Subject, why: &str) -> AppError {
        AppError::with_status(format!("the comments kept on {} cannot be read: {why}", subject.named()), 500)
    }

    /// How many comments each of `ids` has, in one reading of the document for the whole list (#339). Each count is `feed`'s own
    /// reading, so the number a row draws and the page of the feed it stands for cannot disagree. A feed that refuses keeps its words
    /// for that one id: an engine whose feed this version cannot read does not take the other engines' numbers away.
    pub fn tally(doc: &Document, kind: SubjectKind, ids: &[&str]) -> Tally {
        let mut tally = Tally::default();
        for id in ids {
            let Ok(subject) = Subject::of(kind.word(), id) else {
                // An id this kind does not name has no feed kept under it, and a count of it would be a number for nothing.
                continue;
            };
            match Self::feed(doc, &subject) {
                Ok(comments) => {
                    tally.counts.insert(subject.id().to_string(), comments.len() as i64);
                }
                Err(refused) => {
                    tally.unreadable.insert(subject.id().to_string(), refused.message);
                }
            }
        }
        tally
    }

    /// The feed of `subject`, oldest first, read strictly: a feed this version cannot read whole refuses every reading and every write,
    /// so nothing rewrites it without what could not be read. No section, no kind, no feed: no comments, which is a fact, not a gap.
    fn feed(doc: &Document, subject: &Subject) -> Result<Vec<Comment>, AppError> {
        let Some(section) = doc.get(Self::SECTION) else {
            return Ok(Vec::new());
        };
        let kinds = section.as_object().ok_or_else(|| Self::unreadable(subject, "the section is no map"))?;
        let Some(feeds) = kinds.get(subject.kind().word()) else {
            return Ok(Vec::new());
        };
        let feeds = feeds.as_object().ok_or_else(|| Self::unreadable(subject, "its kind is no map"))?;
        let Some(feed) = feeds.get(subject.id()) else {
            return Ok(Vec::new());
        };
        let feed = feed.as_array().ok_or_else(|| Self::unreadable(subject, "the feed is no list"))?;
        let comments = feed.iter().map(Comment::read).collect::<Result<Vec<_>, _>>();
        let comments = comments.map_err(|refused| Self::unreadable(subject, &refused.message))?;
        let mut ids = std::collections::HashSet::new();
        if let Some(twice) = comments.iter().find(|comment| !ids.insert(comment.id())) {
            return Err(Self::unreadable(subject, &format!("{} stands in it twice", twice.id())));
        }
        Ok(comments)
    }

    /// `feed` kept as the feed of `subject`. An emptied feed is no key, and an emptied kind and section go with it: no comments leaves
    /// nothing behind. Only after `feed` read the same document, so the maps on the way are maps.
    fn keep(doc: &mut Document, subject: &Subject, feed: &[Comment]) -> Result<(), AppError> {
        let kinds = doc.entry(Self::SECTION.to_string()).or_insert_with(|| json!({}));
        let kinds = kinds.as_object_mut().ok_or_else(|| Self::unreadable(subject, "the section is no map"))?;
        let feeds = kinds.entry(subject.kind().word().to_string()).or_insert_with(|| json!({}));
        let feeds = feeds.as_object_mut().ok_or_else(|| Self::unreadable(subject, "its kind is no map"))?;
        if !feed.is_empty() {
            feeds.insert(subject.id().to_string(), Value::Array(feed.iter().map(Comment::value).collect()));
            return Ok(());
        }
        feeds.shift_remove(subject.id());
        if feeds.is_empty() {
            kinds.shift_remove(subject.kind().word());
        }
        if kinds.is_empty() {
            doc.shift_remove(Self::SECTION);
        }
        Ok(())
    }

    /// What every route of a feed answers: the subject, whether the caravan knows it (`known`, asked before any write, so an answer that
    /// cannot be made never follows a change that was kept), whether this reader may add, the limits, and the comments oldest first,
    /// each saying whether this reader may change it; `comment` names the one a write touched.
    fn told(subject: &Subject, reader: &Reader, known: bool, feed: &[Comment], comment: Option<&str>) -> Value {
        let mut out = Map::new();
        out.insert("ok".to_string(), json!(true));
        out.insert("kind".to_string(), json!(subject.kind().word()));
        out.insert("subject".to_string(), json!(subject.id()));
        out.insert("known".to_string(), json!(known));
        out.insert("mayAdd".to_string(), json!(reader.writes && known && feed.len() < Self::MOST));
        out.insert("limits".to_string(), json!({"text": Comment::LIMIT, "label": CommentLabels::LIMIT, "comments": Self::MOST}));
        out.insert("comments".to_string(), feed.iter().map(|comment| comment.said(reader.may_change(comment))).collect());
        if let Some(id) = comment {
            out.insert("comment".to_string(), json!(id));
        }
        Value::Object(out)
    }

    /// The feed of `subject` as `reader` is told it. Reading writes nothing.
    pub fn answer(doc: &Document, registry: &RunnerRegistry, subject: &Subject, reader: &Reader) -> Result<Value, AppError> {
        let known = subject.knows(doc, registry)?;
        let feed = Self::feed(doc, subject)?;
        Ok(Self::told(subject, reader, known, &feed, None))
    }

    /// A new comment by `reader` on `subject`: its `text`, its labels (`version`, `machine`) as the body says them, written `now`, its id
    /// of what `draw` gives. Only to a subject the caravan knows, and only while the feed has room; each refusal says why.
    pub fn add(
        doc: &mut Document,
        registry: &RunnerRegistry,
        subject: &Subject,
        reader: &Reader,
        body: &Value,
        now: i64,
        draw: &mut dyn FnMut() -> Option<Vec<u8>>,
    ) -> Result<Value, AppError> {
        if !reader.writes {
            return Err(AppError::with_status("a read-only account writes no comments", 403));
        }
        let text = Comment::words(body.get("text"))?;
        let labels = CommentLabels::default().with(&LabelsAsked::of(body)?);
        if !subject.knows(doc, registry)? {
            let words = format!("no {} in the caravan: a comment goes to one it knows", subject.named());
            return Err(AppError::with_status(words, 404));
        }
        let mut feed = Self::feed(doc, subject)?;
        if feed.len() >= Self::MOST {
            let words = format!("{} keeps {} comments, the most a feed holds: take one away first", subject.named(), feed.len());
            return Err(AppError::with_status(words, 409));
        }
        let id = Self::fresh_id(&feed, draw)?;
        feed.push(Comment::new(id.clone(), reader.user.clone(), now, text, labels));
        Self::keep(doc, subject, &feed)?;
        Ok(Self::told(subject, reader, true, &feed, Some(&id)))
    }

    /// An id no comment of `feed` has, of what `draw` gives: drawn again for a taken one, refused when the system gives no randomness.
    fn fresh_id(feed: &[Comment], draw: &mut dyn FnMut() -> Option<Vec<u8>>) -> Result<String, AppError> {
        for _ in 0..Self::DRAWS {
            let drawn = draw().as_deref().and_then(CommentId::fresh);
            let id = drawn.ok_or_else(|| AppError::with_status("the system gave no randomness for a new comment's id", 500))?;
            if !feed.iter().any(|comment| comment.id() == id) {
                return Ok(id);
            }
        }
        Err(AppError::with_status("no free id for a new comment", 500))
    }

    /// The comment a body names by `comment`, as its feed names it.
    fn named(body: &Value) -> Result<String, AppError> {
        let id = body.get("comment").and_then(Value::as_str).filter(|id| CommentId::is_one(id));
        id.map(str::to_string)
            .ok_or_else(|| AppError::new("comment must be a comment's id as its feed names it: cmt- and eight hex digits"))
    }

    /// The comment `id` of `feed`, or the refusal that says the feed has none.
    fn found<'feed>(feed: &'feed mut [Comment], subject: &Subject, id: &str) -> Result<&'feed mut Comment, AppError> {
        let found = feed.iter_mut().find(|comment| comment.id() == id);
        found.ok_or_else(|| AppError::with_status(format!("no comment {id} on {}", subject.named()), 404))
    }

    /// A comment's words or labels changed, by its author or an admin: the body says the `comment`, and `text`, `version` or `machine`;
    /// a label it does not say is kept, an empty one taken away. Only a change says when it was made (`editedAt`).
    pub fn edit(
        doc: &mut Document,
        registry: &RunnerRegistry,
        subject: &Subject,
        reader: &Reader,
        body: &Value,
        now: i64,
    ) -> Result<Value, AppError> {
        let id = Self::named(body)?;
        let text = match body.get("text") {
            None | Some(Value::Null) => None,
            said => Some(Comment::words(said)?),
        };
        let asked = LabelsAsked::of(body)?;
        if text.is_none() && !asked.says_any() {
            return Err(AppError::new("an edit says what it changes: text, version or machine"));
        }
        let known = subject.knows(doc, registry)?;
        let mut feed = Self::feed(doc, subject)?;
        let comment = Self::found(&mut feed, subject, &id)?;
        reader.change_allowed(comment)?;
        let labels = comment.labels().with(&asked);
        if comment.edit(text, labels, now) {
            Self::keep(doc, subject, &feed)?;
        }
        Ok(Self::told(subject, reader, known, &feed, Some(&id)))
    }

    /// A comment taken away, by its author or an admin: the body says the `comment`.
    pub fn remove(
        doc: &mut Document,
        registry: &RunnerRegistry,
        subject: &Subject,
        reader: &Reader,
        body: &Value,
    ) -> Result<Value, AppError> {
        let id = Self::named(body)?;
        let known = subject.knows(doc, registry)?;
        let mut feed = Self::feed(doc, subject)?;
        reader.change_allowed(Self::found(&mut feed, subject, &id)?)?;
        feed.retain(|comment| comment.id() != id);
        Self::keep(doc, subject, &feed)?;
        Ok(Self::told(subject, reader, known, &feed, Some(&id)))
    }

    /// A comment pinned or its pin taken away, by its author or an admin: the body says the `comment` and `pinned`, true or false.
    pub fn pin(
        doc: &mut Document,
        registry: &RunnerRegistry,
        subject: &Subject,
        reader: &Reader,
        body: &Value,
    ) -> Result<Value, AppError> {
        let id = Self::named(body)?;
        let pinned = body.get("pinned").and_then(Value::as_bool).ok_or_else(|| AppError::new("pinned must be true or false"))?;
        let known = subject.knows(doc, registry)?;
        let mut feed = Self::feed(doc, subject)?;
        let comment = Self::found(&mut feed, subject, &id)?;
        reader.change_allowed(comment)?;
        if comment.pin(pinned) {
            Self::keep(doc, subject, &feed)?;
        }
        Ok(Self::told(subject, reader, known, &feed, Some(&id)))
    }
}
