//! Token-rate history, fed by the proxy's own records.

use super::client_ids::FormerPorts;
use super::config::ProxiesConfig;
use crate::app::App;
use files::AtomicFile;
use plumbing::log::Log;
use rules::{Coerce, PythonJson};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};

/// The history in memory: read once, written whole.
#[derive(Default)]
pub struct TokenHistoryMemory {
    rows: Mutex<Option<Vec<Value>>>,
}

/// The history of this controller.
pub struct TokenHistory<'app> {
    app: &'app App,
}

impl<'app> TokenHistory<'app> {
    const RECENT: usize = 2000;
    const RANGES: [(&'static str, i64); 3] = [("1h", 3600), ("12h", 12 * 3600), ("24h", 24 * 3600)];

    /// The history of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn load(&self) -> Vec<Value> {
        let raw = std::fs::read(&self.app.paths.token_history_file).ok();
        let said = raw.and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        // absent-ok: what is not a list is no samples.
        said.and_then(|said| said.as_array().cloned()).unwrap_or_default()
    }

    fn save(&self, rows: &mut Vec<Value>) {
        let cutoff = self.app.now() - self.app.paths.token_history_retention_sec as f64;
        // absent-ok: `h.get("t", 0)`: a row with no moment is older than any cutoff.
        rows.retain(|row| Coerce::float_or_zero(row.get("t")) >= cutoff);
        let most = usize::try_from(self.app.paths.token_history_max).unwrap_or(usize::MAX);
        let extra = rows.len().saturating_sub(most);
        rows.drain(..extra);
        let mut text = PythonJson::spaced_letters(&Value::Array(rows.clone()));
        text.push('\n');
        if let Err(error) = AtomicFile::write(&self.app.paths.token_history_file, text.as_bytes()) {
            Log::line(&format!("token history: not written: {error}"));
        }
    }

    fn usage_of(item: &Value) -> Option<&Value> {
        let of = |key: &str| {
            item.get(key).and_then(|part| part.get("usage")).filter(|usage| usage.is_object() && Coerce::truthy(Some(*usage)))
        };
        of("response").or_else(|| of("stream"))
    }

    /// Generation speed derived from a completed request's totals; `None` when it says none.
    fn usage_sample(item: &Value) -> Option<Value> {
        if !item.is_object() || Coerce::truthy(item.get("timings")) {
            return None;
        }
        let usage = Self::usage_of(item)?;
        let number = |from: &Value, keys: [&str; 2]| {
            let said = keys.iter().filter_map(|key| from.get(*key)).find(|said| Coerce::truthy(Some(*said)));
            said.map_or(Some(0.0), Coerce::float)
        };
        let eval_tokens = number(usage, ["completion_tokens", "completionTokens"])? as i64;
        let prompt_tokens = number(usage, ["prompt_tokens", "promptTokens"])? as i64;
        let total_ms = number(item, ["durationMs", "elapsedMs"])?;
        let first_byte_ms = number(item, ["firstByteMs", "firstByteMs"])?;
        let gen_ms = total_ms - first_byte_ms;
        if eval_tokens <= 0 || gen_ms <= 0.0 {
            return None;
        }
        Some(json!({
            "evalTokens": eval_tokens, "promptTokens": prompt_tokens, "genMs": gen_ms.round() as i64,
            "evalTps": Coerce::rounded(eval_tokens as f64 / (gen_ms / 1000.0), 1),
        }))
    }

    fn row_of(&self, item: &Value, recent: &BTreeSet<String>) -> Option<Value> {
        let timed = item.get("timings").filter(|timings| timings.is_object() && Coerce::truthy(Some(*timings)));
        let derived = if timed.is_some() { None } else { Self::usage_sample(item) };
        let at_timed = |key: &str| timed.and_then(|timed| timed.get(key));
        // absent-ok: `float(tm.get(key) or 0)`: what the timings do not state took nothing.
        let measure = |key: &str| at_timed(key).and_then(Coerce::float).unwrap_or(0.0);
        // absent-ok: a derived row holds every field this reads: `usage_sample` wrote them.
        let derived_at = |key: &str| derived.as_ref().and_then(|row| row.get(key)).and_then(Value::as_f64).unwrap_or(0.0);
        let eval_tokens = if timed.is_some() { measure("predicted_n") as i64 } else { derived_at("evalTokens") as i64 };
        if eval_tokens <= 0 {
            return None;
        }
        let finished = item.get("finishedAt").filter(|at| Coerce::truthy(Some(*at)));
        let id = Coerce::text(item.get("id"));
        let eval_tps = if timed.is_some() {
            Coerce::str_of(at_timed("predicted_per_second"))
        } else {
            Coerce::str_of(derived.as_ref().and_then(|row| row.get("evalTps")))
        };
        let sig = if id.is_empty() {
            format!(
                "{}:{eval_tokens}:{eval_tps}",
                item.get("finishedAt").map_or_else(|| "None".to_string(), |at| Coerce::str_of(Some(at)))
            )
        } else {
            id
        };
        if recent.contains(&sig) {
            return None;
        }
        let finishes =
            |key: &str| item.get(key).and_then(|part| part.get("finishReasons")).filter(|said| Coerce::truthy(Some(*said)));
        let finish = finishes("response").or_else(|| finishes("stream")).and_then(Value::as_array).and_then(|rows| rows.first());
        let moment = finished.and_then(Coerce::int).unwrap_or_else(|| self.app.now_whole());
        let client = item.get("client").filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!(""));
        let route = item.get("route").filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!(""));
        Some(json!({
            "t": moment,
            "sig": sig,
            "client": client,
            "routeId": Coerce::text(item.get("routeId")),
            "route": route,
            "model": Coerce::text(item.get("model")),
            "promptTps": if timed.is_some() { json!(Coerce::rounded(measure("prompt_per_second"), 1)) } else { json!(0) },
            "evalTps": if timed.is_some() { json!(Coerce::rounded(measure("predicted_per_second"), 1)) } else { json!(derived_at("evalTps")) },
            "promptTokens": if timed.is_some() { measure("prompt_n") as i64 } else { derived_at("promptTokens") as i64 },
            "evalTokens": eval_tokens,
            "promptMs": if timed.is_some() { measure("prompt_ms").round() as i64 } else { 0 },
            "genMs": if timed.is_some() { measure("predicted_ms").round() as i64 } else { derived_at("genMs") as i64 },
            // absent-ok: the record states no first byte when none came (`Facts::first_byte_ms`); the row says none, not 0 ms.
            "ttftMs": item.get("firstByteMs").filter(|at| Coerce::truthy(Some(*at))).and_then(Coerce::int),
            "cacheTokens": if timed.is_some() { measure("cache_n") as i64 } else { 0 },
            "finish": finish.map_or_else(String::new, |word| Coerce::str_of(Some(word))),
            "source": if timed.is_some() { "timings" } else { "usage" },
        }))
    }

    /// One entry per completed proxy request of the sample, attributed to its client by the record's id.
    pub fn record(&self, sample: &Value) {
        let agents = sample.get("agentProxies").and_then(|proxies| proxies.get("agents")).and_then(Value::as_object);
        let mut items: Vec<&Value> = Vec::new();
        for row in agents.into_iter().flatten().map(|(_, row)| row) {
            for item in row.get("recent").and_then(Value::as_array).into_iter().flatten() {
                let timed = item.get("timings").is_some_and(|timings| timings.is_object() && Coerce::truthy(Some(timings)));
                if item.is_object() && (timed || Self::usage_sample(item).is_some()) {
                    items.push(item);
                }
            }
        }
        if items.is_empty() {
            return;
        }
        let mut held = self.app.token_history.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let rows = held.get_or_insert_with(|| self.load());
        let tail = rows.len().saturating_sub(Self::RECENT);
        let mut recent: BTreeSet<String> = rows.iter().skip(tail).map(|row| Coerce::text(row.get("sig"))).collect();
        let mut changed = false;
        for item in items {
            if let Some(row) = self.row_of(item, &recent) {
                recent.insert(Coerce::text(row.get("sig")));
                rows.push(row);
                changed = true;
            }
        }
        if changed {
            self.save(rows);
        }
    }

    /// The rows a query names, over a range: of one client of the entry (`route_id`), or of one sender's address. One rule
    /// for the samples and for the per-model picture, so the two never disagree about whose rows these are. A row written
    /// before 2026-11-07 names its client by the number it had then, and is that client's still.
    fn rows_in(&self, client: &str, range: &str, route_id: Option<&str>) -> (Vec<Value>, FormerPorts) {
        let mut rows = {
            let mut held = self.app.token_history.rows.lock().unwrap_or_else(PoisonError::into_inner);
            held.get_or_insert_with(|| self.load()).clone()
        };
        let former = FormerPorts::of(&ProxiesConfig::of(self.app).read_payload());
        if let Some(route_id) = route_id {
            rows.retain(|row| former.client_of(row).as_deref() == Some(route_id));
        } else if !client.is_empty() {
            rows.retain(|row| row.get("client").and_then(Value::as_str) == Some(client));
        }
        if let Some((_, span)) = Self::RANGES.iter().find(|(name, _)| *name == range) {
            let cutoff = self.app.now() - *span as f64;
            // absent-ok: `h.get("t", 0)`: a row with no moment is older than any cutoff.
            rows.retain(|row| Coerce::float_or_zero(row.get("t")) >= cutoff);
        }
        (rows, former)
    }

    /// The rows of one client of the entry (`route_id`), or of one sender's address, over a range.
    pub fn query(&self, client: &str, range: &str, route_id: Option<&str>) -> Value {
        let (rows, former) = self.rows_in(client, range, route_id);
        let shown: Vec<Value> = rows
            .iter()
            .map(|row| {
                let or = |key: &str, otherwise: Value| row.get(key).cloned().unwrap_or(otherwise);
                json!({
                    "t": row.get("t"), "promptTps": or("promptTps", json!(0)), "evalTps": or("evalTps", json!(0)),
                    "promptTokens": or("promptTokens", json!(0)), "evalTokens": or("evalTokens", json!(0)),
                    "promptMs": or("promptMs", json!(0)), "genMs": or("genMs", json!(0)),
                    // absent-ok: a row written before 2026-11-12 names no model and no first byte: each is said as none, not invented.
                    "ttftMs": or("ttftMs", json!(Value::Null)), "model": or("model", json!("")),
                    "cacheTokens": or("cacheTokens", json!(0)), "finish": or("finish", json!("")),
                    // absent-ok: a row of no client of the entry is said with no id.
                    "routeId": former.client_of(row).unwrap_or_default(), "route": or("route", json!("")), "client": or("client", json!("")),
                })
            })
            .collect();
        Value::Array(shown)
    }

    /// The speed of each model the rows name, over the same range (issue #30): the median of the measured speeds and of the
    /// first bytes, with the requests and the generated tokens behind them. A model no row measured says nothing — a zero
    /// drawn as its speed would read as a model that answers nothing.
    pub fn by_model(&self, client: &str, range: &str, route_id: Option<&str>) -> Value {
        let (rows, _) = self.rows_in(client, range, route_id);
        let mut models: BTreeMap<String, ModelSpeeds> = BTreeMap::new();
        for row in &rows {
            let model = Coerce::text(row.get("model"));
            // absent-ok: a row of no model (one written before 2026-11-12) is no model's measure.
            if model.is_empty() {
                continue;
            }
            let speeds = models.entry(model).or_default();
            speeds.requests += 1;
            speeds.eval_tokens += Coerce::i64_or_zero(row.get("evalTokens"));
            let tps = Coerce::float_or_zero(row.get("evalTps"));
            if tps > 0.0 {
                speeds.eval_tps.push(tps);
            }
            let ttft = Coerce::float_or_zero(row.get("ttftMs"));
            if ttft > 0.0 {
                speeds.ttft_ms.push(ttft);
            }
        }
        let shown: Vec<Value> = models
            .into_iter()
            .filter(|(_, speeds)| !speeds.eval_tps.is_empty())
            .map(|(model, speeds)| speeds.row(&model))
            .collect();
        Value::Array(shown)
    }
}

