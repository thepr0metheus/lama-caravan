//! A scout's report in the shape the record keeps.

use super::*;
use crate::config::shown::ShownLine;
use crate::domain::before_inventory::ReportedHomes;
use rules::{ScoutTarget, Temperatures, TemperaturesUnread};

/// `(id, state, [(port, state)])` of a machine's model, as far as a change of it matters.
/// A model of a machine's entry as a report says it: its name, its state, and each copy by its cell, the port its run holds and its state.
pub(super) type ReportedModel = (String, String, Vec<(String, i64, String)>);

/// A scout's report in the shape the record keeps.
pub struct HostReport;

impl HostReport {
    pub(super) const GPU_FIELDS: [&'static str; 13] = [
        "index",
        "uuid",
        "name",
        "vendor",
        "driverStatus",
        "memoryTotalMiB",
        "memoryUsedMiB",
        "memoryFreeMiB",
        "utilizationGpuPct",
        "temperatureC",
        "powerDrawW",
        // The card's bus, since scout 2.45.0: what weights left in RAM come to it over (the board's estimate of the speed).
        "pcieGen",
        "pcieWidth",
    ];

    pub(super) fn cut(raw: Option<&Value>, most: usize) -> String {
        let text: String = Coerce::stripped(raw).chars().take(most).collect();
        Coerce::strip(&text).to_string()
    }

    pub(super) fn cut_raw(raw: Option<&Value>, most: usize) -> String {
        Coerce::text(raw).chars().take(most).collect()
    }

    /// The GPU inventory a scout reports in its heartbeat.
    pub fn gpus(raw: Option<&Value>) -> Vec<Value> {
        let mut gpus = Vec::new();
        for item in raw.and_then(Value::as_array).into_iter().flatten().take(8).filter(|item| item.is_object()) {
            let mut row = Map::new();
            for key in Self::GPU_FIELDS {
                if let Some(said) = item.get(key).filter(|said| !said.is_null()) {
                    let shown = Coerce::str_of(Some(said));
                    let shown = Coerce::strip(&shown);
                    if !shown.is_empty() {
                        row.insert(key.to_string(), json!(shown.chars().take(80).collect::<String>()));
                    }
                }
            }
            if Coerce::truthy(row.get("name")) {
                gpus.push(Value::Object(row));
            }
        }
        gpus
    }

    /// A scout's word on its fresh llama.cpp build as the record keeps it.
    pub(super) fn suspect(raw: Option<&Value>) -> Value {
        let Some(raw) = raw.filter(|raw| raw.is_object()) else {
            return Value::Null;
        };
        if raw.get("suspect") != Some(&json!(true)) {
            return json!({"suspect": false});
        }
        // absent-ok: `int(raw.get(key) or 0)`, with 0 for what is no number: a count not said is none.
        let number = |key: &str| Coerce::whole(raw.get(key));
        let candidate =
            raw.get("restoreCandidate").filter(|candidate| candidate.is_object() && Coerce::truthy(candidate.get("id")));
        let restore = candidate.map_or(Value::Null, |candidate| {
            let kept: Map<String, Value> = ["id", "commit", "version", "builtAt", "sizeMb"]
                .iter()
                .filter_map(|key| candidate.get(*key).map(|said| ((*key).to_string(), said.clone())))
                .collect();
            Value::Object(kept)
        });
        json!({
            "suspect": true, "crashes15m": number("crashes15m"), "builtAt": number("builtAt"),
            "currentCommit": Self::cut_raw(raw.get("currentCommit"), 40),
            "firstSeenAt": number("firstSeenAt"), "lastSeenAt": number("lastSeenAt"), "restoreCandidate": restore,
        })
    }

    pub(super) fn compute_apps(raw: Option<&Value>) -> Vec<Value> {
        let apps = raw.and_then(Value::as_array).into_iter().flatten().take(64).filter(|app| app.is_object());
        apps.filter_map(|app| {
            let (pid, used) = (Coerce::int_or_zero(app.get("pid"))?, Coerce::int_or_zero(app.get("usedMiB"))?);
            Some(json!({"gpuUuid": Self::cut_raw(app.get("gpuUuid"), 80), "pid": pid, "name": Self::cut(app.get("name"), 60), "usedMiB": used}))
        })
        .collect()
    }

