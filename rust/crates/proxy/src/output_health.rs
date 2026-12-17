//! What this process knows about each output's health a pool's rows read.
//!
//! A verdict comes from traffic. A fresh "dead" passes the row over — but not for the whole quarantine: once a probe's turn comes, one
//! request re-checks the output instead of being refused (issue #209: a restarted cell was loaded and answering minutes before its verdict
//! expired, and the proxy kept refusing, because nothing but a successful request could revive it and no request was let through). An
//! expired verdict is re-checked by the next request as before. A 400 is that request's problem: the output answered, and it must not
//! divert five minutes of everyone's traffic.

use rules::{Coerce, MachineOutput, UpstreamFailure};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// One verdict.
#[derive(Debug, Clone, PartialEq)]
struct Verdict {
    dead: bool,
    status: Option<u16>,
    kind: String,
    message: String,
    checked_at: f64,
    last_ok_at: Option<f64>,
}

/// Per-output verdicts with an expiry.
#[derive(Debug, Default)]
pub struct OutputHealth {
    rows: Mutex<BTreeMap<String, Verdict>>,
    /// When each output's probe was last claimed; an output never probed has no entry, not a zero.
    probes: Mutex<BTreeMap<String, f64>>,
}

impl OutputHealth {
    /// How long a verdict holds: the five minutes of idle.
    const HOLDS_SECONDS: f64 = 300.0;
    /// How often a fresh-dead output may be re-checked while its verdict holds: one probe per this many seconds, counted from the last
    /// check — the failure itself, or a probe since. A truly dead cell is asked once a turn, not by every request (issue #209).
    const PROBE_EVERY_SEC: f64 = 30.0;
    const MESSAGE_LETTERS: usize = 200;

    fn put(&self, output: &str, mut verdict: Verdict) {
        if output.is_empty() {
            return;
        }
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        if verdict.dead {
            // A failure does not erase when the output last answered.
            verdict.last_ok_at = rows.get(output).and_then(|row| row.last_ok_at);
        }
        rows.insert(output.to_string(), verdict);
    }

    /// The output answered usefully: alive, from this moment.
    pub fn note_ok(&self, output: &str, now: f64) {
        self.put(
            output,
            Verdict {
                dead: false,
                status: None,
                kind: String::new(),
                message: String::new(),
                checked_at: now,
                last_ok_at: Some(now),
            },
        );
    }

    /// The output could not serve: dead, from this moment, with the reason kept.
    pub fn note_error(&self, output: &str, status: Option<u16>, kind: &str, message: &str, now: f64) {
        let kind = if kind.is_empty() {
            status.map_or_else(|| "error".to_string(), |status| format!("http {status}"))
        } else {
            kind.to_string()
        };
        let message = Coerce::first_letters(message, Self::MESSAGE_LETTERS).to_string();
        self.put(output, Verdict { dead: true, status, kind, message, checked_at: now, last_ok_at: None });
    }

    /// An HTTP answer as a verdict: a request-specific 4xx is alive.
    pub fn note_status(&self, output: &str, status: u16, message: &str, now: f64) {
        if UpstreamFailure::is_dead_status(status) {
            self.note_error(output, Some(status), "", message, now);
        } else {
            self.note_ok(output, now);
        }
    }

    /// An answer of a machine's model as a verdict — but none for an assembly of an on-demand group (issue #302): its group's
    /// controller says whether it stands, and a 503 while another assembly of the group had the card is no verdict on it.
    pub fn note_machine_status(&self, output: &MachineOutput, status: u16, message: &str, now: f64) {
        if output.on_demand.is_none() {
            self.note_status(&output.id, status, message, now);
        }
    }

    /// A machine's model that could not be reached, as a verdict: none for an assembly of a group, as `note_machine_status`.
    pub fn note_machine_error(&self, output: &MachineOutput, kind: &str, message: &str, now: f64) {
        if output.on_demand.is_none() {
            self.note_error(&output.id, None, kind, message, now);
        }
    }

