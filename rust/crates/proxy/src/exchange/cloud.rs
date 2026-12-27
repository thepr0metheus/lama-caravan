//! A row of a provider: the request said in its words, its limits and its refusals.

use super::{Asked, Exchange, Next, Walk};
use crate::pool_steps::CloudRow;
use crate::provider_call::{AnswerWindows, Miss, ProviderCall};
use crate::provider_request::ProviderRequest;
use crate::record::LegNow;
use crate::stop::{Ending, UpstreamEnd};
use crate::upstream::Answer;
use files::Settings;
use serde_json::{Value, json};
use std::sync::Arc;

impl Exchange<'_> {
    /// A row of a provider.
    pub(super) fn cloud_leg(&mut self, row: CloudRow, walk: &mut Walk) -> Result<Next, Ending> {
        // One request asks a provider whose rest after a failure is over: whoever comes before its answer goes past the row.
        self.proxy.pools.health.claim_probe(&row.place(), self.proxy.clock.epoch());
        self.update(self.record.cloud_patch(&row));
        self.leg = LegNow::Cloud(row.clone());
        let settings = Arc::clone(&self.settings);
        let request = self.provider_request(&row, &settings)?;
        if let Some(swap) = &request.swap {
            self.update(json!({"effort": swap.as_json()}));
        }
        self.facts.reasoning_sent = rules::Reasoning::body(&request.body);
        self.note_started(request.meta(), Some(request.fields_for_journal()));
        let output = self.record.pool_output();
        let row_key = format!("row:{}", row.row_id);
        let mut answer = match self.asked_of(&row, &request) {
            Ok(answer) => answer,
            Err(Miss::Ended(ending)) => return Err(ending),
            Err(Miss::Unreached(error) | Miss::Socket(error)) => {
                return self.provider_failed(&error, &request, &row, row_key, walk);
            }
        };
        let now = self.proxy.clock.epoch();
        if row.provider.subscription {
            self.proxy.pools.usage.keep(&row.provider.usage_account_id, AnswerWindows::of(&answer.head.headers), now);
        }
        self.note_answer(&answer, request.words_for_journal(&answer.error_text()), request.meta());
        let status = answer.head.status;
        self.proxy.pools.health.note_status(&output, status, &self.upstream_error_text, now);
        if !walk.effort_asked_again && self.facts.bytes == 0 {
            // A provider refusing the effort its model does not take, and listing those it does: the same leg is asked again, once, with the nearest.
            if let Some(lesson) = self.proxy.efforts.learn(request.host(), &request.body, status, &self.upstream_error_text) {
                walk.effort_asked_again = true;
                let fields = json!({"host": request.host(), "model": lesson.model, "asked": lesson.asked, "sent": lesson.sent, "takes": lesson.takes});
                self.note("effort_retry", None, fields);
                return Ok(Next::Again);
            }
        }
        // A row's provider refusing it for a limit sends the request on to the pool's next row, only before output. Other errors are the row's.
        let waited = answer.head.headers.get("Retry-After");
        if self.facts.bytes == 0 && self.facts.chunks == 0 && self.proxy.pools.failed(&row.provider, status, waited.as_deref()) {
            walk.excluded.insert(row.provider.usage_account_id.clone());
            let fields = json!({"poolId": self.record.pool_id(), "stepId": row.row_id, "accountId": row.provider.account_id, "status": status});
            self.note("pool_retry", None, fields);
            return Ok(Next::Again);
        }
        if status >= Self::SERVER_ERROR && self.goes_on(walk, &row_key) {
            let fields = json!({"poolId": self.record.pool_id(), "stepId": row.row_id, "output": Value::Null, "status": status, "reason": "status", "upstreamErrorBody": self.retry_words()});
            self.note("pool_retry", None, fields);
            walk.excluded.insert(row_key);
            walk.legs += 1;
            return Ok(Next::Again);
        }
        self.facts.effort.clone_from(&request.swap);
        self.relay_cloud(&request, &mut answer)?;
        self.keep_connection(request.target.clone(), answer);
        Ok(Next::Done)
    }

    /// What the provider of `row` answers. What that says of the provider itself is noted: whether it takes a connection, and whether it failed. The row of one that
    /// failed rests (`PoolSteps::FAILING`).
    fn asked_of(&mut self, row: &CloudRow, request: &ProviderRequest) -> Result<Answer, Miss> {
        let (pools, clock) = (&self.proxy.pools, &self.proxy.clock);
        let call = ProviderCall::new(self.proxy, self.record, request);
        let answer = call.ask(&mut self.clock, &mut self.watch, &mut self.client);
        match &answer {
            Ok(answer) => {
                pools.unreached.clear(&row.provider);
                // What it says of one request, or of the account (`PoolSteps::failed`), is no failure of its own.
                match answer.head.status {
                    status @ Self::SERVER_ERROR.. => pools.health.note_error(&row.place(), Some(status), "", "", clock.epoch()),
                    _ => pools.health.note_ok(&row.place(), clock.epoch()),
                }
            }
            Err(Miss::Unreached(_)) => pools.unreached.note(&row.provider),
            Err(Miss::Socket(_)) => pools.health.note_error(&row.place(), None, "connect", "", clock.epoch()),
            Err(Miss::Ended(_)) => {}
        }
        answer
    }

    /// The request said in the provider's words: the request as it came, or — for a row that cannot read its pictures — with
    /// the reader's captions in their place.
    fn provider_request(&mut self, row: &CloudRow, settings: &Settings) -> Result<ProviderRequest, Ending> {
        if !row.read_first {
            return ProviderRequest::build(self.proxy, settings, row, &self.asked, &self.record.path);
        }
        let body = self.body_for(true)?;
        let asked = &self.asked;
        let read_for = Asked { headers: asked.headers.clone(), target: asked.target.clone(), body, streaming: asked.streaming };
        ProviderRequest::build(self.proxy, settings, row, &read_for, &self.record.path)
    }

    fn provider_failed(
        &mut self,
        error: &std::io::Error,
        request: &ProviderRequest,
        row: &CloudRow,
        row_key: String,
        walk: &mut Walk,
    ) -> Result<Next, Ending> {
        let words = rules::Coerce::first_letters(&error.to_string(), 200).to_string();
        let said = format!("upstream connect failed: {words}");
        self.update(json!({"phase": "reading", "status": 502, "response": {"contentType": "", "headers": {"server": "", "xRequestId": ""}}}));
        self.note(
            "upstream_response",
            None,
            json!({"status": 502, "contentType": "", "upstreamErrorBody": said, "cloudMeta": request.meta()}),
        );
        self.proxy.pools.health.note_error(&self.record.pool_output(), None, "connect", &words, self.proxy.clock.epoch());
        if !self.goes_on(walk, &row_key) {
            return Err(Ending::Upstream(UpstreamEnd::of(error)));
        }
        let fields = json!({"poolId": self.record.pool_id(), "stepId": row.row_id, "output": Value::Null, "status": 0, "reason": "connect", "upstreamErrorBody": rules::Coerce::first_letters(&said, Self::RETRY_WORDS)});
        self.note("pool_retry", None, fields);
        walk.excluded.insert(row_key);
        walk.legs += 1;
        Ok(Next::Again)
    }
}
