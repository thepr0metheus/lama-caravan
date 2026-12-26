//! What waits until the names of a round are open: an undo of a mark its judges score, and the texts of its answers. Both go by the task: whose answers were
//! dealt stands under the password.

use super::dealing::Kind;
use super::refused::Refused;
use super::round::State;
use super::{Book, Judging};
use rules::AppError;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// What is told of a round whose names are closed.
struct Shut {
    nomination: String,
    state: State,
    kind: Option<Kind>,
}

/// The rounds whose names are closed, by every question they ask; or why the rounds do not read. Nobody can tell then which tasks are in one, and every task
/// with a rule is taken for such.
pub(crate) struct Closed(Result<HashMap<String, Shut>, AppError>);

impl Judging<'_> {
    /// Asked before the book's turn: no lock is held over another here.
    pub(crate) fn closed(&self, now: i64) -> Closed {
        Closed(self.look(|rounds| {
            let mut closed = HashMap::new();
            for round in rounds.iter().filter(|round| round.closed(now)) {
                for question in round.questions() {
                    let shut = Shut { nomination: round.nomination().to_string(), state: round.state(now), kind: round.kind() };
                    closed.insert(question.to_string(), shut);
                }
            }
            closed
        }))
    }
}

impl Closed {
    /// An undo waits until the names are open: refuses the last change of `book` where it put back a mark of a closed task.
    pub(crate) fn lets(self, book: &Value) -> Result<(), AppError> {
        let last = book["changes"].as_array().and_then(|changes| changes.last());
        let marks = last.into_iter().flat_map(|change| Book::rows(&change["before"]["results"]));
        let mut tasks = marks.filter_map(Value::as_object).flat_map(Map::keys);
        let closed = match self.0 {
            Ok(closed) => closed,
            Err(refused) => return if tasks.any(|task| Self::judged(book, task)) { Err(refused) } else { Ok(()) },
        };
        // One change may have marks of two rounds. The one whose judges are at work is named: its keys can be taken back.
        let working = |shut: &&Shut| shut.state == State::On;
        match tasks.filter_map(|task| closed.get(&Book::asked(book, task)?)).max_by_key(working) {
            None => Ok(()),
            Some(shut) if working(&shut) => Err(Refused::Working(&shut.nomination).told()),
            Some(shut) => Err(Refused::Done(&shut.nomination).told()),
        }
    }

    /// The tasks of `book` whose texts are closed, whatever the marks are. One more judge closes none: the names are open meanwhile.
    pub(crate) fn texts<'book>(&self, book: &'book Value) -> Vec<&'book str> {
        let shut = |task: &&str| match &self.0 {
            Ok(closed) => {
                let round = Book::asked(book, task).and_then(|asked| closed.get(&asked));
                round.is_some_and(|shut| shut.kind != Some(Kind::More))
            }
            Err(_) => Self::judged(book, task),
        };
        book["tasks"].as_object().into_iter().flat_map(Map::keys).map(String::as_str).filter(shut).collect()
    }

    /// Whether the answers to `task` are for judges to score.
    fn judged(book: &Value, task: &str) -> bool {
        book["tasks"][task]["rule"].is_string()
    }
}
