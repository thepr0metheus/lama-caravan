//! The cells this machine starts by itself when it boots.
//!
//! An entry keeps the start request the controller last sent for its cell, by the cell's own name, so that the scout starts the cell with no controller at hand. At boot, not at every scout start: the scout also
//! restarts on an update, and starting its autostart cells then would bring back a cell the operator had stopped. The machine's boot id tells the two apart. A machine that will not say which boot it is gets no
//! autostart, and the log says why: a surprise start is worse than a missing one. A start leases the cell's port as any start does: an entry keeps none.

use crate::cells::Cells;
use crate::cells::saved_start::SavedStart;
use crate::cells::table::CellTable;
use crate::errors::AppError;
use crate::log::Log;
use crate::state::ScoutState;
use os::clock::Clock;
use rules::{CellId, Coerce};
use serde_json::{Map, Value, json};
mod attempts;
mod forget;
use attempts::{Attempt, Attempts};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The autostart's records.
pub struct Autostart {
    state: Arc<ScoutState>,
    cells: Arc<Cells>,
    clock: Arc<dyn Clock>,
    attempts: Mutex<Attempts>,
}

impl Autostart {
    const KEY: &'static str = "autostart";
    const BOOT: &'static str = "autostartBoot";
    /// The cells this boot did not start because their start is refused (issues #344, #355), by name: the words why.
    const REFUSED: &'static str = "autostartRefused";

    /// The autostart of these cells.
    pub fn new(state: Arc<ScoutState>, cells: Arc<Cells>, clock: Arc<dyn Clock>) -> Self {
        Self { state, cells, clock, attempts: Mutex::default() }
    }

    /// A null answer rules out the offline fallback even on a later boot. Only a fresh start or an operator can replace it.
    const UNCONFIRMED: &'static str = "autostartUnconfirmed";

    fn attempts(&self) -> MutexGuard<'_, Attempts> {
        self.attempts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Capture before reading the heartbeat. Changes during collection conservatively wait for the next report.
    pub fn revision(&self) -> u64 {
        self.attempts().revision
    }

    /// An operator's start or stop overtakes a boot question, including one still on the wire.
    pub fn cancel_boot(&self, id: Option<&str>) {
        let mut attempts = self.attempts();
        if let Some(id) = id {
            attempts.pending.remove(id);
        } else {
            attempts.pending.clear();
        }
    }

    fn entries(&self) -> Map<String, Value> {
        // absent-ok: no entries is no autostart.
        self.state.get(Self::KEY).and_then(|entries| entries.as_object().cloned()).unwrap_or_default()
    }

    /// The cells that have it, by name, in order. A key that is no cell's name is no entry.
    pub fn cells(&self) -> Vec<String> {
        Self::names(&self.entries())
    }

    fn names(entries: &Map<String, Value>) -> Vec<String> {
        let mut ids: Vec<String> = entries.keys().filter(|key| CellId::is_name(key)).cloned().collect();
        ids.sort_unstable();
        ids
    }

    /// The kept start requests by cell, as a controller keeps a cell: its settings (`config`, whole: an empty value is a flag taken off), the model it names and whether its models stay cached, and the
    /// engine ID and the values by alias ID of a build the request was sent with: the build's own (the reader's Important 4 on !1149). The scout drops a stopped cell from its report, and a controller
    /// that did not start the cell has no record of it; from these it keeps one. An entry without settings is no request, and is left out; a request of before says no engine ID and no values.
    pub fn requests(&self) -> Value {
        let mut out = Map::new();
        for (key, entry) in self.entries().into_iter().filter(|(key, _)| CellId::is_name(key)) {
            let payload = entry.get("payload").filter(|payload| payload.is_object());
            let config = payload.and_then(|payload| payload.get("config")).filter(|config| config.is_object());
            let (Some(payload), Some(config)) = (payload, config) else {
                continue;
            };
            let model =
                if Coerce::truthy(payload.get("modelPath")) { Coerce::text(payload.get("modelPath")) } else { String::new() };
            let mut request =
                json!({"config": config, "modelPath": model, "cacheModels": Coerce::truthy(payload.get("cacheModels"))});
            for said in ["engineId", "values"] {
                if let Some(kept) = payload.get(said).filter(|kept| !kept.is_null()) {
                    Coerce::put(&mut request, said, kept.clone());
                }
            }
            out.insert(key, request);
        }
        Value::Object(out)
    }

    /// What the report says of the autostart: `autostart` — the cells that start with the machine, stopped ones too: the board shows ↟ on
    /// a parked cell as well; `autostartRequests` — the start request kept for each of them: a controller that did not start a cell
    /// keeps its record from it, so that the cell stays on its board when it stops; `autostartRefused` — the ones this boot did not
    /// start, their start refused (issues #344, #355): the words why, by name.
    pub fn facts(&self) -> Map<String, Value> {
        Map::from_iter([
            ("autostart".to_string(), json!(self.cells())),
            ("autostartRequests".to_string(), self.requests()),
            ("autostartRefused".to_string(), self.refused()),
        ])
    }

