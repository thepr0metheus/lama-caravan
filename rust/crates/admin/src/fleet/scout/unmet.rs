//! An order to a machine that was not done: the words for a page, and whether the machine is silent (#768).

use super::UnderWay;
use plumbing::http_client::HttpError;
use rules::{AppError, KeptCopies};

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