/// What one model's rows add up to: the speeds and first bytes measured, and the totals behind them.
#[derive(Default)]
struct ModelSpeeds {
    requests: i64,
    eval_tokens: i64,
    eval_tps: Vec<f64>,
    ttft_ms: Vec<f64>,
}

impl ModelSpeeds {
    /// The model's line: medians of what was measured, never a zero for what was not.
    fn row(&self, model: &str) -> Value {
        json!({
            "model": model,
            "requests": self.requests,
            "evalTps": Coerce::rounded(Self::median(&self.eval_tps), 1),
            // absent-ok: no first byte measured: the line says none, not 0 ms.
            "ttftMs": if self.ttft_ms.is_empty() { Value::Null } else { json!(Self::median(&self.ttft_ms).round() as i64) },
            "evalTokens": self.eval_tokens,
        })
    }

    /// The middle value, the mean of the two middle ones for an even count. A pure rule of figures with no state, so it
    /// stands as a function of the impl; the callers hold only measured values, and none has no median.
    fn median(values: &[f64]) -> f64 {
        if values.is_empty() {
            // absent-ok: nothing measured has no median; the caller says none rather than draw this.
            return 0.0;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let mid = sorted.len() / 2;
        // absent-ok: the middle of a non-empty list is within it.
        let middle = sorted.get(mid).copied().unwrap_or(0.0);
        // absent-ok: the one before the middle is within it too; an odd count does not read it.
        let before = sorted.get(mid.saturating_sub(1)).copied().unwrap_or(0.0);
        if sorted.len() % 2 == 1 { middle } else { (before + middle) / 2.0 }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use std::sync::Arc;

    #[test]
    fn speed_is_derived_from_a_request_s_totals() {
        let item = json!({"durationMs": 2000, "firstByteMs": 1000, "response": {"usage": {"completion_tokens": 50, "prompt_tokens": 7}}});
        assert_eq!(
            TokenHistory::usage_sample(&item).unwrap(),
            json!({"evalTokens": 50, "promptTokens": 7, "genMs": 1000, "evalTps": 50.0})
        );
        assert!(TokenHistory::usage_sample(&json!({"timings": {"x": 1}})).is_none());
        assert!(TokenHistory::usage_sample(&json!({"response": {"usage": {"completion_tokens": 0}}})).is_none());
        // negative: a generation window of zero is no speed — the whole answer came with its first byte.
        assert!(
            TokenHistory::usage_sample(&json!({"durationMs": 1000, "firstByteMs": 1000,
            "response": {"usage": {"completion_tokens": 50}}}))
            .is_none()
        );
    }

    fn stand(name: &str) -> (TestFolder, Arc<HandClock>, Arc<App>) {
        let folder = TestFolder::new(&format!("token-history-{name}"));
        let clock = HandClock::at(10_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        (folder, clock, app)
    }

    fn sample(items: Value) -> Value {
        json!({"agentProxies": {"agents": {"a": {"recent": items}}}})
    }

    fn usage_row(id: &str, model: &str, tokens: i64, gen_ms: i64, first_byte: Value) -> Value {
        let total = gen_ms + first_byte.as_i64().unwrap_or(0);
        json!({"id": id, "model": model, "finishedAt": 9990, "durationMs": total, "firstByteMs": first_byte,
            "response": {"usage": {"completion_tokens": tokens, "prompt_tokens": 5}}})
    }

    #[test]
    fn a_row_carries_the_model_and_the_first_byte_the_record_stated() {
        let (_folder, _clock, app) = stand("carry");
        let history = TokenHistory::of(&app);
        history.record(&sample(json!([
            usage_row("u1", "gpt-x", 50, 1000, json!(1000)),
            {"id": "t1", "model": "qwen", "finishedAt": 9991, "firstByteMs": 120,
             "timings": {"predicted_n": 40, "predicted_per_second": 33.3, "predicted_ms": 1200}},
            usage_row("u2", "gpt-x", 10, 900, Value::Null),
        ])));
        let rows = history.query("", "all", None);
        let rows = rows.as_array().unwrap();
        assert_eq!(
            (rows[0]["model"].clone(), rows[0]["ttftMs"].clone(), rows[0]["evalTps"].clone()),
            (json!("gpt-x"), json!(1000), json!(50.0))
        );
        assert_eq!(
            (rows[1]["model"].clone(), rows[1]["ttftMs"].clone(), rows[1]["evalTps"].clone()),
            (json!("qwen"), json!(120), json!(33.3))
        );
        // absent-ok: no first byte came — the row says none, and the generation window is the whole answer.
        assert_eq!((rows[2]["ttftMs"].clone(), rows[2]["genMs"].clone()), (Value::Null, json!(900)));
    }

    #[test]
    fn a_row_written_before_the_model_and_the_first_byte_reads_as_absent() {
        let (_folder, _clock, app) = stand("old-rows");
        let old = json!([{"t": 9990, "sig": "old1", "client": "c", "routeId": "client-a", "evalTps": 10.0, "evalTokens": 20, "genMs": 2000}]);
        std::fs::write(&app.paths.token_history_file, serde_json::to_vec(&old).unwrap()).unwrap();
        let history = TokenHistory::of(&app);
        let rows = history.query("", "all", None);
        assert_eq!((rows[0]["model"].clone(), rows[0]["ttftMs"].clone()), (json!(""), Value::Null));
        // negative: a row of no model is no model's measure — the per-model picture says nothing.
        assert_eq!(history.by_model("", "all", None), json!([]));
    }

    #[test]
    fn the_per_model_picture_is_the_median_of_what_was_measured() {
        let (_folder, _clock, app) = stand("median");
        let history = TokenHistory::of(&app);
        history.record(&sample(json!([
            usage_row("a1", "gpt-x", 10, 1000, json!(100)),
            usage_row("a2", "gpt-x", 20, 1000, json!(300)),
            usage_row("a3", "gpt-x", 30, 1000, json!(200)),
            usage_row("b1", "gpt-y", 10, 1000, json!(400)),
            usage_row("b2", "gpt-y", 10, 1000, json!(600)),
            // negative: a speed of zero is no measure — its model says nothing at all.
            {"id": "z1", "model": "silent", "finishedAt": 9992, "timings": {"predicted_n": 5, "predicted_per_second": 0}},
            // A measured speed with no first byte: the model stands, its ttft is none.
            usage_row("c1", "no-ttft", 10, 1000, Value::Null),
        ])));
        assert_eq!(
            history.by_model("", "all", None),
            json!([
                {"model": "gpt-x", "requests": 3, "evalTps": 20.0, "ttftMs": 200, "evalTokens": 60},
                {"model": "gpt-y", "requests": 2, "evalTps": 10.0, "ttftMs": 500, "evalTokens": 20},
                {"model": "no-ttft", "requests": 1, "evalTps": 10.0, "ttftMs": Value::Null, "evalTokens": 10},
            ])
        );
        assert_eq!(ModelSpeeds::median(&[]), 0.0);
        assert_eq!(ModelSpeeds::median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(ModelSpeeds::median(&[4.0, 1.0]), 2.5);
    }

    #[test]
    fn the_per_model_picture_keeps_the_range_and_the_client_of_the_samples() {
        let (_folder, _clock, app) = stand("range");
        let history = TokenHistory::of(&app);
        let mut old = usage_row("o1", "gpt-x", 10, 1000, json!(100));
        old["finishedAt"] = json!(1000); // older than an hour before the clock's 10_000
        let mut other = usage_row("n1", "gpt-x", 10, 1000, json!(100));
        other["routeId"] = json!("client-b");
        history.record(&sample(json!([usage_row("a1", "gpt-x", 10, 1000, json!(100)), old, other])));
        assert_eq!(
            history.by_model("", "1h", None),
            json!([{"model": "gpt-x", "requests": 2, "evalTps": 10.0, "ttftMs": 100, "evalTokens": 20}])
        );
        assert_eq!(history.by_model("", "all", None)[0]["requests"], json!(3));
        assert_eq!(
            history.by_model("", "all", Some("client-b")),
            json!([{"model": "gpt-x", "requests": 1, "evalTps": 10.0, "ttftMs": 100, "evalTokens": 10}])
        );
        // negative: nothing kept at all — no models, not a zero.
        let (_folder2, _clock2, empty) = stand("empty");
        assert_eq!(TokenHistory::of(&empty).by_model("", "all", None), json!([]));
    }
}