    pub(super) fn cpu(raw: Option<&Value>) -> Value {
        let mut cpu = Map::new();
        let Some(raw) = raw.filter(|raw| raw.is_object() && Coerce::truthy(Some(*raw))) else {
            return Value::Object(cpu);
        };
        for key in ["loadPct", "ncpu", "logicalCores", "physicalCores", "availableCores"] {
            if let Some(said) = raw.get(key).filter(|said| !said.is_null()) {
                cpu.insert(key.to_string(), said.clone());
            }
        }
        if let Some(ram) = raw.get("ram").filter(|ram| ram.is_object()) {
            cpu.insert("ram".to_string(), json!({"usedGb": ram.get("usedGb"), "totalGb": ram.get("totalGb")}));
        }
        Value::Object(cpu)
    }

    pub(super) fn node(raw: &Value) -> Value {
        if !raw.is_object() {
            return json!({});
        }
        let pids = raw.get("pids").and_then(Value::as_array).into_iter().flatten();
        let pids: Vec<&Value> = pids.filter(|pid| pid.as_i64().is_some_and(|pid| pid > 1)).take(64).collect();
        let ctx_max = raw.get("ctxMax").filter(|said| Coerce::truthy(Some(*said))).or_else(|| raw.get("nCtx"));
        let tail: Vec<char> = Coerce::text(raw.get("startingTail")).chars().collect();
        let tail: String = tail.iter().skip(tail.len().saturating_sub(1500)).collect();
        // absent-ok: `int(raw.get(key) or 0)`: what is not said to be read is none so far.
        let count = |key: &str| Coerce::whole(raw.get(key));
        let object = |key: &str| raw.get(key).filter(|said| said.is_object());
        let size = |key: &str| EngineReport::size(raw.get(key));
        let node = json!({
            // The cell by its name since scout 2.46; a scout of before names none, and its port names the cell `c<port>` (ServerCells::node_cell).
            "id": raw.get("id").filter(|said| said.is_string()).and_then(CellId::read),
            "running": Coerce::truthy(raw.get("running")),
            // The port this run of the cell leased; none while it holds none.
            "port": raw.get("port"),
            "modelPath": ShownLine::model(Self::cut_raw(raw.get("modelPath"), 300)), // a line of a start loses its keys (#772)
            "mmprojPath": Self::cut_raw(raw.get("mmprojPath"), 300),
            "specPath": Self::cut_raw(raw.get("specPath"), 300),
            "specType": Self::cut_raw(raw.get("specType"), 40),
            "uptimeSec": raw.get("uptimeSec"),
            "pid": raw.get("pid"),
            "pids": pids,
            "ramBytes": size("ramBytes"), "ownRamBytes": size("ownRamBytes"), // the second of #761, none of a scout before it
            // What the cell's own memory scope says — its charge against the ceilings the scout gave it (#183). Said as the scout
            // said it: numbers of the machine, for the board to weigh, and `null` for a cell that runs in no scope of its own.
            "memory": Self::scope_memory(raw.get("memory")),
            // A refusal says what to do after why: Strata's "no room" ran to 270 characters and lost its advice at 200 (2026-11-03).
            "lastError": Self::cut_raw(raw.get("lastError"), 500),
            "phase": Self::cut_raw(raw.get("phase"), 20),
            "downloadedBytes": count("downloadedBytes"),
            "totalBytes": count("totalBytes"),
            "downloadingFile": Self::cut_raw(raw.get("downloadingFile"), 200),
            "downloadBytesPerSec": EngineReport::size(raw.get("downloadBytesPerSec")),
            "readBytes": size("readBytes"), "readBytesPerSec": size("readBytesPerSec"), "modelBytes": size("modelBytes"),
            "mappedFiles": MappedFiles::kept(raw.get("mappedFiles")), // #516, none before scout 2.74
            "expertCells": ExpertCells::kept(raw.get("expertCells"), raw.get("expertCellsOnDisk")), // #661, none before scout 2.76
            "promptTps": raw.get("promptTps"), "genTps": raw.get("genTps"),
            "requestsProcessing": raw.get("requestsProcessing"),
            "noMetrics": raw.get("noMetrics") == Some(&json!(true)),
            "requestsWaiting": raw.get("requestsWaiting"),
            "ctxMax": ctx_max, "ctxUsed": raw.get("ctxUsed"),
            "modalities": RemoteCells::normalize_modalities(raw.get("modalities")),
            "firewall": object("firewall"),
            "crash": object("crash"),
            "listening": raw.get("listening").filter(|said| said.is_boolean()),
            "startingTail": tail,
            "launchDiskNewer": raw.get("launchDiskNewer").and_then(Value::as_array).map(|said| LaunchFiles::disk_newer(said)),
        });
        let node = MachineModels::with_loading(node, raw.get(MachineModels::LOADING));
        PeakKeep::said_in(AssemblyRuns::said_in(Self::with_ready(node, raw), raw), raw)
    }

