//! A remote cell as this controller reads it — through its machine's scout (`cell_doorway.rs`): a cell listens on its machine's loopback
//! alone since 2026-11-08 — and the histories its card draws.

use crate::app::App;
use crate::common::misc::TtlCache;
use crate::fleet::cell_answer::CellAnswer;
use crate::fleet::cell_doorway::CellDoorway;
use crate::fleet::server_cells::ServerCells;
use crate::store::topology::Topology;
use rules::{Coerce, LoadingModel};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// What was asked a moment ago, and the histories.
pub struct RemoteMemory {
    health: TtlCache<String, String>,
    modalities: TtlCache<String, CellAnswer<Option<Value>>>,
    about: TtlCache<String, CellAnswer<Value>>,
    histories: Mutex<Histories>,
}

impl Default for RemoteMemory {
    fn default() -> Self {
        Self {
            health: TtlCache::new(3.0),
            modalities: TtlCache::new(300.0),
            about: TtlCache::new(30.0),
            histories: Mutex::new(Histories::default()),
        }
    }
}

#[derive(Default)]
struct Histories {
    gpu: BTreeMap<String, Vec<Value>>,
    tps: BTreeMap<String, Vec<Value>>,
    /// The report each machine's last samples were taken from (its `lastSeen`): a tick that finds no newer one takes none.
    sampled: BTreeMap<String, i64>,
}

/// What is carried from a cell's own word on its health.
pub struct CellHealthWords;

impl CellHealthWords {
    const CARRIED: [&'static str; 21] = [
        "status",
        "engine",
        "model",
        "source",
        "backend",
        "kinds",
        "langs",
        "codeset",
        "srcLang",
        "targetLang",
        "srcLangRequired",
        "acceptsShortCodes",
        "acceptsIso639_1",
        "maxAudioMs",
        "maxNewTokens",
        "device",
        "dtype",
        "deviceReason",
        "downloadedBytes",
        "totalBytes",
        "error",
    ];

    /// The subset of a cell's reply that travels to the board.
    pub fn carry(payload: &Value) -> Map<String, Value> {
        Self::CARRIED.iter().filter_map(|key| payload.get(*key).map(|said| ((*key).to_string(), said.clone()))).collect()
    }
}

/// The token rates a cell has now, as the history of the machine's token speed records them: a server that serves nobody keeps saying its last rate.
pub struct TokenRates;

impl TokenRates {
    /// How many requests a cell says it answers; `None` for what is no whole count.
    pub fn count(value: Option<&Value>) -> Option<i64> {
        let number = value.filter(|said| !said.is_boolean())?.as_f64()?;
        (number.is_finite() && number >= 0.0 && number.fract() == 0.0).then_some(number as i64)
    }

    /// The rates, none while nobody is served.
    pub fn now<'said>(
        prompt: Option<&'said Value>,
        generated: Option<&'said Value>,
        requests: Option<&Value>,
    ) -> (Option<&'said Value>, Option<&'said Value>, bool) {
        if Self::count(requests) == Some(0) { (None, None, true) } else { (prompt, generated, false) }
    }
}

/// A remote cell as this controller reads it.
pub struct RemoteCells<'app> {
    app: &'app App,
}

impl<'app> RemoteCells<'app> {
    const HISTORY_RETENTION: i64 = 600;
    const HISTORY_MAX: usize = 300;
    const HISTORY_EMIT: usize = 150;

