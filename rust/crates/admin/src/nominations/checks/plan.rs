//! Only identifiers cross a scheduling boundary. Look up both the task and the build again at dispatch.
use super::{Answers, App, Book, Builds, Change, Checks, GroupView, Variant};
use rules::AppError;
use serde_json::{Value, json};
use std::collections::HashSet;

pub(crate) struct Plan {
    pub offers: Value,
    pub ready: bool,
    pub count: usize,
    tasks: Vec<String>,
    missing: Vec<(String, Vec<usize>)>,
}

impl Plan {
    /// Seconds for a task of a participant nobody has timed, the pause after its answer included.
    const UNTIMED: f64 = 45.0;

    pub fn snapshot(app: &App) -> Result<(Value, Self), AppError> {
        let book = Book::read(&app.nominations)?;
        Ok((book["revision"].clone(), Self::page(app, &book, &book, &Builds::snapshot(app))))
    }

    pub fn page(app: &App, book: &Value, seen: &Value, builds: &Value) -> Self {
        let variant = Variant::of(app);
        Self::of(book, seen, builds, &GroupView::all(app), Some(&Answers::of(app)), &|b, n| variant.prepared(b, n).is_ok())
    }

    pub fn of(
        book: &Value,
        seen: &Value,
        builds: &Value,
        groups: &[GroupView],
        answers: Option<&Answers<'_>>,
        can: &dyn Fn(&Value, u64) -> bool,
    ) -> Self {
        let ready = answers.is_some_and(Answers::ready);
        let tasks: Vec<String> = Book::rows(&book["tasks"])
            .filter(|t| t["removed"] != true && (t["answer"].is_string() || ready && t["rule"].is_string()))
            .filter_map(|t| t["id"].as_str().map(str::to_owned))
            .collect();
        let mut missing = Vec::new();
        let mut count = 0;
        let people = Book::people(book, builds);
        let mut offers = json!({});

        for p in Book::rows(&people).filter(|p| p["hidden"] != true) {
            let Some(id) = p["id"].as_str() else { continue };
            let mut offer = Self::offer(p, builds, can);
            Self::details(&mut offer, groups, &book["check"]["refused"][id]);
            let mut asked = HashSet::new();
            let mut seconds = 0.0;
            let mut n = 0;
            for (task, m) in book["results"][id].as_object().into_iter().flatten() {
                if m["mark"] == "skip" || book["tasks"][task]["removed"] == true {
                    continue;
                }
                let t = &book["tasks"][task];
                if ready && Self::unjudged(m) && t["rule"].is_string() && !answers.is_some_and(|a| a.current(book, id, task)) {
                    continue;
                }
                asked.insert(task.as_str());
                // The time of an answer that waits for judges is told with the names.
                if let Some(t) = seen["results"][id][task]["seconds"].as_f64() {
                    seconds += t;
                    n += 1;
                }
            }
            offer["seconds"] = json!(if n == 0 { Self::UNTIMED } else { seconds / f64::from(n) + Checks::PAUSE.as_secs_f64() });
            offer["estimated"] = json!(n == 0);
            let mut left = Vec::new();
            if offer["reason"].is_null() {
                left.extend((0..tasks.len()).filter(|&i| !asked.contains(tasks[i].as_str())));
            }
            count += left.len();
            offer["newCount"] = json!(left.len());
            if !left.is_empty() {
                missing.push((id.to_owned(), left));
            }
            offers[id] = offer;
        }
        Self { offers, ready, count, tasks, missing }
    }

    // Forgetting the answer texts leaves the judges' scores on the mark.
    fn unjudged(mark: &Value) -> bool {
        mark["mark"] == "pending" && mark["said"].as_array().is_none_or(Vec::is_empty)
    }

    /// A pending mark that lost its text is itself a reason to repeat a judging task.
    pub(super) fn answered(book: &Value, person: &str, task: &str) -> bool {
        let mark = &book["results"][person][task];
        book["check"]["daily"] == true && mark["mark"].is_string() && mark["mark"] != "skip" && !Self::unjudged(mark)
    }