    /// The run's own health address and first ready time. Older scouts omit them. An empty address checks the listener alone.
    fn with_ready(mut node: Value, raw: &Value) -> Value {
        if let Some(path) = raw.get("healthPath").and_then(Value::as_str) {
            Coerce::put(&mut node, "healthPath", json!(path));
        }
        if let Some(ready) = RunMeasure::clean(raw.get("ready")) {
            Coerce::put(&mut node, "ready", ready);
        }
        node
    }

    /// What a cell's own memory scope says of the machine's memory: its charge, the ceilings it was given, and how far it was
    /// pushed under them (#183). Kept as the five figures the board weighs, each a number or none — a scout is a program on
    /// somebody's machine, and what it says of memory lands on this controller's disk and on every drawing of the cell. `null`
    /// where the scout said no scope: a cell that runs in none has no ceiling to be squeezed by.
    fn scope_memory(said: Option<&Value>) -> Value {
        if !said.is_some_and(Value::is_object) {
            return Value::Null;
        }
        let figure = |key: &str| said.and_then(|said| said.get(key)).and_then(Coerce::int).map_or(Value::Null, |n| json!(n));
        // Whose number the soft ceiling is ("operator" or "rule", issue #192). A word the scout names, kept as a word and never
        // turned into a figure here: the board reads it to say whose ceiling a card shows.
        // absent-ok: a scout too old to name an author names none, and the card says whose ceiling it is not rather than a word of its own.
        let author = said.and_then(|said| said.get("highSaid")).and_then(Value::as_str).map_or(Value::Null, |word| json!(word));
        json!({
            "chargeBytes": figure("chargeBytes"),
            "highBytes": figure("highBytes"),
            "maxBytes": figure("maxBytes"),
            "highEvents": figure("highEvents"),
            "stallMicros": figure("stallMicros"),
            "highSaid": author,
        })
    }

    /// A cell's run as the record keeps it: when it started (`startedAt`, this controller's clock at the report less the run's
    /// `uptimeSec`), not how long ago — an age changed with every report and the board's picture with it (issue #85), and the page
    /// counts the uptime itself. A run that says no uptime says no start.
    pub(super) fn started(mut node: Value, now: i64) -> Value {
        let up = node.get("uptimeSec").and_then(Coerce::int).filter(|up| *up >= 0);
        if let Some(row) = node.as_object_mut() {
            row.remove("uptimeSec");
            if let Some(up) = up {
                row.insert("startedAt".to_string(), json!(now - up));
            }
        }
        node
    }

    /// How far apart two reports of one run may put its start and still mean the same moment: the start is a report's moment less its
    /// uptime, two whole seconds of two clocks, and came out a second either side from one report to the next.
    pub const STEADY_SECONDS: i64 = 2;

    /// Two starts of one process, told by its number, are one while they are less than this apart: a report of a machine whose model hangs
    /// is late by as long as its scout waited for that model, and every start reckoned from it is later by as much (#781). No machine gives
    /// a number out again within a minute.
    const ONE_PROCESS_SECONDS: i64 = 60;

    /// Each run's start kept as the record before said it, while both mean one start of one cell: a start that wobbled by a second made a
    /// new picture of the board with every report. Another number is another process, however near its start. Two reports that name no
    /// process are told apart by the start alone, within `STEADY_SECONDS`: a minute would hide a restart.
    pub fn steady(previous: &Value, report: &mut Value) {
        let before: Vec<Value> = ["llamaNodes", "llamaNode"]
            .iter()
            .flat_map(|key| match previous.get(*key) {
                Some(Value::Array(rows)) => rows.clone(),
                Some(row @ Value::Object(_)) => vec![row.clone()],
                _ => Vec::new(),
            })
            .collect();
        let same_run = |old: &Value, new: &Value| {
            ServerCells::node_cell(old).is_some()
                && ServerCells::node_cell(old) == ServerCells::node_cell(new)
                && old.get("pid") == new.get("pid")
        };
        let mut keep = |node: &mut Value| {
            let Some(at) = node.get("startedAt").and_then(Value::as_i64) else {
                return;
            };
            let named = node.get("pid").and_then(Value::as_i64).is_some_and(|pid| pid > 0);
            let one = |apart: i64| if named { apart < Self::ONE_PROCESS_SECONDS } else { apart <= Self::STEADY_SECONDS };
            let kept =
                before.iter().filter(|old| same_run(old, node)).find_map(|old| old.get("startedAt").and_then(Value::as_i64));
            if let Some(kept) = kept.filter(|kept| one((kept - at).abs())) {
                Coerce::put(node, "startedAt", json!(kept));
            }
        };
        if let Some(rows) = report.get_mut("llamaNodes").and_then(Value::as_array_mut) {
            rows.iter_mut().for_each(&mut keep);
        }
        if let Some(row) = report.get_mut("llamaNode").filter(|row| row.is_object()) {
            keep(row);
        }
    }

