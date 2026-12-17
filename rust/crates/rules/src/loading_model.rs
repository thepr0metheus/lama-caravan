//! What a server of llama.cpp's answers while it loads its model: HTTP 503, with «Loading model» in its error (llama.cpp's
//! server-http.cpp, while it is not ready; it listens before it loads). The proxy waits for such a cell, and the board draws it on its
//! way, not broken: until issue #141 the board read InferSSD's answer, a fork of llama.cpp's server, as a server that does not answer,
//! and every start said «не отвечает» for its two seconds of loading.

/// The answer of a server still loading its model.
pub struct LoadingModel;

impl LoadingModel {
    /// The words of llama.cpp's answer.
    const WORDS: &'static [u8] = b"Loading model";

    /// Whether an answer of `status` with `body` is that one.
    pub fn said(status: u16, body: &[u8]) -> bool {
        status == 503 && body.windows(Self::WORDS.len()).any(|piece| piece == Self::WORDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// llama.cpp's own answer while it loads, as InferSSD's server gave it on every start (issue #141).
    const LLAMA: &[u8] = br#"{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}"#;

    #[test]
    fn a_server_that_says_it_loads_its_model_is_loading() {
        assert!(LoadingModel::said(503, LLAMA));
        assert!(LoadingModel::said(503, b"Loading model"), "the words wherever they stand in the body");
        assert!(!LoadingModel::said(503, b""), "negative: a 503 that says nothing is no load: a dead engine answers so");
        assert!(!LoadingModel::said(503, br#"{"error":"engine dead"}"#), "negative: other words are no load");
        assert!(!LoadingModel::said(500, LLAMA), "negative: only a 503 says it");
        assert!(!LoadingModel::said(200, LLAMA), "negative: a server that answers is ready");
    }
}
