//! What the judges' scores come to: who solved a task, by what mean, and where the judges parted.
//!
//! The book keeps the scores alone, `said` beside the mark `pending`. The mean and the mark are worked out here at every reading: they hang on who else
//! was judged, and a copy of them in the book would go stale with the next answer.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A judge, as the page names one: an agent and the model it said it ran on. One agent on two models is two judges.
pub(in crate::nominations) type Judge = (String, Option<String>, bool);

/// One answer the judges scored.
struct Judged<'book> {
    person: &'book str,
    said: &'book [Value],
}

impl Judged<'_> {
    fn judges(&self) -> BTreeSet<Judge> {
        self.said.iter().map(Verdicts::judge).collect()
    }

    /// The round of the first score the answer has.
    fn first(&self) -> Option<u64> {
        self.said.iter().filter_map(|one| one["round"].as_u64()).min()
    }
}

/// The scores of one task, read together.
pub(in crate::nominations) struct Verdicts;

impl Verdicts {
    /// The mark of an answer the judges are to score, and of one they did: `said` beside it tells the two apart.
    pub(in crate::nominations) const PENDING: &'static str = "pending";
    /// The mean an answer is solved from.
    pub(super) const PASS: u64 = 7;
    /// How far the highest score is from the lowest where the judges parted.
    const APART: u64 = 4;
    /// The highest score.
    pub(super) const MOST: u64 = 10;

    /// The judge who said `said`. The owner is one of the name of the account, and no agent of that name is taken for the owner.
    pub(in crate::nominations) fn judge(said: &Value) -> Judge {
        // absent-ok: a line without an agent is no line this program writes; it is a judge of its own, and counts with no other.
        let agent = said["agent"].as_str().unwrap_or_default().to_lowercase();
        // A model written otherwise is the same model: "Star 6.1" and "star-6.1".
        let plain = |model: &str| model.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        (agent, said["model"].as_str().map(plain), said["own"] == true)
    }

    /// The marks as every reader sees them: `results` of the book with the judges' scores made into marks. `shut` are the tasks whose names a round has
    /// closed again: their scores are left out, and the answers wait.
    pub(super) fn applied(results: &Value, shut: impl Fn(&str) -> bool) -> Value {
        let mut seen = results.clone();
        let mut tasks: BTreeMap<&str, Vec<Judged<'_>>> = BTreeMap::new();
        for (person, marks) in results.as_object().into_iter().flatten() {
            for (task, mark) in marks.as_object().into_iter().flatten().filter(|(_, mark)| mark["mark"] == Self::PENDING) {
                if let Some(row) = seen.pointer_mut(&Self::place(person, task)).and_then(Value::as_object_mut) {
                    // Whoever knows how long an answer took knows whose it is: the time is told with the names.
                    row.shift_remove("said");
                    row.insert("seconds".to_string(), Value::Null);
                }
                if let Some(said) = mark["said"].as_array().filter(|said| !said.is_empty() && !shut(task)) {
                    tasks.entry(task).or_default().push(Judged { person, said });
                }
            }
        }
        for (task, answers) in tasks {
            for (person, verdict) in Self::of_task(&answers) {
                let seconds = &results[person][task]["seconds"];
                if let Some(row) = seen.pointer_mut(&Self::place(person, task)).and_then(Value::as_object_mut) {
                    row.extend(verdict);
                    if row.get("mark").is_some_and(|mark| mark != Self::PENDING) {
                        row.insert("seconds".to_string(), seconds.clone());
                    }
                }
            }
        }
        seen
    }

    /// Where a mark stands among the results (RFC 6901): a participant's or a task's own number may hold any letter.
    fn place(person: &str, task: &str) -> String {
        let safe = |part: &str| part.replace('~', "~0").replace('/', "~1");
        format!("/{}/{}", safe(person), safe(task))
    }

    /// Models are compared by the same judges alone. The judges of the task's first round are the measure: an answer that lacks one of them is not
    /// compared, and waits. Of the others only the judges who scored each compared answer count, so that a model nobody compared before moves no other's mean.
    fn of_task<'book>(answers: &[Judged<'book>]) -> Vec<(&'book str, Map<String, Value>)> {
        let first = answers.iter().filter_map(Judged::first).min();
        let measure: BTreeSet<Judge> =
            answers.iter().flat_map(|answer| answer.said).filter(|one| one["round"].as_u64() == first).map(Self::judge).collect();
        let compared = |answer: &&Judged<'book>| answer.judges().is_superset(&measure);
        let jury = answers.iter().filter(compared).map(Judged::judges).reduce(|jury, more| &jury & &more);
        let verdict = |answer| (answer, jury.as_ref().filter(|_| compared(&answer)));
        answers.iter().map(verdict).map(|(answer, jury)| (answer.person, Self::verdict(answer.said, jury))).collect()
    }

    /// The scores of one answer, each with whether it counts, and what those that do come to. `jury` is none for an answer that is not compared.
    fn verdict(said: &[Value], jury: Option<&BTreeSet<Judge>>) -> Map<String, Value> {
        let counts = |one: &Value| jury.is_some_and(|jury| jury.contains(&Self::judge(one)));
        let lines: Vec<Value> = said
            .iter()
            .map(|one| {
                let mut line = one.clone();
                line["counts"] = json!(counts(one));
                line
            })
            .collect();
        let mut out = Map::from_iter([("said".to_string(), json!(lines))]);
        let scores: Vec<u64> = said.iter().filter(|one| counts(one)).filter_map(|one| one["score"].as_u64()).collect();
        out.extend(Self::sum(&scores));
        out
    }

    /// The mean of `scores`, the mark it gives and whether they lie far apart. No score, no mark.
    pub(super) fn sum(scores: &[u64]) -> Map<String, Value> {
        let (Some(low), Some(high)) = (scores.iter().min(), scores.iter().max()) else { return Map::new() };
        let (all, count) = (scores.iter().sum::<u64>(), scores.len() as u64);
        let solved = all >= Self::PASS * count;
        Map::from_iter([
            ("mark".to_string(), json!(if solved { "yes" } else { "no" })),
            ("mean".to_string(), json!(all as f64 / count as f64)),
            ("apart".to_string(), json!(high - low >= Self::APART)),
        ])
    }

    /// Whether the answer waits for judges: nobody scored it yet, or it lacks one of those the others were scored by. `mark` is one `applied` made.
    pub(in crate::nominations) fn waits(mark: &Value) -> bool {
        mark["mark"] == Self::PENDING
    }

    /// Leaves of the marks what an agent may know: whether an answer passed. By what mean and with whose scores is not for a judge of tomorrow.
    pub(super) fn bare(seen: &mut Value) {
        for mark in seen
            .as_object_mut()
            .into_iter()
            .flat_map(|people| people.values_mut())
            .filter_map(Value::as_object_mut)
            .flat_map(|marks| marks.values_mut())
        {
            if let Some(fields) = mark.as_object_mut() {
                fields.retain(|name, _| !matches!(name.as_str(), "said" | "mean" | "apart"));
            }
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
