//! Whose words a refusal is told in: the caravan's, or another server's (#772). The record of a request keeps both in the same fields, and another
//! server may repeat in its words whatever it was sent, the key of the account too. No list of phrases finds that, so whoever may not see a key is
//! told the caravan's own words and hears of another server's only that there were some.

use crate::on_demand::OnDemandMark;
use crate::pool_refusal::PoolRefusal;
use serde_json::{Map, Value};

/// The refusals the caravan writes itself. No server names its own by these words: `UpstreamFailure::summary` gives one that does the kind of its status.
pub struct OwnRefusal;

impl OwnRefusal {
    /// The settings do not name any more the model a request waits for: its machine was taken off the board, it was deleted or has another name (#772).
    pub const GONE: &'static str = "model_gone";
    /// The kinds the proxy ends a request with, and those of a connection that failed: their words are the caravan's or the system's.
    const KINDS: [&'static str; 12] = [
        "blocked",
        "client_disconnected",
        "connect",
        "proxy_error",
        "queue_timeout",
        "stopped",
        "upstream_disconnected",
        "upstream_timeout",
        Self::GONE,
        OnDemandMark::OFF,
        OnDemandMark::SILENT,
        OnDemandMark::STOPPED,
    ];
    /// The kinds of a pool that refused a request itself. The last three are the names before pools of steps, still in the day of logs the board reads.
    const OF_A_POOL: [&'static str; 5] = [
        PoolRefusal::KIND,
        PoolRefusal::CONTEXT_KIND,
        "usage_reserve",
        "subscription_pool_unavailable",
        "subscription_pool_context_required",
    ];
    /// How every refusal of the entry is named (`EntryRefusal`).
    const ENTRY: &'static str = "entry:";
    /// How an answer whose server gave no code of its own is named, before its status.
    const STATUS: &'static str = "http_";
    /// The caravan's own refusals whose words pass on what an engine or another server said.
    const PASSED_ON: [&'static str; 2] = [OnDemandMark::FAILED, "entry:media-reader-failed"];
    /// What a row says of itself where its kind is not kept: true for the caravan's own words. The monitor marks its requests so.
    pub const MARK: &'static str = "ownWords";
    /// The rows of the journal that tell of a connection that failed, in the system's words.
    const OF_A_CONNECTION: [&'static str; 2] = ["machine_entry_wait", "upstream_reconnect"];

    /// Whether `kind` is the refusal of a pool, which asked no provider.
    pub fn of_a_pool(kind: &str) -> bool {
        Self::OF_A_POOL.contains(&kind)
    }

    /// Whether the word `kind` is the caravan's. Any other is a code another server gave.
    pub fn names(kind: &str) -> bool {
        let of_a_status = || kind.strip_prefix(Self::STATUS).is_some_and(|status| status.parse::<u16>().is_ok());
        Self::KINDS.contains(&kind)
            || Self::of_a_pool(kind)
            || Self::PASSED_ON.contains(&kind)
            || kind.starts_with(Self::ENTRY)
            || of_a_status()
    }

    /// Whether the words of a refusal of `kind` are the caravan's too.
    fn words_of(kind: &str) -> bool {
        Self::names(kind) && !kind.starts_with(Self::STATUS) && !Self::PASSED_ON.contains(&kind)
    }

    /// Whether the words of `row`, the record of a request or a row of the proxy's journal, are the caravan's own. A row that does not say so by its
    /// kind or its event is taken for another server's.
    pub fn told_in(row: &Map<String, Value>) -> bool {
        if let Some(own) = row.get(Self::MARK).and_then(Value::as_bool) {
            return own;
        }
        // absent-ok: a row that names no kind, no event or no reason says nothing of whose words it holds.
        let word = |name: &str| row.get(name).and_then(Value::as_str).unwrap_or_default();
        let kind = if row.contains_key("errorKind") { word("errorKind") } else { word("kind") };
        match (word("event"), word("reason")) {
            // Why a request left a row of its pool: the row's connection failed, or its wait was over. Of the other reasons the words may be another's.
            ("pool_retry", reason) => matches!(reason, "connect" | "yield"),
            // The kind is said of these words, the event of the whole row: what the caravan stopped may have failed in an engine's words.
            _ if !kind.is_empty() => Self::words_of(kind),
            (event, _) => Self::words_of(event) || Self::OF_A_CONNECTION.contains(&event),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn told(row: Value) -> bool {
        OwnRefusal::told_in(row.as_object().unwrap())
    }

    #[test]
    fn the_caravan_s_own_words_are_known_by_the_kind_and_the_event_and_every_other_is_another_s() {
        for own in [
            json!({"errorKind": "upstream_timeout", "error": "timed out"}),
            json!({"errorKind": "pool_unavailable"}),
            json!({"errorKind": "subscription_pool_unavailable"}),
            json!({"errorKind": "entry:settings-unreadable"}),
            json!({"kind": "connect", "message": "Connection refused"}),
            json!({"kind": "usage_reserve", "error": "x"}),
            json!({"event": OnDemandMark::OFF, "error": "the group is off"}),
            json!({"event": "model_gone", "errorKind": "model_gone", "error": "it is not on the board"}),
            json!({"event": "machine_entry_wait", "error": "Connection refused"}),
            json!({"event": "upstream_reconnect", "error": "x"}),
            json!({"event": "pool_retry", "reason": "connect", "upstreamErrorBody": "x"}),
            json!({"event": "pool_retry", "reason": "yield", "error": "30"}),
            json!({"error": "timed out", OwnRefusal::MARK: true}),
        ] {
            assert!(told(own.clone()), "{own}");
        }
        for other in [
            json!({"event": "blocked", "errorKind": OnDemandMark::FAILED, "error": "x"}),
            json!({"event": "upstream_reconnect", "errorKind": "invalid_api_key", "error": "x"}),
            json!({"errorKind": "invalid_api_key", "error": "x"}),
            json!({"errorKind": "http_401", "error": "x"}),
            json!({"errorKind": "", "error": "x"}),
            json!({"errorKind": null, "kind": "upstream_timeout", "error": "it timed out, says the server"}),
            json!({"kind": "http 503", "message": "x"}),
            json!({"errorKind": OnDemandMark::FAILED, "error": "what the engine said"}),
            json!({"event": OnDemandMark::FAILED, "error": "what the engine said"}),
            json!({"errorKind": "entry:media-reader-failed", "error": "it answered 401: x"}),
            json!({"event": "upstream_response", "status": 502, "upstreamErrorBody": "upstream connect failed: x"}),
            json!({"event": "upstream_stream_failed", "upstreamErrorBody": "x"}),
            json!({"event": "pool_retry", "reason": "status", "upstreamErrorBody": "x"}),
            json!({"event": "pool_retry", "reason": "queue", "error": "what the engine said"}),
            json!({"error": "x"}),
            json!({"errorKind": "stopped", "error": "x", OwnRefusal::MARK: false}),
        ] {
            assert!(!told(other.clone()), "{other}");
        }
    }

    #[test]
    fn a_code_of_another_server_is_no_word_of_the_caravan_s() {
        for own in
            ["stopped", "http_401", "entry:no-key", "entry:media-reader-failed", OnDemandMark::FAILED, "pool_context_required"]
        {
            assert!(OwnRefusal::names(own), "{own}");
        }
        for other in ["", "invalid_api_key", "http_", "http_x", "http_99999999", "http 401", "Stopped"] {
            assert!(!OwnRefusal::names(other), "{other}");
        }
    }
}
