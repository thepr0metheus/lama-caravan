//! What the shut answers say no with, to a program in one word and to a person in a sentence.

use super::AnswerFile;
use crate::store::auth::AuthStore;
use rules::AppError;

/// Why an answer was not shut or opened, or the password not taken. The check of the models reads `word`, a person `told`.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// Nobody has made up a password, or somebody forgot it a moment ago.
    NoPassword,
    /// The password made up is shorter than an account's may be.
    Short,
    /// There is a password already: another window made it up.
    Made,
    /// The password does not open.
    Wrong,
    /// Another password is being counted.
    Busy,
    /// The book does not ask the task that was answered.
    #[cfg(test)]
    Task,
    /// The answer waits for its judges. Until they are done nobody is shown whose it is, the owner no more than anyone.
    Pending,
    /// The file is there and is not to be trusted, and why. It stays as it is.
    Unread(String),
    /// The texts have taken all the room there is for them. Nothing goes by itself: the owner deletes tasks for good, and their texts go with them.
    #[cfg(test)]
    Full,
    /// The file did not take the change, and why.
    Write(String),
}

impl Refusal {
    pub(super) fn unshut(what: &str) -> Self {
        Self::Write(format!("the system did not shut {what}"))
    }

    /// The refusal in one word.
    #[cfg(test)]
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Self::NoPassword => "password",
            Self::Short => "short",
            Self::Made => "made",
            Self::Wrong => "wrong",
            Self::Busy => "busy",
            Self::Task => "task",
            Self::Pending => "pending",
            Self::Unread(_) => "unread",
            Self::Full => "full",
            Self::Write(_) => "write",
        }
    }

    /// The refusal as an answer. The password is in none of them.
    pub(crate) fn told(&self) -> AppError {
        const NOTHING: [(&str, &str); 0] = [];
        let file = AnswerFile::NAME;
        let refused = |words: &str, status: u16, key| AppError::with_status(words, status).said(key, NOTHING);
        match self {
            Self::NoPassword => refused("no password is made up for the answers", 409, "answersNoPassword"),
            Self::Short => {
                let least = AuthStore::PASSWORD_LEAST.to_string();
                AppError::new(format!("the password is shorter than {least} characters")).said("answersShort", [("n", least)])
            }
            Self::Made => refused("another window made up the password already", 409, "answersMade"),
            Self::Wrong => refused("the password does not open the answers", 403, "answersWrong"),
            Self::Busy => refused("another password is being checked, try again in a second", 429, "answersBusy"),
            #[cfg(test)]
            Self::Task => crate::nominations::Change::bad("task"),
            Self::Pending => refused("the answer stays shut until its judges are done", 409, "answersPending"),
            Self::Unread(why) => AppError::with_status(
                format!(
                    "the caravan did not read {file} ({why}). Nothing is changed. Repair the file and start the caravan again"
                ),
                409,
            )
            .said("answersUnread", [("file", file), ("why", why)]),
            #[cfg(test)]
            Self::Full => refused(
                "the texts of the answers have taken all the room there is for them. Delete for good the tasks nobody needs",
                409,
                "answersFull",
            ),
            Self::Write(why) => AppError::with_status(format!("the caravan did not write {file}: {why}"), 503)
                .said("answersWrite", [("why", why)]),
        }
    }
}