    /// The autostart cells this boot did not start because their start is refused (issues #344, #355), by name: the words why — the
    /// controller's, or its last ones while it does not answer. A cell started since, or whose autostart is off, is not among them.
    pub fn refused(&self) -> Value {
        // absent-ok: no record is no refusal.
        self.state.get(Self::REFUSED).filter(|kept| kept.is_object()).unwrap_or_else(|| json!({}))
    }

    /// The refusal of cell `id` kept for the report, or forgotten (`None`).
    fn note_refused(&self, id: &str, words: Option<&str>) {
        let mut refused = self.refused();
        let Some(kept) = refused.as_object_mut() else {
            return;
        };
        let changed = match words {
            Some(words) => kept.insert(id.to_string(), json!(words)).is_none_or(|before| before != json!(words)),
            None => kept.remove(id).is_some(),
        };
        if changed {
            self.state.change(|doc| doc.insert(Self::REFUSED.to_string(), refused));
        }
    }

    /// The entry kept for a request of cell `id`: the request names its cell, and no port — a start leases one.
    fn entry_of(&self, payload: &Map<String, Value>, id: &str) -> Value {
        let mut request = payload.clone();
        request.insert("cellId".to_string(), json!(id));
        request.remove("port");
        if let Some(Value::Object(config)) = request.get_mut("config") {
            config.remove("PORT");
        }
        json!({"payload": request, "savedAt": self.clock.epoch() as i64})
    }

    /// Turns a cell's autostart on (with the request that starts it) or off.
    pub fn set(&self, cell: Option<&Value>, enabled: bool, payload: Option<&Value>) -> Result<Value, AppError> {
        let id = CellTable::named(cell)?;
        let request = payload.and_then(Value::as_object).filter(|payload| !payload.is_empty());
        if enabled && request.is_none() {
            return Err(AppError::new("the start request is required to turn autostart on"));
        }
        let mut attempts = self.attempts();
        self.replace(&mut attempts, &id, request.filter(|_| enabled));
        Ok(json!({"ok": true, "cellId": id, "autostart": self.cells()}))
    }

    /// Called under the attempts lock, like the final decision to start.
    fn replace(&self, attempts: &mut Attempts, id: &str, request: Option<&Map<String, Value>>) {
        self.write_entry(attempts, id, request, |_| {});
    }

    fn write_entry(
        &self,
        attempts: &mut Attempts,
        id: &str,
        request: Option<&Map<String, Value>>,
        also: impl FnOnce(&mut Map<String, Value>),
    ) {
        attempts.replace(id, request.is_some());
        let mut entries = self.entries();
        match request {
            Some(request) => {
                entries.insert(id.to_string(), self.entry_of(request, id));
            }
            None => {
                entries.remove(id);
            }
        }
        self.state.change(|doc| {
            doc.insert(Self::KEY.to_string(), Value::Object(entries));
            if let Some(unconfirmed) = doc.get_mut(Self::UNCONFIRMED) {
                Coerce::take(unconfirmed, id);
            }
            also(doc);
        });
        self.note_refused(id, None);
    }

    /// A cell with autostart on was started: keeps the request it was started with, so that the next boot starts what runs now, not what ran then.
    pub fn refresh(&self, cell: Option<&Value>, payload: &Value) {
        let (Some(id), Some(request)) = (cell.and_then(CellId::read), payload.as_object()) else {
            return;
        };
        let mut attempts = self.attempts();
        if self.entries().contains_key(&id) {
            self.replace(&mut attempts, &id, Some(request));
        } else {
            self.note_refused(&id, None);
        }
    }

    /// Starts the autostart cells, on the first scout start of a boot only. The cells it started.
    pub fn start_all(&self) -> Vec<String> {
        let boot = self.cells.machine.boot_id();
        if boot.is_empty() {
            Log::line("[autostart] this machine does not say which boot it is — not starting anything");
            return Vec::new();
        }
        let guard = self.attempts();
        if self.state.get(Self::BOOT).as_ref().and_then(Value::as_str) == Some(boot.as_str()) {
            return Vec::new();
        }
        self.state.change(|doc| {
            doc.insert(Self::BOOT.to_string(), json!(boot));
            doc.remove(Self::REFUSED)
        });
        let entries = self.queue_under(guard);
        let mut started = Vec::new();
        for id in Self::names(&entries) {
            if Self::started(&id, self.boot_start(&id, &entries)) {
                started.push(id);
            }
        }
        started
    }

    /// Register every cell while taking the snapshot. A stop can then withdraw a later cell during the first query.
    fn queue_under(&self, mut attempts: MutexGuard<'_, Attempts>) -> Map<String, Value> {
        let entries = self.entries();
        for id in entries.keys().filter(|key| CellId::is_name(key)) {
            attempts.pending.insert(id.clone(), Attempt::Queued);
        }
        entries
    }

