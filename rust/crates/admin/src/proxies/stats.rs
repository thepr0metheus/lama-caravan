//! Readers over the proxy's artifacts: its state file and its journal.

use super::client_ids::FormerPorts;
use crate::app::App;
use crate::cloud::spend::JournalDays;
use crate::common::entry::EntryDoor;
use os::LocalTime;
use regex::Regex;
use rules::{AppError, Coerce, OwnRefusal};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::sync::{Mutex, PoisonError};

mod logs;

/// Where a request of the journal went, as far as its record can say (issue #126). A machine's leg says its model's address, and so
/// does an engine's or a cell's of before; a provider's leg, a pool's own answer and a request refused before any row say none, and
/// the proxy names all of them `cloud`. What a proxy before issue #126 wrote there was its client's record's address, the
/// controller's made-up 127.0.0.1:8080: it is not read as where the request went, on the monitor or in the journal's thirty days.
pub struct RecordPlace;

impl RecordPlace {
    /// The fields of an address on a record.
    const FIELDS: [&'static str; 3] = ["upstream", "upstreamHost", "upstreamPort"];

    /// Whether a record whose leg is of `kind` names no address of its own.
    fn names_none(kind: Option<&str>) -> bool {
        kind == Some("cloud")
    }

    /// The journal's record as one of now says it: the address an older proxy wrote on a leg that had none, taken off.
    pub fn forget_made_up(item: &mut Value) {
        if !Self::names_none(item.get("upstreamType").and_then(Value::as_str)) {
            return;
        }
        if let Value::Object(fields) = item {
            for key in Self::FIELDS {
                if let Some(said) = fields.get_mut(key) {
                    *said = Value::Null;
                }
            }
        }
    }
}

/// One day of the journal, read once: today's file only for the bytes added since. A row names its client by its record's id; one
/// written before 2026-11-07, by the number the client had then: both are kept as written, and the numbers are read through
/// `FormerPorts` when they are asked for.
#[derive(Clone, Default)]
struct DaySeen {
    size: u64,
    ids: BTreeMap<String, i64>,
    ports: BTreeMap<i64, i64>,
    embeddings: i64,
}

/// What the journal's days said.
pub struct StatsMemory {
    seen: Mutex<BTreeMap<String, DaySeen>>,
    route_id: Regex,
    port: Regex,
    time: Regex,
    status: Regex,
    embed: Regex,
}

impl StatsMemory {
    /// The empty memory.
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            seen: Mutex::new(BTreeMap::new()),
            route_id: Regex::new(r#""routeId":"([^"]+)""#)?,
            port: Regex::new(r#""port":(\d+)"#)?,
            time: Regex::new(r#""time":(\d+)"#)?,
            status: Regex::new(r#""status":(\d{3})"#)?,
            embed: Regex::new(r#""path":"[^"]*/embeddings/?""#)?,
        })
    }

    fn first_number(pattern: &Regex, line: &str) -> Option<i64> {
        pattern.captures(line)?.get(1)?.as_str().parse().ok()
    }

    fn read_line(&self, line: &str, day: &mut DaySeen) {
        if !line.contains("\"event\":\"finished\"") {
            return;
        }
        let Some(when) = Self::first_number(&self.time, line) else {
            return;
        };
        if self.embed.is_match(line) && when > day.embeddings {
            day.embeddings = when;
        }
        let good = self.status.captures(line).and_then(|found| found.get(1)).is_some_and(|code| code.as_str().starts_with('2'));
        if !good {
            return;
        }
        let id = self.route_id.captures(line).and_then(|found| found.get(1)).map(|id| id.as_str().to_string());
        if let Some(id) = id {
            let seen = day.ids.entry(id).or_insert(0);
            *seen = (*seen).max(when);
        } else if let Some(port) = Self::first_number(&self.port, line) {
            let seen = day.ports.entry(port).or_insert(0);
            *seen = (*seen).max(when);
        }
    }
}

/// The readers of this controller.
pub struct ProxyStats<'app> {
    app: &'app App,
}

impl<'app> ProxyStats<'app> {
    /// The readers of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn usage_tokens(item: &Value) -> i64 {
        let usage_of = |key: &str| {
            item.get(key).and_then(|part| part.get("usage")).filter(|usage| usage.is_object() && Coerce::truthy(Some(*usage)))
        };
        let usage = usage_of("response").or_else(|| usage_of("stream"));
        let at = |key: &str| usage.and_then(|usage| usage.get(key)).filter(|said| Coerce::truthy(Some(*said)));
        // absent-ok: `int(... or 0)`: a request that says no tokens counted none.
        at("total_tokens").or_else(|| at("totalTokens")).and_then(Coerce::int).unwrap_or(0)
    }

