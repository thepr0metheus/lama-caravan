//! How a message written on a machine's page ends (`page_messages.rs`): its answer, why there is none, or taken back.

use serde_json::Value;

/// Why a message got no answer: what its page tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedWhy {
    /// Its assembly's start failed, or no card of its group takes it.
    Failed,
    /// Its group is switched off.
    Off,
    /// Its machine is silent (issue #761).
    Silent,
    /// It waited as many seconds as a program's request may.
    Limit(i64),
    /// Its assembly is in no group any more.
    Removed,
    /// Its assembly is deleted.
    Deleted,
    /// Its page asked nothing of it for too long: nobody is there for the answer.
    Left,
    /// The assembly was asked and gave no answer, or cannot take the message.
    Cell,
}

impl RefusedWhy {
    /// The word the page reads.
    pub fn code(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::Off => "off",
            Self::Silent => "silent",
            Self::Limit(_) => "limit",
            Self::Removed => "removed",
            Self::Deleted => "deleted",
            Self::Left => "left",
            Self::Cell => "cell",
        }
    }
}

/// How a message ended.
#[derive(Debug, Clone)]
pub enum MessageEnd {
    /// Its assembly answered: what `CellTalk` says of the answer.
    Answered(Value),
    /// It got no answer: why, and the words of it.
    Refused(RefusedWhy, Value),
    /// Whoever wrote it took it back.
    Cancelled,
}
