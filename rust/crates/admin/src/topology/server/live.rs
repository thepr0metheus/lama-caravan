//! A running cell's card: what it says of itself, and what the board makes of it.

use super::*;
use crate::config::shown::ShownLine;
use crate::fleet::on_demand::Wishes;

/// One live cell's facts as they are read.
pub(super) struct LiveRow<'row> {
    pub(super) client: &'row Value,
    pub(super) node: &'row Value,
    pub(super) slot: Option<&'row Value>,
    pub(super) config: BuildFields,
    /// The cell's own id: what joins the report to its slot.
    pub(super) cell: String,
    /// The port leased for this run; null while it holds none.
    pub(super) port: Value,
    pub(super) ip: String,
    pub(super) phase: String,
    pub(super) running: bool,
}

/// What a cell's health page and the board make of it.
pub(super) struct LiveHealth {
    pub(super) body: Option<Value>,
    pub(super) phase: String,
    pub(super) word: Option<String>,
    /// Whether the cell has still to say what it is (`FleetCells::unsaid`): it was asked, and does not answer, loads its model or is not well.
    pub(super) unsaid: bool,
}

/// What a live cell says of itself: its health, what it takes in, what it is, and the model a cell nobody keeps names on its own page.
pub(super) struct LiveWords {
    pub(super) health: LiveHealth,
    pub(super) modalities: Option<Value>,
    pub(super) meta: Map<String, Value>,
    model: String,
}

/// What a live cell's card is drawn from, once it has been asked.
pub(super) struct LiveFacts {
    pub(super) is_command: bool,
    pub(super) slot_model: String,
    pub(super) model_path: String,
    pub(super) health: LiveHealth,
    pub(super) effective: String,
    pub(super) note: &'static str,
    pub(super) modalities: Option<Value>,
    pub(super) crash: Option<Value>,
    pub(super) model_name: String,
    pub(super) meta: Map<String, Value>,
    pub(super) trained: Option<i64>,
}

impl<'app> TopologyServer<'app> {
    /// One running, starting or failed cell, as its machine reports it.
    pub(super) fn live_row(&self, row: &LiveRow<'_>, reading: &ServerReading<'_>) -> Value {
        let facts = self.live_facts(row, reading);
        let mut out = self.live_card(row, &facts, reading);
        Coerce::extend(&mut out, &self.live_progress(row, &facts));
        // Said only while it is so (issue #772): `crash` says nothing of this fall yet, neither that the machine starts the cell again nor that it does not.
        if AssemblyRuns::just_fell(row.node) {
            Coerce::put(&mut out, "justFell", json!(true));
        }
        // Whose run it is, while a check of the nominations has it (#778).
        if let Some(run) = VariantRun::marked(row.node) {
            let unsure = row.slot.and_then(VariantRun::kept).is_some_and(|run| run.unsure);
            Coerce::put(&mut out, "check", Wishes::said_of_run(run, unsure));
        } else if facts.effective != "error" && reading.checked.contains(&row.cell) {
            Coerce::put(&mut out, "check", Wishes::said(None));
        }
        // One that fell stands as a parked one does: when its last run ended is its place among the others of its group (issue #737).
        if let Some(slot) = row.slot.filter(|_| facts.effective == "error") {
            Coerce::put(&mut out, "lastStop", reading.runs.word(&row.cell, slot));
        }
        out
    }