    /// Dead means a fresh error verdict; an expired one is only a memory.
    pub fn is_dead(&self, output: &str, now: f64) -> bool {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        rows.get(output).is_some_and(|row| row.dead && now - row.checked_at < Self::HOLDS_SECONDS)
    }

    /// Whether a fresh-dead output's probe is due: the verdict still holds, and `PROBE_EVERY_SEC` has passed since the last check and
    /// since a probe was last claimed. The failure itself is the last check: before its turn nothing is asked, and the row is refused.
    fn due(row: &Verdict, probed: Option<f64>, now: f64) -> bool {
        row.dead
            && now - row.checked_at < Self::HOLDS_SECONDS
            && now - row.checked_at >= Self::PROBE_EVERY_SEC
            && probed.is_none_or(|at| now - at >= Self::PROBE_EVERY_SEC)
    }

    /// Whether a request now would be the output's probe: asked without claiming, for the row's word and the pool's dry looks.
    pub fn probe_due(&self, output: &str, now: f64) -> bool {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let probes = self.probes.lock().unwrap_or_else(PoisonError::into_inner);
        rows.get(output).is_some_and(|row| Self::due(row, probes.get(output).copied(), now))
    }

    /// Claim this turn's probe of a fresh-dead output: true once per `PROBE_EVERY_SEC`, so two requests at once cannot both probe. The
    /// claim is spent even if its request never reaches the output — that only holds the next probe back a turn, never lets a dead cell
    /// be asked by every request.
    pub fn claim_probe(&self, output: &str, now: f64) -> bool {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let mut probes = self.probes.lock().unwrap_or_else(PoisonError::into_inner);
        let due = rows.get(output).is_some_and(|row| Self::due(row, probes.get(output).copied(), now));
        if due {
            probes.insert(output.to_string(), now);
        }
        due
    }

