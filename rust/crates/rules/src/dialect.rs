//! How a request is told its failures: the entry's way for a consumer.

use crate::on_demand::OnDemandMark;
use crate::openai_error::OpenAiError;
use crate::own_refusal::OwnRefusal;
use crate::provider_refusal::{ProviderRefusal, ProviderStream};
use serde_json::Value;

/// A failure as the client gets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// The status.
    pub status: u16,
    /// The body.
    pub body: Vec<u8>,
    /// The fields beside it.
    pub headers: Vec<(&'static str, String)>,
}

impl From<OpenAiError> for Told {
    fn from(error: OpenAiError) -> Self {
        Self { status: error.status, body: error.body(), headers: error.headers() }
    }
}

/// A consumer is told everything in OpenAI's shape and the caravan's words, with nothing of what stands behind its model:
/// not an upstream's headers, not its words about the caravan's sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAiDialect {
    model: String,
}

impl OpenAiDialect {
    /// The upstream headers a consumer gets.
    const HEADERS: [&'static str; 3] = ["content-type", "content-length", "cache-control"];

    /// The dialect of a request to the model called `model`.
    pub fn new(model: &str) -> Self {
        Self { model: model.to_string() }
    }

    /// The model a client calls.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// A refusal the pool made itself, as it stands.
    pub fn own_refusal(&self, error: OpenAiError) -> OpenAiError {
        error
    }

    /// A failure of the caravan's own, in words that name nothing behind the model; `wait` — for how many seconds more it stands, where that is
    /// known.
    pub fn error(&self, status: u16, kind: &str, wait: Option<u64>) -> OpenAiError {
        if kind == "blocked" {
            return OpenAiError::paused();
        }
        if status == 429 {
            return OpenAiError::limit(&self.model, 30);
        }
        let told = if status < 500 { 502 } else { status };
        let code = if kind.is_empty() { "proxy_error" } else { kind };
        let what = match kind {
            OnDemandMark::STOPPED => "was stopped while it was loading",
            OnDemandMark::SILENT => "cannot be reached: its machine does not answer",
            OwnRefusal::GONE => "cannot be reached: no machine of the caravan has it now",
            _ => "failed",
        };
        let when = wait.map_or_else(|| "later".to_string(), |wait| format!("in {}", OpenAiError::duration(wait)));
        OpenAiError {
            code: Some(code.to_string()),
            retry_after: wait,
            ..OpenAiError::new(told, format!("The model `{}` {what}. Try again {when}.", self.model))
        }
    }

    /// (status, body, fields) of a failure the caravan tells itself.
    pub fn failure(&self, status: u16, kind: &str, wait: Option<u64>) -> Told {
        self.error(status, kind, wait).into()
    }

    /// The data of the error event once a stream is open.
    pub fn stream_failure(&self, kind: &str, wait: Option<u64>) -> Value {
        self.error(502, kind, wait).payload()
    }

    /// Whether an upstream header reaches the client.
    pub fn header_ok(name: &str) -> bool {
        Self::HEADERS.iter().any(|allowed| allowed.eq_ignore_ascii_case(name))
    }

    /// A provider's refusal of the request `asked` as the consumer is told it: the reason in the caravan's words, or the provider's sentence when it is not known.
    pub fn provider_error(&self, status: u16, body: &str, asked: &Value) -> Told {
        ProviderRefusal::of(&self.model, status, body, asked).error().into()
    }

    /// The same for what a provider tells in a stream already open.
    pub fn provider_stream(&self) -> ProviderStream {
        ProviderStream::new(&self.model)
    }

    /// An upstream's error as the consumer is told it. `code` is what the cell behind a local row called its refusal.
    pub fn answer_error(&self, status: u16, reason: &str, code: Option<&Value>) -> Told {
        OpenAiError::upstream(status, &self.model, reason, code).into()
    }
}
