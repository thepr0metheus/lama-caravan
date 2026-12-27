//! A crashed cell comes back, as systemd brings the controller's: what `Restart=on-failure` does. A cell that died without being stopped, a non-zero exit or gone while adopted, is launched again the same
//! way 10 s later, at most 3 times in 10 minutes, and at most 3 times in a row that it never came up; then it stays down and says why. A clean exit is not a crash.

use crate::cells::Cells;
use crate::cells::saved_start::{SavedStart, StartRefused};
use crate::cells::suspect::CrashSuspect;
use crate::cells::table::Cell;
use crate::log::Log;
use os::clock::Clock;
use os::{LocalTime, Signals};
use rules::{Coerce, RunReady};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// A cell's crashes since the operator last started it by hand: the 💥 on the board, and the lines under it on hover. The lines are read when the crash is seen: the relaunch moves that log aside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrashNote {
    /// How many.
    pub count: i64,
    /// When the last one was.
    pub at: String,
    /// Why it fell, in the log's words: until it falls again, whatever comes of the starts after it.
    pub reason: String,
    /// Why nobody but a person or a request starts it again, as the controller refused the watchdog: `{error, key, params}`. Never in place
    /// of `reason`: a card another assembly has now is not what this one died of (#755).
    pub refused: Option<Value>,
    /// Why the watchdog's last start of it made no process, "" where it made one. Never in place of `reason` either: memory its machine has no
    /// more is not what it died of (#772).
    pub start_failed: String,
    /// The log's last lines.
    pub tail: String,
    /// When the restarts were.
    restarts: Vec<f64>,
    /// When the next restart is due.
    due: Option<f64>,
    /// It stays down.
    pub gave_up: bool,
    /// It stays down, and it never got ready.
    pub never_ready: bool,
    /// The starts in a row that died before their run had come up (`Watchdog::came_up`).
    pub(super) unready: i64,
    /// Nobody heard the run it fell on last on its port: what the system keeps there is not that run's own (#757).
    unheard: bool,
    /// The starts in a row that did not take, the one it fell on last among them; a run that had come up begins the row anew (#755). An
    /// on-demand group waits for the start after the first of them and refuses after the second.
    failed_in_row: i64,
    /// Which start the watchdog owes the cell: `Some(3)` while its third start is scheduled or being made, `None` when it owes nothing —
    /// the cell got ready on it, or the scout stopped trying. The number is the scout's to know: a page that counted the deaths it saw
    /// would disagree with the scout about a cell it restarted while nobody was looking (issue #162).
    retry: Option<i64>,
}

impl CrashNote {
    /// The note of a run that ended while no scout watched it (issue #153): one crash, found when the scout started again. It stays down: a
    /// start that took the scout down with it would only do it again. The operator starts it again, and that start clears the note.
    pub fn unseen(now: f64, reason: String, tail: String) -> Self {
        // absent-ok: a system that cannot place the moment has no time to show.
        let at = LocalTime::of(now as i64).map_or_else(String::new, |moment| moment.iso_with_zone());
        Self { count: 1, at, reason, tail, gave_up: true, failed_in_row: 1, ..Self::default() }
    }

    /// The note as the controller reads it, or `None`.
    ///
    /// `retryTry` is what the watchdog means to do next, and it is the whole of what a page cannot see for itself: between a death and the
    /// restart it scheduled the cell is simply `error`, and a page with no word of that draws it as a dead end with a «Start» on it
    /// (issue #162, the owner: «состояние и кнопка не показывают повторные попытки»). Absence is said by the field not being there at all:
    /// no `retryTry` is no start owed — the cell came back on its own, or the scout gave up on it. How soon the start is is left unsaid on
    /// purpose: `due` is the scout's clock, and a countdown a page reads from a report grows stale between two of them. Whether the start
    /// has begun the phase already says.
    pub fn public(&self) -> Option<Value> {
        if self.count <= 0 {
            return None;
        }
        let mut out = Map::new();
        out.insert("count".to_string(), json!(self.count));
        out.insert("at".to_string(), json!(self.at));
        out.insert("reason".to_string(), json!(self.reason));
        out.insert("failedInRow".to_string(), json!(self.failed_in_row));
        if !self.tail.is_empty() {
            out.insert("tail".to_string(), json!(self.tail));
        }
        if self.gave_up {
            out.insert("gaveUp".to_string(), json!(true));
        }
        if self.never_ready {
            out.insert("neverReady".to_string(), json!(true));
        }
        if let Some(start) = self.retry {
            out.insert("retryTry".to_string(), json!(start));
        }
        if let Some(refused) = &self.refused {
            out.insert("refused".to_string(), refused.clone());
        }
        if !self.start_failed.is_empty() {
            out.insert("startFailed".to_string(), json!(self.start_failed));
        }
        Some(Value::Object(out))
    }
}

/// How a process ended, in words: the card's and the crash note's alike.
pub struct ProcessEnd;

