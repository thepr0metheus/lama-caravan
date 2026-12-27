//! Keep inverse edits private. Permanent removal also discards the inverses that could bring a question back.
use super::{Book, Change, emoji::Emojis};
use rules::AppError;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};

impl Book {
    /// The questions a change deleted for good. It stays on the disk, like the inverse of a change.
    const ERASED: &'static str = "erased";

    /// What tells a question from every other, of any book: its number, and when it was made. The number alone does not. A lost book is begun anew, and it
    /// counts from one again.
    fn question(number: &str, task: &Value) -> String {
        format!("{number}@{}", task["at"])
    }

    /// The question `book` asks under `number` now. None for a number it does not know.
    pub(super) fn asked(book: &Value, number: &str) -> Option<String> {
        book["tasks"].get(number).map(|task| Self::question(number, task))
    }

    /// The number `book` asks `question` under. None when it does not ask it.
    pub(super) fn number<'said>(book: &Value, question: &'said str) -> Option<&'said str> {
        let (number, _) = question.rsplit_once('@')?;
        (Self::asked(book, number).as_deref() == Some(question)).then_some(number)
    }

    /// The questions `book` says were deleted for good. One it does not know may still stand in another copy of it: a lost book is begun anew, and a copy of
    /// yesterday does not know the tasks of today.
    pub(super) fn erased(book: &Value) -> HashSet<String> {
        let said = book["changes"].as_array().into_iter().flatten().filter_map(|change| change[Self::ERASED].as_array());
        said.flatten().filter_map(Value::as_str).map(str::to_string).collect()
    }

    /// Whether the change `revision` of `book` put or took back the mark of `person` at `task`.
    pub(super) fn marked(book: &Value, revision: &Value, person: &str, task: &str) -> bool {
        let mut last = book["changes"].as_array().into_iter().flatten().rev();
        last.find(|change| change["id"] == *revision)
            .is_some_and(|change| change["before"]["results"][person].get(task).is_some())
    }
}

