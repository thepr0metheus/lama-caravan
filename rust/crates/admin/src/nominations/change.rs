//! One successful request has one revision. Only validated fields enter the book.
use super::{Book, Builds, emoji::Emojis};
use crate::domain::author::Author;
use rules::{AppError, EngineFolder};
use serde_json::{Value, json};
use std::collections::HashSet;

pub(crate) struct Change<'a> {
    pub(super) book: &'a mut Value,
    pub(super) entry: Value,
    revision: u64,
    builds: &'a Value,
    agent: bool,
}

impl<'a> Change<'a> {
    /// How a category checks its answers, `check` of it: the caravan compares them with the right one, which is what a category without the word does.
    pub(super) const ANSWER: &'static str = "answer";
    /// The same: judges score them, and the caravan alone knows whose they are (`Judging`).
    pub(super) const JUDGES: &'static str = "judges";
    /// The answers to a task somebody spoiled on purpose, each shut: a judge reads them among the models' own. The page tells nobody they are there.
    pub(super) const SPOILED: &'static str = "spoiled";

    pub(crate) fn apply(
        book: &'a mut Value,
        builds: &'a Value,
        op: &str,
        b: &Value,
        who: Author<'_>,
        at: i64,
    ) -> Result<Value, AppError> {
        let revision = b["revision"].as_u64().ok_or_else(|| Self::bad("revision"))?;
        if book["revision"] != revision {
            return Err(
                AppError::with_status("Read the current revision first", 409).said("nominationStale", [] as [(&str, &str); 0])
            );
        }
        let mut c = Self::own(book, op, who, at)?;
        c.builds = builds;
        c.agent = matches!(who, Author::Agent { .. });
        match op {
            "save" => c.save(b)?,
            "tasks" => c.tasks(b)?,
            "results" => c.results(b, false)?,
            "checked" if !c.agent => {
                c.entry["action"] = json!("results");
                c.results(b, true)?;
            }
            "participants" if !c.agent => c.participant(b)?,
            "undo" if !c.agent => c.undo(b)?,
            "delete" if !c.agent => c.delete(b)?,
            _ => return Err(Self::bad("action")),
        }
        if Book::rows(&c.book["tasks"]).count() > 2000 {
            return Err(Self::limit("tasks", 2000));
        }
        if Book::rows(&c.book["nominations"]).count() > 60 {
            return Err(Self::limit("nominations", 60));
        }
        c.finish(op == "checked")
    }

    /// A change of the book as it stands: the caravan makes it of what it knows itself, and nobody read a revision to begin from.
    pub(super) fn own(book: &'a mut Value, op: &str, who: Author<'_>, at: i64) -> Result<Self, AppError> {
        let revision = book["revision"].as_u64().and_then(|last| last.checked_add(1)).ok_or_else(Book::unavailable)?;
        let entry = json!({"id":revision,"by":who.json(),"at":at,"action":op,"added":0,"removed":0,"before":{},"categories":[]});
        Ok(Self { book, builds: &Value::Null, revision, entry, agent: false })
    }

    pub(crate) fn bad(field: &str) -> AppError {
        AppError::new(format!("Invalid or unexpected field ({field})")).said("nominationInvalid", [("field", field)])
    }

    fn limit(field: &str, max: usize) -> AppError {
        AppError::new(format!("{field} exceeds {max}"))
            .said("nominationLimit", [("field", field.to_string()), ("max", max.to_string())])
    }

    fn item(index: usize, error: AppError) -> AppError {
        let n = (index + 1).to_string();
        AppError::new(format!("Item {n}: {error}")).said("nominationItem", [("index", n)])
    }

    pub(crate) fn fields(v: &Value, allowed: &[&str]) -> Result<(), AppError> {
        if !v.as_object().is_some_and(|o| o.keys().all(|k| allowed.contains(&k.as_str()))) {
            return Err(Self::bad("fields"));
        }
        Ok(())
    }

