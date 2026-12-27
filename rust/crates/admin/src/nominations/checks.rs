//! One queue for manual and nightly checks. Temporary launches and the answer store have their own lifetimes.
use super::{Answers, variant::Variant};
use regex::Regex;

pub(super) struct Reply {
    pub mark: &'static str,
    pub seconds: f64,
    pub text: Option<String>,
}
impl Reply {
    pub fn mark(text: &str, expected: Option<&str>) -> Result<&'static str, regex::Error> {
        let Some(expected) = expected else { return Ok("pending") };
        let line = Regex::new(r"(?i)ANSWER\s*:\s*(.+)")?;
        let Some(last) = line.captures_iter(text).last() else { return Ok("format") };
        let (_, [value]) = last.extract();
        let given = Self::plain(value)?;
        if given.is_empty() {
            return Ok("format");
        }
        Ok(if Self::same(&given, &Self::plain(expected)?)? { "yes" } else { "no" })
    }

    fn plain(value: &str) -> Result<String, regex::Error> {
        let value = Regex::new(r"\\(?:boxed|text)\{([^}]*)\}")?.replace_all(value, "$1");
        let value = value.replace(['*', '`', '$', '"', '\'', '<', '>'], "");
        let value = value.trim().trim_end_matches('.').trim();
        // Match the whole group so 1,234,567 loses both separators without lookaround.
        let groups = Regex::new(r"\d(?:,\d{3}\b)+")?;
        let value = groups.replace_all(value, |m: &regex::Captures<'_>| m[0].replace(',', ""));
        Ok(value.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())
    }

    fn same(given: &str, key: &str) -> Result<bool, regex::Error> {
        let pair = given.replace(['(', ')', '[', ']', ','], " ");
        if given == key || pair.split_whitespace().eq(key.split_whitespace()) {
            return Ok(true);
        }
        let unit = Regex::new(r"^(-?\d+)\s*[^\W\d_]+$")?;
        if unit.captures(given).is_some_and(|m| &m[1] == key) {
            return Ok(true);
        }
        Ok(key.chars().all(|c| matches!(c, 't' | 'l'))
            && given.chars().all(|c| matches!(c, 't' | 'f'))
            && given.replace('f', "l") == key)
    }
}

use super::{Book, Builds, Change};
use crate::app::App;
use crate::fleet::on_demand::GroupView;
use rules::AppError;
use serde_json::{Value, json};
mod handover;
mod plan;
pub(super) use plan::Plan;

/// A night belongs to the local day on which it starts. A scheduled run resumes the next day.
pub(super) struct Night {
    day: String,
    open: bool,
}

impl Night {
    pub(super) fn at(day: &str, hour: u32) -> Self {
        Self { day: day.to_owned(), open: (2..7).contains(&hour) }
    }

    fn now(app: &App) -> Result<Self, AppError> {
        let local = os::LocalTime::of(app.now_whole()).ok_or_else(Book::unavailable)?;
        Ok(Self::at(&local.date(), local.hour))
    }

    pub(super) fn due(&self, run: &Value) -> bool {
        self.open && run["lastNight"] != self.day && (run["enabled"] == true || run["state"] == "scheduled")
    }
}

mod question;
pub(super) use question::Question;
mod seats;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
mod work;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub(crate) struct Checks {
    active: AtomicBool,
    /// The check at work was left by the program before this one, and its machines have not been heard yet.
    resuming: AtomicBool,
    /// The file has not taken yet what became of the check of the program before (`recover`).
    unsettled: AtomicBool,
    /// Held while a mark and the text it is of go to their files.
    marks: Mutex<()>,
}

impl Checks {
    /// How long the worker waits after an answer before it asks the switch again: a word of readiness lives for three seconds.
    const PAUSE: std::time::Duration = std::time::Duration::from_secs(3);