    /// The report as a record. The engines installed (`installedEngines`, scout 2.56.0, #222) are `null` from a scout that does not say
    /// them: not knowing what it installed, never "nothing installed". Two jobs an older scout reports are kept no more: of an install
    /// (`engineInstall`, before 2.80.0) — the caravan installs nothing since #715 — and of a version's trial (`engineTrial`, before
    /// 2.81.0), for it tries none since #760. The homes of before that stand (`homesBefore`, 2.71.0, #422) are said only by a scout that
    /// says them (`ReportedHomes::with`).
    pub fn of(payload: &Value, now: i64) -> Result<Value, AppError> {
        let host = payload.get("host").filter(|host| host.is_object());
        let at = |key: &str| host.and_then(|host| host.get(key));
        let host_id = HostRecord::reported_id(payload)?;
        let raw_nodes = payload.get("llamaNodes").and_then(Value::as_array);
        let read = |raw: &Value| Self::started(Self::node(raw), now);
        let mut nodes: Vec<Value> = raw_nodes.into_iter().flatten().filter(|node| node.is_object()).map(read).collect();
        let one = payload.get("llamaNode").map_or_else(|| json!({}), read);
        let node = if Coerce::truthy(Some(&one)) { one } else { nodes.first().cloned().unwrap_or_else(|| json!({})) };
        if nodes.is_empty() && Coerce::truthy(Some(&node)) {
            nodes.push(node.clone());
        }
        let object = |key: &str| payload.get(key).filter(|said| said.is_object()).cloned().unwrap_or_else(|| json!({}));
        // The cells the scout starts with its machine, by their names; a scout of before said their ports, which name the cells `c<port>`.
        let cells = payload.get("autostart").and_then(Value::as_array);
        let autostart = cells.map(|said| said.iter().filter_map(CellId::read).collect::<BTreeSet<_>>());
        let telemetry = payload.get("telemetry").filter(|said| said.is_object()).map(|said| {
            let kept: Map<String, Value> = ["watchedSeconds", "idleSeconds", "retentionSeconds"]
                .iter()
                .filter_map(|key| said.get(*key).map(|value| ((*key).to_string(), value.clone())))
                .collect();
            Value::Object(kept)
        });
        let name = Self::cut(at("name"), 120);
        let record = json!({
            "id": host_id,
            "name": if at("name").is_some_and(|said| Coerce::truthy(Some(said))) { name } else { host_id.clone() },
            "hostname": Self::cut(at("hostname"), 160), "ip": Self::cut(at("ip"), 80),
            "agentUrl": Self::cut(payload.get("agentUrl"), 240),
            "gpus": Self::gpus(payload.get("gpus")),
            "gpuError": Self::cut(payload.get("gpuError"), 200),
            "computeApps": Self::compute_apps(payload.get("computeApps")),
            "engines": EngineReport::engines(payload.get("engines")),
            "cpu": Self::cpu(payload.get("cpu")),
            "platform": Self::cut(payload.get("platform"), 40),
            "driver": DriverOutlook::clean(payload.get("driver").unwrap_or(&Value::Null)),
            "llamaNode": node,
            "llamaNodes": nodes,
            "llamaBinaryVersion": Self::cut(payload.get("llamaBinaryVersion"), 120),
            "prismRuntime": object("prismRuntime"),
            "buildFlags": object("buildFlags"),
            "llamaBinaryMtime": Self::cut(payload.get("llamaBinaryMtime"), 30),
            "llamaUpdate": object("llamaUpdate"),
            "installedEngines": InstalledEngines::clean(payload.get("installedEngines")),
            "scoutVersion": Self::cut(payload.get("scoutVersion"), 40),
            "autostart": autostart,
            "llamaSuspect": Self::suspect(payload.get("llamaSuspect")),
            "telemetry": telemetry,
            "entryModels": MachineModels::clean(payload.get("entryModels")),
            "modelCache": ModelCacheFacts::clean(payload.get("modelCache")),
            "firstSeen": now, "lastSeen": now,
        });
        let record = Self::with_temperatures(Self::with_release(record, payload), payload);
        Ok(CardsRead::with(ReportedHomes::with(record, payload), payload))
    }

