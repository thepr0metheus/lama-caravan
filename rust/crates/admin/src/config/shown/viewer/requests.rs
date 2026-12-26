//! What a request came to, as an account that may only read is told it (#772): the caravan's own words as they are, but for a key in them, and of another
//! server's words only that there were some. What a request was answered with stays: its status, its moment, its account and its model.

use super::ViewerSight;
use crate::cloud::cabinet::CabinetRefusal;
use rules::{Coerce, OwnRefusal};
use serde_json::{Map, Value};

/// What of another server's words an answer passes on: they stand there in the fields of the caravan's own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum OthersWords {
    /// Nothing.
    #[default]
    None,
    /// What the servers said of the requests that went to them.
    OfRequests,
    /// What a provider's web pages said when they were asked what is left on a plan.
    OfCabinet,
}

impl OthersWords {
    const OF_REQUESTS: [&'static str; 3] = ["/api/agent-proxy-logs", "/api/cloud-upstream-errors", "/api/system-monitor"];
    const OF_CABINET: [&'static str; 2] = ["/api/cloud-accounts/cabinet-credits", "/api/cloud-accounts/qwen-night"];
    /// What the monitor measures itself, and the answer as a whole: their errors are the caravan's own.
    const MEASURED: [&'static str; 8] = ["", "agentProxies", "cpu", "cpuLoad", "disk", "gpu", "memory", "net"];

    /// What the answer to `path` passes on.
    pub(super) fn of(path: &str) -> Self {
        match path {
            _ if Self::OF_REQUESTS.contains(&path) => Self::OfRequests,
            _ if Self::OF_CABINET.contains(&path) => Self::OfCabinet,
            _ => Self::None,
        }
    }

    /// The field `name` of `row`, which stands under `holder`, where such words may be in it; none for any other field.
    pub(super) fn field(
        self,
        sight: &ViewerSight,
        holder: &str,
        row: &Map<String, Value>,
        name: &str,
        said: &Value,
    ) -> Option<Value> {
        match self {
            Self::None => None,
            Self::OfRequests => Self::of_request(sight, holder, row, name, said),
            Self::OfCabinet => (name == "error")
                .then(|| Value::from(CabinetRefusal::without_words(&Coerce::text(Some(said)), ViewerSight::MARK))),
        }
    }

    fn of_request(sight: &ViewerSight, holder: &str, row: &Map<String, Value>, name: &str, said: &Value) -> Option<Value> {
        match name {
            // Of an answer that counts requests it is a table by client.
            "summary" if said.is_object() => Some(sight.below(name, said)),
            // An incident whose request came with no error is told in the monitor's words: how long it took.
            "summary" if Coerce::text(row.get("error")).is_empty() => Some(ViewerSight::open(said)),
            "error" if Self::MEASURED.contains(&holder) => Some(ViewerSight::open(said)),
            "error" | "message" | "summary" | "upstreamErrorBody" | "body" if said.is_string() => {
                Some(if OwnRefusal::told_in(row) { ViewerSight::open(said) } else { ViewerSight::closed(said) })
            }
            // A client may write its key into the address it asks at and into a header of its own. The proxy keeps neither, and a row that has one all the
            // same is told without it.
            "path" if said.as_str().is_some_and(|path| path.contains('?')) => Some(ViewerSight::closed(said)),
            "headers" if holder == "item" => Some(ViewerSight::hidden(said)),
            "errorKind" => Some(Self::kind(said)),
            // The spending window names a failure by its kind.
            "kind" if row.contains_key("okSince") => Some(Self::kind(said)),
            "byKind" => Some(Self::counted(said)),
            _ => None,
        }
    }

    /// The kind of a refusal: told where it is the caravan's word, and hidden where another server named it.
    pub(super) fn kind(said: &Value) -> Value {
        match said.as_str() {
            Some(kind) if !OwnRefusal::names(kind) => ViewerSight::closed(said),
            _ => said.clone(),
        }
    }

    /// Refusals counted by kind: those another server named are one row.
    fn counted(said: &Value) -> Value {
        let mut kinds = Map::new();
        for (kind, count) in said.as_object().into_iter().flatten() {
            let kind = Self::kind(&Value::from(kind.as_str()));
            let row = kinds.entry(Coerce::text(Some(&kind))).or_insert_with(|| Value::from(0));
            *row = Value::from(Coerce::i64_or_zero(Some(row)) + Coerce::i64_or_zero(Some(count)));
        }
        Value::Object(kinds)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test")]
mod tests {
    use super::*;
    use crate::store::base::Document;
    use serde_json::json;

    fn seen(path: &str, answer: &Value) -> Value {
        ViewerSight::of(path, &Document::new()).unwrap().seen(answer)
    }

    /// `key` stands where a server repeats what it was given: in no spelling a list of keys knows, and cut anywhere.
    #[test]
    fn a_request_keeps_the_caravan_s_words_and_loses_every_one_of_another_server_s() {
        let journal = |row: Value| seen("/api/agent-proxy-logs", &json!({"rows": [row]}))["rows"][0].clone();
        for (row, told) in [
            (
                json!({"cloudHeaders": {"cookie": "key"}, "status": 503, "error": "timed out", "errorKind": "upstream_timeout",
                       "item": {"request": {"model": "m", "lastTextPreview": "key"}, "error": "timed out", "errorKind": "upstream_timeout"}}),
                json!({"status": 503, "error": "timed out", "errorKind": "upstream_timeout",
                       "item": {"request": {"model": "m"}, "error": "timed out", "errorKind": "upstream_timeout"}}),
            ),
            (
                json!({"error": "key provided: key", "errorKind": "invalid_api_key", "status": 401, "cloudAccountId": "a", "cloudModel": "m"}),
                json!({"error": "‹hidden›", "errorKind": "‹hidden›", "status": 401, "cloudAccountId": "a", "cloudModel": "m"}),
            ),
            (
                json!({"error": "Invalid token key", "errorKind": "http_401"}),
                json!({"error": "‹hidden›", "errorKind": "http_401"}),
            ),
            (json!({"error": "key", "event": "on_demand_failed"}), json!({"error": "‹hidden›", "event": "on_demand_failed"})),
            (
                json!({"event": "pool_retry", "reason": "status", "upstreamErrorBody": "{\"error\": \"no such key 'key'\"}"}),
                json!({"event": "pool_retry", "reason": "status", "upstreamErrorBody": "‹hidden›"}),
            ),
            (
                json!({"event": "pool_retry", "reason": "connect", "upstreamErrorBody": "Connection refused"}),
                json!({"event": "pool_retry", "reason": "connect", "upstreamErrorBody": "Connection refused"}),
            ),
            // The caravan's own words are read for a key in them all the same: the reason a request was stopped with is typed by a person.
            (
                json!({"error": "stop --api-key key", "errorKind": "stopped"}),
                json!({"error": "stop --api-key ‹hidden›", "errorKind": "stopped"}),
            ),
            (
                json!({"error": "", "errorKind": "", "upstreamErrorBody": null}),
                json!({"error": "", "errorKind": "", "upstreamErrorBody": null}),
            ),
        ] {
            assert_eq!(journal(row.clone()), told, "{row}");
        }
    }

    #[test]
    fn the_monitor_s_own_figures_say_why_they_are_not_known_and_an_output_loses_the_words_of_its_server() {
        let sample = |health: &str, code: &str| {
            json!({"latest": {"gpu": {"ok": false, "error": "no GPU here"}, "agentProxies": {"ok": true, "outputHealth": {
                       "cb:p": {"state": "error", "kind": "http 401", "message": health}, "mm:a": {"kind": "connect", "message": "refused"}}},
                       "correlatedActivity": {"recentRequests": [{"error": health, "ownWords": false}, {"error": "timed out", "ownWords": true}]}},
                   "incidents": [
                       {"kind": "failed", "summary": code, "error": health, "errorKind": null, "ownWords": false, "status": 401},
                       {"kind": "slow_request", "summary": "130s - 4 chunks", "error": "", "errorKind": null, "ownWords": null}]})
        };
        assert_eq!(
            seen("/api/system-monitor", &sample("Invalid token key", "Invalid token key")),
            sample("‹hidden›", "‹hidden›")
        );
    }

    #[test]
    fn a_failure_counted_by_its_kind_is_counted_still_where_another_server_named_the_kind() {
        let logs = json!({"summary": {"client-a": {"route": "A", "errors": 6, "byKind": {"key": 1, "invalid_api_key": 2, "stopped": 3}}}});
        let told = json!({"summary": {"client-a": {"route": "A", "errors": 6, "byKind": {"‹hidden›": 3, "stopped": 3}}}});
        assert_eq!(seen("/api/agent-proxy-logs", &logs), told);
        let spent = |words: &str, kind: &str| json!({"byAccount": {"a": [{"code": "HTTP 401", "count": 2, "error": words, "kind": kind, "okSince": 0}]}});
        assert_eq!(seen("/api/cloud-upstream-errors", &spent("key", "key")), spent("‹hidden›", "‹hidden›"));
        assert_eq!(
            seen("/api/cloud-upstream-errors", &spent("no step fits", "pool_unavailable")),
            spent("no step fits", "pool_unavailable")
        );
        let client = |reason: &str| json!({"proxies": [{"misses": {"items": [{"method": "POST", "path": "/v1", "status": 401, "reason": reason}], "more": 0}}]});
        assert_eq!(seen("/api/topology", &client("key")), client("‹hidden›"));
        assert_eq!(seen("/api/topology", &client("entry:no-pool")), client("entry:no-pool"));
    }

    #[test]
    fn a_provider_s_web_page_refuses_in_the_board_s_words_and_its_own_are_left_out() {
        for path in ["/api/cloud-accounts/cabinet-credits", "/api/cloud-accounts/qwen-night"] {
            let told = |words: &str| seen(path, &json!({"ok": true, "stale": true, "error": words}))["error"].clone();
            assert_eq!(told("QwenCloud refused the credits read: FAIL::key"), "QwenCloud refused the credits read: ‹hidden›");
            assert_eq!(told("QwenCloud did not answer: timed out"), "QwenCloud did not answer: timed out");
        }
    }
}
