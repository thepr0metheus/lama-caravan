//! The monitor's history as its file keeps it (issue #105): a point for every ten seconds, written as the controller leaves and once in
//! half an hour against a crash. An hour of it at a sample a second was 6.1 MB, rewritten every ten minutes on the NAS's disks (measured
//! 2026-11-14). The charts read the history in memory, a sample a second; the file is only what a restart starts from.
//!
//! A point stands for the samples of its ten seconds (`covers`) and keeps every request any of them saw. A stretch nobody recorded — the
//! controller was down, or ended without writing — is a point of its own that says so (`lost`), as wide as the stretch: the charts draw it
//! empty and say why, rather than join the two sides as if the history never broke.

use rules::{Coerce, PythonJson};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The file's shape, and the history read from it.
pub struct HistoryFile;

impl HistoryFile {
    /// Seconds one point of the file stands for.
    pub const STEP: i64 = 10;
    /// Seconds between two writes against a crash: what a crash loses at most. A controller that ends its own way writes as it goes
    /// (crate::leaving), and loses nothing.
    pub const CHECKPOINT_EVERY: f64 = 1800.0;
    /// More samples than this missing between the file's newest point and the start is a stretch nobody recorded; fewer is a restart's
    /// blink, too narrow to draw.
    const GAP_SAMPLES: f64 = 3.0;
    /// What a stretch nobody recorded is, by how the file was written: on the controller's way out, the history before it is whole and only
    /// the restart is missing; at a checkpoint, the controller ended without writing, and what it saw after the checkpoint is gone.
    const RESTART: &'static str = "restart";
    const CRASH: &'static str = "crash";

    /// How many of the monitor's samples `sample` stands for: one, a point of the file ten, a stretch nobody recorded as many as it is long.
    pub fn covers(sample: &Value) -> i64 {
        // absent-ok: a sample of its own second stands for itself.
        sample.get("covers").and_then(Value::as_i64).filter(|count| *count >= 1).unwrap_or(1)
    }

    /// Whether `sample` is a stretch nobody recorded.
    pub fn lost(sample: &Value) -> bool {
        sample.get("lost").is_some_and(Value::is_string)
    }

    fn time_of(sample: &Value) -> f64 {
        Coerce::float_or_zero(sample.get("time"))
    }

    /// The samples as the file keeps them: of each ten seconds, its newest sample, standing for all of them, with the requests any of them
    /// saw. A stretch nobody recorded stays as it is.
    pub fn thinned(samples: &[Value]) -> Vec<Value> {
        let mut out = Vec::new();
        let mut window: Vec<&Value> = Vec::new();
        for sample in samples {
            if Self::lost(sample) {
                out.extend(Self::point(&window));
                window.clear();
                out.push(sample.clone());
                continue;
            }
            let key = (Self::time_of(sample) as i64).div_euclid(Self::STEP);
            if window.last().is_some_and(|last| (Self::time_of(last) as i64).div_euclid(Self::STEP) != key) {
                out.extend(Self::point(&window));
                window.clear();
            }
            window.push(sample);
        }
        out.extend(Self::point(&window));
        out
    }

    /// The point of one window: its newest sample, how many it stands for, the requests of all of them.
    fn point(window: &[&Value]) -> Option<Value> {
        let mut point = (*window.last()?).clone();
        if window.len() > 1 {
            let covers: i64 = window.iter().map(|sample| Self::covers(sample)).sum();
            Coerce::put(&mut point, "covers", json!(covers));
            if let Some(activity) = Self::activity(window) {
                Coerce::put(&mut point, "correlatedActivity", activity);
            }
        }
        Some(point)
    }

    /// The requests and the routes the window's samples saw, each once, as its newest sample's activity says them.
    fn activity(window: &[&Value]) -> Option<Value> {
        let said: Vec<&Value> =
            window.iter().filter_map(|sample| sample.get("correlatedActivity")).filter(|said| said.is_object()).collect();
        let mut merged = (*said.last()?).clone();
        Coerce::put(&mut merged, "ok", json!(said.iter().all(|one| one.get("ok") != Some(&json!(false)))));
        for key in ["activeRequests", "recentRequests"] {
            Coerce::put(&mut merged, key, Value::Array(Self::each_once(&said, &[key], true)));
        }
        for (part, key) in [
            ("llamaServer", "activeRoutes"),
            ("llamaServer", "activeClients"),
            ("gpu", "activeRoutes"),
            ("gpu", "cloudActiveRoutes"),
        ] {
            let words = Value::Array(Self::each_once(&said, &[part, key], false));
            if let Some(Value::Object(fields)) = merged.get_mut(part) {
                fields.insert(key.to_string(), words);
            }
        }
        Some(merged)
    }

