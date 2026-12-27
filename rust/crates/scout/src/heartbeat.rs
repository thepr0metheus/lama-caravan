//! The scout's heartbeat to its controller: one beat is the report POSTed to `<controllerUrl>/api/topology/client-heartbeat`; the loop beats forever; pairing, which the CONTROLLER does, from its board, points the scout at it and beats once to show whether that works; unpairing lets go. Every outcome is written to `state.json`. The controller's answer names the cells it keeps for this machine: they are kept for the entry's list of models, and forgotten with the controller.

use crate::cells::Cells;
use crate::config::ScoutConfig;
use crate::entry::known::KnownCells;
use crate::errors::AppError;
use crate::http_client::HttpClient;
use crate::log::Log;
use crate::report::Report;
use crate::state::ScoutState;
use os::clock::Clock;
use rules::{Coerce, PythonJson};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// The heartbeat.
pub struct Heartbeat {
    config: Arc<ScoutConfig>,
    state: Arc<ScoutState>,
    report: Arc<Report>,
    cells: Arc<Cells>,
    known: Arc<KnownCells>,
    http: Arc<HttpClient>,
    clock: Arc<dyn Clock>,
}

impl Heartbeat {
    const PATH: &'static str = "/api/topology/client-heartbeat";
    const TIMEOUT: Duration = Duration::from_secs(5);

    /// The heartbeat of this scout.
    pub fn new(
        config: Arc<ScoutConfig>,
        state: Arc<ScoutState>,
        report: Arc<Report>,
        cells: Arc<Cells>,
        known: Arc<KnownCells>,
        http: Arc<HttpClient>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { config, state, report, cells, known, http, clock }
    }

    fn record(&self, status: &Value) {
        self.state.change(|doc| doc.insert("heartbeat".to_string(), status.clone()));
    }

    fn post(&self, url: &str, payload: &Value, token: &str) -> Result<Value, String> {
        let mut fields =
            vec![("Content-Type", "application/json".to_string()), (rules::AutostartRecovery::HEADER, "1".to_string())];
        if !token.is_empty() {
            fields.push(("X-Caravan-Token", token.to_string()));
        }
        let answer = self
            .http
            .ask("POST", url, &fields, PythonJson::spaced(payload).as_bytes(), Self::TIMEOUT)
            .map_err(|error| error.to_string())?;
        let raw = answer.text(64 << 20).map_err(|error| error.to_string())?;
        if raw.is_empty() {
            return Ok(json!({"ok": true}));
        }
        serde_json::from_slice(&raw).map_err(|error| error.to_string())
    }

    /// One beat: the report POSTed to the controller; its answer.
    pub fn once(&self) -> Result<Value, AppError> {
        let controller = self.config.text("controllerUrl");
        let controller = controller.trim_end_matches('/');
        if controller.is_empty() {
            return Err(AppError::new("controllerUrl is required"));
        }
        let url = format!("{controller}{}", Self::PATH);
        let revision = self.report.autostart.revision();
        let report = self.report.heartbeat();
        let answer = self.post(&url, &report, &self.config.token()).map_err(|words| AppError::with_status(words, 500))?;
        self.known.take(&answer);
        if self.config.text("controllerUrl").trim_end_matches('/') == controller {
            self.report.autostart.confirmed(revision, &report, &answer);
        }
        Ok(answer)
    }

    fn outcome(&self) -> Value {
        let started = self.clock.epoch() as i64;
        match self.once() {
            Ok(result) => json!({"state": "ok", "lastAt": started, "result": result}),
            Err(error) => json!({"state": "error", "lastAt": started, "error": error.message}),
        }
    }

    /// One turn of the loop: beats, writes the outcome down, and rests. `changed_within` is a rest of so long, which a cell that fell cuts short. A scout nobody has paired yet has nobody to beat to: it records that it waits, rather than an error every minute.
    pub fn turn(&self, changed_within: impl Fn(Duration) -> bool) {
        const USUAL: i64 = 60;
        let said = self
            .config
            .get("heartbeatIntervalSeconds")
            .filter(|said| Coerce::truthy(Some(said)))
            .and_then(|said| Coerce::int(&said))
            .unwrap_or(USUAL);
        let usual = u64::try_from(said).unwrap_or(USUAL as u64);
        let beat = || {
            let is_paired = Coerce::truthy(self.config.get("controllerUrl").as_ref());
            self.record(&if is_paired { self.outcome() } else { json!({"state": "unpaired"}) });
        };
        Self::pace(usual, || self.cells.on_their_way(), beat, changed_within);
    }

