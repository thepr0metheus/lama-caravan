//! One worker. Book commits span a transition or a mark, never a network operation.
use super::seats::{Seat, Seats};
use super::{Answers, App, Book, Builds, Change, Checks, GroupView, Night, Plan, Question, Reply};
use crate::domain::author::Author;
use crate::models::model_list::ModelList;
use rules::AppError;
use serde_json::{Value, json};
use std::sync::{Arc, atomic::Ordering};

/// What a worker is started for.
enum Work {
    /// The program before this one fell in the middle of a check: the models of these groups go back to their cards. The first pass of the switch may stop a
    /// temporary process, so they are as the first report said.
    Return(Vec<GroupView>),
    /// The check that the program before this one left at work goes on, with the wish for its model placed.
    GoOn(Option<Seat>),
    /// The check that a person started, or the one due tonight.
    Check(Night),
}

impl Checks {
    pub(super) fn status<T>(app: &App, read: impl FnOnce(&Value) -> T) -> T {
        app.nominations.read(|doc| read(doc.get("book").and_then(|b| b.get("check")).unwrap_or(&Value::Null)))
    }

    /// Only starts without a request wait for the check to release this group.
    pub(crate) fn holds(app: &App, group: &str) -> bool {
        Self::status(app, |run| run["cards"].get(group).is_some())
    }

    fn end(app: &App, state: &str, error: Option<&str>) {
        if Book::edit(&app.nominations, |book| {
            let run = &mut book["check"];
            let stopped = run["state"] == "stopping" && state != "restarted";
            run["state"] = json!(if stopped { "stopped" } else { state });
            run["error"] = json!(error);
            run["waiting"] = json!(false);
            run["cards"] = Value::Null;
            if run["state"] != "scheduled" || run["daily"] == true {
                run["queue"] = Value::Null;
            }
            Ok(Value::Null)
        })
        .is_err()
        {
            plumbing::log::Log::line("Could not record the end of the nomination check");
        }
    }

    /// What there is to do now, if anything.
    fn work(app: &App) -> Option<Work> {
        if app.checks.active.load(Ordering::Acquire) || !Self::recovered(app) {
            return None;
        }
        if app.checks.is_resuming() {
            return Some(Work::GoOn(Seats::again(app)));
        }
        if Self::status(app, |run| run["state"] == "restarted" && run["cards"].is_object()) {
            return Seats::reported(app).map(Work::Return);
        }
        let night = Night::now(app).ok()?;
        let goes = Self::status(app, Self::at_work) || Self::status(app, |run| night.due(run)) && Seats::all_known(app);
        goes.then_some(Work::Check(night))
    }

    pub(crate) fn tick(app: &Arc<App>) {
        let Some(work) = Self::work(app) else { return };
        if app.checks.active.swap(true, Ordering::AcqRel) {
            return;
        }
        let worker = Arc::clone(app);
        let spawned = std::thread::Builder::new().name("model-check".into()).spawn(move || {
            let _active = Active(&worker);
            match work {
                Work::Return(views) => {
                    let result = Seats::new(&worker).restore(&views);
                    Self::end(&worker, "restarted", result.err());
                }
                Work::GoOn(seat) => Self::whole(&worker, Self::resumed(&worker, seat)),
                Work::Check(night) => {
                    if matches!(Self::prepare(&worker, &night), Ok(true)) {
                        Self::whole(&worker, Seats::new(&worker));
                    }
                }
            }
        });
        if spawned.is_err() {
            // A check left by the program before keeps its wish, and is tried again at the next tick.
            if !app.checks.is_resuming() {
                Self::end(app, "failed", Some("worker"));
            }
            app.checks.active.store(false, Ordering::Release);
        }
    }

    /// The check at work, to its end: the questions, and the models back on their cards.
    fn whole(app: &App, mut seats: Seats<'_>) {
        let result = Self::run(app, &mut seats);
        let restored = seats.restore(&GroupView::all(app));
        match result {
            Ok(()) => Self::end(app, "done", restored.err()),
            Err("yield") => Self::end(app, "scheduled", restored.err()),
            Err(e) => Self::end(app, "failed", Some(e)),
        }
    }

