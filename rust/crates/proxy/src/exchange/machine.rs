//! A row of a machine: its model's queue, then its model.

use super::{Exchange, Next, PoolAsk, Walk};
use crate::admission::Admission;
use crate::pool_steps::MachineRow;
use crate::record::LegNow;
use crate::stop::{Ending, UpstreamEnd};
use crate::upstream::UpstreamCall;
use rules::RowWork;
use serde_json::json;
use std::sync::Arc;

impl Exchange<'_> {
    /// A row of a machine: the model's queue, as a local route waits in it, then its model. A stream gets its keepalive first.
    pub(super) fn machine_leg(&mut self, row: MachineRow, walk: &mut Walk) -> Result<Next, Ending> {
        if !self.claims_probe(&row, walk) {
            return Ok(Next::Again);
        }
        self.update(self.record.machine_patch(&row));
        self.leg = LegNow::Machine(row.clone());
        if self.asked.streaming && !self.client.head_sent() {
            self.client.open_stream()?;
        }
        // The pictures are read before the model's queue: a place on the model is not held while its reader works.
        let body = self.body_for(row.read_first)?;
        let row_key = format!("row:{}", row.row_id);
        let settings = Arc::clone(&self.settings);
        let ask = PoolAsk {
            proxy: self.proxy,
            settings: &settings,
            pool: &self.pool,
            body: &self.asked.body,
            path: &self.record.path,
            reads: self.reads,
        };
        let admission = Admission::new(self.proxy, self.record, &row.output, &settings.policy, row.leave);
        let way_on = || ask.can_go_on_past(&walk.excluded, &row_key, true);
        let place = match admission.wait(&mut self.client, &way_on) {
            Ok((place, queued_ms)) => {
                self.facts.queued_ms += queued_ms;
                place
            }
            Err(ending @ (Ending::Yielded(_) | Ending::Blocked { .. })) => {
                return self.left_the_queue(ending, &row, row_key, walk);
            }
            Err(other) => return Err(other),
        };
        let mut call = UpstreamCall::new(self.proxy, self.record, &row.output, &self.asked.headers, &self.asked.target, body);
        self.facts.reasoning_sent = call.reasoning();
        self.note_started(None, None);
        let loading_wait = settings.policy.loading_model_wait_sec as f64;
        let answer = match call.ask(&mut self.clock, &mut self.watch, &mut self.client, loading_wait) {
            Ok(answer) => answer,
            Err(Ending::Upstream(end)) => return self.machine_failed(end, &row, row_key, walk),
            Err(other) => return Err(other),
        };
        self.note_answer(&answer, answer.error_text(), None);
        let status = answer.head.status;
        self.proxy.pools.health.note_machine_status(&row.output, status, &self.upstream_error_text, self.proxy.clock.epoch());
        // An engine's 404 is about the address of this one request, and the next row may know it (issue #787).
        if status == 404 && row.output.on_demand.is_some() {
            walk.excluded.extend(self.rows_on_no_card());
        }
        if (status == 404 || status >= Self::SERVER_ERROR) && self.goes_on(walk, &row_key) {
            let fields = json!({"poolId": self.record.pool_id(), "stepId": row.row_id, "output": row.output.id, "status": status, "reason": "status", "upstreamErrorBody": self.retry_words()});
            self.note("pool_retry", None, fields);
            walk.excluded.insert(row_key);
            walk.legs += 1;
            return Ok(Next::Again);
        }
        let answered = self.relay_machine(answer);
        drop(place);
        answered.map(|()| Next::Done)
    }

    /// Whether this leg may ask its output: a fresh-dead one was let through as the turn's probe (issue #209), and the claim is taken
    /// here, before anything is sent — two requests at once cannot both probe, and a dry look of the pool never spends one. The request
    /// that finds the claim taken asks the pool again with its row excluded; a claim spent on a request that never reaches the output
    /// only holds the next probe back a turn.
    fn claims_probe(&self, row: &MachineRow, walk: &mut Walk) -> bool {
        let now = self.proxy.clock.epoch();
        if row.output.on_demand.is_some() || !self.proxy.pools.health.is_dead(&row.output.id, now) {
            return true;
        }
        if self.proxy.pools.health.claim_probe(&row.output.id, now) {
            return true;
        }
        walk.excluded.insert(format!("row:{}", row.row_id));
        false
    }

    /// The model's queue let it go, its patience over or its limit: the pool's next row is asked, or, with none left, the request is refused as
    /// a queue's is.
    fn left_the_queue(&mut self, ending: Ending, row: &MachineRow, row_key: String, walk: &mut Walk) -> Result<Next, Ending> {
        walk.excluded.insert(row_key);
        if !self.pool_ask().can_go_on(&walk.excluded, false) {
            self.facts.status = 503;
            return Err(match ending {
                Ending::Blocked { .. } => ending,
                _ => Ending::Blocked {
                    status: 503,
                    words: "the cell's queue gave up on the request".to_string(),
                    kind: "queue_timeout",
                    wait: None,
                },
            });
        }
        let (reason, error) = match &ending {
            Ending::Yielded(waited) => ("yield", waited.to_string()),
            Ending::Blocked { words, .. } => ("queue", words.clone()),
            _ => ("queue", String::new()),
        };
        let fields = json!({"poolId": self.record.pool_id(), "stepId": row.row_id, "output": row.output.id, "reason": reason, "error": error});
        self.note("pool_retry", None, fields);
        Ok(Next::Again)
    }

    fn machine_failed(&mut self, end: UpstreamEnd, row: &MachineRow, row_key: String, walk: &mut Walk) -> Result<Next, Ending> {
        self.proxy.pools.health.note_machine_error(&row.output, "connect", &end.words, self.proxy.clock.epoch());
        if !self.goes_on(walk, &row_key) {
            return Err(Ending::Upstream(end));
        }
        let words = format!("upstream connect failed: {}", end.words);
        let fields = json!({"poolId": self.record.pool_id(), "stepId": row.row_id, "output": row.output.id, "status": 0, "reason": "connect", "upstreamErrorBody": rules::Coerce::first_letters(&words, Self::RETRY_WORDS)});
        self.note("pool_retry", None, fields);
        walk.excluded.insert(row_key);
        walk.legs += 1;
        Ok(Next::Again)
    }

    /// Whether a row that failed before its first byte sends the request on: with no row left the client is told the failure it met, not that
    /// no row fits.
    pub(super) fn goes_on(&self, walk: &Walk, row_key: &str) -> bool {
        self.facts.bytes == 0
            && self.facts.chunks == 0
            && walk.legs < Self::MOST_LEGS
            && self.pool_ask().can_go_on_past(&walk.excluded, row_key, false)
    }

    /// The rows whose models are of an on-demand group and on no card, by the settings of this moment: the request may have waited since it came. None of them is
    /// asked after the 404 of a model that is on its card: for each such request its group would take that one off the card (issue #787).
    fn rows_on_no_card(&self) -> Vec<String> {
        let now = self.proxy.settings.current();
        let is_off = |id: &str| {
            now.models.output(id).and_then(|found| found.machine.as_ref()).is_some_and(|machine| !Admission::open(machine))
        };
        let rows = self.pool.rows.iter().filter(|row| matches!(&row.work, RowWork::Output(id) if is_off(id)));
        rows.map(|row| format!("row:{}", row.id)).collect()
    }

    pub(super) fn retry_words(&self) -> Option<String> {
        (!self.upstream_error_text.is_empty())
            .then(|| rules::Coerce::first_letters(&self.upstream_error_text, Self::RETRY_WORDS).to_string())
    }
}