    pub(crate) fn word<'b>(b: &'b Value, k: &str, max: usize) -> Result<&'b str, AppError> {
        let text = b[k].as_str().filter(|s| !s.trim().is_empty()).ok_or_else(|| Self::bad(k))?;
        if text.chars().count() > max {
            return Err(Self::limit(k, max));
        }
        Ok(text)
    }

    fn list<'b>(b: &'b Value, k: &str) -> Result<&'b [Value], AppError> {
        match b.get(k) {
            None => Ok(&[]),
            Some(Value::Array(items)) => Ok(items),
            _ => Err(Self::bad(k)),
        }
    }

    fn save(&mut self, b: &Value) -> Result<(), AppError> {
        Self::fields(b, &["revision", "id", "name", "meaning", "hidden", "threshold", "order", "check", Emojis::FIELD])?;
        let new = b.get("id").is_none();
        let id = if new { format!("n{}", self.revision) } else { Self::word(b, "id", 120)?.to_owned() };
        let mut row = self.book["nominations"][&id].clone();
        if new {
            Self::word(b, "name", 120)?;
            let last = Book::rows(&self.book["nominations"]).filter_map(|n| n["order"].as_u64()).max();
            let order = last.map_or(Some(0), |n| n.checked_add(1)).ok_or_else(|| Self::bad("order"))?;
            row = json!({"id":id,"order":order});
            self.entry["added"] = json!(1);
        } else if row.is_null() {
            return Err(Self::bad("id"));
        }
        for (k, max) in [("name", 120), ("meaning", 2000)] {
            if b.get(k).is_some() {
                if !(b[k].is_null() && (k == "meaning" || row["source"].is_string())) {
                    Self::word(b, k, max)?;
                }
                row[k] = b[k].clone();
            }
        }
        for k in ["hidden", "threshold", "order", "check"] {
            if let Some(v) = b.get(k) {
                let ok = match k {
                    "check" => id != "all" && !v.is_null() && Self::judged_by(v).is_ok(),
                    "hidden" => v.is_boolean(),
                    "threshold" => v.is_null() || v.as_u64().is_some_and(|n| (1..=2000).contains(&n)),
                    _ => v.is_u64(),
                };
                if !ok {
                    return Err(Self::bad(k));
                }
                row[k] = v.clone();
            }
        }
        if let Some(said) = b.get(Emojis::FIELD) {
            row[Emojis::FIELD] = json!(Emojis::of(self.book).given(&id, said)?);
        }
        self.category(&id);
        self.put("nominations", &id, row)
    }

    fn tasks(&mut self, b: &Value) -> Result<(), AppError> {
        Self::fields(b, &["revision", "nomination", "add", "remove", "restore", "replace"])?;
        let nom = Self::word(b, "nomination", 120)?;
        if nom == "all" || self.book["nominations"][nom].is_null() {
            return Err(Self::bad("nomination"));
        }
        self.category(nom);
        let mut ids = Vec::new();
        let mut removed = 0;
        let mut seen = HashSet::new();
        for kind in ["remove", "restore", "replace", "add"] {
            for (i, v) in Self::list(b, kind)?.iter().enumerate() {
                let result = (|| {
                    if kind != "add" {
                        let old = if kind == "replace" { &v["task"] } else { v };
                        let id = old.as_str().filter(|id| seen.insert(*id)).ok_or_else(|| Self::bad("task"))?;
                        let mut t = self.book["tasks"][id].clone();
                        let remove = kind != "restore";
                        if t["nomination"] != nom || (t["removed"] == true) == remove {
                            return Err(Self::bad("task"));
                        }
                        if remove {
                            t["removed"] = json!(true);
                            removed += 1;
                        } else if let Some(o) = t.as_object_mut() {
                            o.shift_remove("removed");
                        }
                        self.put("tasks", id, t)?;
                    }
                    if matches!(kind, "add" | "replace") {
                        let id = format!("t{}-{}", self.revision, ids.len() + 1);
                        let task = self.task(v, &id, nom, kind == "replace")?;
                        self.put("tasks", &id, task)?;
                        ids.push(id);
                    }
                    Ok(())
                })();
                result.map_err(|e| Self::item(i, e))?;
            }
        }
        self.entry["added"] = json!(ids.len() + Self::list(b, "restore")?.len());
        self.entry["removed"] = json!(removed);
        self.entry["ids"] = json!(ids);
        Ok(())
    }

    fn task(&self, v: &Value, id: &str, nom: &str, replace: bool) -> Result<Value, AppError> {
        let fields = ["text", "title", "answer", "rule", Self::SPOILED, "task"];
        Self::fields(v, if replace { &fields } else { &fields[..5] })?;
        let text = Self::word(v, "text", 8000)?;
        let mut t = json!({"id":id,"nomination":nom,"text":text,"by":self.entry["by"],"at":self.entry["at"]});
        for (k, max) in [("title", 120), ("answer", 2000), ("rule", 2000)] {
            if v.get(k).is_some() {
                t[k] = json!(Self::word(v, k, max)?)
            }
        }
        self.checked(v, nom)?;
        if let Some(boxes) = v.get(Self::SPOILED) {
            t[Self::SPOILED] = boxes.clone();
        }
        Ok(t)
    }

    /// Whether judges check a category, `check` being its word for it; a category without one compares.
    pub(super) fn judged_by(check: &Value) -> Result<bool, AppError> {
        match check.as_str() {
            Some(Self::JUDGES) => Ok(true),
            Some(Self::ANSWER) => Ok(false),
            None if check.is_null() => Ok(false),
            _ => Err(Self::bad("check")),
        }
    }

    /// Whether a task can be checked the way its category is. The caravan compares an answer with `answer`; judges score it by `rule`, which says what is
    /// worth a 10. One task has one of the two. An agent brings answers spoiled on purpose along with a rule: without them nobody sees which judge sleeps.
    fn checked(&self, v: &Value, nom: &str) -> Result<(), AppError> {
        let (judged, has) = (Self::judged_by(&self.book["nominations"][nom]["check"])?, |k: &str| v.get(k).is_some());
        if judged {
            if has("answer") {
                return Err(Self::bad("answer"));
            }
            if !has("rule") {
                return Err(Self::bad("rule"));
            }
            if self.agent && !has(Self::SPOILED) {
                return Err(Self::bad(Self::SPOILED));
            }
        } else if let Some(k) = ["rule", Self::SPOILED].into_iter().find(|k| has(k)) {
            return Err(Self::bad(k));
        }
        Ok(())
    }

    fn participant(&mut self, b: &Value) -> Result<(), AppError> {
        Self::fields(b, &["revision", "participant", "cell", "passes", "builtIn", "reasoning", "name", "hidden"])?;
        let people = Book::people(self.book, self.builds);
        let mut p = if b.get("cell").is_some() {
            let mut build = Builds::public(&self.builds[Self::word(b, "cell", 120)?]);
            if build.is_null() || b.get("participant").is_some() {
                return Err(Self::bad("cell"));
            }
            if let Some(n) = b.get("passes") {
                let count = n.as_u64().filter(|n| *n <= 128).ok_or_else(|| Self::bad("passes"))?;
                let n = json!(crate::domain::runner::LayerPasses::normalized(count as u32));
                let built = n != 0 && b["builtIn"] == true;
                let known = build["passChoices"].as_array().is_some_and(|l| l.contains(&n));
                if n != 0 && n != build["passes"] && !known && !built {
                    return Err(Self::bad("passes"));
                }
                build["passes"] = n;
                build["builtIn"] = json!(built);
            }
            if !b["reasoning"].is_null() {
                if !matches!(b["reasoning"].as_str(), Some("short" | "long")) {
                    return Err(Self::bad("reasoning"));
                }
                build["reasoning"] = b["reasoning"].clone();
            }
            build["id"] = Builds::key(&build);
            let key = build["id"].as_str().ok_or_else(Book::unavailable)?;
            if people[key].is_object() { people[key].clone() } else { build }
        } else {
            if ["passes", "builtIn", "reasoning"].iter().any(|k| b.get(*k).is_some()) {
                return Err(Self::bad("passes"));
            }
            people[Self::word(b, "participant", 120)?].clone()
        };
        let id = Self::word(&p, "id", 120)?.to_owned();
        if let Some(name) = b.get("name") {
            p["name"] = if name.is_null() {
                json!(crate::benchmarks::Benchmarks::model_label(Self::word(&p, "file", 8192)?))
            } else {
                json!(Self::word(b, "name", 120)?)
            };
        }
        if let Some(hidden) = b.get("hidden") {
            if !hidden.is_boolean() {
                return Err(Self::bad("hidden"));
            }
            p["hidden"] = hidden.clone();
        }
        self.entry["participant"] = json!(id);
        self.put("participants", &id, p)
    }

    fn tested_at(&self, b: &Value) -> Result<String, AppError> {
        let Some(day) = b.get("testedAt") else {
            return self.entry["at"].as_i64().and_then(os::LocalTime::of).map(|t| t.date()).ok_or_else(Book::unavailable);
        };
        let day = day.as_str().filter(|s| s.len() == 10).ok_or_else(|| Self::bad("testedAt"))?;
        crate::common::misc::IsoMoment::epoch(day)
            .and_then(|n| os::LocalTime::of(n as i64))
            .map(|t| t.date())
            .filter(|d| d == day)
            .ok_or_else(|| Self::bad("testedAt"))
    }

    /// The version participant `p` answered on, and its build from now on. The page names the version of that build and compares the marks with it, so one that
    /// answered a check on another version takes its place. It is the page's as long as no other one runs as the participant did (`Book::people`, #792).
    fn answered_by(&self, b: &Value, p: &Value, checked: bool) -> Result<(Value, Value), AppError> {
        if checked {
            // One participant may have several matching builds. Only the one in the queue answered.
            let item = super::checks::Checks::current(&self.book["check"]).ok_or_else(Book::unavailable)?;
            let cell = item[2].as_str().ok_or_else(Book::unavailable)?;
            let version = self.builds[cell]["version"].clone();
            let cell = if version == p["version"] { p["cell"].clone() } else { json!(cell) };
            return Ok((version, cell));
        }
        if b.get("version").is_none() {
            return Ok((p["version"].clone(), p["cell"].clone()));
        }
        let version = Self::word(b, "version", EngineFolder::MOST)?;
        if !EngineFolder::holds(version) {
            return Err(Self::bad("version"));
        }
        Ok((json!(version), p["cell"].clone()))
    }

    fn results(&mut self, b: &Value, checked: bool) -> Result<(), AppError> {
        Self::fields(b, &["revision", "participant", "version", "testedAt", "results"])?;
        let day = self.tested_at(b)?;
        let id = Self::word(b, "participant", 120)?;
        let people = Book::people(self.book, self.builds);
        let p = &people[id];
        if p.is_null() || (self.agent && p["hidden"] == true) {
            return Err(Self::bad("participant"));
        }
        let (version, cell) = self.answered_by(b, p, checked)?;
        let items = Self::list(b, "results")?;
        if items.is_empty() {
            return Err(Self::bad("results"));
        }
        let mut seen = HashSet::new();
        for (i, m) in items.iter().enumerate() {
            let checked = (|| {
                Self::fields(m, &["task", "mark", "seconds"])?;
                let task = Self::word(m, "task", 120)?;
                let t = &self.book["tasks"][task];
                if t.is_null() || t["removed"] == true || !seen.insert(task) {
                    return Err(Self::bad("task"));
                }
                let mark = Self::word(m, "mark", 8)?;
                if !(matches!(mark, "yes" | "no" | "timeout" | "skip") || checked && matches!(mark, "format" | "pending")) {
                    return Err(Self::bad("mark"));
                }
                if matches!(mark, "yes" | "no") && t["rule"].is_string() {
                    return Err(AppError::new("judges mark the answers to this task, by its rule"));
                }
                if !m["seconds"].is_null() && (mark == "skip" || !m["seconds"].as_f64().is_some_and(|n| n >= 0.0)) {
                    return Err(Self::bad("seconds"));
                }
                let nom = Self::word(t, "nomination", 120)?.to_owned();
                self.category(&nom);
                self.put_mark(id, task, json!({"mark":mark,"seconds":m["seconds"],"version":version,"testedAt":day}))
            })();
            checked.map_err(|e| Self::item(i, e))?;
        }
        let stored = &self.book["participants"][id];
        if stored.is_null() || cell != p["cell"] {
            let mut person = if stored.is_null() { p.clone() } else { stored.clone() };
            person["cell"] = cell;
            self.put("participants", id, person)?
        }
        self.entry["count"] = json!(items.len());
        self.entry["participant"] = json!(id);
        Ok(())
    }
}
