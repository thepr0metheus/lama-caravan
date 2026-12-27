//! Answers somebody spoiled on purpose. They are mixed in among the models' own to see which judge sleeps, so nobody is told that a task has them. What was done to one is told
//! to its owner alone, with the names (`Judging::names`).

use super::{Answers, Change};
use crate::app::App;
use rules::AppError;
use serde_json::{Value, json};

/// The spoiled answers of the tasks in one request.
pub(crate) struct Spoiled;

impl Spoiled {
    /// How many one task has at most: each costs every judge its reading.
    const MOST: usize = 5;
    /// What was done to the answer, as whoever wrote it says it: a few words, for the page names the answer by them.
    const WHAT: &'static str = "what";
    const WHAT_LONGEST: usize = 120;

    /// `body`, a change of the tasks, with every spoiled answer in it shut like the models' own. Before the book's turn: this takes the lock of the answers, and
    /// without a password there is nothing to shut them with.
    pub(crate) fn shut(app: &App, mut body: Value) -> Result<Value, AppError> {
        for list in ["add", "replace"] {
            for task in body.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(said) = task.get_mut(Change::SPOILED) {
                    *said = Self::boxed(app, said)?;
                }
            }
        }
        Ok(body)
    }

    /// The answers in `said`, each in a box, beside the name of the lock they are shut with.
    fn boxed(app: &App, said: &Value) -> Result<Value, AppError> {
        let some = said.as_array().filter(|some| (1..=Self::MOST).contains(&some.len()));
        let some = some.ok_or_else(|| Change::bad(Change::SPOILED))?;
        let answers = Answers::of(app);
        let lock = answers.name();
        let shut = |one: &Value| answers.shut(Change::SPOILED, &Self::kept_of(one)?).map_err(|refusal| refusal.told());
        Ok(json!({"lock": lock, "boxes": some.iter().map(shut).collect::<Result<Vec<_>, _>>()?}))
    }

    /// What goes into the box of `one`, a text or `{text, what}`: the text cut as a model's is, and `what` beside it where it is said. A judge gets the text alone, for
    /// the deck takes nothing else out of a box (`Unnamed::answer`).
    fn kept_of(one: &Value) -> Result<Value, AppError> {
        let text = if one.is_object() { &one["text"] } else { one };
        let text = text.as_str().filter(|text| !text.trim().is_empty() && text.len() <= Answers::LONGEST);
        let mut kept = Answers::kept_of(text.ok_or_else(|| Change::bad(Change::SPOILED))?);
        if one.is_object() {
            Change::fields(one, &["text", Self::WHAT])?;
        }
        if one.get(Self::WHAT).is_some() {
            kept[Self::WHAT] = json!(Change::word(one, Self::WHAT, Self::WHAT_LONGEST)?);
        }
        Ok(kept)
    }

    /// The boxes `task` has under `lock`, the one that is now. None where a password was forgotten since: nothing opens those, and no judge is promised one.
    pub(super) fn boxes<'task>(task: &'task Value, lock: Option<&str>) -> impl Iterator<Item = &'task str> {
        let said = &task[Change::SPOILED];
        let boxes = said["boxes"].as_array().filter(|_| lock.is_some_and(|lock| said["lock"] == lock));
        boxes.into_iter().flatten().filter_map(Value::as_str)
    }
}
