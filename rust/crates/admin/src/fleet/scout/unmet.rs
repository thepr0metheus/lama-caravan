//! An order to a machine that was not done, or got no answer: the words for a page, and whether the machine is silent (#768).

use super::{ScoutCall, UnderWay};
use plumbing::http_client::HttpError;
use rules::{AppError, KeptCopies};
use serde_json::Value;
use std::io::ErrorKind;

/// What was asked of a machine, and not done.
#[derive(Debug)]
pub struct Unmet {
    /// Why, in the words a page shows.
    pub refusal: AppError,
    /// Whether the machine did not answer at all, and no other word of it can be had now.
    pub silent: bool,
}

impl Unmet {
    /// The refusal a `failure` is told by, in `words`, with the key the pages have their own for. A folder that is not left for the copies of models in it is no
    /// failure of the machine: that refusal keeps its status, and names them.
    pub(super) fn told(failure: &HttpError, words: String) -> AppError {
        if let HttpError::Status(status, body) = failure
            && let Some(said) = serde_json::from_str(body).ok().as_ref().and_then(KeptCopies::said)
        {
            return AppError { message: words, status: *status, said: Some(said) };
        }
        let refused = AppError::with_status(words, 502);
        match UnderWay::key(failure) {
            Some(key) => refused.said(key, std::iter::empty::<(&str, &str)>()),
            None => refused,
        }
    }
}

impl From<AppError> for Unmet {
    /// A refusal that is no machine's silence: this controller's own, or the machine's answer.
    fn from(refusal: AppError) -> Self {
        Self { refusal, silent: false }
    }
}

impl ScoutCall<'_> {
    /// The connection was never made.
    const NOT_REACHED: [ErrorKind; 3] = [ErrorKind::ConnectionRefused, ErrorKind::HostUnreachable, ErrorKind::NetworkUnreachable];

    /// Asks the scout to act; a failure is a refusal a page has words for (`silent_or_refused`). An order that left and got no answer may have run all the
    /// same: `lost` says that. Only a machine that took no connection has not heard it.
    pub fn post_or_lost(
        &self,
        path: &str,
        payload: &Value,
        timeout: u64,
        lost: impl FnOnce() -> AppError,
    ) -> Result<Value, AppError> {
        self.sent(path, payload, timeout, |failure| match &failure {
            HttpError::Io(error) if failure.is_silence() && !Self::NOT_REACHED.contains(&error.kind()) => lost(),
            _ => self.silent_or_refused(&failure),
        })
    }
}
