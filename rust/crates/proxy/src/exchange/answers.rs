//! What comes back to the client: a machine's answer as it came, a provider's in the words its client speaks, a kept connection given back.

use super::Exchange;
use crate::provider_request::{Flavor, ProviderRequest};
use crate::record::CapturedAnswer;
use crate::relay::{ResponsesRelay, StreamRelay, TranslatedRelay, Translation, WholeRead, WholeRelay};
use crate::stop::{Ending, UpstreamEnd, Waited};
use crate::upstream::{Answer, UpstreamCall};
use net::{KeptConnections, Stream, Target};
use rules::{
    AnthropicToChat, ChunkFold, OpenAiDialect, ProviderRefusal, ProviderStream, RequestJson, ResponsesToChat, StreamTranslator,
    Told, UpstreamFailure,
};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;
use wire::{AnswerBody, Lines};

impl Exchange<'_> {
    pub(super) fn relay_machine(&mut self, mut answer: Answer) -> Result<(), Ending> {
        if answer.head.status >= 400 {
            let code = UpstreamFailure::code(&self.upstream_error_text);
            return self.tell_refusal(answer.head.status, code.as_ref());
        }
        if !self.client.head_sent() {
            self.send_answer_head(&answer)?;
        }
        if answer.is_event_stream() {
            return self.relay_stream(&mut answer, None);
        }
        self.relay_whole(&mut answer.body)
    }

    /// What a provider's answer comes back as, by who it was translated for.
    pub(super) fn relay_cloud(&mut self, request: &ProviderRequest, answer: &mut Answer) -> Result<(), Ending> {
        let status = answer.head.status;
        let relayed = match &request.flavor {
            Flavor::SubscriptionResponses { client_stream } if status == 200 => {
                self.relay_responses(request, answer, *client_stream)
            }
            Flavor::SubscriptionChat { completion_id, model } if status == 200 => {
                self.relay_subscription_chat(answer, completion_id, model)
            }
            Flavor::Anthropic { completion_id, model } if status == 200 => self.relay_anthropic(answer, completion_id, model),
            _ if status >= 400 => self.tell_provider_refusal(status),
            _ => self.relay_provider(request, answer),
        };
        if !self.facts.said_in_stream.is_empty() {
            let said = request.words_for_journal(&self.facts.said_in_stream);
            self.note("upstream_stream_failed", None, json!({"upstreamErrorBody": said}));
        }
        relayed
    }

    /// A provider's answer as it came, for a client that speaks its words. Some providers fail with a status of 200 and say so in the body: a whole answer that
    /// does is a refusal, and is told as one.
    fn relay_provider(&mut self, request: &ProviderRequest, answer: &mut Answer) -> Result<(), Ending> {
        let streams = answer.is_event_stream();
        let first = if answer.is_json() { self.gathered(answer)? } else { Vec::new() };
        if let Some((status, said)) = ProviderRefusal::within(&first, UpstreamCall::ERROR_KEPT) {
            self.upstream_error_text = request.words_for_journal(&said);
            self.facts.status = status;
            return self.tell_provider_refusal(status);
        }
        if !self.client.head_sent() {
            self.send_answer_head(answer)?;
        }
        if streams {
            return self.relay_stream(answer, Some((self.dialect.provider_stream(), request)));
        }
        self.relay_whole(&mut first.as_slice().chain(&mut answer.body))
    }

    /// A whole JSON answer, up to the length of a line that is read as one (`Lines::LIMIT`): no client reads any of it before its end, and its end may say that
    /// it is none. The blank lines by which a provider keeps the client of a slow answer go on as they come, and what is no JSON object comes back at once.
    fn gathered(&mut self, answer: &mut Answer) -> Result<Vec<u8>, Ending> {
        let has_length = answer.head.headers.get("Content-Length").is_some();
        let (mut said, mut piece) = (Vec::new(), vec![0u8; 64 * 1024]);
        while said.len() < Lines::<Stream>::LIMIT {
            match answer.body.read(&mut piece) {
                Ok(0) => break,
                Ok(count) => {
                    self.clock.first_bytes();
                    self.watch.byte_came();
                    said.extend_from_slice(piece.get(..count).unwrap_or_default());
                    match said.trim_ascii_start().first() {
                        None if !has_length => {
                            if !self.client.head_sent() {
                                self.send_answer_head(answer)?;
                            }
                            self.relay_whole(&mut said.as_slice())?;
                            said.clear();
                        }
                        None | Some(b'{') => self.watch.gathering(&mut self.client)?,
                        Some(_) => break,
                    }
                }
                Err(error) if Waited::is(&error) => self.watch.waited_for_upstream(&mut self.client)?,
                Err(error) => return Err(Ending::Upstream(UpstreamEnd::of(&error))),
            }
        }
        Ok(said)
    }

    fn relay_stream(&mut self, answer: &mut Answer, provider: Option<(ProviderStream, &ProviderRequest)>) -> Result<(), Ending> {
        let (facts, clock, watch, client) = (&mut self.facts, &mut self.clock, &mut self.watch, &mut self.client);
        StreamRelay::new(self.proxy, self.record, provider).run(&mut answer.body, facts, clock, watch, client)
    }

    fn relay_whole(&mut self, body: &mut impl Read) -> Result<(), Ending> {
        let (facts, clock, watch, client) = (&mut self.facts, &mut self.clock, &mut self.watch, &mut self.client);
        WholeRelay::new(self.proxy, self.record).run(body, facts, clock, watch, client)
    }

    /// A client that speaks Responses gets the Codex stream as it came, or, when it asked for a buffered answer, the final `response` as JSON.
    fn relay_responses(&mut self, request: &ProviderRequest, answer: &mut Answer, client_stream: bool) -> Result<(), Ending> {
        if client_stream && !self.client.head_sent() {
            self.client.open_stream()?;
        }
        let mut relay = ResponsesRelay::new(self.proxy, self.record, (self.dialect.provider_stream(), request));
        let (facts, clock, watch, client) = (&mut self.facts, &mut self.clock, &mut self.watch, &mut self.client);
        let tally = relay.run(&mut answer.body, client_stream, facts, clock, watch, client)?;
        if client_stream {
            return Ok(());
        }
        let done = tally.done;
        let last = tally.response.unwrap_or_else(|| json!({"error": {"message": "stream ended without response.completed"}}));
        let body = rules::PythonJson::spaced(&last).into_bytes();
        self.facts.bytes = body.len() as u64;
        if !self.client.head_sent() {
            let (status, reason) = if done { (200, "OK") } else { (502, "Bad Gateway") };
            let reply = self
                .client
                .reply_with_reason(status, reason)
                .field("Content-Type", "application/json")
                .field("Content-Length", body.len().to_string())
                .field("Connection", "close");
            self.client.send_head(&reply)?;
        }
        self.client.write(&body)
    }

    /// The Codex backend always streams. A client that did not ask for a stream gets the one chat completion OpenAI's API answers with.
    fn relay_subscription_chat(&mut self, answer: &mut Answer, completion_id: &str, model: &str) -> Result<(), Ending> {
        let mut whole = (!self.asked.streaming).then(ChunkFold::default);
        if whole.is_none() && !self.client.head_sent() {
            self.client.open_stream()?;
        }
        let mut translator = ResponsesToChat::new(completion_id, model, self.proxy.clock.epoch() as i64);
        self.relay_translated(answer, &mut translator, &mut whole)?;
        let Some(fold) = whole else {
            return Ok(());
        };
        if !fold.finished() {
            // A stream that ended without its last word is no answer: the client is told it failed, not handed half an answer as whole.
            return Err(Ending::Upstream(UpstreamEnd {
                words: "the model's stream ended before the answer was complete".to_string(),
                kind: "proxy_error",
            }));
        }
        let body = rules::PythonJson::spaced(&fold.completion()).into_bytes();
        self.facts.bytes = body.len() as u64;
        if !self.client.head_sent() {
            let reply = self
                .client
                .reply(200)
                .field("Content-Type", "application/json")
                .field("Content-Length", body.len().to_string())
                .field("Connection", "close")
                .field("X-Request-Id", self.record.id.as_bytes());
            self.client.send_head(&reply)?;
        }
        self.client.write(&body)
    }

    fn relay_anthropic(&mut self, answer: &mut Answer, completion_id: &str, model: &str) -> Result<(), Ending> {
        let now = self.proxy.clock.epoch() as i64;
        if answer.is_event_stream() {
            if !self.client.head_sent() {
                self.client.open_stream()?;
            }
            let mut translator = AnthropicToChat::new(completion_id, model, now);
            let ended = self.relay_translated(answer, &mut translator, &mut None);
            // A stream that was cut never reached its last chunk, where the usage rides: what the provider had said by then, billed all the same.
            if translator.used().known() {
                self.facts.usage_said_so_far = Some(translator.used().openai());
            }
            return ended;
        }
        let raw = WholeRead::of(
            self.proxy,
            self.record,
            &mut answer.body,
            &mut self.facts,
            &mut self.clock,
            &mut self.watch,
            &mut self.client,
        )?;
        let body = AnthropicToChat::whole(&raw, completion_id, model, now);
        self.facts.bytes = body.len() as u64;
        self.facts.response = CapturedAnswer::summary(&body);
        if !self.client.head_sent() {
            let reply = self
                .client
                .reply(200)
                .field("Content-Type", "application/json")
                .field("Content-Length", body.len().to_string())
                .field("Connection", "close");
            self.client.send_head(&reply)?;
        }
        self.client.write(&body)
    }

    fn relay_translated(
        &mut self,
        answer: &mut Answer,
        translator: &mut dyn StreamTranslator,
        whole: &mut Option<ChunkFold>,
    ) -> Result<(), Ending> {
        let (facts, clock, watch, client) = (&mut self.facts, &mut self.clock, &mut self.watch, &mut self.client);
        TranslatedRelay::new(self.proxy, self.record).run(
            &mut answer.body,
            Translation { translator, whole },
            facts,
            clock,
            watch,
            client,
        )
    }

    /// A machine's refusal, in the dialect's words: its body and headers stay here, and the journal keeps its reason. `code` is what the cell called it.
    fn tell_refusal(&mut self, status: u16, code: Option<&Value>) -> Result<(), Ending> {
        let (reason, _) = UpstreamFailure::summary(status, &self.upstream_error_text);
        let told = self.dialect.answer_error(status, &reason, code);
        self.tell(&told)
    }

    /// A provider's refusal: the client is told the reason in the caravan's words, and the journal keeps the provider's.
    fn tell_provider_refusal(&mut self, status: u16) -> Result<(), Ending> {
        // absent-ok: a request that is no JSON has no field a refusal could name.
        let asked = RequestJson::read(&self.asked.body).unwrap_or(Value::Null);
        let told = self.dialect.provider_error(status, &self.upstream_error_text, &asked);
        if self.client.head_sent() && !self.client.hears_events() {
            // Blank lines have gone ahead of a whole answer (`gathered`), and it is the answer.
            self.facts.bytes += told.body.len() as u64;
            return self.client.write(&told.body);
        }
        self.tell(&told)
    }

    fn tell(&mut self, told: &Told) -> Result<(), Ending> {
        self.facts.bytes += told.body.len() as u64;
        if self.client.head_sent() {
            let payload: Value = serde_json::from_slice(&told.body).unwrap_or(Value::Null);
            return self.client.send_stream_error(&payload);
        }
        self.client.send_told(told, &self.record.id)
    }

    /// The upstream's status with the fields a consumer may see of it.
    fn send_answer_head(&mut self, answer: &Answer) -> Result<(), Ending> {
        let mut reply = self.client.reply_with_reason(answer.head.status, &answer.head.reason);
        for field in answer.head.headers.iter().filter(|field| OpenAiDialect::header_ok(&field.name)) {
            reply = reply.field(&field.name, field.value.clone());
        }
        reply = reply.field("X-Request-Id", self.record.id.as_bytes());
        if answer.is_event_stream() {
            reply = reply.field("X-Accel-Buffering", "no");
        }
        self.client.send_head(&reply.field("Connection", "close"))
    }

    /// A provider's connection is kept only after a clean relay. An answer read to its end goes back at once; one with bytes still to come is
    /// drained on a thread of its own, within its time, and nobody waits for it.
    pub(super) fn keep_connection(&self, target: Target, answer: Answer) {
        if answer.head.closes || answer.body.until_close() {
            return;
        }
        let kept = Arc::clone(&self.proxy.kept);
        let clock = Arc::clone(&self.proxy.clock);
        if answer.body.is_done() {
            KeptDrain::give_back(&kept, target, answer.body, clock.epoch());
            return;
        }
        let drained = std::thread::Builder::new().name("provider-drain".into()).spawn(move || {
            let mut body = answer.body;
            if KeptDrain::finish(&mut body) {
                KeptDrain::give_back(&kept, target, body, clock.epoch());
            }
        });
        // No thread for it: the connection goes with the failed spawn, and the next request opens its own.
        drop(drained);
    }
}

/// A provider's connection on its way back to the kept ones.
struct KeptDrain;

impl KeptDrain {
    /// How long the stream's closing bytes are waited for.
    const TURN: Duration = Duration::from_secs(1);
    /// How much of them is read.
    const MOST: usize = 65_536;

    /// Reads what is left of an answer: whether its end came.
    fn finish(body: &mut AnswerBody<Stream>) -> bool {
        let mut piece = [0u8; 16_384];
        let mut left = Self::MOST;
        while left > 0 {
            match body.read(&mut piece) {
                Ok(0) => break,
                Ok(count) => left = left.saturating_sub(count),
                Err(_) => return false,
            }
        }
        body.is_done()
    }

    /// Keeps the connection, when nothing is left in its buffer: bytes nobody asked for would be read as the next answer's.
    fn give_back(kept: &KeptConnections, target: Target, body: AnswerBody<Stream>, now: f64) {
        let source = body.into_source();
        if source.buffer().is_empty() {
            let stream = source.into_inner();
            if stream.set_read_timeout(Some(Self::TURN)).is_ok() {
                kept.give_back(target, stream, now);
            }
        }
    }
}