    /// Every verdict, for the state file: `OutputHealth.snapshot`.
    pub fn snapshot(&self, now: f64) -> Value {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = Map::new();
        for (output, row) in rows.iter() {
            let age = (now - row.checked_at).max(0.0) as i64;
            let holds = Self::HOLDS_SECONDS as i64;
            out.insert(
                output.clone(),
                json!({
                    "state": if row.dead { "error" } else { "ok" },
                    "status": row.status,
                    "kind": row.kind,
                    "message": row.message,
                    "checkedAt": row.checked_at,
                    "lastOkAt": row.last_ok_at,
                    "source": "traffic",
                    "ageSec": age,
                    "fresh": age < holds,
                    "retryInSec": (holds - age).max(0),
                }),
            );
        }
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_failure_is_dead_and_an_old_one_is_a_memory() {
        let health = OutputHealth::default();
        assert!(!health.is_dead("a", 100.0));
        health.note_status("a", 500, "words", 100.0);
        assert!(health.is_dead("a", 100.0));
        assert!(health.is_dead("a", 399.9));
        assert!(!health.is_dead("a", 400.0));
    }

    #[test]
    fn an_assembly_of_an_on_demand_group_gets_no_verdict_from_its_traffic() {
        let output = |mark: Value| {
            let said = json!({"id": "mm:a", "upstreamType": "machine", "upstreamModel": "a", "upstreamHost": "h", "upstreamPort": 8092,
                              "onDemand": mark});
            MachineOutput::read(&said).unwrap()
        };
        let health = OutputHealth::default();
        let held = output(json!({"group": "g1", "state": "held"}));
        health.note_machine_status(&held, 503, "model_not_running", 100.0);
        health.note_machine_error(&held, "connect", "refused", 100.0);
        assert!(!health.is_dead("mm:a", 101.0), "issue #302: its turn away from the card is no failure of it");
        health.note_machine_status(&output(Value::Null), 503, "", 100.0);
        assert!(health.is_dead("mm:a", 101.0), "negative: a model of no group that answers 503 is dead for its five minutes");
    }

    #[test]
    fn a_request_s_own_refusal_counts_as_alive() {
        let health = OutputHealth::default();
        health.note_status("a", 500, "", 100.0);
        health.note_status("a", 400, "too long", 101.0);
        assert!(!health.is_dead("a", 101.0));
        for dead in [401, 402, 403, 404, 408, 429, 500, 502, 503, 504] {
            health.note_status("a", dead, "", 102.0);
            assert!(health.is_dead("a", 102.0), "{dead}");
        }
    }

    #[test]
    fn a_failure_keeps_when_the_output_last_answered() {
        let health = OutputHealth::default();
        health.note_ok("a", 100.0);
        health.note_error("a", None, "connect", "refused", 150.0);
        let said = health.snapshot(160.0);
        assert_eq!(said["a"]["lastOkAt"], json!(100.0));
        assert_eq!(said["a"]["state"], json!("error"));
        assert_eq!(said["a"]["kind"], json!("connect"));
        assert_eq!(said["a"]["ageSec"], json!(10));
        assert_eq!(said["a"]["retryInSec"], json!(290));
        assert_eq!(said["a"]["fresh"], json!(true));
        health.note_error("", None, "connect", "", 170.0);
        assert_eq!(health.snapshot(170.0).as_object().unwrap().len(), 1, "no output, no verdict");
    }

    #[test]
    fn a_status_names_its_kind_when_nothing_else_does() {
        let health = OutputHealth::default();
        health.note_status("a", 503, &"x".repeat(300), 100.0);
        let said = health.snapshot(100.0);
        assert_eq!(said["a"]["kind"], json!("http 503"));
        assert_eq!(said["a"]["message"].as_str().unwrap().len(), 200);
        health.note_error("b", None, "", "", 100.0);
        assert_eq!(health.snapshot(100.0)["b"]["kind"], json!("error"));
    }

    #[test]
    fn a_probe_s_turn_comes_once_per_interval_while_the_verdict_holds() {
        let health = OutputHealth::default();
        health.note_error("a", None, "connect", "refused", 100.0);
        assert!(!health.probe_due("a", 129.9), "the failure itself is the last check: before its turn the row is refused");
        assert!(health.probe_due("a", 130.0));
        assert!(health.claim_probe("a", 130.0));
        assert!(!health.probe_due("a", 130.0), "the turn's probe is claimed");
        assert!(!health.claim_probe("a", 131.0), "two requests at once cannot both probe");
        assert!(!health.probe_due("a", 159.9));
        assert!(health.claim_probe("a", 160.0));
        assert!(!health.probe_due("a", 400.0), "an expired verdict is a memory: the next request goes as normal, not as a probe");
        assert!(!health.claim_probe("a", 400.0));
    }

    #[test]
    fn a_probe_s_turn_is_counted_from_the_last_check() {
        let health = OutputHealth::default();
        health.note_error("a", None, "connect", "refused", 100.0);
        assert!(health.claim_probe("a", 130.0));
        // The probe failed: the new verdict counts its own turn from itself, not from the failure before it.
        health.note_error("a", None, "connect", "refused", 132.0);
        assert!(!health.probe_due("a", 161.9));
        assert!(health.probe_due("a", 162.0));
        // The probe answered: the output is alive, and nothing is left to probe.
        health.note_ok("a", 162.0);
        assert!(!health.probe_due("a", 200.0));
        assert!(!health.claim_probe("a", 200.0));
    }

    #[test]
    fn an_output_nothing_is_known_of_has_no_probe() {
        let health = OutputHealth::default();
        assert!(!health.probe_due("a", 100.0), "no verdict is unknown, not dead: nothing to re-check");
        assert!(!health.claim_probe("a", 100.0));
        health.note_ok("a", 100.0);
        assert!(!health.probe_due("a", 200.0), "an alive output is not probed");
        assert!(!health.claim_probe("a", 200.0));
    }
}
