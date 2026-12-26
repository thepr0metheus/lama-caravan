//! What the caravan itself writes into the book of the judges' work. Nobody undoes it: a score is of an answer, and stays with it or goes with it.

use super::Change;
use super::judging::{Judged, Verdicts};
use crate::domain::author::Author;
use rules::AppError;
use serde_json::{Value, json};

impl Change<'_> {
    /// The scores of a round, each put beside its answer, which stays as it is marked: whether it passed hangs on who else was judged and is worked out at every
    /// reading (`Verdicts`). Said a second time it changes nothing: the caravan may have been stopped before the round was put away, and two windows may open the
    /// same names at one time.
    pub(super) fn judged(book: &mut Value, judged: &Judged, by: Author<'_>, at: i64) -> Result<Value, AppError> {
        let mut marks = Vec::new();
        for (person, own) in book["results"].as_object().into_iter().flatten() {
            for task in &judged.tasks {
                let mark = own.get(task).filter(|mark| mark["mark"] == Verdicts::PENDING);
                let Some(mark) = mark else { continue };
                let new = judged.answers.iter().find(|one| one.person == *person && one.task == *task && one.mark == *mark);
                let new = new.map(|one| one.said.as_slice());
                // absent-ok: an answer this round has no score of gets no line, and loses its old ones where all is judged anew.
                let said = Self::together(&mark["said"], new.unwrap_or_default(), judged);
                if said != mark["said"] {
                    let mut mark = mark.clone();
                    if let Some(fields) = mark.as_object_mut() {
                        fields.shift_remove("said");
                    }
                    if !said.is_null() {
                        mark["said"] = said;
                    }
                    marks.push((person.clone(), task.clone(), mark));
                }
            }
        }
        if marks.is_empty() {
            return Ok(Value::Null);
        }
        let mut change = Change::own(book, "judged", by, at)?;
        change.category(&judged.nomination);
        change.entry["count"] = json!(marks.len());
        for (person, task, mark) in marks {
            change.put_mark(&person, &task, mark)?;
        }
        change.finish(false)
    }

    /// The lines an answer has after a round: `new` ones, and of the `old` those of other judges, unless all is judged anew. Null where there is none. A round
    /// takes only what was said before it: an answer with a line of this very round, or of a later one, stays as it is.
    fn together(old: &Value, new: &[Value], judged: &Judged) -> Value {
        let held = || old.as_array().into_iter().flatten();
        if held().any(|line| line["round"].as_u64().is_some_and(|round| round >= judged.round)) {
            return old.clone();
        }
        let other = |line: &&Value| !judged.anew && !new.iter().any(|one| Verdicts::judge(one) == Verdicts::judge(line));
        let lines: Vec<Value> = held().filter(other).chain(new).cloned().collect();
        if lines.is_empty() { Value::Null } else { json!(lines) }
    }

    /// A forgotten password took the texts of the answers. Those that waited for judges are no answers any more, and the models are to be asked again; the
    /// spoiled ones were shut with the same lock and go too. What the judges scored before stays.
    pub(super) fn unanswered(book: &mut Value, by: Author<'_>, at: i64) -> Result<Value, AppError> {
        for task in
            book["tasks"].as_object_mut().into_iter().flat_map(|tasks| tasks.values_mut()).filter_map(Value::as_object_mut)
        {
            task.shift_remove(Self::SPOILED);
        }
        let mut gone = Vec::new();
        for (person, own) in book["results"].as_object().into_iter().flatten() {
            let waits = |mark: &Value| Verdicts::waits(mark) && mark["said"].as_array().is_none_or(Vec::is_empty);
            let own = own.as_object().into_iter().flatten().filter(|(_, mark)| waits(mark));
            gone.extend(own.map(|(task, _)| (person.clone(), task.clone())));
        }
        if gone.is_empty() {
            return Ok(Value::Null);
        }
        let mut change = Change::own(book, "unanswered", by, at)?;
        change.entry["count"] = json!(gone.len());
        for (person, task) in gone {
            if let Some(category) = change.book["tasks"][&task]["nomination"].as_str().map(str::to_string) {
                change.category(&category);
            }
            change.put_mark(&person, &task, Value::Null)?;
        }
        change.finish(false)
    }
}
