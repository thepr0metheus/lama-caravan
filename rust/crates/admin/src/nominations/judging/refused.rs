//! Why a judge or the owner is refused. No key, no password and no answer is in any of the words.

use super::JudgeFile;
use rules::AppError;

/// A refusal of the judging. What a person meets has a key a page says it by; a judge is an agent and reads the words.
#[derive(Debug)]
pub(super) enum Refused<'said> {
    /// The key opens nothing: unknown, somebody else's, or over. One answer for all of them, so that nobody learns which.
    Stranger,
    /// The judge has not said who it is.
    Unsaid,
    /// The key was made for the judge of this name.
    Other(&'said str),
    /// It has named this model before, or said that it does not know its own.
    Model(Option<&'said str>),
    /// Another judge of the round has the same name and model.
    Twin,
    /// The judge's own model is among those that answered.
    Own,
    /// Something the caravan needs to know a judge by does not read. What it is, and why, the owner reads on the page: here anybody may knock.
    Silent,
    /// The file of the answers does not read any more, though the key is good.
    Deck,
    /// What a judge sent is no score.
    Score(usize, &'static str),
    /// Judges are at work on this category.
    On,
    /// An undo would put back a mark of this category, and its judges are at work.
    Working(&'said str),
    /// The same where they are done, and its names are still closed.
    Done(&'said str),
    /// No answer of the category waits for a judge.
    Nothing,
    /// No round of the category is over, and none was opened.
    Closed,
    /// The seat the owner judges from is gone, or it is another administrator's.
    Seat,
    /// So many judges are done, and the owner who ends the round was told of fewer: scores would go that nobody asked about.
    Since(usize),
    /// The owner was asked about a round that is no more, and another one stands in its place.
    Anew,
    /// The file is there and is not to be trusted, and why.
    Unread(String),
    /// The disk or the system did not take the change, and why.
    Write(String),
}

impl Refused<'_> {
    /// The refusal as an answer.
    pub(super) fn told(&self) -> AppError {
        let conflict = |words: &str| AppError::with_status(words, 409);
        let plain = |words: &str, key| conflict(words).said(key, [] as [(&str, &str); 0]);
        match self {
            Self::Stranger => AppError::with_status(
                "This key opens nothing. Either it is not a judge's key, or its 24 hours are over, or its owner took it back, or its last score is in. If you have scored every answer, your work is done: tell your person so",
                401,
            ),
            Self::Silent => AppError::with_status(
                "The caravan cannot tell its judges now. It is no fault of yours: tell the owner, whose page says what is wrong. Ask again when it is repaired",
                503,
            ),
            Self::Unsaid => conflict("Say first who you are: POST /api/judge/start with your name and the model you run on"),
            Self::Other(name) => AppError::new(format!(
                "This key was made for the judge {name:?}. Give that very name in \"agent\", or ask your person for a text of your own"
            )),
            Self::Model(Some(model)) => conflict(&format!(
                "You have said that you run on {model:?}. One judge stays on one model until its last score. Another model is another judge, with a key of its own"
            )),
            Self::Model(None) => conflict(
                "You have said that you do not know your model. One judge says it once. Another judge needs a key of its own",
            ),
            Self::Twin => conflict(
                "Another judge of these answers has given the same name and the same model. Two such judges are one: ask your person",
            ),
            Self::Own => conflict(
                "This very model wrote some of the answers. No model judges its own: tell your person, and do not try other names. A key with 5 refusals opens nothing",
            ),
            Self::Deck => plain(
                "The answers do not read any more. It is no fault of yours: ask your person to make the texts anew",
                "judgesDeck",
            ),
            Self::Score(at, what) => AppError::new(format!("Score {at} of the list: {what}. None of the list was taken")),
            Self::On => plain("The judges are at work, and names and answers are closed until they are done", "judgesOn"),
            Self::Working(category) => conflict(&format!(
                "Judges are scoring the nomination {category} now, and this cannot be undone. Take their keys back, and then it can"
            ))
            .said("judgesWorking", [("nomination", *category)]),
            Self::Done(category) => conflict(&format!(
                "The judges of the nomination {category} are done, and its names are still closed. While they are, this cannot be undone"
            ))
            .said("judgesDone", [("nomination", *category)]),
            Self::Nothing => plain("No answer waits for judges here", "judgesNothing"),
            Self::Closed => plain("There are no names to open here yet", "judgesClosed"),
            Self::Seat => plain("You are no judge of these answers any more", "judgesSeat"),
            Self::Since(done) => conflict(&format!(
                "{done} of the judges are done by now, more than \"done\" says. Nothing is changed: read the round again before you end it"
            ))
            .said("judgesSince", [("n", done.to_string())]),
            Self::Anew => plain("A new round has begun, with another \"until\". Nothing is changed", "judgesAnew"),
            Self::Unread(why) => conflict(&format!(
                "the caravan did not read {} ({why}). Nothing is changed. Repair the file and start the caravan again",
                JudgeFile::NAME
            ))
            .said("answersUnread", [("file", JudgeFile::NAME), ("why", why)]),
            Self::Write(why) => AppError::with_status(format!("the caravan did not write {}: {why}", JudgeFile::NAME), 503)
                .said("judgesWrite", [("why", why)]),
        }
    }

    /// The owner ends a round by what the page said of it: `told` of its judges were done. With more of them by now, `done`, the owner is asked again.
    pub(super) fn since(done: usize, told: u64) -> Result<(), AppError> {
        if done as u64 > told { Err(Self::Since(done).told()) } else { Ok(()) }
    }

    /// The system gave no random bytes, or shut nothing: a judge gets no order and no key made in another way.
    pub(super) fn chance() -> AppError {
        Refused::Write("the system gave no random bytes".to_string()).told()
    }
}
