//! The emoji of a category (#792): one each, and no two have the same. What one emoji is `EngineIcon` says, whose it is stands here.
use super::{Book, Change};
use crate::domain::engine_icon::EngineIcon;
use rules::AppError;
use serde_json::{Value, json};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// Whose each emoji of a book is. A hidden category is in the book and keeps its own, one deleted for good is not.
pub(super) struct Emojis<'book>(Vec<(&'book str, &'static str)>);

impl<'book> Emojis<'book> {
    /// A category without this word has the emoji of `Book::START`. Where a person took it away the word is there and empty, and the table gives nothing back.
    pub(super) const FIELD: &'static str = "emoji";

    /// A release before #792 keeps the word and knows no rule of it, so a book may say one emoji twice. A category that was given it comes before one that has it of the
    /// table, and then they go as on the page.
    pub(super) fn of(book: &'book Value) -> Self {
        let mut rows: Vec<_> = book["nominations"].as_object().into_iter().flatten().collect();
        rows.sort_by_key(|(_, row)| (row.get(Self::FIELD).is_none(), row["order"].as_u64()));
        let mut own = Self(Vec::new());
        for (id, row) in rows {
            if let Some(emoji) = Self::said(id, row).filter(|emoji| own.whose(emoji).is_none()) {
                own.0.push((id, emoji));
            }
        }
        own
    }

    fn said(id: &str, row: &Value) -> Option<&'static str> {
        match row.get(Self::FIELD) {
            None => Book::START.iter().find(|first| first.0 == id).map(|first| first.2),
            Some(said) => said.as_str().and_then(EngineIcon::one),
        }
    }

    fn whose(&self, emoji: &str) -> Option<&'book str> {
        self.0.iter().find(|(_, one)| *one == emoji).map(|(id, _)| *id)
    }

    /// The emoji of the category `id`, "" where it has none.
    pub(super) fn category(&self, id: &str) -> &'static str {
        self.0.iter().find(|(one, _)| *one == id).map_or("", |(_, emoji)| emoji)
    }

    /// What a change writes for the category `id`: one emoji no other category has, or "", which takes its own away.
    pub(super) fn given(&self, id: &str, said: &Value) -> Result<&'static str, AppError> {
        let text = said.as_str().ok_or_else(|| Change::bad(Self::FIELD))?;
        if text.is_empty() {
            return Ok("");
        }
        let emoji = EngineIcon::one(text)
            .ok_or_else(|| AppError::new("Send one emoji, without words").said("nominationEmoji", [] as [(&str, &str); 0]))?;
        match self.whose(emoji).filter(|other| *other != id) {
            Some(other) => Err(AppError::new(format!("The category {other} has the emoji {emoji} already"))
                .said("nominationEmojiTaken", [("nomination", other)])),
            None => Ok(emoji),
        }
    }

    /// The row of the category `id` as an undo brings it back. Where somebody took its emoji meanwhile, it comes back without one.
    pub(super) fn returned(&self, id: &str, mut row: Value) -> Value {
        let taken = Self::said(id, &row).and_then(|emoji| self.whose(emoji)).is_some_and(|other| other != id);
        if row.is_object() && taken {
            row[Self::FIELD] = json!("");
        }
        row
    }
}