impl ProcessEnd {
    /// What a SIGKILL that this scout did not send usually is. The process cannot catch it, so its own log says nothing of it: the last line is merely the last thing it said before it was killed.
    const KILLED: &'static str =
        " (killed from outside — on a machine short of memory that is systemd-oomd or the kernel's OOM killer)";
    /// What a run that ended unseen is known by: nothing of its end but that it came. On a machine short of memory systemd-oomd ends the
    /// scout and its cells together, but nothing here says that it was that, and the reason does not guess.
    const UNSEEN: &'static str =
        "its process was gone when the scout started again: how it ended is not known here, its exit code is lost";
    const REASON_LETTERS: usize = 300;

    /// The reason of a run that ended while no scout watched it (issue #153), then its log's last words when it said any.
    pub fn unseen(last_words: &str) -> String {
        let said = if last_words.is_empty() { String::new() } else { format!(" — its last words: {last_words}") };
        Coerce::first_letters(&format!("{}{said}", Self::UNSEEN), Self::REASON_LETTERS).to_string()
    }

    /// A signal by its name ("died of SIGSEGV" says what "exited (code -11)" hides, and the build's suspect reads it), the exit code, or that the code is not known: a process adopted after a scout's restart
    /// is not this scout's child, and its exit code is lost.
    pub fn how(status: &Map<String, Value>) -> String {
        let Some(code) = status.get("exitCode").filter(|code| !code.is_null()) else {
            return "ended with an unknown exit code (adopted after a scout restart)".to_string();
        };
        let name = code.as_i64().filter(|code| *code < 0).and_then(|code| i32::try_from(-code).ok()).and_then(Signals::name);
        name.map_or_else(|| format!("exited (code {code})"), |name| format!("died of {name}"))
    }

    /// The crash note's reason: what the log says was the cause, or, when the process was ended by SIGKILL, which is not a thing it did itself, that first, with the log's last words after it.
    pub fn reason(status: &Map<String, Value>) -> String {
        let cause = if Coerce::truthy(status.get("lastError")) { Coerce::text(status.get("lastError")) } else { String::new() };
        let how = Self::how(status);
        let said = if status.get("exitCode").and_then(Value::as_i64) == Some(-i64::from(Signals::KILL)) {
            let words = if cause.is_empty() { String::new() } else { format!(" — its last words: {cause}") };
            format!("{how}{}{words}", Self::KILLED)
        } else if cause.is_empty() {
            how
        } else {
            cause
        };
        Coerce::first_letters(&said, Self::REASON_LETTERS).to_string()
    }
}

/// The watchdog.
pub struct Watchdog {
    cells: Arc<Cells>,
    suspect: Arc<CrashSuspect>,
    clock: Arc<dyn Clock>,
    /// One pending report survives a change during a heartbeat. Simultaneous falls share the next report.
    pending: Mutex<bool>,
    wake: Condvar,
}

impl Watchdog {
    const RESTART_SEC: f64 = 10.0;
    const BURST: usize = 3;
    /// The window of the burst, in seconds.
    pub const WINDOW_SEC: i64 = 600;

    /// The watch over these cells.
    pub fn new(cells: Arc<Cells>, suspect: Arc<CrashSuspect>, clock: Arc<dyn Clock>) -> Self {
        Self { cells, suspect, clock, pending: Mutex::new(false), wake: Condvar::new() }
    }

