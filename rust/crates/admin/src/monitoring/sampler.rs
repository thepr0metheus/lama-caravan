//! The monitor's samples, kept for the charts.

use super::activity::Activity;
use super::history_file::HistoryFile;
use super::incidents::IncidentLog;
use super::machine::{CpuTimes, MachineState};
use crate::app::App;
use crate::monitoring::token_counters::TokenCounters;
use crate::proxies::stats::ProxyStats;
use crate::proxies::token_history::TokenHistory;
use files::AtomicFile;
use plumbing::Ticking;
use rules::{AppError, Coerce, OwnRefusal};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The history, and what the next sample is measured from.
#[derive(Default)]
pub struct MonitorMemory {
    held: Mutex<MonitorBook>,
}

#[derive(Default)]
struct MonitorBook {
    history: VecDeque<Value>,
    latest_full: Option<Value>,
    last_cpu: Option<CpuTimes>,
    last_disk: Option<Value>,
    last_net: Option<Value>,
    last_persist: f64,
}

/// The monitor of this controller.
pub struct MonitorSampler<'app> {
    app: &'app App,
}

impl<'app> MonitorSampler<'app> {
    const SLIM_ITEM_FIELDS: [&'static str; 25] = [
        "id",
        "label",
        "port",
        "state",
        "phase",
        "isCloud",
        "client",
        "method",
        "path",
        "status",
        "startedAt",
        "finishedAt",
        "durationMs",
        "elapsedMs",
        "firstByteMs",
        "error",
        "errorKind",
        OwnRefusal::MARK,
        "queuedMs",
        "upstream",
        "upstreamHost",
        "upstreamPort",
        "upstreamType",
        "providerId",
        "chain",
    ];
    const SLIM_SAMPLE_FIELDS: [&'static str; 7] = ["time", "cpuLoad", "cpu", "memory", "disk", "net", "gpu"];

    /// The monitor of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// How long samples are kept.
    pub fn retention_seconds(&self) -> i64 {
        let said = self
            .app
            .admin
            .read(|doc| doc.get("monitor").and_then(|monitor| monitor.get("retentionSeconds")).and_then(Coerce::int));
        said.unwrap_or(self.app.paths.monitor_retention_default).clamp(60, 3600)
    }

    /// How long samples are kept from now on.
    pub fn set_retention(&self, seconds: Option<&Value>) -> Result<(), AppError> {
        let value = seconds.and_then(Coerce::int).ok_or_else(|| AppError::new("retentionSeconds must be a number"))?;
        self.app.admin.saving(|doc| {
            let monitor = doc.entry("monitor".to_string()).or_insert_with(|| json!({}));
            Coerce::put(monitor, "retentionSeconds", json!(value.clamp(60, 3600)));
        });
        self.trim();
        self.persist(false);
        Ok(())
    }

    fn time_of(row: &Value) -> f64 {
        Coerce::float_or_zero(row.get("time"))
    }

    fn trim(&self) {
        let cutoff = self.app.now() - self.retention_seconds() as f64;
        let mut book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
        while book.history.front().is_some_and(|first| Self::time_of(first) < cutoff) {
            book.history.pop_front();
        }
        if let Some(front) = book.history.front_mut() {
            HistoryFile::trim_front(front, cutoff, self.app.paths.monitor_sample_interval);
        }
    }

    /// The history to its file, a point for every ten seconds (`HistoryFile`); `leaving` says it is written on the controller's way out.
    fn persist(&self, leaving: bool) {
        let now = self.app.now();
        let samples: Vec<Value> = {
            let mut book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
            book.last_persist = now;
            book.history.iter().cloned().collect()
        };
        let text = HistoryFile::text(&samples, self.retention_seconds(), now, leaving);
        let path = &self.app.paths.monitor_history_file;
        if let Some(parent) = path.parent() {
            drop(std::fs::create_dir_all(parent));
        }
        // A history that was not written is written on the next pass: the charts read the one in memory.
        drop(AtomicFile::write(path, text.as_bytes()));
    }

    /// The history to its file when the last write is `CHECKPOINT_EVERY` old: what a crash would otherwise take whole. The first one comes
    /// that long after the start: the file holds what the controller before wrote until then.
    fn checkpoint(&self) {
        let due = {
            let book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
            self.app.now() - book.last_persist >= HistoryFile::CHECKPOINT_EVERY
        };
        if due {
            self.persist(false);
        }
    }

    /// The history to the file now, whenever it was last written: a process that is about to end.
    pub fn persist_now(&self) {
        self.persist(true);
    }

    /// What the file holds, and the stretch since its newest point said as nobody's record (`HistoryFile::read`).
    fn load(&self) {
        let now = self.app.now();
        let payload =
            std::fs::read(&self.app.paths.monitor_history_file).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        let (interval, retention) = (self.app.paths.monitor_sample_interval, self.retention_seconds() as f64);
        let mut book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
        book.last_persist = now;
        let Some(payload) = payload else {
            return;
        };
        for point in HistoryFile::read(&payload, now, interval, retention) {
            book.history.push_back(Self::slim_sample(&point));
        }
    }

    fn slim_item(item: &Value) -> Value {
        let kept: Map<String, Value> = Self::SLIM_ITEM_FIELDS
            .iter()
            .filter_map(|key| item.get(*key).map(|said| ((*key).to_string(), said.clone())))
            .collect();
        Value::Object(kept)
    }

    /// A sample as the charts' history keeps it, with what a point of the history's file says beside it (`HistoryFile::KEPT`).
    pub fn slim_sample(sample: &Value) -> Value {
        let mut slim: Map<String, Value> = Self::SLIM_SAMPLE_FIELDS
            .iter()
            .filter_map(|key| sample.get(*key).map(|said| ((*key).to_string(), said.clone())))
            .collect();
        slim.extend(HistoryFile::kept_of(sample));
        if let Some(activity) = sample.get("correlatedActivity").filter(|said| said.is_object()) {
            let items = |key: &str| -> Vec<Value> {
                activity
                    .get(key)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|item| item.is_object())
                    .map(Self::slim_item)
                    .collect()
            };
            let words = |part: &str, key: &str| {
                activity
                    .get(part)
                    .and_then(|part| part.get(key))
                    .filter(|said| Coerce::truthy(Some(*said)))
                    .cloned()
                    .unwrap_or_else(|| json!([]))
            };
            slim.insert(
                "correlatedActivity".to_string(),
                json!({
                    "ok": activity.get("ok").cloned().unwrap_or_else(|| json!(true)),
                    "time": activity.get("time"),
                    "activeRequests": items("activeRequests"),
                    "recentRequests": items("recentRequests"),
                    "llamaServer": {"activeRoutes": words("llamaServer", "activeRoutes"), "activeClients": words("llamaServer", "activeClients")},
                    "gpu": {"activeRoutes": words("gpu", "activeRoutes"), "cloudActiveRoutes": words("gpu", "cloudActiveRoutes")},
                }),
            );
        }
        Value::Object(slim)
    }