    fn item_exit(
        kind: Option<&Value>,
        provider: Option<&Value>,
        host: Option<&Value>,
        port: Option<&Value>,
        upstream: &str,
    ) -> String {
        let kind = kind.and_then(Value::as_str);
        if kind == Some("cloud") {
            return Coerce::stripped(provider);
        }
        if matches!(kind, Some("llama" | "engine")) && Coerce::truthy(host) && Coerce::truthy(port) {
            return format!("{}:{}", Coerce::str_of(host), Coerce::str_of(port));
        }
        if kind == Some("machine") && upstream.contains('/') {
            return upstream.to_string();
        }
        String::new()
    }

    /// The host and the port an item says, or what its upstream's address says for the ones it does not.
    fn upstream_place(host: Option<&Value>, port: Option<&Value>, upstream: &str) -> (Option<Value>, Option<Value>) {
        let (mut host, mut port) = (host.cloned(), port.cloned());
        if !upstream.is_empty() && (host.is_none() || port.is_none()) {
            let bare = upstream.strip_prefix("http://").or_else(|| upstream.strip_prefix("https://")).unwrap_or(upstream);
            let host_port = bare.split('/').next().unwrap_or(bare);
            if let Some((name, number)) = host_port.rsplit_once(':') {
                host = Some(json!(name));
                if let Ok(number) = number.parse::<i64>() {
                    port = Some(json!(number));
                }
            }
        }
        (host, port)
    }

    /// One request of the proxy's state, as the board's monitor shows it.
    pub fn summarize_item(label: &str, row: &Value, item: &Value, state: &str) -> Value {
        let said = |key: &str| item.get(key).filter(|value| Coerce::truthy(Some(*value)));
        let either = |key: &str| said(key).or_else(|| row.get(key).filter(|value| Coerce::truthy(Some(*value))));
        let route_id = either("routeId");
        // What the record or its route says the request went to. Nothing said stays nothing: read as "llama", a request of unknown
        // way was blamed on llama.cpp's prompt processing when it was slow (issue #77, `IncidentCause`).
        let kind = either("upstreamType").map_or(Value::Null, |said| json!(Coerce::str_of(Some(said))));
        let nowhere = RecordPlace::names_none(kind.as_str());
        let upstream = either("upstream").filter(|_| !nowhere).cloned().unwrap_or_else(|| json!(""));
        let upstream_text = Coerce::str_of(Some(&upstream));
        let (host, upstream_port) =
            if nowhere { (None, None) } else { Self::upstream_place(said("upstreamHost"), said("upstreamPort"), &upstream_text) };
        let duration = said("durationMs").or_else(|| said("elapsedMs"));
        let elapsed = said("elapsedMs").or_else(|| said("durationMs"));
        let object = |key: &str| item.get(key).filter(|value| value.is_object()).cloned().unwrap_or_else(|| json!({}));
        let word = |key: &str, otherwise: Value| said(key).cloned().unwrap_or(otherwise);
        let id = said("id").cloned().unwrap_or_else(|| {
            let moment = said("startedAt").or_else(|| said("finishedAt")).map_or_else(String::new, |at| Coerce::str_of(Some(at)));
            json!(format!("{label}:{}:{moment}", route_id.map_or_else(|| "None".to_string(), |id| Coerce::str_of(Some(id)))))
        });
        let mut shown = json!({
            "id": id,
            "state": state,
            "label": label,
            "routeId": route_id,
            "upstream": upstream,
            // absent-ok: an address nothing said is null — unknown, never 127.0.0.1:8080 (issue #126).
            "upstreamHost": host.filter(|said| Coerce::truthy(Some(said))).unwrap_or(Value::Null),
            // absent-ok: as above, a port nothing said.
            "upstreamPort": upstream_port.filter(|said| Coerce::truthy(Some(said))).unwrap_or(Value::Null),
            "upstreamType": kind,
            "providerId": either("providerId").map_or_else(String::new, |said| Coerce::str_of(Some(said))),
            "exit": Self::item_exit(item.get("upstreamType"), item.get("providerId"), said("upstreamHost"), said("upstreamPort"), &upstream_text),
            "client": word("client", json!("")),
            "method": word("method", json!("POST")),
            "path": word("path", json!("")),
            "status": item.get("status"),
            "phase": word("phase", json!(state)),
            "startedAt": item.get("startedAt"),
            "finishedAt": item.get("finishedAt"),
            "durationMs": duration,
            "elapsedMs": elapsed,
            "bytes": word("bytes", json!(0)),
            "chunks": word("chunks", json!(0)),
            "firstByteMs": item.get("firstByteMs"),
            "request": object("request"),
            "response": object("response"),
            "stream": object("stream"),
            "error": word("error", json!("")),
            "usageTokens": Self::usage_tokens(item),
        });
        // The monitor tells no kind of a refusal, so whose its words are is said beside them, for an account that may not read another server's (#772).
        if let (Some(_), Some(fields)) = (said("error"), item.as_object()) {
            Coerce::put(&mut shown, OwnRefusal::MARK, json!(OwnRefusal::told_in(fields)));
        }
        shown
    }