impl Change<'_> {
    pub(super) fn category(&mut self, id: &str) {
        if let Some(ids) = self.entry["categories"].as_array_mut()
            && !ids.iter().any(|v| v == id)
        {
            ids.push(json!(id));
        }
    }

    pub(super) fn put(&mut self, section: &str, id: &str, value: Value) -> Result<(), AppError> {
        self.entry["before"][section][id] = self.book[section][id].clone();
        Self::set(&mut self.book[section], id, value)
    }

    pub(super) fn put_mark(&mut self, p: &str, id: &str, value: Value) -> Result<(), AppError> {
        self.entry["before"]["results"][p][id] = self.book["results"][p][id].clone();
        Self::set(&mut self.book["results"][p], id, value)
    }

    fn set(rows: &mut Value, id: &str, value: Value) -> Result<(), AppError> {
        if value.is_null() {
            rows.as_object_mut().ok_or_else(Book::unavailable)?.shift_remove(id);
        } else {
            rows[id] = value
        }
        Ok(())
    }

    // A run has one inverse. Keep the first value of each mark, including a missing one.
    fn join_check(&mut self, mut first: Value) -> Result<(), AppError> {
        for category in first["categories"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            self.category(category);
        }
        let person = self.entry["participant"].as_str().ok_or_else(Book::unavailable)?;
        let before = &mut first["before"];
        for (task, old) in self.entry["before"]["results"][person].as_object().into_iter().flatten() {
            if before["results"][person].get(task).is_none() {
                before["results"][person][task] = old.clone();
            }
        }
        if let Some(old) = self.entry["before"]["participants"].get(person) {
            before["participants"][person] = old.clone();
        }
        self.entry["before"] = before.take();
        self.entry["id"] = first["id"].take();
        self.entry["count"] = json!(first["count"].as_u64().ok_or_else(Book::unavailable)? + 1);
        if self.entry["participant"] != first["participant"] {
            self.entry.as_object_mut().ok_or_else(Book::unavailable)?.shift_remove("participant");
            // Eight participants at one task are eight marks and not eight tasks: a run of several says both numbers.
            let marks = self.entry["before"]["results"].as_object().ok_or_else(Book::unavailable)?;
            let tasks: BTreeSet<&String> = marks.values().filter_map(Value::as_object).flat_map(|own| own.keys()).collect();
            let (people, tasks) = (marks.len(), tasks.len());
            self.entry["people"] = json!(people);
            self.entry["tasks"] = json!(tasks);
        }
        Ok(())
    }

    pub(super) fn finish(mut self, checked: bool) -> Result<Value, AppError> {
        if self.entry["before"] == json!({}) && self.entry["action"] != "delete" {
            return Err(Self::bad("change"));
        }
        self.book["results"]
            .as_object_mut()
            .ok_or_else(Book::unavailable)?
            .retain(|_, marks| !marks.as_object().is_some_and(|o| o.is_empty()));
        // History IDs and the edit revision coincide until the first automatic check.
        let revision = self.book["revision"].as_u64().ok_or_else(Book::unavailable)?;
        let last = self.book["lastChange"].as_u64().unwrap_or(revision).max(revision);
        let previous = self.book["check"]["history"].clone();
        let changes = self.book["changes"].as_array_mut().ok_or_else(Book::unavailable)?;
        // Only adjacent marks share an undo. An intervening edit keeps its place in time.
        if checked && changes.last().is_some_and(|c| c["id"] == previous) {
            let first = changes.pop().ok_or_else(Book::unavailable)?;
            self.join_check(first)?;
        } else {
            self.entry["id"] = json!(last.checked_add(1).ok_or_else(Book::unavailable)?);
            self.book["lastChange"] = self.entry["id"].clone();
        }
        if checked {
            self.book["check"]["history"] = self.entry["id"].clone();
        } else {
            self.book["revision"] = json!(revision + 1);
        }
        let answer = json!({"ok":true,"revision":self.book["revision"],"change":Self::public(&self.entry),
            "ids":self.entry["ids"],"participant":self.entry["participant"]});
        let changes = self.book["changes"].as_array_mut().ok_or_else(Book::unavailable)?;
        changes.push(self.entry.take());
        if changes.len() > 200 {
            changes.remove(0);
        }
        Ok(answer)
    }

    pub(crate) fn public(change: &Value) -> Value {
        let mut out = json!({});
        for (k, v) in change.as_object().into_iter().flatten() {
            if k != "before" && k != Book::ERASED {
                out[k] = v.clone()
            }
        }
        out
    }

    fn touches(c: &Value, task: &str) -> bool {
        let patch = &c["before"];
        patch["tasks"].get(task).is_some() || Book::rows(&patch["results"]).any(|m| m.get(task).is_some())
    }

    fn conflicts(first: &Value, later: &Value) -> bool {
        let (a, b) = (&first["before"], &later["before"]);
        for (id, old) in a["nominations"].as_object().into_iter().flatten() {
            if b["nominations"].get(id).is_some() || (old.is_null() && Self::in_category(later, id)) {
                return true;
            }
        }
        for (id, _) in a["participants"].as_object().into_iter().flatten() {
            if b["participants"].get(id).is_some() || b["results"].get(id).is_some() {
                return true;
            }
        }
        for (id, _) in a["tasks"].as_object().into_iter().flatten() {
            if Self::touches(later, id) {
                return true;
            }
        }
        for (p, marks) in a["results"].as_object().into_iter().flatten() {
            for (id, _) in marks.as_object().into_iter().flatten() {
                if b["results"][p].get(id).is_some() || b["tasks"].get(id).is_some() {
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn in_category(c: &Value, id: &str) -> bool {
        c["categories"].as_array().is_some_and(|ids| ids.iter().any(|v| v == id))
    }

    pub(super) fn in_progress(book: &Value, id: &Value) -> bool {
        *id == book["check"]["history"] && matches!(book["check"]["state"].as_str(), Some("running" | "stopping" | "scheduled"))
    }

    pub(super) fn undo(&mut self, b: &Value) -> Result<(), AppError> {
        Self::fields(b, &["change", "revision"])?;
        let changes = self.book["changes"].as_array().ok_or_else(Book::unavailable)?;
        let start = changes.iter().position(|c| c["id"] == b["change"]).ok_or_else(|| Self::bad("change"))?;
        if Self::in_progress(self.book, &b["change"]) {
            return Err(Self::bad("change"));
        }
        let mut since = changes.iter().skip(start);
        // What was deleted for good is not in the book any more, and what the caravan wrote of the judges stands beside its answers.
        let lasting = |c: &Value| ["delete", "judged", "unanswered"].iter().any(|op| c["action"] == *op);
        let c = since.next().filter(|c| !lasting(c)).ok_or_else(|| Self::bad("change"))?;
        if let Some(later) = since.rev().find(|later| Self::conflicts(c, later)) {
            let who = later["by"]["name"].as_str().or_else(|| later["by"]["user"].as_str()).ok_or_else(Book::unavailable)?;
            let at = later["at"].to_string();
            return Err(AppError::with_status(format!("Changed by {who} at {at}"), 409)
                .said("nominationConflict", [("who", who.to_owned()), ("at", at)]));
        }
        self.entry["categories"] = c["categories"].clone();
        self.entry["added"] = c["removed"].clone();
        self.entry["removed"] = c["added"].clone();
        self.entry["undone"] = b["change"].clone();
        if let Some(p) = c.get("participant") {
            self.entry["participant"] = p.clone();
        }
        let before = c["before"].clone();
        for (id, v) in before["nominations"].as_object().into_iter().flatten() {
            let row = Emojis::of(self.book).returned(id, v.clone());
            self.put("nominations", id, row)?;
        }
        for section in ["tasks", "participants"] {
            for (id, v) in before[section].as_object().into_iter().flatten() {
                self.put(section, id, v.clone())?;
            }
        }
        for (p, marks) in before["results"].as_object().into_iter().flatten() {
            for (id, v) in marks.as_object().into_iter().flatten() {
                self.put_mark(p, id, v.clone())?
            }
        }
        Ok(())
    }

    /// A mixed batch must still block undo of an earlier mark on a surviving task.
    fn forget(change: &mut Value, tasks: &[String], category: Option<&str>) -> bool {
        let erased = |id: &str| tasks.iter().any(|task| task == id);
        if let Some(ids) = change.get_mut("ids").and_then(Value::as_array_mut) {
            ids.retain(|id| !id.as_str().is_some_and(erased));
        }
        if let Some(category) = category {
            if let Some(categories) = change["categories"].as_array_mut() {
                categories.retain(|id| id != category);
            }
            if let Some(rows) = change["before"].get_mut("nominations").and_then(Value::as_object_mut) {
                rows.shift_remove(category);
            }
        }
        let before = &mut change["before"];
        if let Some(rows) = before.get_mut("tasks").and_then(Value::as_object_mut) {
            rows.retain(|id, _| !erased(id));
        }
        if let Some(results) = before.get_mut("results").and_then(Value::as_object_mut) {
            results.retain(|_, marks| {
                if let Some(rows) = marks.as_object_mut() {
                    rows.retain(|id, _| !erased(id));
                    return !rows.is_empty();
                }
                true
            });
        }
        if let Some(rows) = before.as_object_mut() {
            rows.retain(|_, v| !v.as_object().is_some_and(|m| m.is_empty()));
            if !rows.is_empty() {
                return true;
            }
        }
        change["action"] == "delete" && change["categories"].as_array().is_some_and(|ids| !ids.is_empty())
    }

    pub(super) fn delete(&mut self, b: &Value) -> Result<(), AppError> {
        Self::fields(b, &["revision", "task", "nomination"])?;
        let mut ids = Vec::new();
        let mut erased = BTreeSet::new();
        let (nom, whole) = match (b.get("task"), b.get("nomination")) {
            (Some(Value::String(id)), None) => {
                let t = &self.book["tasks"][id];
                if t["removed"] != true {
                    return Err(Self::bad("task"));
                }
                ids.push(id.clone());
                erased.insert(Book::question(id, t));
                (Self::word(t, "nomination", 120)?.to_owned(), false)
            }
            (None, Some(Value::String(id))) if id == "all" => {
                return Err(AppError::new("The overall nomination can be hidden but not deleted")
                    .said("nominationKeepAll", [] as [(&str, &str); 0]));
            }
            (None, Some(Value::String(id))) if self.book["nominations"][id].is_object() => {
                // A reversed addition can live only in the inverse of that undo.
                let history =
                    self.book["changes"].as_array().into_iter().flatten().flat_map(|c| Book::rows(&c["before"]["tasks"]));
                for t in Book::rows(&self.book["tasks"]).chain(history).filter(|t| t["nomination"] == *id) {
                    let id = Self::word(t, "id", 120)?;
                    ids.push(id.to_owned());
                    erased.insert(Book::question(id, t));
                }
                // An earlier deletion leaves the history with its nomination, and the answers may not have followed it yet.
                erased.extend(Book::erased(self.book));
                ids.sort_unstable();
                ids.dedup();
                Self::set(&mut self.book["nominations"], id, Value::Null)?;
                (id.clone(), true)
            }
            _ => return Err(Self::bad("delete")),
        };
        self.category(&nom);
        // Tasks kept only for undo must be erased too, but they were already gone from the book.
        self.entry["removed"] = json!(ids.iter().filter(|id| self.book["tasks"].get(id.as_str()).is_some()).count());
        for id in &ids {
            Self::set(&mut self.book["tasks"], id, Value::Null)?;
            for marks in self.book["results"].as_object_mut().ok_or_else(Book::unavailable)?.values_mut() {
                if let Some(o) = marks.as_object_mut() {
                    o.shift_remove(id);
                }
            }
        }
        self.book["changes"]
            .as_array_mut()
            .ok_or_else(Book::unavailable)?
            .retain_mut(|c| Self::forget(c, &ids, whole.then_some(nom.as_str())));
        self.entry[Book::ERASED] = json!(erased);
        Ok(())
    }
}
