//! What a finished request says it generated, read from its own words (issue #184).
//!
//! A request answers with two sets of token words: the exact `timings` a llama.cpp cell gives, and the `usage` block the proxy wrote
//! from the answer (`rules::UsageWords`: `prompt`, `completion`, and `cacheRead` only when there is one). A cell that gives both agrees
//! between them, and a request whose answer says neither measured nothing. The preference — the exact timings first, `usage` only where
//! they are missing — lives here, in one place, and the counters ask nobody else (`monitoring/token_counters.rs`).
//!
//! A second reader of the same record is still standing where it was: the token-rate history (`proxies/token_history.rs`) digs its
//! counts out of `response.usage` / `stream.usage` — the provider's own words, `completion_tokens` — because its rows are speeds and it
//! reached those words first. Its counts are the same numbers for an OpenAI-worded answer, and fewer for an Anthropic-worded one, which
//! the record's `usage` already carries and `usage_sample` does not look for. One question, two answers, and where they differ the chart
//! and the counters will say different amounts for one request: folding the history onto this reader is a change to the chart, and it is
//! not this issue's to make (`patterns`, «один факт в двух местах»).
//!
//! A third reader stays where it is on purpose: the board's chat window says its own numbers and speeds
//! (`fleet/cell_talk/mode.rs`, `TalkMode::counts`). The counters do not read a chat's answer a second time — they take the numbers that
//! window was given, so what the operator read in the window and what the page sums cannot drift apart.

use rules::Coerce;
use serde_json::Value;

/// The token counts one finished request states about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generated {
    /// Tokens read as a prompt.
    pub prompt: i64,
    /// Tokens the model wrote.
    pub written: i64,
    /// Tokens the answer took from its cache; none when the answer names none.
    pub cached: i64,
}

impl Generated {
    /// What `record` — a finished request as the proxy states it — says it generated. `None` when it says nothing of tokens, which is an
    /// answer and not a zero: a whisper or a TTS request, an engine that reports neither timings nor usage.
    pub fn of(record: &Value) -> Option<Self> {
        let timed = record.get("timings").filter(|timings| timings.is_object());
        let usage = record.get("usage").filter(|usage| usage.is_object());
        let said = |timed_word: &str, usage_word: &str| {
            let timed = timed.and_then(|timings| Coerce::int_or_zero(timings.get(timed_word)));
            let said = timed.or_else(|| usage.and_then(|usage| Coerce::int_or_zero(usage.get(usage_word))));
            // absent-ok: a word neither set names took no tokens, which the caller reads as nothing measured, not as a zero.
            said.unwrap_or_default()
        };
        let (written, prompt, cached) =
            (said("predicted_n", "completion"), said("prompt_n", "prompt"), said("cache_n", "cacheRead"));
        (written > 0 || prompt > 0).then_some(Self { prompt, written, cached })
    }

    /// The counts a chat window was given (`tokens: {read, written}`, the shape `TalkMode::counts` writes). A figure the cell did not
    /// state is left out, not read as nothing; `None` when the window was given none.
    pub fn of_chat(tokens: &Value) -> Option<Self> {
        // absent-ok: a figure the cell did not state is 0 here and is left out of `row`, so nothing measured is never drawn as nothing.
        let said = |word: &str| Coerce::int_or_zero(tokens.get(word)).filter(|count| *count > 0).unwrap_or_default();
        let (written, prompt) = (said("written"), said("read"));
        (written > 0 || prompt > 0).then_some(Self { prompt, written, cached: 0 })
    }

    /// The figures a counters' row adds of these numbers: only what was measured, so an unmeasured request leaves no zeros behind.
    pub fn row(&self) -> Vec<(String, i64)> {
        [("generated", self.written), ("prompt", self.prompt), ("cached", self.cached)]
            .into_iter()
            .filter(|(_, value)| *value > 0)
            .map(|(word, value)| (word.to_string(), value))
            .collect()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::Generated;
    use serde_json::json;

    #[test]
    fn timings_answer_before_usage_and_both_together_add_once() {
        let both =
            json!({"timings": {"predicted_n": 40, "prompt_n": 12, "cache_n": 4}, "usage": {"completion": 99, "prompt": 99}});
        assert_eq!(Generated::of(&both), Some(Generated { prompt: 12, written: 40, cached: 4 }));
        let only_usage = json!({"usage": {"completion": 7, "prompt": 3, "cacheRead": 1}});
        assert_eq!(Generated::of(&only_usage), Some(Generated { prompt: 3, written: 7, cached: 1 }));
    }

    #[test]
    fn a_request_that_said_nothing_of_tokens_says_none_and_not_zero() {
        // The proxy writes `usage` always, and zeros when the answer said nothing: those zeros are no measurement.
        assert_eq!(Generated::of(&json!({"usage": {"completion": 0, "prompt": 0}})), None);
        assert_eq!(Generated::of(&json!({})), None);
        assert_eq!(Generated::of(&json!({"timings": {}})), None);
    }

    #[test]
    fn a_window_shown_no_numbers_gives_none() {
        assert_eq!(Generated::of_chat(&json!({"written": 5, "read": 20})), Some(Generated { prompt: 20, written: 5, cached: 0 }));
        assert_eq!(Generated::of_chat(&json!({})), None);
        assert_eq!(Generated::of_chat(&json!({"read": 0})), None);
    }

    #[test]
    fn an_unmeasured_request_leaves_no_zeros_behind() {
        assert_eq!(Generated { prompt: 0, written: 12, cached: 0 }.row(), vec![("generated".to_string(), 12)]);
        assert_eq!(
            Generated { prompt: 3, written: 0, cached: 1 }.row(),
            vec![("prompt".to_string(), 3), ("cached".to_string(), 1)]
        );
    }
}
