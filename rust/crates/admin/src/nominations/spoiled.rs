//! Answers somebody spoiled on purpose. They are mixed in among the models' own to see which judge sleeps, so nobody is told that a task has them.

use super::{Answers, Change};
use crate::app::App;
use rules::AppError;
use serde_json::{Value, json};

/// The spoiled answers of the tasks in one request.
pub(crate) struct Spoiled;

impl Spoiled {
    /// How many one task has at most: each costs every judge its reading.
    const MOST: usize = 5;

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

    /// The texts in `said`, each in a box, beside the name of the lock they are shut with.
    fn boxed(app: &App, said: &Value) -> Result<Value, AppError> {
        let bad = || Change::bad(Change::SPOILED);
        let texts = said.as_array().filter(|texts| (1..=Self::MOST).contains(&texts.len())).ok_or_else(bad)?;
        let answers = Answers::of(app);
        let lock = answers.name();
        let shut = |text: &Value| {
            let text = text.as_str().filter(|text| !text.trim().is_empty() && text.len() <= Answers::LONGEST).ok_or_else(bad)?;
            answers.shut(Change::SPOILED, &Answers::kept_of(text)).map_err(|refusal| refusal.told())
        };
        Ok(json!({"lock": lock, "boxes": texts.iter().map(shut).collect::<Result<Vec<_>, _>>()?}))
    }

    /// The boxes `task` has under `lock`, the one that is now. None where a password was forgotten since: nothing opens those, and no judge is promised one.
    pub(super) fn boxes<'task>(task: &'task Value, lock: Option<&str>) -> impl Iterator<Item = &'task str> {
        let said = &task[Change::SPOILED];
        let boxes = said["boxes"].as_array().filter(|_| lock.is_some_and(|lock| said["lock"] == lock));
        boxes.into_iter().flatten().filter_map(Value::as_str)
    }
}