    /// The rows under `path` in each of `said`, each once: a request by its id, a word by itself.
    fn each_once(said: &[&Value], path: &[&str], by_id: bool) -> Vec<Value> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for one in said {
            let rows = path.iter().try_fold(*one, |at, key| at.get(*key)).and_then(Value::as_array).into_iter().flatten();
            for row in rows {
                let key = if by_id && row.get("id").is_some() { Coerce::str_of(row.get("id")) } else { row.to_string() };
                if seen.insert(key) {
                    out.push(row.clone());
                }
            }
        }
        out
    }

    /// The file's text: its points, when it was written, and whether on the controller's way out.
    pub fn text(samples: &[Value], retention: i64, now: f64, leaving: bool) -> String {
        let points = Self::thinned(samples);
        PythonJson::spaced(&json!({"retentionSeconds": retention, "savedAt": now as i64, "leaving": leaving, "samples": points}))
    }

    /// What the file holds, for memory: its points of the last `retention` seconds, then the stretch between its newest point and `now`
    /// when it is wider than a restart's blink, said as nobody's record. `interval`: seconds between two of the monitor's samples.
    pub fn read(payload: &Value, now: f64, interval: f64, retention: f64) -> Vec<Value> {
        let samples = payload.get("samples").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        // A stretch said before ends where the controller that said it began: what was recorded reaches as far as that too.
        let newest =
            samples.iter().map(Self::time_of).fold(None, |most: Option<f64>, at| Some(most.map_or(at, |most| most.max(at))));
        let mut points: Vec<Value> = samples.iter().filter(|sample| Self::time_of(sample) >= now - retention).cloned().collect();
        let interval = interval.max(0.001);
        if let Some(from) = newest.filter(|from| now - from > Self::GAP_SAMPLES * interval) {
            let leaving = payload.get("leaving") == Some(&json!(true));
            let wide = ((now - from.max(now - retention)) / interval).round().max(1.0) as i64;
            points.push(json!({
                "time": now as i64, "covers": wide, "from": from as i64,
                "lost": if leaving || payload.get("leaving").is_none() { Self::RESTART } else { Self::CRASH },
            }));
        }
        points
    }

    /// The oldest of the history cut to what is left of it within `cutoff`: a stretch nobody recorded is drawn no wider than the history is
    /// kept.
    pub fn trim_front(front: &mut Value, cutoff: f64, interval: f64) {
        if !Self::lost(front) {
            return;
        }
        let left = ((Self::time_of(front) - cutoff) / interval.max(0.001)).round().max(1.0) as i64;
        if Self::covers(front) > left {
            Coerce::put(front, "covers", json!(left));
        }
    }

    /// The fields of a sample that the history keeps beside its measurements.
    pub const KEPT: [&'static str; 3] = ["covers", "lost", "from"];

    /// Of `sample`, what the history keeps beside its measurements.
    pub fn kept_of(sample: &Value) -> Map<String, Value> {
        Self::KEPT.iter().filter_map(|key| sample.get(*key).map(|said| ((*key).to_string(), said.clone()))).collect()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn sample(at: i64, requests: &[&str], route: &str) -> Value {
        let rows: Vec<Value> = requests.iter().map(|id| json!({"id": id})).collect();
        json!({"time": at, "cpu": {"total": at % 100}, "correlatedActivity": {"ok": true, "time": at, "activeRequests": rows, "recentRequests": [],
               "llamaServer": {"activeRoutes": [route], "activeClients": []}, "gpu": {"activeRoutes": [], "cloudActiveRoutes": []}}})
    }

    #[test]
    fn ten_seconds_become_one_point_that_stands_for_them_and_keeps_their_requests() {
        let samples: Vec<Value> =
            (100..125).map(|at| sample(at, if at == 103 { &["a"] } else { &[] }, if at < 110 { "r1" } else { "r2" })).collect();
        let points = HistoryFile::thinned(&samples);
        let times: Vec<i64> = points.iter().map(|point| point["time"].as_i64().unwrap()).collect();
        assert_eq!(times, [109, 119, 124], "each window's newest sample");
        let covers: Vec<i64> = points.iter().map(HistoryFile::covers).collect();
        assert_eq!(covers, [10, 10, 5], "and how many it stands for: a window cut short by the end stands for what it holds");
        assert_eq!(
            points[0]["correlatedActivity"]["activeRequests"],
            json!([{"id": "a"}]),
            "a request of the third second is kept"
        );
        assert_eq!(points[0]["cpu"]["total"], 9, "the measurement is the newest sample's own, nothing made up");
        assert_eq!(points[1]["correlatedActivity"]["llamaServer"]["activeRoutes"], json!(["r2"]));
        assert_eq!(HistoryFile::thinned(&points), points, "negative: points thinned again stay as they are");
        let alone = sample(500, &[], "r");
        assert_eq!(
            HistoryFile::thinned(std::slice::from_ref(&alone)),
            [alone],
            "negative: a sample alone in its ten seconds is itself"
        );
        // A request a cell's server left without an id is kept by what it says: two of them are two.
        let unnamed = |at: i64, path: &str| {
            let mut one = sample(at, &[], "r");
            Coerce::put(&mut one["correlatedActivity"], "activeRequests", json!([{"path": path}]));
            one
        };
        let both = HistoryFile::thinned(&[unnamed(600, "/a"), unnamed(601, "/b")]);
        assert_eq!(both[0]["correlatedActivity"]["activeRequests"], json!([{"path": "/a"}, {"path": "/b"}]));
    }

    #[test]
    fn a_stretch_nobody_recorded_is_said_and_drawn_as_wide_as_it_was() {
        let file = |leaving: Option<bool>| {
            let mut payload = json!({"samples": [sample(1_000, &[], "r"), sample(1_010, &[], "r")]});
            if let Some(leaving) = leaving {
                Coerce::put(&mut payload, "leaving", json!(leaving));
            }
            payload
        };
        let crash = HistoryFile::read(&file(Some(false)), 1_610.0, 1.0, 3_600.0);
        assert_eq!(crash.len(), 3);
        assert_eq!(
            (crash[2]["lost"].clone(), crash[2]["from"].clone(), crash[2]["covers"].clone()),
            (json!("crash"), json!(1_010), json!(600))
        );
        assert_eq!(HistoryFile::read(&file(Some(true)), 1_610.0, 1.0, 3_600.0)[2]["lost"], "restart", "written on the way out");
        assert_eq!(HistoryFile::read(&file(None), 1_610.0, 1.0, 3_600.0)[2]["lost"], "restart", "a file of before says neither");
        assert_eq!(
            HistoryFile::read(&file(Some(false)), 1_013.0, 1.0, 3_600.0).len(),
            2,
            "negative: a restart's blink, three samples at the most, is no stretch"
        );
        assert_eq!(HistoryFile::read(&file(Some(false)), 1_014.0, 1.0, 3_600.0).len(), 3, "a fourth missing sample is one");
        // A sample every two seconds: the blink is three of them, six seconds, and a stretch says how many samples it lost.
        assert_eq!(
            HistoryFile::read(&file(Some(false)), 1_016.0, 2.0, 3_600.0).len(),
            2,
            "negative: six seconds of a two-second monitor"
        );
        assert_eq!(
            HistoryFile::read(&file(Some(false)), 1_018.0, 2.0, 3_600.0)[2]["covers"],
            4,
            "eight seconds are four samples of two"
        );
        let old = HistoryFile::read(&file(Some(false)), 100_000.0, 1.0, 3_600.0);
        assert_eq!(old.len(), 1, "a file older than the history is kept holds no point of it");
        assert_eq!(
            (old[0]["covers"].clone(), old[0]["from"].clone()),
            (json!(3_600), json!(1_010)),
            "and its stretch is no wider than an hour"
        );
        assert!(
            HistoryFile::read(&json!({"samples": []}), 1_000.0, 1.0, 3_600.0).is_empty(),
            "negative: no record, no stretch made up"
        );
    }

    #[test]
    fn a_stretch_at_the_front_is_cut_to_the_history_kept() {
        let mut front = json!({"time": 5_000, "covers": 3_000, "lost": "crash", "from": 2_000});
        HistoryFile::trim_front(&mut front, 4_000.0, 1.0);
        assert_eq!(front["covers"], 1_000);
        let mut slower = json!({"time": 5_000, "covers": 3_000, "lost": "crash", "from": 2_000});
        HistoryFile::trim_front(&mut slower, 4_000.0, 2.0);
        assert_eq!(slower["covers"], 500, "a thousand seconds are five hundred samples of two");
        let mut sample = json!({"time": 5_000, "covers": 10});
        HistoryFile::trim_front(&mut sample, 4_999.0, 1.0);
        assert_eq!(sample["covers"], 10, "negative: a point of the file is no stretch");
    }
}