    /// Whether any client still has a request queued or running.
    pub fn has_active(state: &Value) -> bool {
        state.get("agents").and_then(Value::as_object).into_iter().flatten().any(|(_, row)| Coerce::truthy(row.get("active")))
    }

    /// The proxy's state as the admin hands it on: its routes without their keys.
    pub fn sample(&self) -> Value {
        let path = &self.app.paths.agent_proxy_state_file;
        if !path.exists() {
            return json!({"ok": false, "error": "agent proxy state missing", "agents": {}});
        }
        let read = std::fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).map_err(|error| error.to_string()));
        let mut payload = match read {
            Ok(payload) if payload.is_object() => payload,
            Ok(_) => return json!({"ok": false, "error": "'list' object does not support item assignment", "agents": {}}),
            Err(error) => return json!({"ok": false, "error": error, "agents": {}}),
        };
        Coerce::put(&mut payload, "ok", json!(true));
        if let Some(routes) = payload.get("routes").and_then(Value::as_array) {
            let public: Vec<Value> = routes.iter().filter(|route| route.is_object()).map(EntryDoor::public_route).collect();
            Coerce::put(&mut payload, "routes", Value::Array(public));
        }
        payload
    }

    fn day_seen(&self, day: &str) -> Option<DaySeen> {
        let path = JournalDays::file(self.app, day);
        let size = std::fs::metadata(&path).ok()?.len();
        let memory = &self.app.stats;
        let cached = memory.seen.lock().unwrap_or_else(PoisonError::into_inner).get(day).cloned();
        if let Some(cached) = cached.as_ref().filter(|cached| cached.size == size) {
            return Some(cached.clone());
        }
        // absent-ok: nothing kept for this day: it is read from its start.
        let mut seen = cached.unwrap_or_default();
        let start = if seen.size <= size { seen.size } else { 0 };
        if start == 0 {
            seen = DaySeen::default();
        }
        let mut file = std::fs::File::open(&path).ok()?;
        file.seek(SeekFrom::Start(start)).ok()?;
        for line in BufReader::new(file).split(b'\n') {
            memory.read_line(&String::from_utf8_lossy(&line.ok()?), &mut seen);
        }
        seen.size = size;
        memory.seen.lock().unwrap_or_else(PoisonError::into_inner).insert(day.to_string(), seen.clone());
        Some(seen)
    }

    /// When a client last asked for embeddings over recent days; 0 for not at all.
    pub fn embeddings_last_called(&self, days: i64) -> i64 {
        let days = days.max(1);
        let cutoff = self.app.now() - (days * 86400) as f64;
        let last = self
            .log_dates()
            .iter()
            .take(days as usize)
            .filter_map(|day| self.day_seen(day))
            .map(|day| day.embeddings)
            .max()
            // absent-ok: no days read is no call heard.
            .unwrap_or(0);
        if last as f64 >= cutoff { last } else { 0 }
    }

    /// `{client id: when it last answered well}`, over recent days; a row of the old numbers counts for the client it became.
    pub fn clients_last_seen(&self, days: i64, former: &FormerPorts) -> BTreeMap<String, i64> {
        let days = days.max(1);
        let cutoff = self.app.now() - (days * 86400) as f64;
        let mut out: BTreeMap<String, i64> = BTreeMap::new();
        let mut note = |id: String, when: i64| {
            let seen = out.entry(id).or_insert(0);
            *seen = (*seen).max(when);
        };
        for day in self.log_dates().iter().take(days as usize) {
            // absent-ok: a day with no journal saw no client.
            let seen = self.day_seen(day).unwrap_or_default();
            for (id, when) in seen.ids {
                note(id, when);
            }
            for (port, when) in seen.ports {
                if let Some(id) = former.id_of(port) {
                    note(id.to_string(), when);
                }
            }
        }
        out.retain(|_, when| *when as f64 >= cutoff);
        out
    }
}