    /// One sample taken and kept.
    pub fn collect(&self) {
        let machine = MachineState::of(self.app);
        let now = self.app.now();
        let (cpu_now, disk_now, net_now) = (machine.cpu_times(), machine.disk_counters(), machine.net_counters());
        let (last_cpu, last_disk, last_net, previous_time) = {
            let book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
            let previous = book.history.back().map_or(now, Self::time_of);
            (book.last_cpu.clone(), book.last_disk.clone(), book.last_net.clone(), previous)
        };
        let elapsed = (now - previous_time).max(0.001);
        let mut sample = json!({
            "time": now as i64,
            "cpu": MachineState::cpu_percentages(last_cpu.as_ref(), &cpu_now),
            "cpuLoad": MachineState::load_rounded(),
            "gpu": machine.gpu_sample(),
            "agentProxies": ProxyStats::of(self.app).sample(),
            "memory": machine.memory_sample(),
            "disk": MachineState::rate_delta(last_disk.as_ref(), &disk_now, elapsed, &["readBytes", "writeBytes"]),
            "net": MachineState::rate_delta(last_net.as_ref(), &net_now, elapsed, &["rxBytes", "txBytes"]),
            "processes": machine.top_processes(),
        });
        let correlated = Activity::correlate(&sample);
        Coerce::put(&mut sample, "correlatedActivity", correlated);
        TokenHistory::of(self.app).record(&sample);
        // The counters read the same sample (issue #184): every generation the proxy measured, kept by day past the journal's pruning.
        TokenCounters::of(self.app).record_proxy(&sample);
        IncidentLog::of(self.app).append_from(&sample);
        {
            let mut book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
            book.last_cpu = Some(cpu_now);
            book.last_disk = Some(disk_now);
            book.last_net = Some(net_now);
            book.history.push_back(Self::slim_sample(&sample));
            book.latest_full = Some(sample);
        }
        self.trim();
        self.checkpoint();
        self.app.agent_access.save_audit(Some(self.app.now_whole()));
    }

    /// The sampler's thread.
    pub fn start_thread(app: &Arc<App>) -> std::io::Result<()> {
        let app = Arc::clone(app);
        std::thread::Builder::new().name("monitor".to_string()).spawn(move || {
            let sampler = MonitorSampler::of(&app);
            sampler.load();
            Ticking::forever("monitor", Duration::from_secs_f64(app.paths.monitor_sample_interval), || sampler.collect());
        })?;
        Ok(())
    }

