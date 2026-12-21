//! What the plan of a saved build says of its machine's memory, for the row of the machine's page to put beside the build's peak
//! (issue #712, I3): the figure the cell window draws as «calculated» for the same build — the whole need of the plan, else its promise.
//! The owner chose the mark on the scale (variant «Б»), and its state 4 — «the calculation is below the peak» — is red on the page of the
//! machine as it is in the window, so the row needs the figure the window has.
//!
//! The plan is the window's own, asked by the window's own question (`CellRamPlan::asked`, one copy of it): it reads the model's files and
//! the machine's report, so it is not worked out at each reading of the topology. It is kept by what it depends on — the machine, the
//! engine ID and the print of the build's settings — and for five minutes, as the size of a parked cell's weights is
//! (`SlotSizeMemory::LIFE_S`); a change of the settings works it out at once.
//!
//! The plan reads the live figures of the machine — what its cards have free, what its memory holds — which a controller has only from the
//! machine's report, and which move. So a row asks the plan only once the machine has reported since this controller began (`lastSeen`, a
//! figure the record in the file does not carry, `HostFigures`): before that the plan would be worked out from a record with no live
//! figure, and its wrong figure, or none, would be kept. The cost of that: the first reading after the report works the figure out, and a
//! figure stands up to five minutes after the room on a card changed; the window's number is the one that decides a start, the row's is
//! a mark of it.

use super::super::*;
use crate::fleet::ram_plan::train::Train;
use crate::topology::server::SlotSizeMemory;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// The figures the plans of the saved builds gave, by cell: the key of what they were worked out under, when, and the figure.
#[derive(Default)]
pub struct PeakCalcMemory {
    held: Mutex<HashMap<String, Kept>>,
}

/// One kept figure: what it was worked out under, the moment, and the figure (none, where the plan said none).
struct Kept {
    key: String,
    at: f64,
    mib: Option<i64>,
}

impl PeakCalcMemory {
    /// The figure kept for `cell` under `key`, if it was worked out less than `SlotSizeMemory::LIFE_S` seconds before `now`; else `work` is
    /// run, and its figure kept from `now` — also where it is none, so that a build the plan says nothing of is not asked at every reading.
    pub(crate) fn of(&self, cell: &str, key: String, now: f64, work: impl FnOnce() -> Option<i64>) -> Option<i64> {
        let kept = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(cell)
            .filter(|kept| kept.key == key && now - kept.at < SlotSizeMemory::LIFE_S)
            .map(|kept| kept.mib);
        if let Some(mib) = kept {
            return mib;
        }
        let mib = work();
        self.held.lock().unwrap_or_else(PoisonError::into_inner).insert(cell.to_string(), Kept { key, at: now, mib });
        mib
    }
}

impl CellRamPlan {
    /// The plan the cell form asks of the controller (`POST /api/cell-ram-plan`): `body` is the form's `config`, `values`, `engineId` and the
    /// `cellId` it plans, and `host_id` the machine. The route and the row of a build say the plan by this one question.
    pub(crate) fn asked(app: &App, body: &Value, host_id: &str, cell: &PlannedCell) -> Result<Value, rules::AppError> {
        let config = body.get("config").filter(|config| config.is_object()).cloned().unwrap_or_else(|| json!({}));
        if Train::editing(app, body) {
            return Train::prepare(app, body, host_id)?.after_stops(body)?.preview(host_id, cell);
        }
        Train::check_pack_words(app, body)?;
        let config = Train::scalar_config(app, body, config)?;
        Self::scalar(app, &config, host_id, cell, &Coerce::text(body.get("engineId")))
    }

    /// The figure the cell window draws as «calculated» for the memory (`ram-plan.js`: the plan's `need.totalMiB`, else its promise
    /// `ram.reserveMiB`) in an answer of the plan; none where the answer says neither.
    pub(crate) fn calculated_mib(answer: &Value) -> Option<i64> {
        let said = |value: Option<&Value>| value.and_then(Value::as_f64).filter(|mib| *mib > 0.0).map(|mib| mib.trunc() as i64);
        said(answer.get("need").and_then(|need| need.get("totalMiB")))
            .or_else(|| said(answer.get("ram").and_then(|ram| ram.get("reserveMiB"))))
    }
}
