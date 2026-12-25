//! The «Замерить» of the hardware page (issue #109; the owner's choices, note 2629): the controller hands the measurement to the machine's scout
//! and follows it, and keeps what it measured — by part, each with when, in the board's document under `hardwareMeasures` — so that a later
//! measurement that skips a disk does not take that disk's figure away. And it sends the bytes the scout's network gauge pulls.

use super::scout::ScoutCall;
use crate::app::App;
use crate::store::topology::Topology;
use crate::web::Exchange;
use os::clock::Clock;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// The measurements of the machines' links.
pub struct MachineMeasure<'app> {
    app: &'app App,
}

impl<'app> MachineMeasure<'app> {
    const SECTION: &'static str = "hardwareMeasures";
    const PATH: &'static str = "/api/host/hardware/measure";
    /// The scout answers a start at once and a look at once: its steps run on a thread of their own.
    const TIMEOUT: u64 = 20;
    /// What a kept step holds of what the scout said.
    const KEPT: [&'static str; 10] =
        ["kind", "target", "mount", "name", "threads", "interface", "bytes", "took", "gbs", "fromCardGbs"];

    /// The measurements of `app`'s machines.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Asks the scout of `hostId` to measure its machine and answers `{ok, hostId, measure}`, `measure` the scout's status. The scout's refusal
    /// keeps its status: 409 while one runs or while the machine is busy, in its words. 400 without `hostId`, 404 for a machine that never
    /// reported, 502 for a scout that did not answer usably (one older than the measurement: it knows no such path).
    pub fn start(&self, host_id: Option<&Value>) -> Result<Value, AppError> {
        let host_id = Coerce::strip(&Coerce::text(host_id)).to_string();
        let scout = ScoutCall::of_host(self.app, &host_id)?;
        let said = scout.post_as_said(Self::PATH, &json!({}), Self::TIMEOUT)?;
        Ok(json!({"ok": true, "hostId": scout.host_id(), "measure": said}))
    }

    /// `{ok, hostId, measure, kept}`: the scout's measurement where it stands, and what is kept for the machine. A measurement that ended is kept
    /// once: each step it measured replaces that part's figure, a step it skipped leaves the figure it had.
    pub fn follow(&self, host_id: &str) -> Result<Value, AppError> {
        let scout = ScoutCall::of_host(self.app, host_id)?;
        let (said, checked) = scout.reading(Self::PATH, Self::TIMEOUT);
        if said.get("state").and_then(Value::as_str) == Some("done") {
            scout.check_legacy(checked)?;
            self.keep(scout.host_id(), &said);
        }
        Ok(json!({"ok": true, "hostId": scout.host_id(), "measure": said, "kept": self.kept(scout.host_id())}))
    }

    /// What is kept for a machine: `{part: {kind, target, …, gbs, at}}` by `disk:<name>`, `memory`, `card:<address>`, `network:<card>`; empty
    /// for none.
    pub fn kept(&self, host_id: &str) -> Value {
        let kept = self
            .app
            .admin
            .change(|doc| Topology::of(doc).named(Self::SECTION).get(host_id).and_then(|machine| machine.get("parts")).cloned());
        kept.filter(Value::is_object).unwrap_or_else(|| json!({}))
    }

    /// The part a step measured: a disk or an array by its name, the memory, an NVIDIA card by its PCI address, the network by the card it
    /// went by.
    fn part(step: &Value) -> Option<String> {
        let word = |key: &str| step.get(key).and_then(Value::as_str).map(str::to_string);
        match step.get("kind").and_then(Value::as_str)? {
            "disk" => word("target").filter(|target| !target.is_empty()).map(|target| format!("disk:{target}")),
            "memory" => Some("memory".to_string()),
            "card" => word("target").filter(|target| !target.is_empty()).map(|target| format!("card:{target}")),
            // absent-ok: a pull whose card was not found is the network's, by no card.
            "network" => Some(format!("network:{}", word("interface").unwrap_or_default())),
            _ => None,
        }
    }

    /// Keeps the measured steps of a measurement that ended, once: a look that finds the same measurement writes nothing.
    fn keep(&self, host_id: &str, said: &Value) {
        let Some(at) = said.get("finishedAt").and_then(Value::as_f64) else { return };
        let fresh = self.app.admin.change(|doc| {
            let kept =
                Topology::of(doc).named(Self::SECTION).get(host_id).and_then(|machine| machine.get("at")).and_then(Value::as_f64);
            kept != Some(at)
        });
        if !fresh {
            return;
        }
        let measured: Vec<(String, Value)> = said
            .get("steps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|step| step.get("state").and_then(Value::as_str) == Some("done") && step.get("gbs").is_some())
            .filter_map(|step| {
                let mut kept = Map::new();
                for key in Self::KEPT {
                    if let Some(value) = step.get(key) {
                        kept.insert(key.to_string(), value.clone());
                    }
                }
                kept.insert("at".to_string(), json!(at));
                Some((Self::part(step)?, Value::Object(kept)))
            })
            .collect();
        self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let section = topology.named(Self::SECTION);
            // absent-ok: a machine measured for the first time has nothing kept yet.
            let mut machine = section.get(host_id).and_then(Value::as_object).cloned().unwrap_or_default();
            // absent-ok: the same: no part kept yet.
            let mut parts = machine.get("parts").and_then(Value::as_object).cloned().unwrap_or_default();
            for (part, value) in measured {
                parts.insert(part, value);
            }
            machine.insert("at".to_string(), json!(at));
            machine.insert("parts".to_string(), Value::Object(parts));
            section.insert(host_id.to_string(), Value::Object(machine));
        });
    }
}

/// The bytes a scout's network gauge pulls: `seconds` of them, as fast as the way takes them, in chunks of a block no line on the way can squeeze.
pub struct SpeedStream;

impl SpeedStream {
    /// The longest stream: the gauge reads 5 s, a little more is asked so that the stream does not end first.
    const MOST: f64 = 10.0;
    const BLOCK: usize = 1 << 20;

    /// Sends the stream on `h`, `seconds` long by `clock`. 400 for seconds that are not from 1 to `MOST`.
    pub fn send(clock: &dyn Clock, h: &mut Exchange<'_>, seconds: &str) -> Result<(), AppError> {
        let seconds = Self::seconds(seconds)?;
        let block = Self::block();
        let size = format!("{:x}\r\n", block.len());
        h.start(
            200,
            &[
                ("Content-Type", "application/octet-stream".to_string()),
                ("Cache-Control", "no-store".to_string()),
                ("Transfer-Encoding", "chunked".to_string()),
            ],
        );
        let started = clock.monotonic();
        while !h.close && clock.monotonic() - started < seconds {
            h.write(size.as_bytes());
            h.write(&block);
            h.write(b"\r\n");
        }
        h.write(b"0\r\n\r\n");
        h.close = true;
        Ok(())
    }

    /// How long a stream is asked to be: from 1 to `MOST` seconds.
    fn seconds(said: &str) -> Result<f64, AppError> {
        said.trim()
            .parse::<f64>()
            .ok()
            .filter(|seconds| (1.0..=Self::MOST).contains(seconds))
            .ok_or_else(|| AppError::new(format!("seconds is how long to send: from 1 to {}", Self::MOST)))
    }

    /// A block of bytes that look like nothing: no compression on the way makes the stream shorter than it is.
    fn block() -> Vec<u8> {
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        (0..Self::BLOCK / 8)
            .flat_map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state.to_le_bytes()
            })
            .collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
