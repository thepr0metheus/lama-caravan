//! The journal's own route: what the controller did, and who asked (issue #488).
//!
//! A read of the trail is an administrator's: the records name accounts, machines and the words of failures. What the journal could not
//! write is said with what it kept, so a reader never takes a hole in the trail for a quiet stretch.

use crate::app::App;
use crate::routes::asked::Asked;
use crate::store::journal::Journal;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::json;

/// The routes.
pub struct JournalRoutes;

impl JournalRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes { get: &[("/api/journal", Self::read)], post: &[], delete: &[] };

    /// `kind`, `route`, `limit`: the records kept, the newest first, with the counts of what the journal lost.
    fn read(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let kind = Self::asked(h, "kind");
        if !matches!(kind.as_deref(), None | Some(Journal::ROUTE | Journal::DOWNLOAD)) {
            return Err(AppError::new("kind must be route or download"));
        }
        let route = Self::asked(h, "route");
        let limit = match Self::asked(h, "limit") {
            None => None,
            Some(word) => Some(
                Coerce::strip(&word)
                    .parse::<usize>()
                    .map_err(|_| AppError::new(format!("limit must be a whole number of records, not {word:?}")))?,
            ),
        };
        if limit.is_some_and(|count| !(1..=Journal::KEPT).contains(&count)) {
            return Err(AppError::new(format!("limit must be between 1 and {}", Journal::KEPT)));
        }
        let journal = Journal::of(app);
        let page = journal.read(kind.as_deref(), route.as_deref(), limit);
        let mut answer = json!({
            "ok": !page.failed,
            "records": page.records,
            "kept": Journal::KEPT,
            "failedWrites": journal.failures(),
            "unreadable": page.unreadable,
        });
        if page.failed {
            Coerce::put(&mut answer, "error", json!("journal read failed"));
        }
        h.ok(&answer);
        Ok(())
    }

    /// A filter of the query, where the query says one.
    fn asked(h: &Exchange<'_>, name: &str) -> Option<String> {
        let word = Asked::word(h, name);
        (!word.is_empty()).then(|| word.to_string())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "journal_tests.rs"]
mod tests;