    fn started(id: &str, result: Option<Result<Value, AppError>>) -> bool {
        match result {
            Some(Ok(result)) if result.get("ok") == Some(&Value::Bool(true)) => {
                Log::line(&format!("[autostart] {id} started"));
                return true;
            }
            Some(Ok(result)) => Log::line(&format!("[autostart] {id} did not start: {}", Coerce::text(result.get("error")))),
            Some(Err(error)) => Log::line(&format!("[autostart] {id} did not start: {error}")),
            None => {}
        }
        false
    }

    /// Ask outside the lock. A change to the entry while waiting cancels the decision.
    fn boot_start(&self, id: &str, entries: &Map<String, Value>) -> Option<Result<Value, AppError>> {
        self.boot_with(id, entries, Cells::start)
    }

    fn boot_with(
        &self,
        id: &str,
        entries: &Map<String, Value>,
        start: impl Fn(&Arc<Cells>, Map<String, Value>) -> Result<Value, AppError>,
    ) -> Option<Result<Value, AppError>> {
        let mut attempts = self.attempts();
        if attempts.pending.get(id) != Some(&Attempt::Queued) {
            return None;
        }
        if self.cells.table.tracking(id) || self.entries().get(id)? != entries.get(id)? {
            attempts.pending.remove(id);
            return None;
        }
        attempts.pending.insert(id.to_string(), Attempt::Asking);
        drop(attempts);
        self.ask(id, start)
    }

    /// Only a successful report of this machine with this build, acknowledged by a recovery-aware controller, can trigger a retry.
    pub fn confirmed(&self, revision: u64, report: &Value, answer: &Value) {
        self.after_report(revision, report, answer, Cells::start);
    }

    fn after_report(
        &self,
        revision: u64,
        report: &Value,
        answer: &Value,
        start: impl Fn(&Arc<Cells>, Map<String, Value>) -> Result<Value, AppError>,
    ) {
        let host = self.cells.config.text("hostId");
        let named = |doc: &Value| doc.get("host").and_then(|row| row.get("id")).and_then(Value::as_str) == Some(host.as_str());
        if host.is_empty()
            || !named(report)
            || !named(answer)
            || answer.get("refused") == Some(&Value::Bool(true))
            || answer.get("ok") != Some(&Value::Bool(true))
            || answer.get(rules::AutostartRecovery::ACK) != Some(&Value::Bool(true))
        {
            return;
        }
        let Some(rows) = answer.get("cells").and_then(Value::as_array) else {
            return;
        };
        let Some(sent) = report.get("autostartRequests").and_then(Value::as_object) else {
            return;
        };
        let mut retry = Vec::new();
        {
            let mut attempts = self.attempts();
            self.forget_reported(&mut attempts, revision, sent, answer);
            for row in rows {
                let Some(id) =
                    row.get("id").and_then(Value::as_str).filter(|id| sent.contains_key(*id) && attempts.current(id, revision))
                else {
                    continue;
                };
                let Some(phase) = attempts.pending.get_mut(id) else {
                    continue;
                };
                match row.get("startRefused") {
                    Some(Value::Null) if matches!(phase, Attempt::Retrying | Attempt::Queued) => continue,
                    Some(Value::Null) if *phase == Attempt::Waiting => {
                        *phase = Attempt::Retrying;
                        retry.push(id.to_string());
                    }
                    Some(Value::Null) => *phase = Attempt::Confirmed,
                    Some(Value::String(words)) => {
                        attempts.pending.remove(id);
                        self.note_refused(id, Some(words));
                    }
                    _ => {}
                }
            }
        }
        for id in retry {
            Self::started(&id, self.ask(&id, &start));
        }
    }