/// What the journal's page asks for.
#[derive(Default)]
pub struct LogQuery {
    /// The day; the newest, when empty.
    pub date: String,
    /// How many rows, from the end.
    pub limit: String,
    /// Comma-separated events.
    pub event: String,
    /// One client, by its record's id; `None` for every client.
    pub route_id: Option<String>,
    /// A part of a route's name.
    pub route: String,
    /// One client's address.
    pub client: String,
    /// Only the failures.
    pub errors: bool,
    /// Without what the state said beside each row.
    pub slim: bool,
    /// Counts per client in place of rows.
    pub summary: bool,
    /// The last minutes only.
    pub since: String,
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exit_is_named_by_what_it_reached() {
        let exit = |kind: &str, host: Option<Value>, port: Option<Value>, upstream: &str| {
            ProxyStats::item_exit(Some(&json!(kind)), Some(&json!(" pool ")), host.as_ref(), port.as_ref(), upstream)
        };
        assert_eq!(exit("cloud", None, None, ""), "pool");
        assert_eq!(exit("llama", Some(json!("h")), Some(json!(1)), ""), "h:1");
        assert_eq!(exit("machine", None, None, "h/m"), "h/m");
        assert_eq!(exit("llama", None, None, ""), "");
    }

    #[test]
    fn a_request_has_one_shape_on_the_monitor() {
        let row = json!({"port": 9, "upstream": "http://h:7/v1", "upstreamType": "engine", "providerId": "p"});
        let shown =
            ProxyStats::summarize_item("l", &row, &json!({"id": "x", "response": {"usage": {"total_tokens": 5}}}), "active");
        assert_eq!(shown["upstreamHost"], "h");
        assert_eq!(shown["upstreamPort"], 7);
        assert_eq!(shown["upstreamType"], "engine");
        assert_eq!(shown["usageTokens"], 5);
        assert_eq!(shown["phase"], "active");
        let shown = ProxyStats::summarize_item("l", &json!({}), &json!({"startedAt": 3}), "done");
        assert_eq!(shown["id"], "l:None:3");
        assert_eq!(
            (shown["upstreamHost"].clone(), shown["upstreamPort"].clone()),
            (Value::Null, Value::Null),
            "issue #126: an address nothing says is unknown, not 127.0.0.1:8080"
        );
        assert_eq!(
            shown["upstreamType"],
            Value::Null,
            "negative: neither the record nor its route says where it went: no type made up"
        );
        let own = ProxyStats::summarize_item("l", &json!({"upstreamType": "cloud"}), &json!({"upstreamType": "machine"}), "done");
        assert_eq!(own["upstreamType"], "machine", "the record's own word before its route's");
        let older =
            json!({"upstream": "127.0.0.1:8080", "upstreamHost": "127.0.0.1", "upstreamPort": 8080, "upstreamType": "cloud"});
        let cloud = ProxyStats::summarize_item("l", &json!({}), &older, "done");
        assert_eq!(
            (cloud["upstream"].clone(), cloud["upstreamHost"].clone(), cloud["upstreamPort"].clone()),
            (json!(""), Value::Null, Value::Null),
            "a provider's leg an older proxy wrote with its client's 127.0.0.1:8080 names no address"
        );
        let leg = json!({"upstream": "h:7/m", "upstreamHost": "h", "upstreamPort": 7, "upstreamType": "machine"});
        let machine = ProxyStats::summarize_item("l", &json!({"upstreamType": "cloud"}), &leg, "done");
        assert_eq!(
            (machine["upstream"].clone(), machine["upstreamPort"].clone()),
            (json!("h:7/m"), json!(7)),
            "negative: a machine's leg keeps the address it went to"
        );
    }

    #[test]
    fn an_older_journal_row_of_a_provider_s_leg_loses_its_client_s_address() {
        let mut row = json!({"upstream": "127.0.0.1:8080", "upstreamHost": "127.0.0.1", "upstreamPort": 8080, "upstreamType": "cloud", "status": 200});
        RecordPlace::forget_made_up(&mut row);
        assert_eq!(
            row,
            json!({"upstream": null, "upstreamHost": null, "upstreamPort": null, "upstreamType": "cloud", "status": 200}),
            "issue #126: the address is taken off and nothing else moves"
        );
        let mut leg = json!({"upstream": "h:7/m", "upstreamHost": "h", "upstreamPort": 7, "upstreamType": "machine"});
        let before = leg.clone();
        RecordPlace::forget_made_up(&mut leg);
        assert_eq!(leg, before, "negative: a machine's leg keeps it");
        let mut bare = json!({"upstreamType": "cloud"});
        RecordPlace::forget_made_up(&mut bare);
        assert_eq!(bare, json!({"upstreamType": "cloud"}), "and a record that said none is given no field");
    }

    #[test]
    fn a_journal_file_is_named_by_its_day() {
        assert!(ProxyStats::is_day("2026-11-01"));
        assert!(!ProxyStats::is_day("2026-1-01"));
        assert!(!ProxyStats::is_day("2026_11_01"));
    }
}