    fn details(offer: &mut Value, groups: &[GroupView], refused: &Value) {
        if let Some(cell) = offer["cell"].as_str()
            && let Some((group, build)) = groups.iter().find_map(|g| Some((g, g.cell(cell)?)))
        {
            if let Some(seconds) = build.start_seconds() {
                offer["startSeconds"] = json!(seconds);
            }
            offer["cards"] =
                json!(group.rooms.iter().filter(|r| group.group.cards.contains(&r.card)).map(|r| &r.name).collect::<Vec<_>>());
            if !group.group.on {
                offer["reason"] = json!("off");
            }
        }
        if !refused.is_null() {
            offer["refused"] = refused.clone();
        }
    }

    /// How many participants stand in `parts` and how long they take after the first `ahead` seconds, in whole seconds: each its tasks, and the start of its model
    /// unless it is `at_work` already. The window of the page adds up its choice from the same numbers of the offers.
    fn time<'a>(&self, ahead: f64, parts: impl Iterator<Item = (&'a str, usize, bool)>) -> Value {
        let (mut people, mut seconds) = (0, ahead);
        for (id, tasks, at_work) in parts {
            // absent-ok: nobody has measured this start, or the one at work cannot be asked any more and its tasks are to be passed over.
            let said = |key: &str| self.offers[id][key].as_f64().unwrap_or_default();
            people += 1;
            seconds += said("seconds") * tasks as f64 + if at_work { 0.0 } else { said("startSeconds") };
        }
        json!({"people": people, "seconds": seconds.round() as u64})
    }

    /// What the next nightly check has to ask.
    pub fn due(&self) -> Value {
        self.time(0.0, self.missing.iter().map(|(id, tasks)| (id.as_str(), tasks.len(), false)))
    }

    /// What the check `run` has still to ask; null where it asks nothing more. A task that was taken off since is to be passed over, and so is whoever was
    /// hidden or switched off: neither is counted, as in `due`. A nightly one that broke off in the morning keeps no queue, and asks what is new by then. Its
    /// model may be asked in `ahead` seconds, the start counted; none where the check has not asked for that model yet.
    pub fn left(&self, run: &Value, ahead: Option<f64>) -> Value {
        let running = run["state"] == "running";
        if !running && run["state"] != "scheduled" {
            return Value::Null;
        }
        let Some(queue) = run["queue"].as_array() else { return self.due() };
        let at = Checks::position(run);
        let asked = at.checked_sub(1).filter(|_| running).and_then(|before| queue.get(before)).map(|item| &item[0]);
        let rest = queue.get(at..).unwrap_or(&[]); // absent-ok: every item of the queue is behind.
        let people = rest.chunk_by(|a, b| a[0] == b[0]).enumerate();
        let parts = people.filter_map(|(i, items)| {
            let person = &items.first()?[0];
            let (id, at_work) = (person.as_str()?, i == 0 && (ahead.is_some() || asked == Some(person)));
            let offer = &self.offers[id];
            let tasks = items.iter().filter(|item| self.tasks.iter().any(|task| item[1] == *task)).count();
            let goes = tasks > 0 && (at_work || offer["cell"].is_string() && offer["reason"].is_null());
            goes.then_some((id, tasks, at_work))
        });
        // absent-ok: before the check asks for the model, its start alone is known.
        self.time(ahead.unwrap_or_default(), parts)
    }

    pub fn fresh(&self) -> Vec<Value> {
        let mut queue = Vec::with_capacity(self.count);
        for (id, tasks) in &self.missing {
            queue.extend(tasks.iter().map(|&i| json!([id, self.tasks[i], self.offers[id]["cell"]])));
        }
        queue
    }

    /// Whether `p` runs as build `b` is saved, with its number told to nobody: the file loops by itself, and the engine has no choice of a number.
    pub(super) fn as_saved(p: &Value, b: &Value) -> bool {
        let looping = (b["builtIn"] == true && p["builtIn"] == true) || Book::same_loop(p, b);
        looping && b["passChoices"].as_array().is_none_or(Vec::is_empty)
    }

    /// The build that a check of participant `p` asks, or the word why none can be. One whose version the page names of it goes first: the mark is compared
    /// with that version, and one of another version would be outdated the moment it came. Of two alike goes the one its own line starts as it is.
    pub(super) fn offer(p: &Value, builds: &Value, can: &dyn Fn(&Value, u64) -> bool) -> Value {
        let mut reason = "group";
        let mut found = Vec::new();
        for b in Book::rows(builds).filter(|b| b["auto"] == true && Book::same_build(p, b)) {
            if let Some(word) = b["checkRefusal"].as_str() {
                reason = word;
                continue;
            }
            if reason == "group" {
                reason = "variant";
            }
            let saved = p["passes"] == b["passes"] || Self::as_saved(p, b);
            let takes = p["passes"] == 0 || b["passChoices"].as_array().is_some_and(|choices| choices.contains(&p["passes"]));
            if p["reasoning"].is_null() && (saved || takes) {
                found.push((b["version"] != p["version"], !saved, b));
            }
        }
        found.sort_by_key(|&(other, temporary, _)| (other, temporary));
        let goes = |temporary: bool, b: &Value| !temporary || p["passes"].as_u64().is_some_and(|n| can(b, n));
        let first = found.into_iter().find(|&(_, temporary, b)| goes(temporary, b));
        first.map_or_else(|| json!({"reason":reason}), |(_, _, b)| json!({"cell":b["cell"]}))
    }

    fn ids<'a>(b: &'a Value, key: &str) -> Result<Vec<&'a str>, AppError> {
        let ids = b[key].as_array().filter(|l| !l.is_empty()).ok_or_else(|| Change::bad(key))?;
        let mut seen = HashSet::new();
        ids.iter().map(|v| v.as_str().filter(|id| seen.insert(*id)).ok_or_else(|| Change::bad(key))).collect()
    }

    /// Why a participant the window offered cannot be asked by now, by the word the page has over one like it (`NominationCheck`). One that is no longer there at
    /// all left the page with its build.
    fn refused(reason: &Value) -> AppError {
        let key = match reason.as_str() {
            Some("off") => "nomGroupOff",
            Some("variant") => "nomNoVariant",
            Some("logFile") => "nomOwnLog",
            Some("quietScout") => "nomQuietScout",
            _ => "nomNoGroup",
        };
        AppError::with_status("A participant cannot be asked now", 409).said(key, [] as [(&str, &str); 0])
    }

    pub fn selected(&self, book: &Value, b: &Value) -> Result<Vec<Value>, AppError> {
        let mut queue = Vec::new();
        let tasks = if b.get("task").is_some() {
            if b.get("nominations").is_some() {
                return Err(Change::bad("nominations"));
            }
            vec![Change::word(b, "task", 120)?]
        } else {
            let mut tasks = Vec::new();
            for nom in Self::ids(b, "nominations")? {
                let count = tasks.len();
                tasks.extend(
                    Book::rows(&book["tasks"])
                        .filter(|t| {
                            t["nomination"] == nom && t["removed"] != true && (t["answer"].is_string() || t["rule"].is_string())
                        })
                        .filter_map(|t| t["id"].as_str()),
                );
                if count == tasks.len() {
                    return Err(Change::bad("nominations"));
                }
            }
            tasks
        };
        for id in Self::ids(b, "participants")? {
            let offer = &self.offers[id];
            let cell =
                offer["cell"].as_str().filter(|_| offer["reason"].is_null()).ok_or_else(|| Self::refused(&offer["reason"]))?;
            for task in &tasks {
                let t = &book["tasks"][*task];
                if !t["text"].is_string() || t["removed"] == true || (!t["answer"].is_string() && !t["rule"].is_string()) {
                    return Err(Change::bad("task"));
                }
                if !t["answer"].is_string() && !self.ready {
                    return Err(Change::bad("password"));
                }
                queue.push(json!([id, task, cell]));
            }
        }
        Ok(queue)
    }
}