    /// What a cell's own health page says, for a cell whose command the operator wrote; the board's word on the rest. Both are
    /// asked through the machine's scout (`way`); a machine with no way to its cells says nothing, and nothing is guessed.
    pub(super) fn live_health(&self, row: &LiveRow<'_>, is_command: bool, way: Option<&CellDoorway>) -> LiveHealth {
        let remote = RemoteCells::of(self.app);
        let listening = row.node.get("listening").and_then(Value::as_bool);
        // A cell no build keeps is asked as one with no settings: at `/health`, llama.cpp's.
        let slot = row.slot.unwrap_or(&Value::Null);
        let runners = &self.app.runners;
        let path = row.node.get("healthPath").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| {
            self.app.admin.read(|doc| EngineIds::health_path(doc, runners, &RunEngine::slot_of_run(doc, runners, slot)))
        });
        let loading =
            row.running && row.node.get(crate::fleet::machine_models::MachineModels::LOADING) == Some(&Value::Bool(true));
        let mut body =
            way.filter(|_| is_command && row.running).map(|way| remote.command_cell_health(way, &path, listening, loading));
        // A first 200 may precede the scout's own probe. Never replace a failure or actual progress.
        if loading
            && is_command
            && body.as_ref().is_none_or(|answer| matches!(answer["status"].as_str(), Some("ok" | "down" | "unknown")))
        {
            body = Some(json!({"status":"loading"}));
        }
        let phase = Coerce::text(body.as_ref().and_then(|health| health.get("status")));
        let word = if is_command {
            match phase.as_str() {
                "ok" => Some("ok".to_string()),
                "downloading" | "loading" => Some("loading".to_string()),
                "broken" => Some("broken".to_string()),
                "down" => Some("down".to_string()),
                _ => None,
            }
        } else if loading {
            Some("loading".to_string())
        } else if row.running {
            way.map(|way| remote.llama_health(way, &path))
        } else {
            None
        };
        // A command cell with no health path is not asked: whether it listens is all there is to know of it.
        let asked = !is_command || RemoteCells::health_at(&path).is_some();
        let unsaid = asked && word.as_deref().is_some_and(|word| word != "ok");
        LiveHealth { body, phase, word, unsaid }
    }

    /// `(the phase the card says, a note on what a starting cell is doing)`.
    pub(super) fn live_phase(row: &LiveRow<'_>, health: &LiveHealth, is_command: bool) -> (String, &'static str) {
        let warming = row.running && health.word.as_deref() == Some("loading");
        let mut effective = if warming {
            "warming".to_string()
        } else if row.running {
            "running".to_string()
        } else {
            row.phase.clone()
        };
        if is_command && matches!(health.phase.as_str(), "downloading" | "loading") {
            effective.clone_from(&health.phase);
        }
        if row.running && is_command && health.phase == "broken" {
            effective = "broken".to_string();
        }
        let mut note = "";
        if row.running && row.node.get("listening") == Some(&json!(false)) {
            effective = "starting".to_string();
            note = CellWords::progress_note(&Coerce::text(row.node.get("startingTail")));
        }
        (effective, note)
    }

    pub(super) fn live_status(row: &LiveRow<'_>, facts: &LiveFacts) -> Value {
        if facts.effective == "broken" {
            return json!({"phase": "broken", "error": Coerce::text(facts.health.body.as_ref().and_then(|health| health.get("error")))});
        }
        let shown_phase = if row.running {
            facts.effective.clone()
        } else if row.phase.is_empty() {
            "starting".to_string()
        } else {
            row.phase.clone()
        };
        let mut out = json!({"phase": shown_phase});
        if !facts.note.is_empty() {
            Coerce::put(&mut out, "progressNote", json!(facts.note));
        }
        if let Some(note) = Self::retry_note(facts.crash.as_ref(), &shown_phase) {
            Coerce::put(&mut out, "lastError", note);
        }
        out
    }

    /// What the cell of `row` says of itself, asked through its machine's scout. The library is not asked: whoever writes the routers' outputs reads this
    /// under the lock of the on-demand groups (`cells`).
    pub(super) fn live_words(&self, row: &LiveRow<'_>, is_command: bool) -> LiveWords {
        let (node, config) = (row.node, &row.config);
        let remote = RemoteCells::of(self.app);
        let way = CellDoorway::of(self.app, row.client, &row.cell);
        let mut health = self.live_health(row, is_command, way.as_ref());
        let well = way.as_ref().filter(|_| health.word.as_deref() == Some("ok") && !is_command);
        let pid = node.get("pid").and_then(Value::as_i64);
        let props = well.map(|way| remote.llama_modalities(way, pid));
        let about = way.as_ref().filter(|_| row.running && config.is_empty()).map(|way| remote.cell_about(way, pid));
        health.unsaid |= props.as_ref().is_some_and(|props| !props.said) || about.as_ref().is_some_and(|about| !about.said);
        let modalities =
            props.and_then(|props| props.words).or_else(|| Some(RemoteCells::normalize_modalities(node.get("modalities"))));
        let about = about.map_or_else(|| json!({}), |about| about.words);
        let mut meta = self.cell_meta(health.body.as_ref(), config, is_command);
        for said in ["engine", "kinds", "langs", "maxAudioMs", "targetLang"] {
            if let Some(value) = about.get(said).filter(|_| !meta.contains_key(said)) {
                meta.insert(said.to_string(), value.clone());
            }
        }
        LiveWords { health, modalities, meta, model: Coerce::text(about.get("model")) }
    }

    pub(super) fn live_facts(&self, row: &LiveRow<'_>, reading: &ServerReading<'_>) -> LiveFacts {
        let node = row.node;
        let is_command = self.is_command(&row.config);
        // The model as a stopped cell's card says it (`parked_row`): the record's own `model` may be of the engine the build was on before (#772).
        // absent-ok: a run nobody keeps a record of names none here.
        let slot_model = row.slot.map(|slot| SlotModel::path(self.app, slot)).unwrap_or_default();
        // A machine names the file of a run. Of a start it names what was asked for, and of a command the first letters of its line. The record of a cell
        // says its model, or that it has none: it does so of a start, and wherever the machine's words may be a line.
        let said = Coerce::text(node.get("modelPath"));
        let path = if row.slot.is_some() && (!row.running || ShownLine::may_be_line(&said)) { "" } else { &said };
        let LiveWords { health, modalities, meta, model } = self.live_words(row, is_command);
        let current = super::run_model::RunModel::changed(self.app, reading, row, &slot_model, &health, path);
        let fallback = current.as_ref().map_or(slot_model.as_str(), |model| model.place.as_str());
        let model_path = if path.is_empty() { fallback.to_owned() } else { said };
        let (effective, note) = Self::live_phase(row, &health, is_command);
        let mut model_name = current.as_ref().map_or_else(
            || match slot_model.is_empty() {
                true if ShownLine::may_be_line(&model_path) => model_path.clone(),
                true => ModelCheckpoints::display_name(&model_path),
                false => ModelCheckpoints::display_name(&slot_model),
            },
            |model| model.name.clone(),
        );
        if model_name.is_empty() {
            model_name = model;
        }
        let cells = CellCommand::of(self.app);
        let trained = Self::positive_int(node.get("ctxTrained"))
            .or_else(|| self.trained_of(&cells, &model_path, reading.models_dir))
            .or_else(|| self.trained_of(&cells, fallback, reading.models_dir));
        let crash = Self::crash_note(node.get("crash"));
        LiveFacts { is_command, slot_model, model_path, health, effective, note, modalities, crash, model_name, meta, trained }
    }

    /// The first half of a live cell's card: what it is and where it stands.
    pub(super) fn live_card(&self, row: &LiveRow<'_>, facts: &LiveFacts, reading: &ServerReading<'_>) -> Value {
        let LiveRow { client, node, slot, config, cell, port, ip, .. } = row;
        let id = Coerce::str_of(client.get("id"));
        let name = {
            let said = Coerce::stripped(client.get("name"));
            if said.is_empty() { Coerce::stripped(client.get("id")) } else { said }
        };
        let disk_newer =
            node.get("launchDiskNewer").and_then(Value::as_array).map_or_else(Vec::new, |said| LaunchFiles::disk_newer(said));
        json!({
            "id": format!("remote:{cell}"), "cellId": cell,
            "name": name, "port": port, "host": ip, "model": facts.model_name,
            "cellLabel": self.app.runners.for_config(config).artifact_label(config, reading.quant_words),
            "cellMeta": facts.meta, "modelPath": facts.model_path,
            "modelStore": self.launch_in_library(config, &facts.slot_model, reading.config, reading.locations),
            "launchFresh": LaunchFiles::new(config, &facts.slot_model).fresh(reading.fresh_report, reading.models_dir),
            "launchDiskNewer": disk_newer,
            "mmproj": Coerce::text(node.get("mmprojPath")),
            "specDraft": Coerce::text(node.get("specPath")),
            "specType": Coerce::text(node.get("specType")),
            "status": Self::live_status(row, facts), "service": "", "gpuIndexes": [], "isRemote": true,
            "clientId": id, "clientIp": ip,
            // Where its start goes, until the machine's report finds it at work (`TopologyNodes::bind_servers`).
            "gpuName": reading.starts.name(cell, *slot, client),
            "startedAt": node.get("startedAt"), "pid": node.get("pid"),
            "pids": node.get("pids").filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!([])),
            "ramBytes": node.get("ramBytes"), "phase": facts.effective,
            // What the cell's scope says of the machine's memory — its charge against the ceilings (#183). `null` for a cell that
            // runs in no scope of its own, and for a scout older than 2.50 that never said it.
            "memory": node.get("memory").filter(|said| said.is_object()).cloned().unwrap_or(Value::Null),
        })
    }

    /// The second half: how far it is, what it served, what its slot keeps.
    pub(super) fn live_progress(&self, row: &LiveRow<'_>, facts: &LiveFacts) -> Value {
        let LiveRow { client, node, slot, config, cell, phase, running, .. } = row;
        let running = *running;
        let count = |key: &str| {
            let said = facts.health.body.as_ref().and_then(|own| own.get(key)).and_then(Value::as_i64).filter(|said| *said != 0);
            said.unwrap_or_else(|| Coerce::whole(node.get(key)))
        };
        let (boot_enabled, boot_supported) = Self::boot_fields(client, cell);
        let runner = self.app.runners.for_config(config);
        let ctx_max = node
            .get("ctxMax")
            .filter(|said| Coerce::truthy(Some(*said)))
            .cloned()
            .unwrap_or_else(|| self.slot_ctx_max(config, facts.trained));
        let last_error: String =
            if phase == "error" { Coerce::text(node.get("lastError")).chars().take(500).collect() } else { String::new() };
        json!({
            "modelReady": running.then(|| facts.health.word.as_deref() == Some("ok")),
            "downloadedBytes": count("downloadedBytes"),
            "totalBytes": count("totalBytes"),
            "downloadingFile": Coerce::text(node.get("downloadingFile")),
            "downloadBytesPerSec": node.get("downloadBytesPerSec"),
            "readBytes": node.get("readBytes"), "readBytesPerSec": node.get("readBytesPerSec"),
            "modelBytes": node.get("modelBytes"),
            // What it maps of each of its model files and how much of that is in memory (#502, file by file since #516): mapped
            // and not in memory is what it reads from the disk while it works. Null where its scout said nothing.
            "mappedFiles": node.get("mappedFiles"),
            // How many cells of Basalt's experts map there are and how many lie in its file (#661), `{total, onDisk}` as it is now:
            // it moves with the length of the request. Null where its scout said no pair — every other engine, a scout before 2.76.
            "expertCells": node.get("expertCells"),
            "promptTps": node.get("promptTps"), "genTps": node.get("genTps"),
            "requestsProcessing": node.get("requestsProcessing"),
            "noMetrics": node.get("noMetrics") == Some(&json!(true)),
            "metricsNext": slot.is_some() && runner.row().llama_config && LlamaArgs::metrics_on(config),
            "ctxMax": ctx_max,
            "ctxServed": Self::positive_int(node.get("ctxMax")),
            "ctxTrained": facts.trained,
            "ctxUsed": node.get("ctxUsed"), "modalities": facts.modalities,
            "lastError": last_error,
            "isSlot": slot.is_some(), "isController": false, "slotConfig": config,
            // The values of a build on values by alias ID, as kept (#651 step 5); null for a cell no build keeps, or a build on fields.
            "slotValues": slot.and_then(|slot| slot.get(BuildValues::KEY)),
            // The engine ID the build is kept on (#650 step 4); null for a cell no build keeps, or a build that keeps none.
            "engineId": slot.map_or(Value::Null, EngineIds::kept_number),
            // The last set this cell was launched from (issue #205): the record's mark beside its config, null when none is kept.
            "setProvenance": SetProvenance::kept(*slot),
            // The last refusal of its start (issue #346): a restart refused while it runs; null when none is kept.
            "startRefusal": StartRefusal::kept(*slot),
            "cacheModels": Coerce::truthy(slot.and_then(|slot| slot.get("cacheModels"))),
            "commandHistory": ServerCells::commands_before(*slot),
            "savedCommand": if facts.is_command { self.saved_command(*slot, config) } else { String::new() },
            "crash": facts.crash,
            "vllmStats": if running && RunnerRegistry::runner_id(config) == "vllm" { Self::vllm_stats(node) } else { Value::Null },
            "bootEnabled": boot_enabled, "bootSupported": boot_supported,
        })
    }
}