    /// A beat and the rest after it: `usual` seconds, and during a start five, so that the board receives the download's and the load's progress in near-real-time. The rest is over as soon as other cells are on their way than when the report was begun: one that answered was said to start for up to five seconds more, and of a start that began in the usual rest nothing was reported until that rest was over (#772).
    fn pace(usual: u64, on_their_way: impl Fn() -> BTreeSet<String>, beat: impl Fn(), changed_within: impl Fn(Duration) -> bool) {
        const DURING_A_START: u64 = 5;
        let told = on_their_way();
        beat();
        let rest = if told.is_empty() { usual } else { DURING_A_START };
        for _ in 0..rest {
            if on_their_way() != told || changed_within(Duration::from_secs(1)) {
                return;
            }
        }
    }

    /// Whether a pairing may bring a fleet token this scout does not hold. When the controller's token is rotated, a paired scout still holds the old one, and a pairing bringing the new one was checked against the old one and refused. A new token is taken only for the SAME controller, and only after that controller accepts a heartbeat carrying it: whoever brings it knows the controller's current token, which is what the gate asks for.
    pub fn takes_new_token(&self, raw_url: &str, raw_token: &str) -> bool {
        let token = Coerce::strip(raw_token);
        let current = self.config.text("controllerUrl");
        if token.is_empty() || current.is_empty() {
            return false;
        }
        let (Ok(said), Ok(address)) = (ScoutConfig::controller_address(raw_url), ScoutConfig::controller_address(&current))
        else {
            return false;
        };
        if said != address || self.post(&format!("{address}{}", Self::PATH), &self.report.heartbeat(), token).is_err() {
            return false;
        }
        Log::line("[pairing] the controller accepted a fleet token this scout did not hold — taking it");
        true
    }

    /// The controller lets go of this machine: the scout forgets its address and token and stops beating. Its cells keep running: stopping them is a separate request, made before this one when wanted.
    pub fn unpair(&self) -> Result<Value, AppError> {
        self.config.unpair()?;
        self.known.forget();
        self.record(&json!({"state": "unpaired"}));
        Log::line("[pairing] unpaired: the controller let go of this machine");
        Ok(json!({"ok": true}))
    }

    /// Points the scout at a controller, which calls this when it adds the scout: stores its address (and token) in `config.json` and tries one heartbeat right away, so that the controller learns at once whether the scout can reach it back.
    pub fn pair(&self, raw_url: &str, raw_token: &str) -> Result<Value, AppError> {
        let url = self.config.pair(raw_url, raw_token)?;
        let status = self.outcome();
        self.record(&status);
        Ok(json!({"ok": true, "controllerUrl": url, "heartbeat": status}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// How many seconds one turn of the loop rests after its beat. `looks` says at each look which cells are on their way, a letter a cell, the last of them from then on; a cell falls at the second `falls_at`. A fall is told once, as `Watchdog::wait_for_change` tells it: a turn that does not mind it rests on.
    fn rests(looks: &[&str], falls_at: u64) -> u64 {
        let (looked, rested) = (Cell::new(0), Cell::new(0));
        let on_their_way = || looks[looked.replace(looked.get() + 1).min(looks.len() - 1)].chars().map(String::from).collect();
        let changed_within = |rest: Duration| {
            let (from, to) = (rested.get(), rested.get() + rest.as_secs());
            let falls = from < falls_at && falls_at <= to;
            rested.set(if falls { falls_at } else { to });
            falls
        };
        Heartbeat::pace(60, on_their_way, || (), changed_within);
        rested.get()
    }

    /// Issue #772 (Н029): the lamp of a model that answered went on saying «starting», for no report was made while it started or one was just made.
    #[test]
    fn the_controller_hears_within_a_second_who_starts_and_who_starts_no_more() {
        const NEVER: u64 = 99;
        let told = [
            (rests(&["a", "a", "a", ""], NEVER), 2, "it answered in the second second of the rest"),
            (rests(&["a", ""], NEVER), 0, "it answered while the report that calls it loading was made"),
            (rests(&["", "", "", "a"], NEVER), 2, "a start that begins in the usual rest ends it"),
            (rests(&["", "a"], NEVER), 0, "a start that began while the report was made"),
            (rests(&["ab", "ab", "b"], NEVER), 1, "one of two answered"),
            (rests(&["a"], NEVER), 5, "one that goes on is reported every five seconds, as before"),
            (rests(&["a"], 2), 2, "a fall is told at once"),
            (rests(&[""], 7), 7, "and with nothing on its way too"),
            (rests(&[""], NEVER), 60, "negative: with nothing on its way the usual rest is whole"),
        ];
        let wrong: Vec<_> = told.iter().filter(|(rested, seconds, _)| rested != seconds).collect();
        assert!(wrong.is_empty(), "(rested, should, when): {wrong:#?}");
    }
}