    /// An overlapping report may already have restored the slot. Consume its confirmation exactly once.
    fn ask(
        &self,
        id: &str,
        start: impl Fn(&Arc<Cells>, Map<String, Value>) -> Result<Value, AppError>,
    ) -> Option<Result<Value, AppError>> {
        loop {
            let answer = self.cells.saved.of(id);
            let mut attempts = self.attempts();
            let phase = attempts.pending.remove(id)?;
            if self.cells.table.tracking(id) {
                return None;
            }
            let request = match answer {
                SavedStart::Request(request) if request.get("cellId").and_then(Value::as_str) == Some(id) => request,
                SavedStart::Request(_) => return None,
                SavedStart::Forget => {
                    self.forget(&mut attempts, id);
                    Log::line(&format!("[autostart] {id} deleted or moved, no longer kept"));
                    return None;
                }
                SavedStart::NoCell => {
                    self.state.change(|doc| {
                        Coerce::put(doc.entry(Self::UNCONFIRMED).or_insert_with(|| json!({})), id, Value::Bool(true))
                    });
                    if phase == Attempt::Confirmed {
                        attempts.pending.insert(id.to_string(), Attempt::Retrying);
                        continue;
                    }
                    if phase == Attempt::Asking {
                        attempts.pending.insert(id.to_string(), Attempt::Waiting);
                    }
                    Log::line(&format!("[autostart] {id} unknown to the controller, kept without starting"));
                    return None;
                }
                SavedStart::Refused(why) => {
                    Log::line(&format!("[autostart] {id} not started — the controller refuses its start: {}", why.words));
                    self.note_refused(id, Some(&why.words));
                    return None;
                }
                SavedStart::NotKnown => {
                    if phase == Attempt::Retrying || self.state.get(Self::UNCONFIRMED).is_some_and(|ids| ids.get(id).is_some()) {
                        return None;
                    }
                    // Reusing the same entry offline must not invalidate an outstanding forget for it.
                    let kept = self.entries().get(id)?.get("payload")?.as_object()?.clone();
                    return Some(start(&self.cells, kept));
                }
            };
            let result = start(&self.cells, request.clone());
            if result.as_ref().is_ok_and(|answer| answer.get("ok") == Some(&Value::Bool(true))) {
                self.replace(&mut attempts, id, Some(&request));
            }
            return Some(result);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::{HandClock, StandIn, TestCells, TestFolder};

    const CELL: &str = "c3f9a02b1";

    impl Autostart {
        /// Take the production queue snapshot without reading a real machine's boot id.
        fn queue(&self) -> Map<String, Value> {
            self.queue_under(self.attempts())
        }
    }

    /// A machine whose controller answers the question of a cell's start with `said`, and whose autostart keeps a request of `CELL`.
    fn booting(name: &str, said: Value) -> (TestFolder, StandIn, Autostart) {
        let folder = TestFolder::new(&format!("autostart-{name}"));
        let controller = StandIn::serving(move |_| StandIn::answer("200 OK", said.to_string().as_bytes()));
        let rig = TestCells::of(&folder, controller.address());
        let autostart = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        // A request this scout refuses at once, as it stands: no port range to lease from. A start tried is an answer; none tried, none.
        autostart.set(Some(&json!(CELL)), true, Some(&json!({"cellId": CELL, "config": {"MODEL_NAME": "kept"}}))).unwrap();
        (folder, controller, autostart)
    }

    /// Issue #680: the controller has lost the slot. Its answer before the first report cannot authorize a start or erase the build.
    #[test]
    fn missing_slot_before_first_report_keeps_the_build_without_starting_it() {
        let (_folder, controller, autostart) = booting("missing-slot", json!({"ok": true, "request": null}));
        let saved = autostart.queue();
        assert!(autostart.boot_start(CELL, &saved).is_none(), "no start without confirmation");
        assert_eq!(controller.targets(), [format!("/api/fleet/cell-start?hostId=the%20box&cell={CELL}")]);
        assert_eq!(autostart.entries(), saved, "the first report still needs this build");
    }

    /// Issue #680: both orderings use only the controller's new request, once. The injected start never runs a process.
    #[test]
    fn a_recovered_boot_starts_once_with_the_new_request_in_either_order() {
        for report_first in [false, true] {
            let folder = TestFolder::new("boot-either-order");
            let restored = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let ready = Arc::clone(&restored);
            let controller = StandIn::serving(move |head| {
                assert!(head.contains("X-Caravan-Autostart-Recovery: 1"));
                let request = ready
                    .load(std::sync::atomic::Ordering::SeqCst)
                    .then(|| json!({"cellId":CELL, "config":{"MODEL_NAME":"new"}}));
                StandIn::answer("200 OK", json!({"ok":true, "request":request}).to_string().as_bytes())
            });
            let rig = TestCells::of(&folder, controller.address());
            let boot = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
            boot.set(Some(&json!(CELL)), true, Some(&json!({"config":{"MODEL_NAME":"old"}}))).unwrap();
            let starts = std::cell::Cell::new(0);
            let start = |_: &Arc<Cells>, request: Map<String, Value>| {
                assert_eq!(request.get("config"), Some(&json!({"MODEL_NAME":"new"})));
                starts.set(starts.get() + 1);
                Ok(json!({"ok":true}))
            };
            if !report_first {
                assert!(boot.boot_with(CELL, &boot.queue(), start).is_none());
            }
            let report = report_of(&boot);
            assert_eq!(report["autostartRequests"][CELL]["config"]["MODEL_NAME"], "old");
            let ack = confirmation();
            restored.store(true, std::sync::atomic::Ordering::SeqCst);
            boot.after_report(boot.revision(), &report, &ack, start);
            if report_first {
                assert!(boot.boot_with(CELL, &boot.queue(), start).is_some());
            }
            boot.after_report(boot.revision(), &report, &ack, start);
            assert_eq!(starts.get(), 1);
            assert_eq!(controller.targets().len(), if report_first { 1 } else { 2 });
            assert_eq!(boot.requests()[CELL]["config"]["MODEL_NAME"], "new");
        }
    }

    fn report_of(boot: &Autostart) -> Value {
        let mut facts = boot.facts();
        facts.insert("host".to_string(), json!({"id":"the box"}));
        crate::report::Report::heartbeat_body(&facts, "8092")
    }

    fn confirmation() -> Value {
        json!({"ok":true,"autostartRecovery":true,"host":{"id":"the box"},"cells":[{"id":CELL,"startRefused":null}]})
    }

    #[test]
    fn review_680_forget_before_the_query_rules_out_offline_start_even_after_restart() {
        let folder = TestFolder::new("early-forget");
        let controller = StandIn::serving(|_| Vec::new());
        let rig = TestCells::of(&folder, controller.address());
        let known = crate::entry::known::KnownCells::new(Arc::clone(&rig.state));
        let boot = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        boot.set(Some(&json!(CELL)), true, Some(&json!({"config":{"MODEL_NAME":"old"}}))).unwrap();
        let snapshot = boot.entries();
        let mut moved = confirmation();
        moved["cells"] = json!([]);
        moved["forgetAutostartIds"] = json!([CELL]);
        known.take(&moved);
        boot.confirmed(boot.revision(), &report_of(&boot), &moved);
        assert!(boot.cells().is_empty(), "the reply arrived before the boot queue");
        boot.queue();
        boot.boot_with(CELL, &snapshot, |_, _| panic!("start after explicit forget"));
        let again = TestCells::of(&folder, controller.address());
        let reboot = Autostart::new(again.state, again.cells, HandClock::at(2000));
        assert!(reboot.cells().is_empty());
        reboot.boot_with(CELL, &snapshot, |_, _| panic!("restart after explicit forget"));
        assert!(controller.targets().is_empty());
    }

    #[test]
    fn review_680_a_late_forget_cannot_erase_even_an_identical_replacement() {
        let (_folder, _controller, boot) = booting("late-forget", json!({"ok":true,"request":null}));
        let revision = boot.revision();
        let report = report_of(&boot);
        let mut moved = confirmation();
        moved["cells"] = json!([]);
        moved["forgetAutostartIds"] = json!([CELL]);
        boot.set(Some(&json!(CELL)), false, None).unwrap();
        boot.set(Some(&json!(CELL)), true, Some(&json!({"config":{"MODEL_NAME":"kept"}}))).unwrap();
        assert_eq!(report, report_of(&boot));
        assert!(boot.boot_start(CELL, &boot.queue()).is_none());
        boot.confirmed(revision, &report, &moved);
        assert_eq!(boot.cells(), [CELL]);
        boot.confirmed(boot.revision(), &report_of(&boot), &moved);
        assert!(boot.cells().is_empty());
    }

    #[test]
    fn review_680_the_first_offline_boot_still_uses_the_kept_request() {
        let folder = TestFolder::new("first-offline");
        let controller = StandIn::serving(|_| Vec::new());
        let rig = TestCells::of(&folder, controller.address());
        let boot = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        boot.set(Some(&json!(CELL)), true, Some(&json!({"config":{"MODEL_NAME":"old"}}))).unwrap();
        let result = boot.boot_with(CELL, &boot.queue(), |_, request| {
            assert_eq!(request["config"]["MODEL_NAME"], "old");
            Ok(json!({"ok":true}))
        });
        assert!(result.unwrap().is_ok());
    }

    fn stop_in_queue(stop: Option<&str>) {
        let first = "c00000001";
        let folder = TestFolder::new(if stop.is_some() { "stop-queued-one" } else { "stop-queued-all" });
        let (asked, question) = std::sync::mpsc::channel();
        let (resume, wait) = std::sync::mpsc::channel();
        let controller = StandIn::serving(move |head| {
            let id = if head.contains(first) {
                asked.send(()).unwrap();
                wait.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
                first
            } else {
                CELL
            };
            StandIn::answer("200 OK", json!({"ok":true,"request":{"cellId":id,"config":{}}}).to_string().as_bytes())
        });
        let rig = TestCells::of(&folder, controller.address());
        let boot = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        for id in [first, CELL] {
            boot.set(Some(&json!(id)), true, Some(&json!({"config":{}}))).unwrap();
        }
        let snapshot = boot.queue();
        assert_eq!(Autostart::names(&snapshot), [first, CELL]);
        std::thread::scope(|scope| {
            let asking = scope.spawn(|| boot.boot_with(first, &snapshot, |_, _| Ok(json!({"ok":true}))));
            question.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
            boot.cancel_boot(stop);
            resume.send(()).unwrap();
            assert_eq!(asking.join().unwrap().is_some(), stop.is_some(), "a stop of B leaves A alone");
        });
        boot.boot_with(CELL, &snapshot, |_, _| panic!("start after stop: {stop:?}"));
        assert_eq!(controller.targets().len(), 1, "B was not asked");
        let again = TestCells::of(&folder, controller.address());
        let reboot = Autostart::new(again.state, again.cells, HandClock::at(2000));
        assert_eq!(reboot.cells(), [first, CELL]);
        assert!(reboot.boot_with(CELL, &reboot.queue(), |_, _| Ok(json!({"ok":true}))).is_some());
    }

    #[test]
    fn review_680_stop_all_cancels_the_queue() {
        stop_in_queue(None);
    }

    #[test]
    fn review_680_stop_one_cancels_its_queued_start() {
        stop_in_queue(Some(CELL));
    }

    #[test]
    fn missing_slot_requires_confirmation_even_after_a_restart_and_never_retries_twice() {
        let (folder, controller, boot) = booting("confirmation", json!({"ok":true,"request":null}));
        assert!(boot.boot_start(CELL, &boot.queue()).is_none());
        let report = report_of(&boot);
        for (field, value) in
            [("ok", json!(false)), ("host", json!({"id":"another"})), ("cells", json!([])), ("autostartRecovery", Value::Null)]
        {
            let mut ack = confirmation();
            ack[field] = value;
            boot.confirmed(boot.revision(), &report, &ack);
        }
        boot.confirmed(boot.revision(), &json!({"host":{"id":"the box"},"autostartRequests":{}}), &confirmation());
        assert_eq!(controller.targets().len(), 1, "no confirmation, no retry");
        for _ in 0..3 {
            boot.after_report(boot.revision(), &report, &confirmation(), |_, _| {
                panic!("a second null must not use a saved request")
            });
        }
        assert_eq!(controller.targets().len(), 2);
        let again = TestCells::of(&folder, "http://127.0.0.1:9");
        let reboot = Autostart::new(again.state, again.cells, HandClock::at(2000));
        assert_eq!(reboot.cells(), [CELL]);
        assert!(reboot.boot_start(CELL, &reboot.queue()).is_none(), "still no fallback");
    }

    #[test]
    fn a_disable_stop_or_refusal_cancels_the_wait_even_if_a_later_report_would_allow_it() {
        for event in ["disable", "stop", "refusal", "replace", "moved"] {
            let (_folder, controller, boot) = booting(event, json!({"ok":true,"request":null}));
            assert!(boot.boot_start(CELL, &boot.queue()).is_none());
            let report = report_of(&boot);
            match event {
                "disable" => {
                    boot.set(Some(&json!(CELL)), false, None).unwrap();
                    assert!(boot.requests().get(CELL).is_none());
                }
                "stop" => boot.cancel_boot(Some(CELL)),
                "moved" => {
                    let mut moved = confirmation();
                    moved["cells"] = json!([]);
                    moved["forgetAutostartIds"] = json!([CELL]);
                    boot.confirmed(boot.revision(), &report, &moved);
                    assert!(boot.requests().get(CELL).is_none());
                }
                "refusal" => {
                    let mut denied = confirmation();
                    denied["cells"][0]["startRefused"] = json!("package rejected");
                    boot.confirmed(boot.revision(), &report, &denied);
                    assert_eq!(boot.refused()[CELL], "package rejected");
                }
                _ => boot.refresh(Some(&json!(CELL)), &json!({"cellId":CELL,"config":{}})),
            }
            boot.confirmed(boot.revision(), &report, &confirmation());
            assert_eq!(controller.targets().len(), 1, "{event}");
        }
    }

    #[test]
    fn only_an_explicit_forget_erases_the_entry_and_refusal_has_priority() {
        for refused in [true, false] {
            let (_folder, _controller, boot) =
                booting("forget", json!({"ok":true, "request":null,"forgetAutostart":true,"refused":refused,"error":"rejected"}));
            assert!(boot.boot_start(CELL, &boot.queue()).is_none());
            assert_eq!(boot.cells().contains(&CELL.to_string()), refused);
        }
    }

    /// Keep the HTTP response in flight while the other input arrives. No sleep decides the order.
    #[test]
    fn a_report_during_the_question_counts_once_and_a_disable_during_the_retry_wins() {
        let (asked, questions) = std::sync::mpsc::channel();
        let (send, replies) = std::sync::mpsc::channel::<Value>();
        let controller = StandIn::serving(move |_| {
            asked.send(()).unwrap();
            let answer = replies.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
            StandIn::answer("200 OK", answer.to_string().as_bytes())
        });
        let folder = TestFolder::new("boot-in-flight");
        let rig = TestCells::of(&folder, controller.address());
        let boot = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        boot.set(Some(&json!(CELL)), true, Some(&json!({"config":{}}))).unwrap();
        let report = report_of(&boot);
        std::thread::scope(|scope| {
            let query = scope.spawn(|| boot.boot_with(CELL, &boot.queue(), |_, _| panic!("disabled while waiting")));
            questions.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
            boot.confirmed(boot.revision(), &report, &confirmation());
            send.send(json!({"ok":true,"request":null})).unwrap();
            questions.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
            boot.confirmed(boot.revision(), &report, &confirmation());
            boot.set(Some(&json!(CELL)), false, None).unwrap();
            send.send(json!({"ok":true,"request":{"cellId":CELL,"config":{}}})).unwrap();
            assert!(query.join().unwrap().is_none());
        });
        boot.confirmed(boot.revision(), &report, &confirmation());
        assert!(boot.cells().is_empty());
        assert_eq!(controller.targets().len(), 2);
    }

    #[test]
    fn a_retry_never_uses_the_kept_request_or_another_cells_request() {
        for (case, reply) in [
            ("refused", Some(json!({"ok":false,"refused":true,"error":"package rejected"}))),
            ("unmade", Some(json!({"ok":false,"error":"no model"}))),
            ("unreachable", None),
            ("mismatch", Some(json!({"ok":true,"request":{"cellId":"c999","config":{}}}))),
        ] {
            let folder = TestFolder::new(case);
            let next = std::sync::atomic::AtomicBool::new(false);
            let controller = StandIn::serving(move |_| {
                if next.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    return reply.as_ref().map_or_else(Vec::new, |v| StandIn::answer("200 OK", v.to_string().as_bytes()));
                }
                StandIn::answer("200 OK", br#"{"ok":true,"request":null}"#)
            });
            let rig = TestCells::of(&folder, controller.address());
            let boot = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
            boot.set(Some(&json!(CELL)), true, Some(&json!({"config":{}}))).unwrap();
            assert!(boot.boot_start(CELL, &boot.queue()).is_none());
            for _ in 0..2 {
                boot.after_report(boot.revision(), &report_of(&boot), &confirmation(), |_, _| panic!("unsafe retry: {case}"));
            }
            assert_eq!(controller.targets().len(), 2, "{case}");
            assert_eq!(boot.cells(), [CELL]);
            if case == "refused" {
                assert_eq!(boot.refused()[CELL], "package rejected");
            }
        }
    }

    /// Issue #344: a machine that boots asks the controller for each of its autostart cells, and a start the controller refuses — the
    /// cards of an on-demand group switched on are the group's — is not made with the request kept here instead. The entry stays: the
    /// next boot asks again.
    #[test]
    fn a_start_the_controller_refuses_is_not_made_at_the_boot_with_the_kept_request() {
        let words = format!("{CELL} would start on GPU 1, which the on-demand group g1 holds while it is on");
        let (_folder, controller, autostart) = booting("refused", json!({"ok": false, "refused": true, "error": words}));
        assert!(autostart.boot_start(CELL, &autostart.queue()).is_none(), "no start tried");
        assert_eq!(controller.targets(), [format!("/api/fleet/cell-start?hostId=the%20box&cell={CELL}")], "it was asked");
        assert_eq!(autostart.cells(), [CELL], "the entry is kept");
        let (_folder, _controller, autostart) = booting("unknown", json!({"ok": false, "error": "cell has no saved model"}));
        assert!(
            autostart.boot_start(CELL, &autostart.queue()).is_some(),
            "negative: a controller that cannot say leaves the machine its kept request"
        );
    }

    /// The reader's Important 4 on !1149: the report says the engine ID and the values a kept start request was sent with, so a
    /// controller that keeps no record of the cell keeps the build's own; a request of before has neither, and says none.
    #[test]
    fn a_kept_request_says_the_engine_id_and_the_values_it_was_sent_with() {
        let folder = TestFolder::new("autostart-requests-values");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        let autostart = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        let before = "c3f9a02b2";
        let config = json!({"CTX_SIZE": "8192"});
        let sent = json!({"cellId": CELL, "modelPath": "m.gguf", "cacheModels": true, "config": config, "engineId": "E2",
                          "values": {"u-window": "16384"}});
        autostart.set(Some(&json!(CELL)), true, Some(&sent)).unwrap();
        autostart
            .set(Some(&json!(before)), true, Some(&json!({"cellId": before, "modelPath": "m.gguf", "config": config})))
            .unwrap();
        let requests = autostart.requests();
        assert_eq!(
            requests[CELL],
            json!({"config": config, "modelPath": "m.gguf", "cacheModels": true, "engineId": "E2", "values": {"u-window": "16384"}})
        );
        assert_eq!(
            requests[before],
            json!({"config": config, "modelPath": "m.gguf", "cacheModels": false}),
            "negative: a request of before says neither"
        );
    }

    /// Issue #355, the acceptance: a machine with an on-demand group switched on, an assembly of no group on its card with autostart,
    /// and a controller that does not answer at the boot. The boot does not start it with the request kept here: the controller's last
    /// word refused it, and the report says the words. A start of it since, or its autostart off, takes the words back.
    #[test]
    fn a_boot_with_no_controller_does_not_start_what_its_last_word_refused_and_says_so() {
        let words = format!("{CELL} would start on GPU 1, which the on-demand group g1 holds while it is on");
        let folder = TestFolder::new("autostart-unheard");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        crate::entry::known::KnownCells::new(Arc::clone(&rig.state))
            .take(&json!({"ok": true, "cells": [{"id": CELL, "startRefused": words}]}));
        let autostart = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        autostart.set(Some(&json!(CELL)), true, Some(&json!({"cellId": CELL, "config": {"MODEL_NAME": "kept"}}))).unwrap();
        assert!(autostart.boot_start(CELL, &autostart.queue()).is_none(), "no start tried");
        assert_eq!(autostart.cells(), [CELL], "the entry is kept: the next boot asks again");
        let said = Coerce::text(autostart.refused().get(CELL));
        assert!(said.contains(&words) && said.contains("does not answer"), "the report says why: {said}");
        autostart.refresh(Some(&json!(CELL)), &json!({"cellId": CELL, "config": {"MODEL_NAME": "kept"}}));
        assert_eq!(autostart.refused(), json!({}), "a start of it since takes the words back");

        let folder = TestFolder::new("autostart-unheard-free");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        crate::entry::known::KnownCells::new(Arc::clone(&rig.state))
            .take(&json!({"ok": true, "cells": [{"id": CELL, "startRefused": null}]}));
        let autostart = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        autostart.set(Some(&json!(CELL)), true, Some(&json!({"cellId": CELL, "config": {"MODEL_NAME": "kept"}}))).unwrap();
        assert!(
            autostart.boot_start(CELL, &autostart.queue()).is_some(),
            "negative: a last word that let it through leaves the machine its kept request"
        );
        assert_eq!(autostart.refused(), json!({}));
    }

    /// The review's finding 2 on !1149: a record of this machine the controller could not take waits there, and its answer to a heartbeat
    /// says the cell with its start refused, in the words a start of it hears. A boot while the controller does not answer starts
    /// nothing of the request kept here, and keeps it. Once the controller has taken the record, its answer refuses nothing: the boot
    /// starts the cell.
    #[test]
    fn a_boot_with_no_controller_does_not_start_a_record_that_waits_there_and_starts_it_once_taken() {
        let words = crate::tests::RECORD_WAITS;
        let folder = TestFolder::new("autostart-waits");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        let known = crate::entry::known::KnownCells::new(Arc::clone(&rig.state));
        let told = |refused: Value| {
            let cell = json!({"id": CELL, "modelPath": "m.gguf", "config": {"MODEL_FILE": "m.gguf", "RUNNER": "llama-server"},
                              "startRefused": refused});
            known.take(&json!({"ok": true, "host": {"id": "the box"}, "cells": [cell]}));
        };
        told(json!(words));
        let autostart = Autostart::new(rig.state, rig.cells, HandClock::at(1000));
        let kept = json!({"cellId": CELL, "modelPath": "m.gguf", "config": {"MODEL_FILE": "m.gguf"}, "engineId": "E999"});
        autostart.set(Some(&json!(CELL)), true, Some(&kept)).unwrap();
        assert!(autostart.boot_start(CELL, &autostart.queue()).is_none(), "no start tried");
        assert_eq!(autostart.cells(), [CELL], "its request is kept: the next boot asks again");
        let said = Coerce::text(autostart.refused().get(CELL));
        assert!(said.contains(words) && said.contains("does not answer"), "the report says why: {said}");
        told(Value::Null);
        assert!(autostart.boot_start(CELL, &autostart.queue()).is_some(), "taken: the boot starts it");
    }

    /// The review's I2 on !1149: a machine of 501 cells, the only refusal at place 501 of its controller's list — past the 500 a scout
    /// keeps. A new process reads `state.json`, and the controller does not answer: the boot does not start the cell, and keeps its
    /// request for the next boot.
    #[test]
    fn a_boot_with_no_controller_does_not_start_a_cell_past_the_cut_of_its_list() {
        let folder = TestFolder::new("autostart-past-the-cut");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        let cells = crate::tests::cells_past_the_cut(CELL, &[(501, crate::tests::RECORD_WAITS)]);
        crate::entry::known::KnownCells::new(Arc::clone(&rig.state)).take(&json!({"ok": true, "cells": cells}));
        let kept = json!({"cellId": CELL, "modelPath": "m.gguf", "config": {"MODEL_FILE": "m.gguf"}});
        Autostart::new(rig.state, rig.cells, HandClock::at(1000)).set(Some(&json!(CELL)), true, Some(&kept)).unwrap();
        let again = TestCells::of(&folder, "http://127.0.0.1:9");
        let autostart = Autostart::new(again.state, again.cells, HandClock::at(1000));
        assert!(autostart.boot_start(CELL, &autostart.queue()).is_none(), "no start tried");
        assert_eq!(autostart.cells(), [CELL], "its request is kept: the next boot asks again");
        let said = Coerce::text(autostart.refused().get(CELL));
        assert!(said.contains("500") && said.contains("does not answer"), "the report says why: {said}");
    }
}