    fn marks(&self) -> MutexGuard<'_, ()> {
        self.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the check `run` has a card now, or is about to give it back.
    fn at_work(run: &Value) -> bool {
        matches!(run["state"].as_str(), Some("running" | "stopping"))
    }

    pub(super) fn current(run: &Value) -> Option<&Value> {
        run["queue"].get(Self::position(run))
    }

    fn position(run: &Value) -> usize {
        // absent-ok: older runs counted completed tasks only.
        (run["done"].as_u64().unwrap_or_default() + run["skipped"].as_u64().unwrap_or_default()) as usize
    }

    fn skip(run: &mut Value, person: &str, word: &str, streak: &mut usize) {
        if word == "answered" {
            // A person or agent already did this part of the nightly queue.
            let at = Self::position(run);
            if let Some(queue) = run["queue"].as_array_mut() {
                queue.remove(at);
                run["total"] = json!(queue.len());
            }
            return;
        }
        let rest = match word {
            "model" => {
                *streak += 1;
                *streak >= 3
            }
            "task" | "password" => false,
            _ => true,
        };
        let n = run["queue"]
            .as_array()
            .into_iter()
            .flatten()
            .skip(Self::position(run))
            .take_while(|item| item[0] == person)
            .take(if rest { usize::MAX } else { 1 })
            .count();
        // absent-ok: this may be the first skip for a run, participant or reason.
        run["skipped"] = json!(run["skipped"].as_u64().unwrap_or_default() + n as u64);
        let n = if word == "model" && n > 1 {
            run["missed"][person]["remaining"] = json!(n - 1);
            1
        } else {
            n
        };
        let count = &mut run["missed"][person][word];
        // absent-ok: no previous failures for this reason.
        *count = json!(count.as_u64().unwrap_or_default() + n as u64);
    }

    /// What the page says of the checks, by the `book` of the file. `seen` is that book as the readers of the page have it (`Judging::seen`).
    pub(crate) fn page(app: &App, book: &Value, seen: &Value, builds: &Value) -> Value {
        let mut plan = Plan::page(app, book, seen, builds);
        let run = &book["check"];
        // absent-ok: no check yet has no completed tasks.
        let done = run["done"].as_u64().unwrap_or_default();
        // absent-ok: an older check had no skipped tasks.
        let skipped = run["skipped"].as_u64().unwrap_or_default();
        for (id, counts) in run["missed"].as_object().into_iter().flatten() {
            if plan.offers[id].is_null() {
                let reason = if counts.get("hidden").is_some() { "hidden" } else { "group" };
                plan.offers[id] = json!({"reason":reason,"newCount":0});
            }
            plan.offers[id]["missed"] = counts.clone();
        }
        let asked = Self::current(run).filter(|_| run["state"] == "running").and_then(|item| item[2].as_str());
        let left = plan.left(run, asked.and_then(|cell| GroupView::check_begins_in(app, cell)));
        let (number, due) = (Self::number(run), plan.due());
        let mut out = json!({"enabled":run["enabled"]==true, "state":run["state"].as_str().unwrap_or("idle"),
            "number":number,"waiting":run["waiting"]==true,"resuming":app.checks.is_resuming(),
            "error":run["error"],"done":done,"skipped":skipped,
            "total":run["total"],"answersReady":plan.ready,"offers":plan.offers,
            "newCount":plan.count,"due":due,"left":left});
        if let Some(item) = Self::current(run) {
            out["participant"] = item[0].clone();
            out["task"] = item[1].clone();
            out["nomination"] = Self::category(book, item).clone();
            out["step"] = Self::step(book, item);
        }
        out
    }