    /// Rest between heartbeats. True when a change ended the rest early.
    pub fn wait_for_change(&self, rest: std::time::Duration) -> bool {
        let pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut pending, _) = self.wake.wait_timeout_while(pending, rest, |flag| !*flag).unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *pending)
    }

    fn changed(&self) {
        *self.pending.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.wake.notify_one();
    }

    /// One pass.
    pub fn tick(&self) {
        let now = self.clock.epoch();
        let listening = self.cells.machine.listening_ports();
        for (id, cell) in self.cells.table.all() {
            let status = cell.process.status();
            let running = status.get("running") == Some(&Value::Bool(true));
            if running {
                Self::watch(&cell, listening.as_ref());
            }
            let note = cell.facts().crash.clone();
            if let Some(due) = note.as_ref().and_then(|note| note.due) {
                if let Some(note) = note.filter(|_| !running && now >= due) {
                    self.restart(&id, &cell, note, now);
                    self.changed();
                }
                continue;
            }
            if running || note.as_ref().is_some_and(|note| note.gave_up) {
                continue;
            }
            if Coerce::truthy(status.get("crashed")) {
                // absent-ok: a first crash starts a note of none.
                self.crashed(&id, &cell, &status, note.unwrap_or_default(), now);
                self.changed();
            } else if let Some(note) = note.filter(|note| note.retry.is_some()) {
                Self::unmade(&id, &cell, note, now);
            }
        }
    }

    /// Notes that this run's port has listened: what the system keeps there is its own from then on (`port_of_another`). It says nothing of the run being ready
    /// (`came_up`). A machine that will not say what listens leaves it unknown, and so does a run that holds no port it was leased.
    fn watch(cell: &Cell, listening: Option<&BTreeSet<i64>>) {
        if let (Some(listening), Some(port)) = (listening, cell.port()) {
            let mut facts = cell.facts();
            facts.listened = Some(facts.listened == Some(true) || listening.contains(&port));
            // The start that was owed is made, and its server is there: without this the board would go on saying «attempt 2» of a cell that has
            // been serving for a day (issue #162).
            if facts.listened == Some(true)
                && let Some(note) = facts.crash.as_mut()
            {
                note.retry = None;
            }
        }
    }

    /// Whether the run `cell` fell on had come up: it had answered its health (`ReadyWatch`). A port that listens is no such word: llama.cpp opens its own
    /// before it reads its model, and one that fell minutes later was loaded again for ever (#787). One that never answered had come up all the same if it
    /// stood for longer than a start may take: such a server works, and its health is not where its start said. Where nobody can ask — the start of a command
    /// named no address of its health, or no port of the run is known — for longer than the restarts are counted in. A run taken over with no word that it
    /// loads had answered the scout before (`CellRecords::unanswered`).
    fn came_up(&self, cell: &Cell, now: f64) -> bool {
        let answered = cell.facts().ready.take().is_some();
        let nobody_asks = cell.port().is_none() || self.cells.records.health_unsaid(&cell.id);
        let enough = if nobody_asks { Self::WINDOW_SEC } else { RunReady::START_LIMIT_SEC };
        let stood = now - cell.process.started_at() as f64;
        answered || stood > enough as f64 || (!nobody_asks && cell.process.launched_at().is_none())
    }

    fn crashed(&self, id: &str, cell: &Cell, status: &Map<String, Value>, mut note: CrashNote, now: f64) {
        note.count += 1;
        // absent-ok: a system that cannot place the moment has no time to show.
        note.at = LocalTime::of(now as i64).map_or_else(String::new, |moment| moment.iso_with_zone());
        let how = ProcessEnd::how(status);
        (note.reason, note.start_failed) = (ProcessEnd::reason(status), String::new());
        note.unheard = cell.facts().listened.take() != Some(true);
        // A run that had come up is no start that did not take, and neither are those before it.
        (note.unready, note.failed_in_row) =
            if self.came_up(cell, now) { (0, 1) } else { (note.unready + 1, note.failed_in_row + 1) };
        note.tail = cell.process.log().tail();
        Self::schedule(id, &mut note, now);
        let words = format!("{}\n{how}\n{}", note.reason, note.tail);
        cell.facts().crash = Some(note);
        if status.get("runner").and_then(Value::as_str) != Some("prism") {
            self.suspect.crashed(&words);
        }
    }

    /// The start the watchdog owes the cell came to no process — a file of it did not come, say —: an attempt that did not take, like one
    /// whose run died before it had come up. No fall of the cell. One still on its way has not ended.
    fn unmade(id: &str, cell: &Cell, mut note: CrashNote, now: f64) {
        let startup = cell.facts().startup.clone();
        if startup.get("phase").and_then(Value::as_str) != Some("error") {
            return;
        }
        note.start_failed = Coerce::first_letters(&Coerce::text(startup.get("error")), ProcessEnd::REASON_LETTERS).to_string();
        note.unready += 1;
        note.failed_in_row += 1;
        Self::schedule(id, &mut note, now);
        let mut facts = cell.facts();
        // No process was made of that request: the next attempt starts it anew, and does not repeat the run of the settings before it.
        (facts.request, facts.crash) = (None, Some(note));
    }

    fn schedule(id: &str, note: &mut CrashNote, now: f64) {
        let why = if note.start_failed.is_empty() {
            note.reason.clone()
        } else {
            format!("{}; its start failed: {}", note.reason, note.start_failed)
        };
        note.restarts.retain(|at| now - *at < Self::WINDOW_SEC as f64);
        let recent = note.restarts.len();
        // A start that takes minutes to die never fills the window: Strata's load ends in a kill after 4 to 8 minutes, and the cell was restarted without end (2026-10-18). Starts in a row that all died
        // before their run had come up are counted on their own: after BURST restarts that did not take, the next death is the last.
        let never = note.unready > Self::BURST as i64;
        if recent >= Self::BURST || never {
            note.gave_up = true;
            note.never_ready = never && recent < Self::BURST;
            note.due = None;
            note.retry = None;
            if note.never_ready {
                Log::line(&format!("[watchdog] {id} never got ready in {} starts — not restarting it: {why}", note.unready));
            } else {
                Log::line(&format!(
                    "[watchdog] {id} crashed {} times in {} minutes — not restarting it: {why}",
                    recent + 1,
                    Self::WINDOW_SEC / 60
                ));
            }
        } else {
            note.due = Some(now + Self::RESTART_SEC);
            // The operator's own start was the first; every one the watchdog brings adds one, a start that came to no process too.
            note.retry = Some(note.retry.unwrap_or(note.count) + 1);
            Log::line(&format!("[watchdog] {id} crashed ({why}) — restarting in {} s", Self::RESTART_SEC));
        }
    }

    /// The cell once more: with the settings saved since its start, when they changed, for a cell that failed at its start is what an operator changes them for (2026-11-01: three tries with the old ones). Else its
    /// process as it ran: nothing new to bring, and a controller that does not answer stops nothing.
    fn again(&self, id: &str, cell: &Arc<Cell>, run: u64) -> Value {
        let saved = self.cells.saved.after_fall(id);
        // A report may have withdrawn this very run while the controller was being asked (#680).
        let restart = cell.restart();
        if restart.revoked || restart.run != run || self.cells.records.restart_revoked(id) || !self.cells.table.holds(id, cell) {
            return json!({"ok": false, "refused": true, "error": "This run was deleted, moved or replaced."});
        }
        let anew = self.port_of_another(cell);
        match saved {
            SavedStart::Request(request) if anew || cell.facts().request.as_ref() != Some(&request) => {
                let how = if anew { "on another port" } else { "with the settings saved since its start" };
                Log::line(&format!("[watchdog] {id} comes back {how}"));
                match Cells::start(&self.cells, request) {
                    Ok(said) => said,
                    Err(error) => json!({"ok": false, "error": error.message}),
                }
            }
            // Issue #344: the cards of an on-demand group switched on are the group's, and the process as it ran is no way round that.
            SavedStart::NoCell => json!({"ok": false, "refused": true, "error": "The controller has no cell here to restart."}),
            SavedStart::Forget => json!({"ok": false, "refused": true, "error": "The cell was deleted or moved."}),
            SavedStart::Refused(why) => {
                let mut said = why.json();
                Coerce::put(&mut said, "ok", json!(false));
                Coerce::put(&mut said, "refused", json!(true));
                said
            }
            _ => match self.cells.turn(cell) {
                Ok(_turn) => {
                    let said = cell.process.relaunch(self.cells.promises_of_others(id));
                    self.cells.records.relaunched(cell);
                    said
                }
                Err(busy) => busy,
            },
        }
    }

    /// Whether the system keeps connections on the port of the run `cell` fell on, and nobody heard that run there: they are another program's that
    /// went, and on that port the run may fall again (#757). A run that was heard has its own there, and its engine takes the port back.
    fn port_of_another(&self, cell: &Cell) -> bool {
        let unheard = cell.facts().crash.as_ref().is_some_and(|note| note.unheard);
        let connected = self.cells.machine.connected_ports();
        unheard && cell.port().zip(connected).is_some_and(|(port, connected)| connected.contains(&port))
    }

    fn restart(&self, id: &str, cell: &Arc<Cell>, mut note: CrashNote, now: f64) {
        // Another process of this scout's still runs the port, the cell that was lost and is still loading, or running: the crash was a second copy's, started beside it. Launching a third would load the
        // model once more; the one that runs is held instead.
        let lost = self.cells.survivor(id);
        if lost != 0 {
            Log::line(&format!("[watchdog] {id} not restarted: pid {lost} still runs it — holding that one"));
            self.cells.adopt_found(id, lost);
            cell.facts().crash = None;
            return;
        }
        let run = cell.restart().run;
        let result = self.again(id, cell, run);
        // Another start of it is under way, asked meanwhile: that one forgot the fall, and nothing is owed (#755).
        if result.get("underWay") == Some(&Value::Bool(true)) {
            Log::line(&format!("[watchdog] {id} not restarted: {}", Coerce::text(result.get("error"))));
            return;
        }
        // A failed attempt belongs to its original run. Never write its refusal over a replacement's crash history.
        let restart = cell.restart();
        if restart.run != run && result.get("ok") != Some(&Value::Bool(true)) {
            return;
        }
        cell.facts().listened = None;
        note.restarts.push(now);
        (note.due, note.start_failed) = (None, String::new());
        if result.get("ok") == Some(&Value::Bool(true)) {
            Log::line(&format!("[watchdog] {id} restarted (pid {})", Coerce::text(result.get("pid"))));
        } else if result.get("refused") == Some(&Value::Bool(true)) {
            // Asked again in ten seconds it says the same: the cell stays down, and the next start is a person's or a request's.
            let why = StartRefused::of(&result);
            Log::line(&format!("[watchdog] {id} not restarted — the controller refuses its start: {}", why.words));
            (note.gave_up, note.retry, note.refused) = (true, None, Some(why.json()));
        } else {
            let said = if Coerce::truthy(result.get("error")) {
                Coerce::text(result.get("error"))
            } else {
                "the restart failed".to_string()
            };
            note.start_failed = Coerce::first_letters(&said, ProcessEnd::REASON_LETTERS).to_string();
            note.failed_in_row += 1;
            Self::schedule(id, &mut note, now);
        }
        cell.facts().crash = Some(note);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::super::table::CellTable;
    use super::*;
    use crate::cells::lease::PortLease;
    use crate::models::SplitGguf;
    use crate::process::{HostProcesses, LogPatterns, MemoryScope, ProcessParts};
    use crate::tests::NoTools;
    use os::clock::SystemClock;

    #[path = "attempts/tests.rs"]
    mod attempts;
    #[path = "port/tests.rs"]
    mod port;

    fn status(code: Value, words: &str) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("exitCode".to_string(), code);
        out.insert("lastError".to_string(), json!(words));
        out
    }

    #[test]
    fn an_end_is_said_by_its_signal_its_code_or_that_it_is_not_known() {
        assert_eq!(ProcessEnd::how(&status(json!(-11), "")), "died of SIGSEGV");
        assert_eq!(ProcessEnd::how(&status(json!(3), "")), "exited (code 3)");
        assert_eq!(ProcessEnd::how(&status(Value::Null, "")), "ended with an unknown exit code (adopted after a scout restart)");
    }

    #[test]
    fn a_kill_from_outside_is_said_before_the_logs_last_words() {
        let said = ProcessEnd::reason(&status(json!(-9), "loading"));
        assert!(said.starts_with("died of SIGKILL (killed from outside"), "{said}");
        assert!(said.ends_with(" — its last words: loading"), "{said}");
        assert_eq!(ProcessEnd::reason(&status(json!(1), "out of memory")), "out of memory");
        assert_eq!(ProcessEnd::reason(&status(json!(1), "")), "exited (code 1)");
    }

    #[test]
    fn the_fourth_crash_in_the_window_stays_down() {
        let mut note = CrashNote { count: 1, ..CrashNote::default() };
        Watchdog::schedule("c8000", &mut note, 100.0);
        assert_eq!(note.due, Some(110.0));
        note.restarts = vec![1.0, 2.0, 3.0];
        Watchdog::schedule("c8000", &mut note, 100.0);
        assert!(note.gave_up && !note.never_ready);
        assert_eq!(note.due, None);
    }

    #[test]
    fn starts_that_never_listen_stop_whatever_the_clock_says() {
        let mut note = CrashNote { count: 5, unready: 4, ..CrashNote::default() };
        Watchdog::schedule("c8000", &mut note, 100.0);
        assert!(note.gave_up && note.never_ready);
        let mut old = CrashNote { restarts: vec![1.0, 2.0, 3.0], ..CrashNote::default() };
        Watchdog::schedule("c8000", &mut old, 1000.0);
        assert!(!old.gave_up, "restarts past the window do not count");
    }

    /// Issue #162: between a death and the restart the watchdog scheduled, the cell is simply `error`, and the board had nothing to
    /// say but «не запустилась» with a «Запустить» on it — while the scout was going to start it again in ten seconds.
    #[test]
    fn a_crash_says_which_start_is_coming_and_when() {
        let mut note = CrashNote { count: 1, at: "t".into(), reason: "r".into(), failed_in_row: 1, ..CrashNote::default() };
        Watchdog::schedule("c8000", &mut note, 100.0);
        assert_eq!(note.public(), Some(json!({"count": 1, "at": "t", "reason": "r", "failedInRow": 1, "retryTry": 2})));
        // The restart went off and the model is being read again: the scout still owes the cell that start, and the board says which.
        note.due = None;
        assert_eq!(note.public(), Some(json!({"count": 1, "at": "t", "reason": "r", "failedInRow": 1, "retryTry": 2})));
    }

    /// The other half of the same words: what the scout does NOT owe. A cell that stayed down is not a cell on its way back, and the
    /// page must not offer a Stop of a restart that is never coming.
    #[test]
    fn a_cell_the_scout_left_alone_owes_no_start() {
        let mut note = CrashNote {
            count: 4,
            at: "t".into(),
            reason: "r".into(),
            restarts: vec![1.0, 2.0, 3.0],
            failed_in_row: 4,
            ..CrashNote::default()
        };
        Watchdog::schedule("c8000", &mut note, 100.0);
        assert!(note.gave_up);
        assert_eq!(note.public(), Some(json!({"count": 4, "at": "t", "reason": "r", "failedInRow": 4, "gaveUp": true})));
        assert_eq!(CrashNote::unseen(100.0, "gone".into(), String::new()).public().unwrap().get("retryTry"), None);
    }

    /// And the moment the debt is paid: a run whose port listens is a start that took. Left unsaid, the board would go on calling a
    /// cell that has served for a day «попытка 2» (the number lives until the operator starts the cell by hand again).
    #[test]
    fn a_start_that_listened_owes_no_more() {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
        let parts = ProcessParts {
            clock: Arc::clone(&clock),
            scope: Arc::new(MemoryScope::new(Arc::new(NoTools), false)),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            meminfo: std::path::PathBuf::from("/no/such/meminfo"),
            processes: HostProcesses::new(std::path::PathBuf::from("/no/such/proc"), Arc::new(NoTools)),
            home: String::new(),
        };
        let table = CellTable::new(parts, Arc::new(SplitGguf::new().unwrap()), clock);
        let cell = table.at("c8000");
        let lease = PortLease::of(Some(&json!({"base": 22001, "upper": 22003}))).unwrap();
        let port = table.lease(&cell, &lease, &BTreeSet::new(), None, None).unwrap();
        cell.facts().crash = Some(CrashNote { count: 1, retry: Some(2), ..CrashNote::default() });
        let owed = || cell.facts().crash.clone().unwrap().public().and_then(|note| note.get("retryTry").cloned());
        // A pass that found nothing listening judges nothing: the start is still owed, and the board says which.
        Watchdog::watch(&cell, Some(&BTreeSet::new()));
        assert_eq!(owed(), Some(json!(2)));
        // Nor does a machine that will not say what listens judge the run.
        Watchdog::watch(&cell, None);
        assert_eq!(owed(), Some(json!(2)));
        // The port listens: this start took, and the scout owes the cell no more — a page that went on saying «attempt 2» of a cell
        // that has served for a day is the other half of issue #162.
        Watchdog::watch(&cell, Some(&BTreeSet::from([port])));
        assert_eq!(owed(), None);
    }

    /// Issue #153: a run that ended while no scout watched it is one crash that stays down, said with what is known of its end.
    #[test]
    fn a_run_that_ended_unseen_is_one_crash_that_stays_down() {
        let note = CrashNote::unseen(1_700_000_000.0, ProcessEnd::unseen("load_model: loading model"), "t".into());
        let said = note.public().unwrap();
        assert_eq!((said["count"].clone(), said["gaveUp"].clone(), note.due), (json!(1), json!(true), None), "{said}");
        assert_eq!(said["failedInRow"], 1, "one start that did not take, for whoever counts them (#755)");
        assert!(said["reason"].as_str().unwrap().ends_with("its exit code is lost — its last words: load_model: loading model"));
        assert!(!ProcessEnd::unseen("").contains("last words"), "negative: a log that said nothing gives no words to quote");
    }

    /// The crash note of cell c3f9a02b1 after the watchdog's restart of it: its controller at `controller`, and the controller's last
    /// list of the machine's cells with their words on their starts (`startRefused`, issue #355), where `said` is one — kept as this
    /// scout keeps it, and read again from `state.json` by the process that restarts the cell.
    fn restarted_by(name: &str, controller: &str, said: Option<Value>) -> CrashNote {
        let folder = crate::tests::TestFolder::new(&format!("watchdog-{name}"));
        if let Some(said) = said {
            let heard = crate::tests::TestCells::of(&folder, controller);
            crate::entry::known::KnownCells::new(heard.state).take(&json!({"ok": true, "cells": said}));
        }
        let rig = crate::tests::TestCells::of(&folder, controller);
        let watchdog = watchdog_of(&rig);
        let cells = &rig.cells;
        let cell = cells.table.at("c3f9a02b1");
        let note = CrashNote { count: 1, reason: "exited (code 1)".into(), retry: Some(2), ..CrashNote::default() };
        watchdog.restart("c3f9a02b1", &cell, note, 100.0);
        cell.facts().crash.clone().unwrap()
    }

    fn watchdog_of(rig: &crate::tests::TestCells) -> Watchdog {
        let cells = &rig.cells;
        let clock = Arc::clone(&cells.clock);
        let builds = crate::runtimes::builds::LlamaBuilds::new(
            Arc::clone(&cells.config),
            Arc::clone(&cells.commands),
            Arc::clone(&cells.paths),
            Arc::clone(&cells.llama),
            Arc::clone(&clock),
        );
        let suspect = Arc::new(CrashSuspect::new(Arc::clone(&rig.state), Arc::new(builds), Arc::clone(&clock)));
        Watchdog::new(Arc::clone(cells), suspect, clock)
    }

    mod moved {
        //! Issue #680. Only a synthetic, empty launch: the unique error from relaunch proves entry without spawning anything.

        use super::*;
        use crate::cells::autostart::Autostart;
        use crate::cells::records::NewRecord;
        use crate::tests::{StandIn, TestCells, TestFolder};

        const ID: &str = "c3f9a02b1";

        struct Move {
            rig: TestCells,
            boot: Autostart,
            watchdog: Watchdog,
            cell: Arc<Cell>,
            report: Value,
            revision: u64,
        }

        impl Move {
            fn new(folder: &TestFolder, controller: &StandIn) -> Self {
                let rig = TestCells::of(folder, controller.address());
                let watchdog = watchdog_of(&rig);
                let cell = rig.cells.table.at(ID);
                let boot = Autostart::new(Arc::clone(&rig.state), Arc::clone(&rig.cells), Arc::clone(&rig.cells.clock));
                Self::enable(&boot);
                let revision = boot.revision();
                let mut facts = boot.facts();
                facts.insert("host".to_string(), json!({"id":"the box"}));
                let report = crate::report::Report::heartbeat_body(&facts, "8092");
                Self { rig, boot, watchdog, cell, report, revision }
            }

            fn enable(boot: &Autostart) {
                boot.set(Some(&json!(ID)), true, Some(&json!({"config":{"MODEL_NAME":"old"}}))).unwrap();
            }

            fn reply(&self) {
                let moved =
                    json!({"ok":true,"host":{"id":"the box"},"cells":[],"autostartRecovery":true,"forgetAutostartIds":[ID]});
                crate::entry::known::KnownCells::new(Arc::clone(&self.rig.state)).take(&moved);
                self.boot.confirmed(self.revision, &self.report, &moved);
            }

            fn again(&self) -> Value {
                assert!(self.cell.process.launch_spec().is_none());
                Self::repeat(&self.watchdog, &self.cell)
            }

            fn repeat(watchdog: &Watchdog, cell: &Arc<Cell>) -> Value {
                let run = cell.restart().run;
                watchdog.again(ID, cell, run)
            }

            fn offline(result: &Value) {
                assert!(result["error"].as_str().unwrap().contains("no launch to repeat"), "{result}");
            }

            fn refused(result: &Value) {
                assert_eq!(result["refused"], true, "old run reached the launch path: {result}");
            }
        }

        #[test]
        fn confirmed_move_blocks_an_offline_relaunch() {
            let folder = TestFolder::new("move-offline");
            let controller = StandIn::serving(|_| Vec::new());
            let case = Move::new(&folder, &controller);
            Move::offline(&case.again());
            case.reply();
            assert!(case.boot.cells().is_empty());
            Move::refused(&case.again());
        }

        #[test]
        fn a_scheduled_retry_is_final_after_the_move() {
            let folder = TestFolder::new("move-due");
            let controller = StandIn::serving(|_| Vec::new());
            let case = Move::new(&folder, &controller);
            let mut note = CrashNote { count: 1, ..CrashNote::default() };
            Watchdog::schedule(ID, &mut note, 90.0);
            assert_eq!(note.due, Some(100.0));
            case.reply();
            case.watchdog.restart(ID, &case.cell, note, 100.0);
            let note = case.cell.facts().crash.clone().unwrap();
            assert!(note.gave_up && note.due.is_none() && note.retry.is_none(), "{note:?}");
        }

        #[test]
        fn a_move_wins_while_the_watchdog_waits_for_a_reply() {
            for stale in [false, true] {
                let folder = TestFolder::new("move-in-flight");
                let (asked, question) = std::sync::mpsc::channel();
                let (resume, wait) = std::sync::mpsc::channel();
                let controller = StandIn::serving(move |_| {
                    asked.send(()).unwrap();
                    wait.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
                    if stale {
                        let answer = json!({"ok":true,"request":{"cellId":ID,"config":{}}});
                        StandIn::answer("200 OK", answer.to_string().as_bytes())
                    } else {
                        Vec::new()
                    }
                });
                let case = Move::new(&folder, &controller);
                std::thread::scope(|scope| {
                    let attempt = scope.spawn(|| case.again());
                    question.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
                    case.reply();
                    resume.send(()).unwrap();
                    Move::refused(&attempt.join().unwrap());
                });
            }
        }

        #[test]
        fn a_withdrawn_retry_does_not_leave_its_crash_on_the_new_run() {
            let folder = TestFolder::new("move-replaced");
            let (asked, question) = std::sync::mpsc::channel();
            let (resume, wait) = std::sync::mpsc::channel();
            let controller = StandIn::serving(move |_| {
                asked.send(()).unwrap();
                wait.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
                Vec::new()
            });
            let case = Move::new(&folder, &controller);
            std::thread::scope(|scope| {
                let attempt = scope.spawn(|| case.watchdog.restart(ID, &case.cell, CrashNote::default(), 100.0));
                question.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
                case.reply();
                case.rig.cells.records.launched(&case.cell, NewRecord::default());
                resume.send(()).unwrap();
                attempt.join().unwrap();
            });
            assert_eq!(case.cell.facts().crash, None);
        }

        #[test]
        fn a_late_move_cannot_revoke_an_identical_new_entry() {
            let folder = TestFolder::new("move-stale");
            let controller = StandIn::serving(|_| Vec::new());
            let case = Move::new(&folder, &controller);
            case.boot.set(Some(&json!(ID)), false, None).unwrap();
            Move::enable(&case.boot);
            case.reply();
            assert_eq!(case.boot.cells(), [ID]);
            Move::offline(&case.again());
        }

        #[test]
        fn only_a_new_launch_lifts_the_refusal_on_this_cell() {
            let folder = TestFolder::new("move-launched");
            let controller = StandIn::serving(|_| Vec::new());
            let case = Move::new(&folder, &controller);
            let records = &case.rig.cells.records;
            records.launched(&case.cell, NewRecord::default());
            case.reply();
            Move::enable(&case.boot);
            Move::refused(&case.again());
            assert!(records.restart_revoked(ID));
            records.launched(&case.cell, NewRecord::default());
            assert!(!records.restart_revoked(ID));
            Move::offline(&case.again());
        }

        #[test]
        fn the_move_follows_an_adopted_run_but_not_its_replacement() {
            let folder = TestFolder::new("move-adopted");
            let controller = StandIn::serving(|_| Vec::new());
            let case = Move::new(&folder, &controller);
            case.rig
                .cells
                .records
                .add(ID, NewRecord { kind: "command", pid: 2_000_000_000, port: Some(8050), ..NewRecord::default() });
            case.reply();
            let next = TestCells::of(&folder, controller.address());
            let watchdog = watchdog_of(&next);
            next.cells.take_over(ID, 2_000_000_000, &next.cells.records.get(ID));
            let old = next.cells.table.at(ID);
            Move::refused(&Move::repeat(&watchdog, &old));
            next.cells.table.drop_cell(ID);
            next.cells.records.forget(ID);
            let fresh = next.cells.table.at(ID);
            Move::offline(&Move::repeat(&watchdog, &fresh));
            Move::refused(&Move::repeat(&watchdog, &old));
        }
    }

    #[test]
    fn review_680_a_legacy_null_is_not_permission_to_relaunch() {
        let offline = crate::tests::StandIn::serving(|_| Vec::new());
        let silent = restarted_by("unheard", offline.address(), None);
        assert!(!silent.gave_up && silent.due.is_some(), "silence still permits offline relaunch");
        for (name, answer) in [
            ("moved", json!({"ok":true,"request":null,"forgetAutostart":true})),
            ("refusal", json!({"ok":false,"refused":true,"error":"package rejected"})),
            ("legacy-null", json!({"ok":true,"request":null})),
        ] {
            let controller =
                crate::tests::StandIn::serving(move |_| crate::tests::StandIn::answer("200 OK", answer.to_string().as_bytes()));
            let note = restarted_by(name, controller.address(), None);
            assert!(note.gave_up && note.due.is_none() && note.retry.is_none(), "{name}: {note:?}");
        }
    }

    /// Issue #344: the watchdog asks the controller for a crashed cell's start, and a start it refuses — the cards of an on-demand group
    /// switched on are the group's — is not made with the process as it ran instead. The cell stays down, in the controller's words.
    #[test]
    fn a_restart_the_controller_refuses_leaves_the_cell_down_in_its_words() {
        let words = "c3f9a02b1 would start on GPU 1, which the on-demand group g1 holds while it is on";
        let restarted = |name: &str, said: Value| {
            let controller =
                crate::tests::StandIn::serving(move |_| crate::tests::StandIn::answer("200 OK", said.to_string().as_bytes()));
            restarted_by(name, controller.address(), None)
        };
        let refused = restarted("refused", json!({"ok": false, "refused": true, "error": words}));
        assert!(refused.gave_up, "it stays down: asked again it would say the same");
        assert_eq!((refused.due, refused.retry), (None, None), "no start owed");
        assert_eq!(
            (refused.refused.unwrap()["error"].as_str(), refused.reason.as_str()),
            (Some(words), "exited (code 1)"),
            "why nobody starts it, and what it died of (#755)"
        );
        let unknown = restarted("unknown", json!({"ok": false, "error": "cell has no saved model"}));
        assert!(
            !unknown.gave_up && unknown.due.is_some(),
            "negative: a controller that cannot say leaves the process as it ran, and the next try is due: {unknown:?}"
        );
    }

    /// The review's finding 2 on !1149: a record of this machine the controller could not take waits there, and its answer to a heartbeat
    /// says the cell with its start refused. The watchdog does not bring the cell back while the controller does not answer: the process
    /// as it ran is no way round the refusal. Once the controller has taken the record, its answer refuses nothing, and the next try is
    /// due.
    #[test]
    fn a_restart_with_no_controller_leaves_a_cell_whose_record_waits_there_down() {
        let words = crate::tests::RECORD_WAITS;
        let alone = |last: Value| json!([{"id": "c3f9a02b1", "modelPath": "m.gguf", "startRefused": last}]);
        let waits = restarted_by("silent-waits", "http://127.0.0.1:9", Some(alone(json!(words))));
        assert!(waits.gave_up, "it stays down: {waits:?}");
        let said = waits.refused.clone().unwrap()["error"].to_string();
        assert!(said.contains(words) && said.contains("does not answer"), "in the controller's words: {waits:?}");
        assert_eq!((waits.due, waits.retry), (None, None), "no start owed");
        let taken = restarted_by("silent-taken", "http://127.0.0.1:9", Some(alone(Value::Null)));
        assert!(!taken.gave_up && taken.due.is_some(), "negative: taken, the next try is due: {taken:?}");
    }

    /// The review's I2 on !1149: the cell at place 501 of its controller's list, the only refusal there — past the 500 a scout keeps —,
    /// crashes while the controller does not answer: the watchdog does not bring it back, and says why.
    #[test]
    fn a_restart_with_no_controller_leaves_a_cell_past_the_cut_down() {
        let said = crate::tests::cells_past_the_cut("c3f9a02b1", &[(501, crate::tests::RECORD_WAITS)]);
        let past = restarted_by("silent-past-the-cut", "http://127.0.0.1:9", Some(said));
        assert!(
            past.gave_up && past.refused.clone().unwrap()["error"].to_string().contains("500"),
            "it stays down, and why: {past:?}"
        );
        assert_eq!((past.due, past.retry), (None, None), "no start owed");
    }

    #[test]
    fn a_note_of_no_crash_says_nothing() {
        assert_eq!(CrashNote::default().public(), None);
        let note =
            CrashNote { count: 2, at: "t".into(), reason: "r".into(), gave_up: true, failed_in_row: 1, ..CrashNote::default() };
        assert_eq!(note.public(), Some(json!({"count": 2, "at": "t", "reason": "r", "failedInRow": 1, "gaveUp": true})));
    }
}