    /// The readings of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn rounded_of(raw: Option<&Value>, digits: usize) -> Value {
        let number = raw.and_then(Coerce::float).filter(|number| number.is_finite());
        number.map_or(Value::Null, |number| json!(Coerce::rounded(number, digits)))
    }

    /// `sample` kept at its moment, the newest of a moment over an older one, at most `HISTORY_MAX` of them.
    fn keep(buffer: &mut Vec<Value>, at: i64, sample: Value) {
        if buffer.last().and_then(|last| last.get(0)).and_then(Value::as_i64) == Some(at) {
            if let Some(last) = buffer.last_mut() {
                *last = sample;
            }
        } else {
            buffer.push(sample);
        }
        let extra = buffer.len().saturating_sub(Self::HISTORY_MAX);
        buffer.drain(..extra);
    }

    /// What a history shows: its newest `HISTORY_EMIT` samples.
    fn shown(buffer: &[Value]) -> Vec<Value> {
        buffer.iter().skip(buffer.len().saturating_sub(Self::HISTORY_EMIT)).cloned().collect()
    }

    /// One pass of the histories' tick: what is older than `HISTORY_RETENTION` goes — a machine gone quiet leaves no samples
    /// standing for good — and each machine whose report is newer than its last samples gets one sample of each of its cards and each
    /// of its cells, at the moment of that report. A report heard twice is sampled once; a read of the board samples nothing.
    pub fn sample_reports(&self) {
        let now = self.app.now_whole();
        let hosts: Vec<Value> = self.app.admin.change(|doc| Topology::of(doc).hosts().values().cloned().collect());
        let mut held = self.app.remote.histories.lock().unwrap_or_else(PoisonError::into_inner);
        let cutoff = now - Self::HISTORY_RETENTION;
        let fresh = |row: &Value| row.get(0).and_then(Value::as_i64).is_none_or(|at| at >= cutoff);
        for buffer in held.gpu.values_mut() {
            buffer.retain(fresh);
        }
        for buffer in held.tps.values_mut() {
            buffer.retain(fresh);
        }
        held.gpu.retain(|_, buffer| !buffer.is_empty());
        held.tps.retain(|_, buffer| !buffer.is_empty());
        for host in &hosts {
            Self::sample_host(&mut held, host);
        }
    }

    /// One machine's samples from its report, when that report is newer than the last one sampled.
    fn sample_host(held: &mut Histories, host: &Value) {
        let id = Coerce::text(host.get("id"));
        let Some(at) = host.get("lastSeen").and_then(Coerce::int) else {
            return;
        };
        if id.is_empty() || held.sampled.get(&id).is_some_and(|last| *last >= at) {
            return;
        }
        held.sampled.insert(id.clone(), at);
        let named =
            host.get("gpus").and_then(Value::as_array).into_iter().flatten().filter(|gpu| Coerce::truthy(gpu.get("name")));
        for gpu in named {
            let Some(index) = gpu.get("index").filter(|index| !index.is_null()).and_then(Coerce::int) else {
                continue;
            };
            let sample = json!([
                at,
                Self::rounded_of(gpu.get("memoryUsedMiB"), 1),
                Self::rounded_of(gpu.get("utilizationGpuPct"), 1),
                Self::rounded_of(gpu.get("powerDrawW"), 1)
            ]);
            Self::keep(held.gpu.entry(format!("{id}:{index}")).or_default(), at, sample);
        }
        let single = [host.get("llamaNode").cloned().unwrap_or(Value::Null)];
        let nodes: &[Value] = host.get("llamaNodes").and_then(Value::as_array).map_or(&single, Vec::as_slice);
        for node in nodes.iter().filter(|node| node.is_object()) {
            let Some(cell) = ServerCells::node_cell(node) else {
                continue;
            };
            let (prompt, generated, idle) =
                TokenRates::now(node.get("promptTps"), node.get("genTps"), node.get("requestsProcessing"));
            let rate = |raw: Option<&Value>| if idle { json!(0.0) } else { Self::rounded_of(raw, 2) };
            let sample = json!([at, rate(prompt), rate(generated)]);
            Self::keep(held.tps.entry(format!("{id}:{cell}")).or_default(), at, sample);
        }
    }

    /// The history of a machine's card, as its row draws it: `[at, used MiB, load %, watts]` a sample.
    pub fn gpu_history(&self, node_id: &str, index: i64) -> Vec<Value> {
        let held = self.app.remote.histories.lock().unwrap_or_else(PoisonError::into_inner);
        held.gpu.get(&format!("{node_id}:{index}")).map_or_else(Vec::new, |buffer| Self::shown(buffer))
    }

    /// The token-speed history of a machine's cell, `[at, prompt t/s, generated t/s]` a sample; `None` while none of its samples
    /// measured a speed: a stopped cell's empty samples, sent as a history, were drawn as a cell at zero (issue #85).
    pub fn tps_history(&self, node_id: &str, cell: &str) -> Option<Vec<Value>> {
        let held = self.app.remote.histories.lock().unwrap_or_else(PoisonError::into_inner);
        let shown = Self::shown(held.tps.get(&format!("{node_id}:{cell}"))?);
        let measured = |row: &Value| [1, 2].iter().any(|at| row.get(*at).is_some_and(|said| !said.is_null()));
        shown.iter().any(measured).then_some(shown)
    }

    /// The cell's own answer through the scout. A different machine's refusal says nothing about the requested cell.
    fn get(&self, way: &CellDoorway, path: &str, timeout_ms: u64) -> Result<(u16, Vec<u8>), plumbing::http_client::HttpError> {
        let answer = self.app.http.answer("GET", &way.url(path), way.fields(), &[], Duration::from_millis(timeout_ms))?;
        let status = answer.head.status;
        let raw = answer.text(65536)?;
        match way.refusal(self.app, status, &raw) {
            Some(error) => Err(plumbing::http_client::HttpError::Status(status, error.message)),
            None => Ok((status, raw)),
        }
    }

    /// What a server answers at `path`, by its status as llama-server's `/health` says it, remembered a moment: ok, loading or down.
    pub fn llama_health(&self, way: &CellDoorway, path: &str) -> String {
        let key = way.key();
        let now = self.app.now();
        if let Some(hit) = self.app.remote.health.get(&key, now, Some(3.0)) {
            return hit;
        }
        let state = match self.get(way, path, 1200) {
            Ok((200, _)) => "ok",
            Ok((503, _)) => "loading",
            Ok((status, _)) if status < 400 => "loading",
            _ => "down",
        };
        self.app.remote.health.put(key, state.to_string(), now);
        state.to_string()
    }

    fn trimmed_word(body: &Value, name: &str, most: usize) -> Option<String> {
        let word = body.get(name)?.as_str().map(Coerce::strip).filter(|word| !word.is_empty())?;
        Some(word.chars().take(most).collect())
    }

    /// What a cell, now the process `pid`, says it is on its `/health`, for a cell this controller holds no settings for.
    pub fn cell_about(&self, way: &CellDoorway, pid: Option<i64>) -> CellAnswer<Value> {
        let key = way.key();
        let now = self.app.now();
        if let Some(hit) = CellAnswer::remembered(&self.app.remote.about, &key, pid, now, 30.0) {
            return hit;
        }
        let answer = self.get(way, "/health", 1000);
        let well = |status: u16, raw: &[u8]| Coerce::text(Self::health_of_answer(status, raw, "/health").get("status")) == "ok";
        let said = answer.as_ref().is_ok_and(|(status, raw)| well(*status, raw));
        let mut about = Map::new();
        if let Ok((status, raw)) = answer
            && status < 400
            && let Ok(body) = serde_json::from_slice::<Value>(&raw)
            && body.is_object()
        {
            for name in ["engine", "model"] {
                if let Some(word) = Self::trimmed_word(&body, name, 120) {
                    about.insert(name.to_string(), json!(word));
                }
            }
            let words = |field: &str, longest: usize, most: usize| -> Vec<String> {
                let rows = body.get(field).and_then(Value::as_array).into_iter().flatten();
                rows.filter_map(Value::as_str)
                    .map(Coerce::strip)
                    .filter(|word| !word.is_empty())
                    .map(|word| word.chars().take(longest).collect())
                    .take(most)
                    .collect()
            };
            let kinds = words("kinds", usize::MAX, 16);
            if !kinds.is_empty() {
                about.insert("kinds".to_string(), json!(kinds));
            }
            let langs = words("langs", 32, 400);
            if !langs.is_empty() {
                about.insert("langs".to_string(), json!(langs));
            }
            if let Some(longest) = body.get("maxAudioMs").and_then(Value::as_i64).filter(|longest| *longest > 0) {
                about.insert("maxAudioMs".to_string(), json!(longest));
            }
            if let Some(word) = Self::trimmed_word(&body, "targetLang", 32) {
                about.insert("targetLang".to_string(), json!(word));
            }
        }
        let about = CellAnswer { words: Value::Object(about), said, pid };
        self.app.remote.about.put(key, about.clone(), now);
        about
    }

    fn health_of_answer(code: u16, raw: &[u8], path: &str) -> Value {
        let data: Value = serde_json::from_slice(raw).unwrap_or_else(|_| json!({}));
        let state = Coerce::text(data.get("status")).to_lowercase();
        let mut out = json!({"status": "down", "downloadedBytes": 0, "totalBytes": 0});
        if matches!(code, 401 | 403) {
            Coerce::put(&mut out, "status", json!("broken"));
            Coerce::put(&mut out, "error", json!(format!("the cell refuses the caravan (HTTP {code} on {path})")));
            return out;
        }
        if matches!(state.as_str(), "downloading" | "resolving" | "loading" | "starting") {
            Coerce::put(
                &mut out,
                "status",
                json!(if matches!(state.as_str(), "downloading" | "resolving") { "downloading" } else { "loading" }),
            );
            // absent-ok: `int(data.get(key) or 0)`: what is not said to be read is none so far.
            let count = |key: &str| Coerce::whole(data.get(key));
            Coerce::put(&mut out, "downloadedBytes", json!(count("downloadedBytes")));
            Coerce::put(&mut out, "totalBytes", json!(count("totalBytes")));
        } else if LoadingModel::said(code, raw) {
            // llama.cpp and its forks listen early and report 503 «Loading model» during a normal start (#141).
            Coerce::put(&mut out, "status", json!("loading"));
        } else if state == "error" || matches!(code, 404 | 409) || code >= 500 {
            Coerce::put(&mut out, "status", json!("broken"));
            let said = Coerce::text(data.get("error"));
            let shown = if said.is_empty() { format!("HTTP {code} on {path}") } else { said };
            Coerce::put(&mut out, "error", json!(shown.chars().take(300).collect::<String>()));
        } else {
            Coerce::put(&mut out, "status", json!("ok"));
        }
        let meta = CellHealthWords::carry(&data);
        if !meta.is_empty() {
            Coerce::put(&mut out, "meta", Value::Object(meta));
        }
        out
    }

    /// Command cell health and startup progress. Without a health path, use the scout's loopback listener check, or `unknown` if unavailable.
    pub fn command_cell_health(&self, way: &CellDoorway, health_path: &str, listening: Option<bool>, loading: bool) -> Value {
        let Some(path) = Self::health_at(health_path) else {
            let state = match listening {
                Some(true) => "ok",
                Some(false) => "down",
                None => "unknown",
            };
            return json!({"status": state, "downloadedBytes": 0, "totalBytes": 0});
        };
        match self.get(way, &path, 1000) {
            // Only an empty reply can stand for silence while the scout sees the model loading.
            Ok((503 | 504, raw)) if loading && raw.trim_ascii().is_empty() => json!({"status":"loading"}),
            Ok((code, raw)) => Self::health_of_answer(code, &raw, &path),
            Err(_) => json!({"status": "down", "downloadedBytes": 0, "totalBytes": 0}),
        }
    }

    /// As in `ReadyWatch`, require a 2xx at the health path. A 404 or 409 can come from a scout that lost the run (#755).
    /// Without a health path, treat the cell as ready unless the scout knows its port is closed.
    pub fn command_cell_ready(&self, way: &CellDoorway, health_path: &str, listening: Option<bool>) -> bool {
        let Some(path) = Self::health_at(health_path) else { return listening != Some(false) };
        self.get(way, &path, 1000).is_ok_and(|(code, _)| (200..300).contains(&code))
    }

    /// The path of a cell's health as it is asked; none where none is said, and the cell is not asked.
    pub fn health_at(said: &str) -> Option<String> {
        let path = Coerce::strip(said);
        (!path.is_empty()).then(|| if path.starts_with('/') { path.to_string() } else { format!("/{path}") })
    }

    /// The input modalities a running llama-server, the process `pid`, accepts, read from its `/props`; no words of a server that says none.
    pub fn llama_modalities(&self, way: &CellDoorway, pid: Option<i64>) -> CellAnswer<Option<Value>> {
        let key = way.key();
        let now = self.app.now();
        if let Some(hit) = CellAnswer::remembered(&self.app.remote.modalities, &key, pid, now, 60.0) {
            return hit;
        }
        let answer = self.get(way, "/props", 1500);
        // A server that fails at the page has not said: 503 while it loads, 500 of a fault that passes, and 502 is the scout's for a cell it does not
        // reach. One that has no such page says so for good, by 404 or 501.
        let said = answer.as_ref().is_ok_and(|(status, _)| *status < 500 || *status == 501);
        let parsed =
            answer.ok().filter(|(status, _)| *status == 200).and_then(|(_, raw)| serde_json::from_slice::<Value>(&raw).ok());
        let words = parsed.and_then(|props| props.get("modalities").filter(|raw| raw.is_object()).map(Self::only_modalities));
        let mods = CellAnswer { words, said, pid };
        self.app.remote.modalities.put(key, mods.clone(), now);
        mods
    }

    fn only_modalities(raw: &Value) -> Value {
        let fields = raw.as_object().into_iter().flatten();
        let kept: Map<String, Value> = fields
            .filter(|(key, _)| matches!(key.as_str(), "vision" | "video" | "audio"))
            .map(|(key, said)| (key.clone(), json!(Coerce::truthy(Some(said)))))
            .collect();
        Value::Object(kept)
    }

    /// A `/props` modalities object as `{vision, video, audio}` flags; `None` when nothing usable is there.
    pub fn normalize_modalities(raw: Option<&Value>) -> Value {
        let Some(raw) = raw.filter(|raw| raw.is_object()) else {
            return Value::Null;
        };
        let kept = Self::only_modalities(raw);
        if Coerce::truthy(Some(&kept)) { kept } else { Value::Null }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// A scout that answers one request with `answer`, and says what it was asked.
    fn scout_once(answer: &'static str) -> (u16, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(socket.try_clone().unwrap()).read_line(&mut line).unwrap();
            (&socket).write_all(answer.as_bytes()).unwrap();
            line
        });
        (port, asked)
    }

    /// A report of the machine `box`: one card, and two running cells — `c1` generating, `c2` an engine that says no speed at all.
    fn report(used_mib: i64) -> Value {
        json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.5"},
               "gpus": [{"index": 0, "name": "RTX", "memoryUsedMiB": used_mib, "utilizationGpuPct": 7, "powerDrawW": 55}],
               "llamaNodes": [{"id": "c1", "running": true, "phase": "running", "promptTps": 120.5, "genTps": 33.25, "requestsProcessing": 1},
                              {"id": "c2", "running": true, "phase": "running"}]})
    }

    /// The samples the board shows of the card and of the two cells: (card, c1, c2).
    fn shown(app: &App) -> (usize, Option<usize>, Option<usize>) {
        let cells = RemoteCells::of(app);
        (
            cells.gpu_history("box", 0).len(),
            cells.tps_history("box", "c1").map(|rows| rows.len()),
            cells.tps_history("box", "c2").map(|rows| rows.len()),
        )
    }

    #[test]
    fn a_read_of_the_board_takes_no_sample_and_each_new_report_takes_one_on_the_tick() {
        let folder = TestFolder::new("histories-tick");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        crate::fleet::reports::FleetReads::of(&app).record(&report(2048), false).unwrap();
        for _ in 0..5 {
            clock.pass(1);
            drop(crate::topology::TopologyState::of(&app).state(false).unwrap());
        }
        assert_eq!(
            shown(&app),
            (0, None, None),
            "issue #85: five reads of the board take no sample — each open tab made the histories run faster"
        );
        RemoteCells::of(&app).sample_reports();
        assert_eq!(
            shown(&app),
            (1, Some(1), None),
            "the tick takes one sample of the report; the cell that says no speed has no history"
        );
        assert_eq!(
            RemoteCells::of(&app).gpu_history("box", 0)[0],
            json!([1000, 2048.0, 7.0, 55.0]),
            "the sample is the report's, at its moment"
        );
        RemoteCells::of(&app).sample_reports();
        clock.pass(5);
        RemoteCells::of(&app).sample_reports();
        assert_eq!(
            shown(&app),
            (1, Some(1), None),
            "negative: a tick with no newer report takes none — a report is sampled once"
        );
        crate::fleet::reports::FleetReads::of(&app).record(&report(4096), false).unwrap();
        RemoteCells::of(&app).sample_reports();
        assert_eq!(shown(&app), (2, Some(2), None), "a newer report: one more sample of each");
    }

    #[test]
    fn the_board_says_no_speed_history_for_a_cell_that_measured_none() {
        let folder = TestFolder::new("histories-board");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        crate::fleet::reports::FleetReads::of(&app).record(&report(2048), false).unwrap();
        RemoteCells::of(&app).sample_reports();
        let board = crate::topology::TopologyState::of(&app).state(false).unwrap();
        let node = &board["nodes"][0];
        let cell =
            |id: &str| node["servers"].as_array().unwrap().iter().find(|row| row["cellId"] == id).cloned().unwrap_or(Value::Null);
        assert_eq!(cell("c1")["tpsHistory"], json!([[1000, 120.5, 33.25]]), "a generating cell's speed as measured");
        assert!(
            cell("c2").get("tpsHistory").is_none(),
            "negative: a cell that measured no speed has no history at all, not a row of nulls drawn as zero"
        );
        assert_eq!(node["gpus"][0]["history"], json!([[1000, 2048.0, 7.0, 55.0]]), "the card's history as the tick took it");
        assert!(node["cpu"].get("history").is_none(), "negative: the processor's history went — nothing on the page drew it");
    }

    #[test]
    fn an_idle_cell_measures_zero_and_a_quiet_machine_s_samples_age_out() {
        let folder = TestFolder::new("histories-age");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let mut idle = report(2048);
        idle["llamaNodes"][0]["requestsProcessing"] = json!(0);
        crate::fleet::reports::FleetReads::of(&app).record(&idle, false).unwrap();
        RemoteCells::of(&app).sample_reports();
        assert_eq!(
            RemoteCells::of(&app).tps_history("box", "c1"),
            Some(vec![json!([1000, 0.0, 0.0])]),
            "a running cell nobody asks measures zero: a figure, not an absence"
        );
        clock.pass(RemoteCells::HISTORY_RETENTION as u64);
        RemoteCells::of(&app).sample_reports();
        assert_eq!(shown(&app), (1, Some(1), None), "negative: a sample as old as the retention stays");
        clock.pass(1);
        RemoteCells::of(&app).sample_reports();
        assert_eq!(
            shown(&app),
            (0, None, None),
            "a machine that said nothing for longer than the retention keeps no samples standing"
        );
    }

    #[test]
    fn a_cell_is_asked_through_its_machine_s_scout() {
        let folder = TestFolder::new("cell-through-scout");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let (port, asked) = scout_once("HTTP/1.1 200 OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"status\":\"ok\"}");
        let way = CellDoorway::of(&app, &json!({"agentUrl": format!("http://127.0.0.1:{port}")}), "c22035").unwrap();
        assert_eq!(RemoteCells::of(&app).llama_health(&way, "/health"), "ok");
        assert_eq!(asked.join().unwrap(), "GET /api/cell/c22035/health HTTP/1.1\r\n", "the door's path, not the cell's port");
    }

    /// Issue #771: another machine has the address by now, and its scout refuses the question. An unknown 4xx of a cell's own server says that the server
    /// lives; this one says that nobody asked the cell.
    #[test]
    fn a_refusal_of_another_machine_is_no_word_of_a_cell_s_health() {
        let folder = TestFolder::new("health-other-machine");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let health = |status: &'static str, body: &'static [u8]| {
            let scout = StandIn::serving_at_once(move |_| StandIn::answer(status, "", body));
            let way = CellDoorway::of(&app, &json!({"id": "hotel", "agentUrl": scout.address()}), "c1").unwrap();
            RemoteCells::of(&app).command_cell_health(&way, "/health", Some(true), false)["status"].clone()
        };
        let refused = br#"{"error": "another machine answers at this address", "scoutHostId": "india"}"#;
        assert_eq!(health("421 Misdirected Request", refused), "down");
        assert_eq!(health("421 Misdirected Request", b"{}"), "ok", "negative: the code alone names no other machine");
        assert_eq!(health("404 Not Found", b"{}"), "broken", "a missing health path is distinct from another machine's refusal");
    }

    #[test]
    fn a_command_cell_with_no_health_path_is_as_well_as_its_port_listens() {
        let folder = TestFolder::new("command-listens");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        // A scout nobody runs: a cell with no health path is not asked, its scout's word on its port is read.
        let way = CellDoorway::of(&app, &json!({"agentUrl": "http://127.0.0.1:1"}), "c1").unwrap();
        let cells = RemoteCells::of(&app);
        assert_eq!(cells.command_cell_health(&way, "", Some(true), false)["status"], "ok");
        assert_eq!(cells.command_cell_health(&way, "", Some(false), false)["status"], "down");
        assert_eq!(cells.command_cell_health(&way, " ", None, false)["status"], "unknown", "negative: not known is not down");
        let ready = [Some(true), Some(false), None].map(|listening| cells.command_cell_ready(&way, "", listening));
        assert_eq!(ready, [true, false, true], "and as ready");
    }

    #[test]
    fn a_health_path_typed_without_its_slash_is_asked_like_any_other() {
        let folder = TestFolder::new("command-slash");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let (port, asked) = scout_once("HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
        let way = CellDoorway::of(&app, &json!({"agentUrl": format!("http://127.0.0.1:{port}")}), "c1").unwrap();
        assert!(RemoteCells::of(&app).command_cell_ready(&way, "ready", None));
        assert_eq!(asked.join().unwrap(), "GET /api/cell/c1/ready HTTP/1.1\r\n");
    }

    #[test]
    fn a_rate_is_none_while_nobody_is_served() {
        let (prompt, generated) = (json!(5.0), json!(9.0));
        let (first, second, idle) = TokenRates::now(Some(&prompt), Some(&generated), Some(&json!(0)));
        assert!(first.is_none() && second.is_none() && idle);
        let (first, _, idle) = TokenRates::now(Some(&prompt), Some(&generated), Some(&json!(1)));
        assert!(first.is_some() && !idle);
        assert!(TokenRates::count(Some(&json!(true))).is_none());
        assert!(TokenRates::count(Some(&json!(1.5))).is_none());
    }

    #[test]
    fn a_cell_says_its_state_in_one_shape() {
        for code in [404, 409] {
            assert_eq!(RemoteCells::health_of_answer(code, br#"{"error":"no such cell"}"#, "/h")["status"], "broken");
        }
        let down = RemoteCells::health_of_answer(401, b"", "/h");
        assert_eq!(down["status"], "broken");
        let loading = RemoteCells::health_of_answer(200, br#"{"status":"downloading","downloadedBytes":5,"totalBytes":9}"#, "/h");
        assert_eq!(loading["status"], "downloading");
        assert_eq!(loading["downloadedBytes"], 5);
        assert_eq!(loading["meta"]["status"], "downloading");
        let broken = RemoteCells::health_of_answer(500, b"nope", "/h");
        assert_eq!(broken["error"], "HTTP 500 on /h");
        assert_eq!(RemoteCells::health_of_answer(200, b"{}", "/h")["status"], "ok");
    }

    /// Issue #141: InferSSD's server, a fork of llama.cpp's, listens before it loads its model and answers 503 «Loading model» meanwhile;
    /// the board drew every start of it «does not answer» for those seconds.
    #[test]
    fn a_server_that_says_it_loads_its_model_is_on_its_way_not_broken() {
        let llama = br#"{"error":{"code":503,"message":"Loading model","type":"unavailable_error"}}"#;
        let loading = RemoteCells::health_of_answer(503, llama, "/health");
        assert_eq!((loading["status"].clone(), loading.get("error").cloned()), (json!("loading"), None));
        let dead = RemoteCells::health_of_answer(503, b"", "/health");
        assert_eq!(
            (dead["status"].clone(), dead["error"].clone()),
            (json!("broken"), json!("HTTP 503 on /health")),
            "negative: a 503 that says nothing is a server that does not answer: a dead engine says so"
        );
        assert_eq!(
            RemoteCells::health_of_answer(500, llama, "/health")["status"],
            "broken",
            "negative: only a 503 says it loads"
        );
    }

    #[test]
    fn modalities_keep_only_what_the_board_knows() {
        assert_eq!(RemoteCells::normalize_modalities(Some(&json!({"vision": 1, "other": 1}))), json!({"vision": true}));
        assert_eq!(RemoteCells::normalize_modalities(Some(&json!({"other": 1}))), Value::Null);
        assert_eq!(RemoteCells::normalize_modalities(None), Value::Null);
    }

    #[test]
    fn a_history_holds_one_sample_a_moment() {
        let mut buffer = Vec::new();
        RemoteCells::keep(&mut buffer, 100, json!([100, 1]));
        RemoteCells::keep(&mut buffer, 100, json!([100, 2]));
        assert_eq!(buffer, [json!([100, 2])], "the newest of a moment over an older one");
        RemoteCells::keep(&mut buffer, 101, json!([101, 3]));
        assert_eq!(
            RemoteCells::shown(&buffer),
            [json!([100, 2]), json!([101, 3])],
            "negative: a new moment is a sample of its own"
        );
    }
}