    /// The nomination of the task that the `item` of a queue asks.
    fn category<'a>(book: &'a Value, item: &Value) -> &'a Value {
        item[1].as_str().map_or(&Value::Null, |task| &book["tasks"][task]["nomination"])
    }

    /// Which of the tasks its participant gets of one nomination the `current` item is, and of how many.
    fn step(book: &Value, current: &Value) -> Value {
        let run = &book["check"];
        let mine = |item: &&Value| item[0] == current[0] && Self::category(book, item) == Self::category(book, current);
        let count = |items: usize| run["queue"].as_array().into_iter().flatten().take(items).filter(mine).count();
        json!({"at": count(Self::position(run) + 1), "of": count(usize::MAX)})
    }

    fn busy() -> AppError {
        AppError::with_status("Check changed", 409).said("nominationStale", [] as [(&str, &str); 0])
    }

    /// Another check stands where the page had none, or another one. Nobody need have edited the nominations for that.
    fn other() -> AppError {
        AppError::with_status("There is another check now", 409).said("nomCheckChanged", [] as [(&str, &str); 0])
    }

    pub(crate) fn command(app: &App, body: &Value, user: &str) -> Result<Value, AppError> {
        let night = Night::now(app)?;
        let action = Change::word(body, "action", 16)?;
        let facts = (action == "start").then(|| Plan::snapshot(app)).transpose()?;
        Book::edit(&app.nominations, |book| {
            let mut run = book["check"].clone();
            let active = matches!(run["state"].as_str(), Some("running" | "scheduled" | "stopping"));
            match action {
                "night" => {
                    Change::fields(body, &["action", "enabled"])?;
                    let on = body["enabled"].as_bool().ok_or_else(|| Change::bad("enabled"))?;
                    run["enabled"] = json!(on);
                    if on {
                        run["owner"] = json!(user);
                    }
                    if !on && active && run["daily"] == true {
                        Self::stop(&mut run, &night);
                    }
                }
                "stop" => {
                    Change::fields(body, &["action", "number"])?;
                    if !active || run["number"] != body["number"] {
                        return Err(Self::other());
                    }
                    Self::stop(&mut run, &night);
                }
                "start" => {
                    Change::fields(body, &["action", "revision", "participants", "nominations", "task", "when"])?;
                    if book["revision"] != body["revision"] {
                        return Err(Self::busy());
                    }
                    if active || run["cards"].is_object() {
                        return Err(Self::other());
                    }
                    let later = match body["when"].as_str() {
                        Some("now") => false,
                        Some("night") => true,
                        _ => return Err(Change::bad("when")),
                    };
                    let (revision, plan) = facts.as_ref().ok_or_else(Book::unavailable)?;
                    if revision != &book["revision"] {
                        return Err(Self::busy());
                    }
                    let queue = plan.selected(book, body)?;
                    Self::begin(&mut run, queue, user, false, later);
                    if later && night.open {
                        run["lastNight"] = json!(night.day);
                    }
                }
                _ => return Err(Change::bad("action")),
            }
            book["check"] = run;
            Ok(json!({"ok":true,"number":book["check"]["number"]}))
        })
    }

    fn number(run: &Value) -> u64 {
        // absent-ok: checks are numbered from one. Zero before the first start.
        run["number"].as_u64().unwrap_or_default()
    }

    fn begin(run: &mut Value, queue: Vec<Value>, user: &str, daily: bool, later: bool) {
        let number = Self::number(run) + 1;
        run["number"] = json!(number);
        run["state"] = json!(if later { "scheduled" } else { "running" });
        run["night"] = json!(later || daily);
        run["daily"] = json!(daily);
        run["user"] = json!(user);
        run["error"] = Value::Null;
        run["waiting"] = json!(false);
        run["history"] = Value::Null;
        run["skipped"] = json!(0);
        run["missed"] = json!({});
        run["refused"] = json!({});
        run["done"] = json!(0);
        run["total"] = json!(queue.len());
        run["queue"] = Value::Array(queue);
    }

    fn stop(run: &mut Value, night: &Night) {
        if run["state"] == "scheduled" {
            run["state"] = json!("stopped");
            run["queue"] = Value::Null;
        } else {
            run["state"] = json!("stopping");
        }
        if night.open {
            run["lastNight"] = json!(night.day);
        }
    }
}
