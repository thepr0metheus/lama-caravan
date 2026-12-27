//! What of a machine's record is a figure: a measurement that moves from one report to the next while nobody does anything there — a
//! card's load and heat, a cell's speed, a download's bytes, the moment of the report itself. The rest of the record is what the machine
//! is and what runs on it: its cards, its cells and their phases, the models of its entry, its engines, its cache's settings, its scout.
//!
//! Figures live in memory alone (issue #105): the scout says them again within seconds, and the admin document was rewritten for them on
//! the NAS's disks, 737 KB every five minutes, though nothing else had moved (measured 2026-11-14). What the machine is goes to the file
//! when it changes: the controller decides from it before the machine's first report after a restart — a start's command line and its
//! card, whether a deleted cell's autostart is let go, the routers' outputs, a cache that is off — and a record without it would start a
//! cell over the network, or bring a deleted one back (the audit of 2026-11-15, in the merge request of issue #105).

use rules::Coerce;
use serde_json::Value;

/// The figures of a machine's record, field by field, and the record without them.
pub struct HostFigures;

impl HostFigures {
    /// The controller alone remembers which cards were absent from consecutive reports.
    pub(crate) const GAPS: &'static str = "onDemandCardGaps";

    /// The record's own: when it was heard and the moments it says of itself, the processes on its cards, how hot each of its parts runs (#340: a record read from the file
    /// says none until the next report, not knowing and not a cold machine), the scout's counters of its watch, a build's progress, the
    /// crashes of the last quarter of an hour. No record holds an install job since #715, nor an engine's trial since #760
    /// (`HostReport::of`).
    const RECORD: [&'static str; 10] = [
        Self::GAPS,
        "lastSeen",
        "gpusReadAt",
        "time",
        "computeApps",
        "temperatures",
        "temperaturesUnread",
        "telemetry",
        "llamaUpdate",
        "llamaSuspect",
    ];
    /// Of each card: what of it is used, how hot and how hungry it runs.
    const CARD: [&'static str; 5] = ["memoryUsedMiB", "memoryFreeMiB", "utilizationGpuPct", "temperatureC", "powerDrawW"];
    /// Of the processor, and of its RAM.
    const CPU: [&'static str; 1] = ["loadPct"];
    const RAM: [&'static str; 1] = ["usedGb"];
    /// Of each cell: what it holds, and what of it is its own (#761), its charge against the ceilings of its own memory scope, its download and its reading of the
    /// weights, what it maps of each of its model files and how much of that is in memory (#502, #516), how many cells of Basalt's
    /// experts map lie in its file (#661), the most its run held of memory and cards (`peak`, #712: it rises with every report while a build loads, and
    /// its slot keeps it), its speed, its requests, what its window holds, the tail of its start's log. When its run started (`startedAt`) is no figure: the record keeps the
    /// start, which a report says again as it was (`HostReport::steady`), not the uptime that moved with every report.
    const CELL: [&'static str; 18] = [
        "ramBytes",
        "ownRamBytes",
        "memory",
        "downloadedBytes",
        "totalBytes",
        "downloadingFile",
        "downloadBytesPerSec",
        "readBytes",
        "readBytesPerSec",
        "mappedFiles",
        "expertCells",
        "peak",
        "promptTps",
        "genTps",
        "requestsProcessing",
        "requestsWaiting",
        "ctxUsed",
        "startingTail",
    ];
    /// Of each model of the entry, and of each of its copies: how many of its slots answer now.
    const MODEL: [&'static str; 1] = ["busy"];
    /// Of each engine installed from its package: what its folder weighs, which moves while its cells write beside it.
    const INSTALLED: [&'static str; 1] = ["sizeBytes"];
    /// Of each engine: what it holds, a download on its way; of each of its models, when it unloads (every request moves it on).
    const ENGINE: [&'static str; 2] = ["ramBytes", "downloading"];
    const ENGINE_MODEL: [&'static str; 1] = ["expiresAt"];
    /// Of each build's flags: when they were read (a reading that failed is read again every five minutes).
    const FLAGS: [&'static str; 1] = ["at"];
    /// Of the model cache: what it holds, what lies in it that is not its own, its disk, a move on its way; of the SSD cache the same.
    const CACHE: [&'static str; 7] = ["managedBytes", "foreign", "disk", "moving", "inventory", "madeBytes", "modelsBytes"];
    const SHELF: [&'static str; 6] = ["bytes", "modelsBytes", "madeBytes", "disk", "models", "inventory"];
    /// Of the engine's own data folders (issue #258): their weight and file counts; the list of paths is the operator's setting and stays in the file.
    const ENGINE_DATA: [&'static str; 2] = ["bytes", "files"];
    /// Of each named folder: whether it stands and what it weighs — measured, not kept.
    const ENGINE_DATA_DIR: [&'static str; 4] = ["exists", "bytes", "files", "disk"];

    /// The record without its figures: what the file keeps of it.
    pub fn without(record: &Value) -> Value {
        let mut kept = record.clone();
        Self::forget(&mut kept);
        kept
    }

    /// The same, in place.
    pub fn forget(kept: &mut Value) {
        Self::drop_from(Some(kept), &Self::RECORD);
        for card in Self::rows(kept, "gpus") {
            Self::drop_from(Some(card), &Self::CARD);
        }
        if let Some(cpu) = kept.get_mut("cpu") {
            Self::drop_from(cpu.get_mut("ram"), &Self::RAM);
            Self::drop_from(Some(cpu), &Self::CPU);
        }
        Self::drop_from(kept.get_mut("llamaNode"), &Self::CELL);
        for cell in Self::rows(kept, "llamaNodes") {
            Self::drop_from(Some(cell), &Self::CELL);
        }
        for model in Self::rows(kept, "entryModels") {
            for copy in Self::rows(model, "copies") {
                Self::drop_from(Some(copy), &Self::MODEL);
            }
            Self::drop_from(Some(model), &Self::MODEL);
        }
        for engine in Self::rows(kept, "engines") {
            for model in Self::rows(engine, "models") {
                Self::drop_from(Some(model), &Self::ENGINE_MODEL);
            }
            Self::drop_from(Some(engine), &Self::ENGINE);
        }
        for version in Self::rows(kept, "installedEngines") {
            Self::drop_from(Some(version), &Self::INSTALLED);
        }
        for flags in kept.get_mut("buildFlags").and_then(Value::as_object_mut).into_iter().flat_map(|all| all.values_mut()) {
            Self::drop_from(Some(flags), &Self::FLAGS);
        }
        if let Some(cache) = kept.get_mut("modelCache") {
            Self::drop_from(cache.get_mut("work"), &Self::SHELF);
            if let Some(data) = cache.get_mut("engineData") {
                Self::drop_from(Some(data), &Self::ENGINE_DATA);
                for row in Self::rows(data, "dirs") {
                    Self::drop_from(Some(row), &Self::ENGINE_DATA_DIR);
                }
            }
            Self::drop_from(Some(cache), &Self::CACHE);
        }
    }

    /// Whether the record holds a report this process heard: the moment of one is its first figure, and a record read from the file holds
    /// none until the machine's next report.
    pub fn heard(record: &Value) -> bool {
        Coerce::truthy(record.get("lastSeen"))
    }

    fn rows<'record>(record: &'record mut Value, key: &str) -> impl Iterator<Item = &'record mut Value> {
        record.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten()
    }

    fn drop_from(part: Option<&mut Value>, keys: &[&str]) {
        if let Some(fields) = part.and_then(Value::as_object_mut) {
            for key in keys {
                fields.shift_remove(*key);
            }
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A report as `HostReport::of` keeps it, the figures of the moment `at` and of a cell that serves.
    fn record(at: i64, load: f64, busy: i64) -> Value {
        json!({
            "id": "box", "name": "Box", "hostname": "box.lan", "ip": "10.0.0.2", "agentUrl": "http://10.0.0.2:8092",
            "gpus": [{"index": "0", "uuid": "GPU-a", "name": "RTX", "memoryTotalMiB": "24576", "memoryUsedMiB": format!("{}", 100 + busy),
                      "memoryFreeMiB": "1", "utilizationGpuPct": format!("{load}"), "temperatureC": "41", "powerDrawW": "31.5"}],
            "gpuError": "", "computeApps": [{"gpuUuid": "GPU-a", "pid": 7, "usedMiB": 100 + busy}],
            "engines": [{"kind": "ollama", "state": "running", "port": 11434, "ramBytes": at, "downloading": {"model": "m", "doneBytes": at},
                         "models": [{"name": "m", "loaded": true, "expiresAt": format!("{at}")}]}],
            "cpu": {"loadPct": load, "ncpu": 8, "ram": {"usedGb": load, "totalGb": 60.5}},
            "platform": "linux", "driver": null,
            "temperatures": [{"sensor": "k10temp@0000:00:18.3", "part": "processor", "tempC": 60.0 + load},
                             {"sensor": "gpu@0", "part": "card", "tempC": 41.0}],
            "llamaNode": {"id": "c1", "running": true, "port": 22004, "phase": "running", "startedAt": 50, "genTps": load, "requestsProcessing": busy,
                          "memory": {"chargeBytes": at, "highBytes": 42000000000_i64, "maxBytes": 48000000000_i64, "highEvents": busy, "stallMicros": at}},
            "llamaNodes": [{"id": "c1", "running": true, "port": 22004, "phase": "running", "startedAt": 50, "genTps": load, "requestsProcessing": busy,
                            "memory": {"chargeBytes": at, "highBytes": 42000000000_i64, "maxBytes": 48000000000_i64, "highEvents": busy, "stallMicros": at},
                            "mappedFiles": [{"path": "/m/a-00001-of-00002.gguf", "mappedBytes": 4096, "residentBytes": at},
                                            {"path": "/m/a-00002-of-00002.gguf", "mappedBytes": 8192, "residentBytes": busy}],
                            "ownRamBytes": at,
                            "expertCells": {"total": 640, "onDisk": busy},
                            "peak": {"ramMiB": at, "ramAt": at, "vramMiB": [{"card": 0, "mib": at, "at": at}]}}],
            "llamaBinaryVersion": "b1", "prismRuntime": {"supported": true}, "llamaBinaryMtime": "t",
            "buildFlags": {"llama-server": {"state": "failed", "error": "e", "at": at}},
            "llamaUpdate": {"running": false, "lastLine": format!("{at}")}, "scoutVersion": "2.48.0", "autostart": ["c1"],
            "llamaSuspect": {"suspect": false}, "telemetry": {"watchedSeconds": at},
            "entryModels": [{"id": "m", "state": "running", "slots": 2, "busy": busy, "copies": [{"id": "c1", "port": 22004, "state": "running", "slots": 2, "busy": busy}]}],
            "modelCache": {"keep": 1, "off": false, "dir": "/c", "dirChosen": true, "managedBytes": at, "disk": {"freeBytes": at},
                           "foreign": {"files": 0}, "work": {"dir": "/w", "chosen": true, "bytes": at, "inventory": []},
                           "engineData": {"dirs": [{"dir": "/home/u/Strata-data/mtp", "exists": true, "bytes": at, "files": 3}], "bytes": at, "files": 3}},
            "firstSeen": 10, "lastSeen": at, "gpusReadAt": at, "time": at,
        })
    }

    #[test]
    fn two_reports_that_differ_only_in_figures_keep_the_same_record() {
        let (one, two) = (HostFigures::without(&record(100, 1.0, 0)), HostFigures::without(&record(160, 93.5, 2)));
        assert_eq!(one, two, "a minute of serving moved figures only");
        assert_ne!(record(100, 1.0, 0), record(160, 93.5, 2), "negative: the reports themselves differ");
    }

    #[test]
    fn what_the_machine_is_and_what_runs_on_it_stays() {
        let kept = HostFigures::without(&record(100, 1.0, 0));
        for key in
            ["id", "name", "hostname", "ip", "agentUrl", "platform", "scoutVersion", "autostart", "firstSeen", "prismRuntime"]
        {
            assert!(kept.get(key).is_some(), "{key} stays");
        }
        assert_eq!(
            kept["gpus"],
            json!([{"index": "0", "uuid": "GPU-a", "name": "RTX", "memoryTotalMiB": "24576"}]),
            "the card, not its load"
        );
        assert_eq!(
            kept["llamaNodes"],
            json!([{"id": "c1", "running": true, "port": 22004, "phase": "running", "startedAt": 50}]),
            "the cell, its phase and when its run started"
        );
        assert!(kept["llamaNodes"][0].get("memory").is_none(), "a cell's charge against its ceilings moves with every report");
        assert!(
            kept["llamaNodes"][0].get("mappedFiles").is_none(),
            "what a cell holds in memory of each of its files moves with every report (#516): it is no reason to write the record"
        );
        assert!(
            kept["llamaNodes"][0].get("expertCells").is_none(),
            "how many cells of Basalt's map lie in its file moves with the length of a request (#661): it is no reason to write the record"
        );
        assert!(
            kept["llamaNodes"][0].get("peak").is_none(),
            "the most a run held rises with every report while its build loads (#712): it is no reason to write the record — its slot keeps it"
        );
        assert_eq!(kept["entryModels"][0]["copies"][0], json!({"id": "c1", "port": 22004, "state": "running", "slots": 2}));
        assert_eq!(
            kept["modelCache"],
            json!({"keep": 1, "off": false, "dir": "/c", "dirChosen": true, "work": {"dir": "/w", "chosen": true},
                   "engineData": {"dirs": [{"dir": "/home/u/Strata-data/mtp"}]}}),
            "the engine data folders' paths are the operator's setting and stay; their weight is measured and goes (issue #258)"
        );
        assert_eq!(kept["cpu"], json!({"ncpu": 8, "ram": {"totalGb": 60.5}}));
        assert_eq!(kept["engines"][0]["models"][0], json!({"name": "m", "loaded": true}));
        assert_eq!(kept["buildFlags"], json!({"llama-server": {"state": "failed", "error": "e"}}));
        for gone in [
            "lastSeen",
            "gpusReadAt",
            "time",
            "computeApps",
            "temperatures",
            "temperaturesUnread",
            "telemetry",
            "llamaUpdate",
            "llamaSuspect",
        ] {
            assert!(kept.get(gone).is_none(), "negative: {gone} is a figure");
        }
        assert!(HostFigures::heard(&record(100, 1.0, 0)) && !HostFigures::heard(&kept), "a kept record holds no report's moment");
    }

    #[test]
    fn a_record_of_another_shape_is_kept_as_it_is() {
        for odd in [json!({}), json!({"gpus": "none", "cpu": 5, "llamaNodes": [1, "x"], "modelCache": null}), json!(7)] {
            assert_eq!(HostFigures::without(&odd), odd);
        }
    }
}