    /// How hot each part of the machine is (scout 2.68.0, #340), the rows `rules::Temperatures` reads: no word at all from a scout that says
    /// none, which does not know its machine's sensors — not a machine with none —, so the record of every scout before keeps its shape.
    /// Beside an empty list, why it is empty in the scout's word (#371, `rules::TemperaturesUnread`): kept only as a word the rule knows,
    /// so a scout from before the word leaves an empty list with no reason, and the page says that, not «no sensors».
    fn with_temperatures(mut record: Value, payload: &Value) -> Value {
        let kept = Temperatures::kept(payload.get("temperatures"));
        let why = TemperaturesUnread::kept(payload.get("temperaturesUnread"), kept.as_ref());
        if let (Some(kept), Some(fields)) = (kept, record.as_object_mut()) {
            fields.insert("temperatures".to_string(), kept);
            if let Some(why) = why {
                fields.insert("temperaturesUnread".to_string(), why);
            }
        }
        record
    }

    /// The release the scout says it runs, and the platform it was built for. Said only by a scout installed as one, and no word at all from the
    /// others, not an empty one: nothing here stands for a release without a name, and a scout that names no platform is one of before
    /// 2026-11-15 (fleet/scout_bundle.rs, RunningScout).
    fn with_release(mut record: Value, payload: &Value) -> Value {
        if payload.get(ScoutTarget::CHECKS) == Some(&Value::Bool(true)) {
            Coerce::put(&mut record, ScoutTarget::CHECKS, json!(true));
        }
        for key in ["scoutCommit", "scoutPlatform"] {
            let word = Self::cut(payload.get(key), 40);
            if !word.is_empty() {
                Coerce::put(&mut record, key, json!(word));
            }
        }
        record
    }

    /// A scout's `/api/state` in the shape of its heartbeat, so that a pull and a beat are stored alike.
    pub fn of_state(state: &Value, agent_url: &str, now: i64) -> Value {
        let or_empty =
            |key: &str, otherwise: Value| state.get(key).filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or(otherwise);
        let object = |key: &str| state.get(key).filter(|said| said.is_object()).cloned();
        let list = |key: &str| state.get(key).filter(|said| said.is_array()).cloned();
        json!({
            "host": or_empty("host", json!({})),
            "gpus": or_empty("gpus", json!([])),
            CardsRead::FIELD: state.get(CardsRead::FIELD),
            "computeApps": or_empty("computeApps", json!([])),
            "engines": state.get("engines"),
            "cpu": or_empty("cpu", json!({})),
            "temperatures": list("temperatures"),
            "temperaturesUnread": state.get("temperaturesUnread"),
            "platform": or_empty("platform", json!("")),
            "driver": state.get("driver"),
            "llamaNode": or_empty("llamaNode", json!({})),
            "llamaNodes": or_empty("llamaNodes", json!([])),
            "uptimeSec": state.get("uptimeSec"),
            "llamaBinaryVersion": or_empty("llamaBinaryVersion", json!("")),
            "prismRuntime": object("prismRuntime").unwrap_or_else(|| json!({})),
            "buildFlags": object("buildFlags"),
            "llamaBinaryMtime": or_empty("llamaBinaryMtime", json!("")),
            "llamaUpdate": object("llamaUpdate").unwrap_or_else(|| json!({})),
            "installedEngines": list("installedEngines"),
            "homesBefore": list("homesBefore"),
            ScoutTarget::CHECKS: state.get(ScoutTarget::CHECKS),
            "scoutVersion": or_empty("scoutVersion", json!("")),
            "scoutCommit": state.get("scoutCommit"),
            "scoutPlatform": state.get("scoutPlatform"),
            "autostart": list("autostart"),
            "autostartRequests": object("autostartRequests"),
            "autostartRefused": object("autostartRefused"),
            "llamaSuspect": object("llamaSuspect"),
            "telemetry": object("telemetry"),
            "entryModels": list("entryModels"),
            "modelCache": object("modelCache"),
            "agentUrl": agent_url,
            "time": or_empty("time", json!(now)),
        })
    }
}