    /// Whether an answer says an incident of moment `at`. The page asks from the newest sample it holds (`since`) and adds what comes
    /// to what it has, so an incident is said once: in the first answer whose newest sample is as new as it. One logged while its
    /// sample was still being taken waits for the next answer; said at once, it came again in the answer after, and the board drew it
    /// twice (issue #78). With no sample yet the page asks for everything each time and adds nothing: all of it is said.
    fn incident_said(at: f64, since: i64, newest_at: f64) -> bool {
        (newest_at <= 0.0 || at <= newest_at) && (since <= 0 || at > since as f64)
    }

    /// The monitor's payload.
    pub fn state(&self, since: i64) -> Value {
        self.trim();
        let (samples, latest_full): (Vec<Value>, Option<Value>) = {
            let book = self.app.monitor.held.lock().unwrap_or_else(PoisonError::into_inner);
            (book.history.iter().cloned().collect(), book.latest_full.clone())
        };
        // absent-ok: no sample yet: the page asks for everything.
        let newest_at = samples.last().map_or(0.0, Self::time_of);
        let newest = if newest_at.fract() == 0.0 { json!(newest_at as i64) } else { json!(newest_at) };
        let incidents = IncidentLog::of(self.app).load(200);
        let shown_samples: Vec<&Value> = if since > 0 {
            samples.iter().filter(|sample| Self::time_of(sample) > since as f64).collect()
        } else {
            samples.iter().collect()
        };
        let shown_incidents: Vec<&Value> =
            incidents.iter().filter(|row| Self::incident_said(Self::time_of(row), since, newest_at)).collect();
        let mut out = json!({
            "ok": true,
            "intervalSeconds": self.app.paths.monitor_sample_interval,
            "retentionSeconds": self.retention_seconds(),
            "samples": shown_samples,
        });
        if since > 0 {
            Coerce::put(&mut out, "partial", json!(true));
        }
        Coerce::put(&mut out, "newestSample", newest);
        Coerce::put(&mut out, "latest", latest_full.or_else(|| samples.last().cloned()).unwrap_or(Value::Null));
        Coerce::put(&mut out, "incidents", json!(shown_incidents));
        Coerce::put(&mut out, "incidentRetentionSeconds", json!(self.app.paths.incident_retention_seconds));
        Coerce::put(&mut out, "time", json!(self.app.now_whole()));
        out
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_sample_holds_only_what_the_charts_read() {
        let sample = json!({"time": 5, "cpu": 1, "processes": [1], "correlatedActivity": {"time": 5, "activeRequests": [{"id": "a", "request": {"x": 1}}], "gpu": {"activeRoutes": ["L"], "activeClients": ["c"]}}});
        let slim = MonitorSampler::slim_sample(&sample);
        assert!(slim.get("processes").is_none());
        assert_eq!(slim["correlatedActivity"]["activeRequests"], json!([{"id": "a"}]));
        assert_eq!(slim["correlatedActivity"]["gpu"], json!({"activeRoutes": ["L"], "cloudActiveRoutes": []}));
        assert_eq!(slim["correlatedActivity"]["ok"], true);
    }

    #[test]
    fn the_history_goes_to_its_file_in_its_half_hour_and_on_the_way_out_a_point_for_ten_seconds() {
        let folder = crate::tests::TestFolder::new("monitor-persist");
        let clock = crate::tests::HandClock::at(1_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[("LLAMA_MONITOR_RETENTION_SECONDS", "3600")], clock.clone());
        let sampler = MonitorSampler::of(&app);
        sampler.load();
        let file = &app.paths.monitor_history_file;
        let second = |count: u64| {
            for _ in 0..count {
                app.monitor.held.lock().unwrap().history.push_back(json!({"time": app.now()}));
                clock.pass(1);
                sampler.checkpoint();
            }
        };
        second(HistoryFile::CHECKPOINT_EVERY as u64 - 1);
        assert!(!file.exists(), "negative: the first half hour after a start writes nothing");
        second(1);
        let doc: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        assert_eq!(
            (doc["samples"].as_array().unwrap().len(), doc["leaving"].clone()),
            (180, json!(false)),
            "1800 seconds in 180 points"
        );
        let before = std::fs::read(file).unwrap();
        second(1_000);
        assert_eq!(std::fs::read(file).unwrap(), before, "negative: nothing until the next half hour");
        sampler.persist_now();
        let doc: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        assert_eq!(
            (doc["samples"].as_array().unwrap().len(), doc["leaving"].clone()),
            (280, json!(true)),
            "on the way out, whenever it is"
        );
    }

    #[test]
    fn a_start_after_a_crash_says_what_was_not_recorded() {
        let folder = crate::tests::TestFolder::new("monitor-crash");
        let clock = crate::tests::HandClock::at(10_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[("LLAMA_MONITOR_RETENTION_SECONDS", "3600")], clock.clone());
        let points: Vec<Value> = (0..30).map(|at| json!({"time": 8_000 + at * 10, "covers": 10, "cpu": {"total": 5}})).collect();
        std::fs::create_dir_all(app.paths.monitor_history_file.parent().unwrap()).unwrap();
        let file = json!({"retentionSeconds": 3600, "savedAt": 8_290, "leaving": false, "samples": points});
        std::fs::write(&app.paths.monitor_history_file, file.to_string()).unwrap();
        let sampler = MonitorSampler::of(&app);
        sampler.load();
        let answer = sampler.state(0);
        let samples = answer["samples"].as_array().unwrap();
        assert_eq!(samples.len(), 31, "the half hour the file kept, and the stretch after it");
        assert_eq!(samples[0]["covers"], 10, "a point stands for its ten seconds");
        let lost = samples.last().unwrap();
        assert_eq!(
            (lost["lost"].clone(), lost["from"].clone(), lost["covers"].clone()),
            (json!("crash"), json!(8_290), json!(1_710))
        );
        assert!(lost.get("cpu").is_none(), "negative: the stretch nobody recorded holds no figure");
    }

    #[test]
    fn the_history_keeps_its_retention_and_a_stretch_at_its_front_is_cut_to_it() {
        let folder = crate::tests::TestFolder::new("monitor-trim");
        let app = crate::tests::TestApp::with_clock(
            &folder.path,
            &[("LLAMA_MONITOR_RETENTION_SECONDS", "600")],
            crate::tests::HandClock::at(10_000),
        );
        let sampler = MonitorSampler::of(&app);
        let held = |rows: &[Value]| {
            let mut book = app.monitor.held.lock().unwrap();
            book.history = rows.iter().cloned().collect();
        };
        let kept = || -> Vec<(i64, i64)> {
            let answer = sampler.state(0);
            let rows = answer["samples"].as_array().unwrap();
            rows.iter().map(|row| (row["time"].as_i64().unwrap(), HistoryFile::covers(row))).collect()
        };
        held(&[json!({"time": 9_300}), json!({"time": 9_399}), json!({"time": 9_400}), json!({"time": 9_401})]);
        assert_eq!(
            kept(),
            [(9_400, 1), (9_401, 1)],
            "ten minutes are kept, the sample at their very edge too — negative: older ones go"
        );
        held(&[
            json!({"time": 9_300}),
            json!({"time": 9_500, "covers": 800, "lost": "crash", "from": 8_700}),
            json!({"time": 9_501}),
        ]);
        assert_eq!(kept(), [(9_500, 100), (9_501, 1)], "a stretch nobody recorded is cut at the history's edge");
    }

    #[test]
    fn an_incident_is_said_in_one_answer_only() {
        // issue #78: the page asks from its newest sample and adds what comes to what it holds; an incident said in two answers was
        // drawn twice.
        let folder = crate::tests::TestFolder::new("monitor-incidents-once");
        let clock = crate::tests::HandClock::at(1_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        let sampler = MonitorSampler::of(&app);
        let sample = |at: i64| app.monitor.held.lock().unwrap().history.push_back(json!({"time": at}));
        let log: String = [998, 999, 1_000]
            .iter()
            .map(|at| format!("{{\"time\": {at}, \"key\": \"k{at}\", \"kind\": \"failed\"}}\n"))
            .collect();
        std::fs::create_dir_all(app.paths.incident_log_file.parent().unwrap()).unwrap();
        std::fs::write(&app.paths.incident_log_file, log).unwrap();
        let said = |since: i64| -> Vec<String> {
            let answer = sampler.state(since);
            answer["incidents"].as_array().unwrap().iter().map(|row| Coerce::text(row.get("key"))).collect()
        };
        assert_eq!(said(0), ["k1000", "k999", "k998"], "no sample yet: the page asks for everything each time, and all is said");
        sample(998);
        assert_eq!(said(0), ["k998"], "the first answer says what its newest sample is as new as");
        assert!(
            said(998).is_empty(),
            "negative: one logged while its sample was being taken waits; the answer said before is not said again"
        );
        sample(999);
        assert_eq!(said(998), ["k999"], "the next answer says it, once its sample stands");
        assert!(said(999).is_empty(), "negative: asked from that sample, it is not said a second time");
        sample(1_000);
        assert_eq!(said(998), ["k1000", "k999"], "a page that missed an answer gets all it has not been told");
    }
}