    fn prepare(app: &App, night: &Night) -> Result<bool, AppError> {
        if Self::status(app, Self::at_work) {
            return Ok(true);
        }
        // A program that has just started has not read the list of the models: it would find nothing to ask, and the night would be over with that.
        ModelList::of(app).whole();
        let (revision, plan) = Plan::snapshot(app)?;
        Book::edit(&app.nominations, |book| {
            let mut run = book["check"].clone();
            if book["revision"] != revision || !night.due(&run) || run["state"] == "running" {
                return Err(Self::busy());
            }
            run["lastNight"] = json!(night.day);
            if run["state"] == "scheduled" && run["daily"] != true {
                run["state"] = json!("running");
            } else if plan.count > 0 {
                let owner = Change::word(&run, "owner", 256)?.to_owned();
                Self::begin(&mut run, plan.fresh(), &owner, true, false);
            } else if run["state"] == "scheduled" {
                run["state"] = json!("done");
            }
            book["check"] = run;
            Ok(json!(book["check"]["state"] == "running"))
        })
        .map(|v| v == true)
    }

    /// With how many passes participant `person` is asked on build `cell`; none where its saved line starts it as it is.
    pub(super) fn passes(app: &App, person: &str, cell: &str) -> Result<Option<u64>, &'static str> {
        let (builds, book) = Self::validated(app, person, cell)?;
        let p = &Book::people(&book, &builds)[person];
        Ok(if Plan::as_saved(p, &builds[cell]) { None } else { p["passes"].as_u64() })
    }

    fn continuing(app: &App) -> bool {
        let (active, night) = Self::status(app, |r| (r["state"] == "running", r["night"] == true));
        active && (!night || Night::now(app).is_ok_and(|n| n.open))
    }

    fn validated(app: &App, person: &str, cell: &str) -> Result<(Value, Value), &'static str> {
        let builds = Builds::snapshot(app);
        let book = Book::read(&app.nominations).map_err(|_| "book")?;
        let p = Book::people(&book, &builds);
        if p[person]["hidden"] == true {
            return Err("hidden");
        }
        // The queue names its build. Another one of the participant may go before it by now, and this one still answers for it.
        let own = json!({cell: builds[cell]});
        if p[person].is_null() || Plan::offer(&p[person], &own, &|_, _| true)["cell"] != cell {
            return Err("group");
        }
        Ok((builds, book))
    }

    pub(in crate::nominations) fn record(
        app: &App,
        builds: &Value,
        person: &str,
        task: &str,
        asked: &Value,
        reply: Reply,
        keep: impl FnOnce(&str) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let mut refusal = "book";
        let _marks = app.checks.marks();
        let said = Book::edit(&app.nominations, |book| {
            if book["check"]["state"] != "running" || book["tasks"][task] != *asked {
                refusal = "task";
                return Err(Self::busy());
            }
            if book["participants"][person]["hidden"] == true {
                refusal = "hidden";
                return Err(Self::busy());
            }
            if Plan::answered(book, person, task) {
                refusal = "answered";
                return Err(Self::busy());
            }
            let user = Change::word(&book["check"], "user", 256)?.to_owned();
            let result = json!({"task":task, "mark":reply.mark, "seconds":reply.seconds});
            let body = json!({"revision":book["revision"], "participant":person, "results":[result]});
            let mut said = Change::apply(book, builds, "checked", &body, Author::Operator(&user), app.now_whole())?;
            said["checked"] = json!([person, task]);
            let done = book["check"]["done"].as_u64().ok_or_else(Book::unavailable)?;
            book["check"]["done"] = json!(done + 1);
            Ok(said)
        })
        .map_err(|_| refusal)?;
        Answers::of(app).follow(&said);
        if let Some(text) = reply.text
            && let Err(word) = keep(&text)
        {
            Book::edit(&app.nominations, |book| {
                book["check"]["refused"][person] = json!(word);
                Ok(Value::Null)
            })
            .map_err(|_| "book")?;
        }
        Ok(())
    }

    fn run(app: &App, seats: &mut Seats<'_>) -> Result<(), &'static str> {
        let mut streak = 0;
        let mut previous = Value::Null;
        loop {
            if !Self::continuing(app) {
                return Err("yield");
            }
            let item = Self::status(app, |r| Self::current(r).cloned());
            let Some(item) = item else { return Ok(()) };
            let person = item[0].as_str().ok_or("book")?;
            let task = item[1].as_str().ok_or("book")?;
            let cell = item[2].as_str().ok_or("book")?;
            if previous != person {
                streak = 0;
                previous = item[0].clone();
            }
            match Self::attempt(|| {
                if !Self::continuing(app) {
                    return Err("yield");
                }
                Self::one(app, seats, person, task, cell)
            }) {
                Ok(()) => streak = 0,
                Err("yield") => return Err("yield"),
                Err("book") => Self::wait_for_disk(app),
                Err(word) => {
                    if !Self::continuing(app) {
                        return Err("yield");
                    }
                    let mut next = streak;
                    if Book::edit(&app.nominations, |book| {
                        Self::skip(&mut book["check"], person, word, &mut next);
                        Ok(Value::Null)
                    })
                    .is_err()
                    {
                        Self::wait_for_disk(app);
                    } else {
                        streak = next;
                    }
                }
            }
        }
    }

    // The item is still at the head of the queue. A full disk must not turn it into a stream of questions.
    fn wait_for_disk(app: &App) {
        for _ in 0..30 {
            if !Self::continuing(app) {
                break;
            }
            app.clock.sleep(std::time::Duration::from_secs(1));
        }
    }

    // A live request can interrupt either attempt, as often as it needs to.
    pub(super) fn attempt(mut ask: impl FnMut() -> Result<(), &'static str>) -> Result<(), &'static str> {
        let mut repeated = false;
        loop {
            match ask() {
                Err("retry") => continue,
                Err("fell") if !repeated => repeated = true,
                Err("fell") => return Err("model"),
                result => return result,
            }
        }
    }

    fn one(app: &App, seats: &mut Seats<'_>, person: &str, task: &str, cell: &str) -> Result<(), &'static str> {
        if app.nominations.read(|doc| doc.get("book").is_some_and(|book| Plan::answered(book, person, task))) {
            return Err("answered");
        }
        if !seats.asked(cell, person) {
            seats.start(cell, person, Self::passes(app, person, cell)?)?;
        }
        seats.await_turn(cell, &|| Self::continuing(app))?;
        let (builds, book) = Self::validated(app, person, cell)?;
        if Plan::answered(&book, person, task) {
            return Err("answered");
        }
        let t = &book["tasks"][task];
        let expected = t["answer"].as_str();
        if t["removed"] == true || expected.is_none() && !t["rule"].is_string() {
            return Err("task");
        }
        let answers = Answers::of(app);
        let keep = answers.ready();
        if expected.is_none() && !keep {
            return Err("password");
        }
        let text = t["text"].as_str().ok_or("task")?;
        let go = || Self::continuing(app) && seats.ready(cell);
        if !go() {
            return Err("retry");
        }
        let wishes = &app.on_demand.wishes;
        // Removal lets just this answer finish. Validation afterwards still requires a seat in the group.
        let during = || Self::continuing(app) && matches!(wishes.ready(cell, app.now()), Ok(true) | Err("left"));
        let ask = || Question::ask(app, cell, text, expected.is_some(), &during);
        let (answer, sitting) = wishes.question(cell, app.now(), ask).ok_or("retry")?;
        let fell = seats.fell(cell, answer.as_ref().err().copied(), &|| Self::continuing(app))?;
        // The run first: it can be another by the time the sitting is looked at, and then that one has gone.
        let its_own = || Self::continuing(app) && GroupView::stands_for_check(app, cell) && wishes.sits(cell, sitting, app.now());
        let reply = Self::settled(app.clock.as_ref(), answer, expected, keep, &its_own);
        if fell {
            seats.retry_after_fall(cell);
            return Err("fell");
        }
        let reply = reply?;
        if expected.is_none() && !answers.ready() {
            return Err("password");
        }
        Self::record(app, &builds, person, task, t, reply, |text| answers.keep(person, task, text))
    }

    pub(super) fn settled(
        clock: &dyn os::clock::Clock,
        answer: Result<(String, f64), &'static str>,
        expected: Option<&str>,
        keep: bool,
        ready: &dyn Fn() -> bool,
    ) -> Result<Reply, &'static str> {
        if matches!(answer, Err("yield")) {
            return Err("retry");
        }
        clock.sleep(Self::PAUSE);
        if !ready() {
            return Err("retry");
        }
        match answer {
            Ok((text, seconds)) => {
                Ok(Reply { mark: Reply::mark(&text, expected).map_err(|_| "worker")?, seconds, text: keep.then_some(text) })
            }
            Err("timeout") => Ok(Reply { mark: "timeout", seconds: Question::LIMIT, text: None }),
            Err(_) => Err("model"),
        }
    }
}
struct Active<'a>(&'a App);
impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.checks.active.store(false, Ordering::Release);
    }
}
