//! The step a restart stands at (#767). The document and the page read it as a word (`phase`); the program holds one of these, so a step left out of
//! a `match` does not build and a word nobody wrote is not a step (#772).

/// From the queue to the end that a person reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    /// It waits for its turn, and the build works as before.
    Queued,
    /// New requests wait, and the answers begun are finished.
    Draining,
    /// The stop is ordered: from here on the caravan owes the build a start.
    Stopping,
    /// It is stopped, and its start is to be ordered.
    Starting,
    /// The start is accepted, and the model loads.
    Loading,
    /// Refused before the stop: the build works on as it did.
    Stayed,
    /// It did not get ready.
    Failed,
}

impl Phase {
    const ALL: [Self; 7] =
        [Self::Queued, Self::Draining, Self::Stopping, Self::Starting, Self::Loading, Self::Stayed, Self::Failed];

    /// The word of it in the document and in an answer.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Draining => "draining",
            Self::Stopping => "stopping",
            Self::Starting => "starting",
            Self::Loading => "loading",
            Self::Stayed => "stayed",
            Self::Failed => "failed",
        }
    }

    /// The step `word` says; none for a word that is no step's.
    pub(super) fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|phase| phase.word() == word)
    }
}
