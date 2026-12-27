//! Count each question once, then project the same marks into a category and the overall row.
use super::{Book, Change, Verdicts};
use crate::common::judges_mean::JudgesMean;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) struct Scores<'a> {
    book: &'a Value,
    people: Vec<&'a Value>,
}

impl<'a> Scores<'a> {
    pub fn of(book: &'a Value, people: &'a Value) -> Self {
        Self { book, people: Book::rows(people).filter(|p| p["hidden"] != true).collect() }
    }

    fn marks(&self, p: &Value) -> &'a Value {
        &self.book["results"][Self::id(p)]
    }

    fn id(v: &Value) -> &str {
        // absent-ok: no saved row can be addressed by the empty string.
        v["id"].as_str().unwrap_or("")
    }

    fn state(solved: usize, (asked, waiting): (usize, usize), total: usize, need: usize) -> &'static str {
        if asked == 0 {
            if waiting == 0 { "none" } else { "wait" }
        } else if solved >= need {
            "yes"
        } else if solved + total - asked < need {
            "no"
        } else {
            "part"
        }
    }

    fn score(&self, p: &Value, ids: &[&str], need: usize) -> Value {
        let marks = self.marks(p);
        let (mut solved, mut asked, mut waiting, mut seconds, mut timed, mut stale) = (0, 0, 0, 0.0, 0, false);
        for id in ids {
            let m = &marks[*id];
            if m.is_null() || m["mark"] == "skip" {
                continue;
            }
            // Neither solved nor failed: a judge has not said yet.
            if Verdicts::waits(m) {
                waiting += 1;
                continue;
            }
            asked += 1;
            solved += usize::from(m["mark"] == "yes");
            if let Some(time) = m["seconds"].as_f64() {
                seconds += time;
                timed += 1;
            }
            stale |= p["version"].is_string() && m["version"].is_string() && p["version"] != m["version"];
        }
        json!({"participant":p["id"],"solved":solved,"asked":asked,"waiting":waiting,"stale":stale,
         "seconds":(timed>0).then(||seconds/f64::from(timed)), "state":Self::state(solved,(asked,waiting),ids.len(),need)})
    }

    /// `people` with what each hidden one of them keeps in its row: it comes back with the participant and goes with the tasks, and no score and no count of a category knows of it (#793).
    /// An agent's `people` have no hidden one.
    pub fn keep(book: &Value, mut people: Value) -> Value {
        for p in people.as_object_mut().into_iter().flat_map(|rows| rows.values_mut()).filter(|p| p["hidden"] == true) {
            if let Some(kept) = Self::kept(book, p) {
                p["kept"] = kept;
            }
        }
        people
    }

    /// How the hidden participant `p` did in the tasks there are, the versions it answered on before the one of now, and the ids of the tasks it has a mark in, removed ones among them.
    /// None for one without a mark.
    fn kept(book: &Value, p: &Value) -> Option<Value> {
        let marks = book["results"][Self::id(p)].as_object()?;
        let tasks: Vec<_> =
            marks.iter().filter(|(_, m)| m["mark"].is_string() && m["mark"] != "skip").map(|(id, _)| id.as_str()).collect();
        let there: Vec<_> = tasks.iter().copied().filter(|id| book["tasks"][*id]["removed"] != true).collect();
        let old: BTreeSet<_> =
            there.iter().filter_map(|id| marks[*id]["version"].as_str()).filter(|v| p["version"] != *v).collect();
        let score = Scores { book, people: vec![] }.score(p, &there, 0);
        (!tasks.is_empty()).then(|| {
            json!({"solved":score["solved"],"asked":score["asked"],"waiting":score["waiting"],"stale":score["stale"],"old":old,"tasks":tasks})
        })
    }

    /// The judges' mean of a participant over those of the tasks that have one, as a person reads it. None where no judge has scored it yet.
    fn mean(&self, p: &Value, ids: &[&str]) -> Option<f64> {
        let marks = self.marks(p);
        let means: Vec<_> = ids.iter().filter_map(|id| marks[*id]["mean"].as_f64()).collect();
        (!means.is_empty()).then(|| JudgesMean::shown(means.iter().sum::<f64>() / means.len() as f64))
    }

    fn pairs(&self, ids: &[&str]) -> Vec<Value> {
        let mut pairs = Vec::new();
        for p in self.people.iter().filter(|p| p["passes"].as_u64().is_some_and(|n| n > 0) && p["builtIn"] != true) {
            let Some(q) = self
                .people
                .iter()
                .find(|q| q["passes"] == 0 && ["file", "engine", "thinking", "reasoning"].iter().all(|k| p[*k] == q[*k]))
            else {
                continue;
            };
            let (plain, repeated) = (self.marks(q), self.marks(p));
            let (mut common, mut delta) = (0, 0);
            for id in ids {
                let (a, b) = (&plain[*id]["mark"], &repeated[*id]["mark"]);
                if [a, b].iter().any(|mark| mark.is_null() || **mark == "skip" || **mark == Verdicts::PENDING) {
                    continue;
                }
                common += 1;
                delta += i32::from(b == "yes") - i32::from(a == "yes");
            }
            pairs.push(json!({"plain":q["id"],"repeated":p["id"],"common":common,"delta":(common>0).then_some(delta)}));
        }
        pairs
    }

    fn row(&self, n: &Value, tasks: &[(&str, bool)]) -> Value {
        let ids: Vec<_> = tasks.iter().filter_map(|(id, asked)| asked.then_some(*id)).collect();
        let total = ids.len();
        let need = n["threshold"].as_u64().map_or_else(|| (total * 4).div_ceil(5), |v| total.min(v as usize));
        let mut scores: Vec<_> = self.people.iter().map(|p| self.score(p, &ids, need)).collect();
        if n["check"] == Change::JUDGES {
            for (p, score) in self.people.iter().zip(&mut scores) {
                if let Some(mean) = self.mean(p, &ids) {
                    score["mean"] = json!(mean);
                }
            }
        }
        // Whom no judge has scored stands after everybody they did, and whom nobody has timed after everybody timed. An agent is told no mean (`Verdicts::bare`), and
        // its rows go by the solved and the time: neither their order nor the best one tells it the mean.
        let mean = |v: &Value| v["mean"].as_f64().unwrap_or(f64::NEG_INFINITY);
        let time = |v: &Value| v["seconds"].as_f64().unwrap_or(f64::INFINITY);
        scores.sort_by(|a, b| {
            let solved = b["solved"].as_u64().cmp(&a["solved"].as_u64());
            solved.then_with(|| mean(b).total_cmp(&mean(a))).then_with(|| time(a).total_cmp(&time(b)))
        });
        let tried = scores.iter().filter(|s| s["state"] != "none" && s["state"] != "wait");
        let best = tried.clone().next().map(|s| &s["participant"]);
        let passed = scores.iter().filter(|s| s["state"] == "yes").count();
        json!({"total":total,"fresh":tasks.len()-total,"scored":ids,"need":need,"best":best,
            "tried":tried.count(),"passed":passed,"scores":scores,"pairs":self.pairs(&ids)})
    }

    pub fn page(&self) -> Value {
        let active: Vec<_> = Book::rows(&self.book["tasks"])
            .filter(|t| t["removed"] != true)
            .map(|t| {
                let id = Self::id(t);
                let asked = self.people.iter().any(|p| {
                    let mark = &self.marks(p)[id]["mark"];
                    mark.is_string() && mark != "skip"
                });
                (id, &t["nomination"], asked)
            })
            .collect();
        let mut out = json!({});
        for n in Book::rows(&self.book["nominations"]) {
            let id = Self::id(n);
            let tasks: Vec<_> = active
                .iter()
                .filter(|(_, category, _)| id == "all" || *category == id)
                .map(|(id, _, asked)| (*id, *asked))
                .collect();
            out[id] = self.row(n, &tasks);
        }
        out
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
