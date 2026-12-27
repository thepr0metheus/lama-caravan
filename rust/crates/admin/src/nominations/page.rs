//! The page and the agent see the same scores. Inverse changes stay on disk.
use super::{Book, Change, Scores, Verdicts, emoji::Emojis};
use rules::AppError;
use serde_json::{Value, json};

impl Book {
    pub(crate) fn page(book: &Value, builds: &Value, agent: bool) -> Value {
        let mut people = Self::people(book, builds);
        let mut results = book["results"].clone();
        let mut tasks = book["tasks"].clone();
        if agent && let Some(rows) = people.as_object_mut() {
            rows.retain(|_, p| p["hidden"] != true);
        }
        if let Some(rows) = results.as_object_mut() {
            rows.retain(|id, _| people[id]["hidden"] != true && !people[id].is_null());
        }
        if let Some(rows) = tasks.as_object_mut() {
            for (id, t) in rows {
                let marks = Self::rows(&results).map(|m| &m[id]["mark"]).filter(|m| m.is_string() && *m != "skip");
                let waiting = marks.clone().filter(|m| **m == Verdicts::PENDING).count();
                t["fresh"] = json!(marks.clone().next().is_none());
                t["asked"] = json!(marks.clone().count() - waiting);
                t["waiting"] = json!(waiting);
                t["solved"] = json!(marks.filter(|m| *m == "yes").count());
                // That there are spoiled answers is told to nobody but the owner, and as a number alone (`Judging::page`).
                if let Some(fields) = t.as_object_mut() {
                    fields.shift_remove(Change::SPOILED);
                }
            }
        }
        let changes: Vec<_> = book["changes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| !agent || c["participant"].as_str().is_none_or(|p| !people[p].is_null()))
            .map(Change::public)
            .collect();
        let scores = Scores::of(book, &people).page();
        let mut out = json!({"revision":book["revision"],"ok":true});
        out["nominations"] = Self::nominations(book, &changes, agent);
        out["participants"] = Scores::keep(book, people);
        out["tasks"] = tasks;
        out["results"] = results;
        out["scores"] = scores;
        out["changes"] = Value::Array(changes);
        if !agent {
            out["builds"] = builds
                .as_object()
                .into_iter()
                .flatten()
                .map(|(id, build)| (id.clone(), super::Builds::public(build)))
                .collect::<serde_json::Map<_, _>>()
                .into()
        }
        out
    }

    /// Each nomination with its emoji and its last change, and for an agent with the words of its name and its meaning.
    fn nominations(book: &Value, changes: &[Value], agent: bool) -> Value {
        let mut nominations = book["nominations"].clone();
        let emojis = Emojis::of(book);
        if let Some(rows) = nominations.as_object_mut() {
            for (id, n) in rows {
                if agent {
                    Self::describe(id, n);
                }
                n[Emojis::FIELD] = json!(emojis.category(id));
                n["last"] =
                    json!(changes.iter().rev().find(|c| !Change::in_progress(book, &c["id"]) && Change::in_category(c, id)));
            }
        }
        nominations
    }

    fn describe(id: &str, n: &mut Value) {
        if let Some((.., name, meaning)) = Self::START.iter().find(|row| row.0 == id) {
            if n["name"].is_null() {
                n["name"] = json!(name);
            }
            if n["meaning"].is_null() {
                n["meaning"] = json!(meaning);
            }
        }
    }

    /// The category `id` with the words of its name and its meaning. The overall one has no tasks of its own, and nothing is ordered for it.
    pub(super) fn described(book: &Value, id: &str) -> Result<Value, AppError> {
        let mut row = book["nominations"][id].clone();
        if id == "all" || row.is_null() {
            return Err(Change::bad("nomination"));
        }
        Self::describe(id, &mut row);
        Ok(row)
    }

    /// A task as the agent is to send it. Judges score an answer by a rule, and what is spoiled on purpose shows which of them reads.
    fn example(judged: bool) -> Value {
        if judged {
            json!({"title":"Example","text":"Explain in three paragraphs how a bicycle keeps its balance.",
                "rule":"10: three paragraphs, the cause is right, no foreign words, the last paragraph sums up.",
                "spoiled":[{"text":"An answer that looks good and breaks the rule.","what":"The last paragraph sums up nothing"}]})
        } else {
            json!({"title":"Example","text":"What is 3 + 4?","answer":"7"})
        }
    }

    fn task_example(book: &Value, b: &Value, id: &str, (count, judged): (u64, bool)) -> Result<(String, Value), AppError> {
        let mut task = Self::example(judged);
        let mut example = json!({"revision":book["revision"],"nomination":if id.is_empty(){"NEW_ID"}else{id}});
        let mut replace = String::new();
        if let Some(ids) = b.get("replace") {
            let list =
                ids.as_array().filter(|l| !id.is_empty() && l.len() as u64 == count).ok_or_else(|| Change::bad("replace"))?;
            let mut unique = std::collections::HashSet::new();
            for item in list {
                let key = item.as_str().ok_or_else(|| Change::bad("replace"))?;
                let old = &book["tasks"][key];
                if old["nomination"] != id || old["removed"] == true || !unique.insert(key) {
                    return Err(Change::bad("replace"));
                }
            }
            replace = format!("Replace only these easy tasks with harder ones, one per ID: {ids}.");
            task["task"] = ids[0].clone();
            example["replace"] = json!([task]);
        } else {
            example["add"] = json!([task]);
        }
        Ok((replace, example))
    }

    /// What the agent writes, in one phrase and in full.
    fn work(judged: bool) -> (&'static str, &'static str) {
        if judged {
            (
                "You only write questions, the rules their answers are scored by, and spoiled answers",
                "Write standalone tasks that have no single right answer. Avoid duplicates. Judges score every answer from 0 to 10 by \"rule\": say in it what an answer must have to get 10. In \"spoiled\" give from 1 to 5 answers that look good and break the rule on purpose, each in a way of its own and as long as a whole answer would be. Beside its \"text\" say in \"what\" what you did to it, up to 120 characters in the language of the task, for example \"Two foreign words are put in\": the person reads it once the judges are done. The caravan mixes them in to test the judges, so tell nobody about them: neither in the title nor in the text nor in your report.",
            )
        } else {
            (
                "You only write questions and reference answers",
                "Write standalone tasks with short, verifiable answers. Avoid duplicates. Check each answer with a program and solve it again independently. If the answers disagree, omit the task.",
            )
        }
    }

    pub(crate) fn brief(book: &Value, b: &Value, address: &str) -> Result<Value, AppError> {
        Change::fields(b, &["nomination", "name", "meaning", "check", "count", "wish", "replace"])?;
        let count = b["count"].as_u64().filter(|n| (1..=2000).contains(n)).ok_or_else(|| Change::bad("count"))?;
        let wish = if b.get("wish").is_some() {
            format!("\nThe person's wish: {}", Change::word(b, "wish", 2000)?)
        } else {
            String::new()
        };
        let mut row = json!({});
        let id = if b.get("nomination").is_some() {
            let id = Change::word(b, "nomination", 120)?;
            row = Self::described(book, id)?;
            id
        } else {
            ""
        };
        for (key, max) in [("name", 120), ("meaning", 2000)] {
            if b.get(key).is_some() {
                row[key] = json!(Change::word(b, key, max)?);
            }
        }
        if let Some(check) = b.get("check") {
            row["check"] = check.clone();
        }
        let judged = Change::judged_by(&row["check"])?;
        let name = Change::word(&row, "name", 120)?;
        let meaning = row["meaning"].as_str().unwrap_or("");
        let start = if id.is_empty() {
            let mut create = json!({"revision":book["revision"],"name":name,"meaning":row["meaning"]});
            if judged {
                create["check"] = json!(Change::JUDGES);
            }
            format!(
                "Create the category first: POST {address}/api/agent/nominations/save with the current revision, for example {create}. Use change.categories[0] from the reply as the new category ID and use its revision."
            )
        } else {
            format!("Use category {id}.")
        };
        let (replace, example) = Self::task_example(book, b, id, (count, judged))?;
        let (yours, how) = Self::work(judged);
        let text=format!("Write {count} tasks for LAMA CARAVAN. Home models solve them. {yours}.
Category: {name}. {meaning}{wish}

1. Use your own token with nominations.write. GET {address}/api/agent/nominations to read the current revision, tasks, reference answers and solved counts.
2. {start} {replace}
3. {how}
4. Send all tasks in one POST {address}/api/agent/nominations/tasks using the latest revision. Example body:
{example}
5. Leave all other categories unchanged. Do not run any checks on models or send model answers. Report which tasks you added or replaced.");
        Ok(json!({"text":text}))
    }
}
