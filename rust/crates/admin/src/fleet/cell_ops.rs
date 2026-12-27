//! Server-cell lifecycle actions, each run through the scout of its machine.

use super::engine_cells::EngineCellFit;
use super::on_demand::OnDemandGroups;
use super::ram_plan::peak::PeakWarning;
use super::scout::ScoutCall;
use super::server_cells::{BuildSave, OpenedBuild, RecordModel, RunEngine, ServerCells, VariantRun};
use super::set_provenance::SetProvenance;
use super::start::ScoutStart;
use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{OtherPasses, RunnerDefaults};
use crate::paths::HostIds;
use crate::status::StatusDesk;
use crate::store::topology::Topology;
use rules::{AppError, CellId, Coerce};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

mod deletion;
mod starts;
use starts::Launch;

/// A cell's autostart follows its record (1.3.504).
pub struct CellAutostart<'app> {
    app: &'app App,
}

impl<'app> CellAutostart<'app> {
    /// The autostarts of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Whether the scout of `host_id` keeps cell `id` on autostart, as its report said: by ids, or by the ports of a scout of before.
    pub(crate) fn kept(&self, host_id: &str, id: &str) -> bool {
        let host = HostIds::canonical(host_id);
        self.app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            let kept = topology.hosts().get(&host).and_then(|host| host.get("autostart")).and_then(Value::as_array).cloned();
            kept.into_iter().flatten().any(|said| CellId::read(&said).as_deref() == Some(id))
        })
    }

    /// A cell's autostart on or off, on its machine: what happened, in words the caller shows.
    pub fn set(&self, id: &str, enabled: bool) -> Value {
        let result = (|| {
            let slot = self.app.admin.change(|doc| Topology::of(doc).slot(id));
            let slot = OnDemandGroups::of(self.app).placed_slot(id, &slot);
            let host_id = Coerce::stripped(slot.get("hostId"));
            if host_id.is_empty() {
                return Err(ServerCells::gone(id));
            }
            let body = if enabled {
                CellOps::of(self.app).scout_start_body(&host_id, id, &slot, false)?
            } else {
                json!({"hostId": host_id, "cellId": id})
            };
            ScoutStart::of(self.app).autostart(&body, enabled)
        })();
        match result {
            Ok(said) => json!({"cellId": id, "enabled": enabled, "ok": Coerce::truthy(said.get("ok"))}),
            Err(error) => ScoutCall::failed(json!({"cellId": id, "enabled": enabled}), &error),
        }
    }

    /// The deleted cell's request goes; `None` when it kept none.
    pub fn forget(&self, host_id: &str, id: &str) -> Option<Value> {
        self.kept(host_id, id).then(|| self.set(id, false))
    }
}

/// The cell a save is of (`CellOps::save_target`): its id, its machine, and whether the request named it — a kept cell — or the save
/// makes it.
#[derive(Debug, Clone)]
pub(crate) struct SaveTarget<'req> {
    id: String,
    host_id: String,
    named: bool,
    recovery: Option<&'req Value>,
}

/// The lifecycle of this controller's cells.
pub struct CellOps<'app> {
    app: &'app App,
}

impl<'app> CellOps<'app> {
    const SCRIPT_MOST: usize = 64 * 1024;

    /// The lifecycle of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Cell `id`, its machine and its slot.
    fn slot_by_id(&self, id: String) -> Result<(String, String, Value), AppError> {
        let slot = self.app.admin.change(|doc| Topology::of(doc).find_slot(&id).cloned());
        let slot = slot.ok_or_else(|| ServerCells::gone(&id))?;
        let host_id = Coerce::stripped(slot.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::with_status(format!("cell {id} has no machine"), 500));
        }
        Ok((id, host_id, slot))
    }

    fn build_host(body: &Value, missing: &str) -> Result<String, AppError> {
        let host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new(missing));
        }
        ServerCells::refuse_controller_host(&host_id)?;
        Ok(host_id)
    }

    /// A persistent cell declared by hand, so that a cable can attach to it before the server runs: a new id on the machine named.
    pub fn slot_add(&self, body: &Value) -> Result<Value, AppError> {
        let cells = ServerCells::of(self.app);
        if Coerce::truthy(body.get("engine")) || !body.get("config").is_some_and(Value::is_object) {
            let result = cells.reserve(body)?;
            return Ok(json!({"ok": true, "slot": result.get("cell"), "cell": result.get("cell")}));
        }
        let host_id = Self::build_host(body, "hostId is required")?;
        let moved = super::ram_plan::train::Train::for_save(self.app, body, &host_id)?;
        let body = moved.as_ref().unwrap_or(body);
        let id = cells.fresh_id()?;
        let save = BuildSave { model: RecordModel::said(body.get("model")), label: body.get("label"), ..BuildSave::asked(body) };
        cells.save_build(&host_id, &id, &save)?;
        let slot = cells.marked(&id, &Map::new())?;
        Ok(json!({"ok": true, "slot": slot, "cell": slot}))
    }

    /// The config a save of `body` keeps: as sent, a page's address checked beside the board's name (`board`), and completed by its
    /// runner. One for the save and for the question asked before it (`same_assembly`), so both see one assembly.
    fn kept_config(&self, body: &Value, board: &str) -> Result<BuildFields, AppError> {
        let mut config =
            body.get("config").filter(|config| config.is_object()).map_or_else(BuildFields::new, BuildFields::of_value);
        let runner = self.app.runners.for_config(&config);
        runner.check_placement(&config)?;
        let page = runner.row().page;
        if !page.field.is_empty() {
            let checked = page.checked_beside_board(config.get_named(page.field), board)?;
            config.put_named(page.field.to_string(), json!(checked));
        }
        // What the runner finds for the cell (a DeepSeek set's Engram, drafter, metadata part): saved with it, and seen in its settings.
        let defaults = RunnerDefaults {
            models_dir: self.app.paths.default_models_dir.to_string_lossy().into_owned(),
            home: self.app.env.home().to_string_lossy().into_owned(),
        };
        runner.complete(&mut config, &defaults);
        Ok(config)
    }

    /// Existing cell with the same launch on this host, if any (#110, #122), on the engine ID the body names or a save keeps it on (#724).
    pub fn same_assembly(&self, body: &Value, board: &str) -> Result<Value, AppError> {
        let host_id = Self::build_host(body, "hostId is required")?;
        let config = self.kept_config(body, board)?;
        let same = ServerCells::of(self.app).same_assembly(&host_id, &config, body.get("values"), body.get("engineId"))?;
        Ok(json!({"ok": true, "hostId": host_id, "cellId": same}))
    }

    /// A cell's config saved without starting the server: of the cell a request names, or — with no `cellId` — of a new cell on the
    /// machine named, which the answer names. A new cell of an assembly the machine keeps already is refused with 409, naming the one it
    /// keeps (issue #110). `board` is the `Host` the save came by: the board's own name, which no cell's page may take
    /// (`PageSpec::checked_beside_board`).
    pub fn save_config(&self, body: &Value, board: &str) -> Result<Value, AppError> {
        let target = self.save_target(body)?;
        let saved = super::ram_plan::train::Train::for_save(self.app, body, &target.host_id)
            .and_then(|moved| self.save_to(moved.as_ref().unwrap_or(body), board, &target));
        // A refusal has written nothing. Where another hand saved the build since the page read it, that is told before what else is wrong with the save (#787).
        saved.map_err(|refused| {
            let held = |doc: &_| OpenedBuild::hold(doc, &self.app.runners, &target.id, None, OpenedBuild::read(body));
            self.app.admin.read(held).err().unwrap_or(refused)
        })
    }

    /// The cell a save of `body` is of: a kept cell by the `cellId` it names, read as the request finds it (`slot_by_id`, 404 for one
    /// this controller does not keep), or a new cell of the machine it names, by a new id. Apart from the save (`save_to`) so a test
    /// changes the document between them.
    pub(crate) fn save_target<'req>(&self, body: &'req Value) -> Result<SaveTarget<'req>, AppError> {
        if body.get("recovery").is_some() {
            return Err(AppError::new("recovery is not allowed. Use a cellId object"));
        }
        if let Some(address) = body.get("cellId").filter(|said| !said.is_null()) {
            // An older controller must reject the whole address, never save by id and ignore the condition.
            let (id, recovery) = if let Some(fields) = address.as_object() {
                let id = fields.get("id").and_then(Value::as_str).filter(|id| CellId::is_name(id));
                let present = |key| fields.get(key).and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
                if body.get("hostId").is_some() || fields.len() != 3 || !present("hostId") || !present("version") {
                    return Err(AppError::new("cellId must contain only id, hostId and version, with no outer hostId"));
                }
                let name = id.ok_or_else(|| AppError::new("cellId.id must be a cell name"))?;
                (name.to_owned(), Some(address))
            } else {
                (ServerCells::asked_id(body)?, None)
            };
            let (id, host_id, _) = self.slot_by_id(id)?;
            return Ok(SaveTarget { id, host_id, named: true, recovery });
        }
        let host_id = Self::build_host(body, "hostId or cellId is required")?;
        Ok(SaveTarget { id: ServerCells::of(self.app).fresh_id()?, host_id, named: false, recovery: None })
    }

    /// The save of `body` into the cell `target` names (`save_config`).
    pub(crate) fn save_to(&self, body: &Value, board: &str, target: &SaveTarget<'_>) -> Result<Value, AppError> {
        let cells = ServerCells::of(self.app);
        let (id, host_id, named) = (target.id.clone(), target.host_id.clone(), target.named);
        let config = self.kept_config(body, board)?;
        // A machine keeps one saved launch of an assembly (issue #110): a new cell of one it keeps already is refused, naming that one.
        let same = if named {
            None
        } else {
            self.app.admin.read(|doc| BuildSave::asked(body).require_values(doc, &self.app.runners, None))?;
            cells.same_assembly(&host_id, &config, body.get("values"), body.get("engineId"))?
        };
        if let Some(same) = same {
            return Err(AppError::with_status(
                format!("cell {same} on this machine is this assembly already: start it, not a second copy"),
                409,
            ));
        }
        let cfg = config.to_value();
        let marks = self.save_marks(body);
        // A save by the cell's id is of a build kept already: one deleted since it was read is not made again (the review's I1 on 03f2ef762).
        let save = BuildSave {
            config: Some(&cfg),
            model: RecordModel::OfSettings,
            kept: named,
            recovery: target.recovery,
            read: OpenedBuild::read(body),
            marks: Some(&marks),
            ..BuildSave::asked(body)
        };
        let slot = cells.save_build(&host_id, &id, &save)?;
        let autostart = CellAutostart::of(self.app).kept(&host_id, &id).then(|| {
            self.scout_start_body(&host_id, &id, &slot, true).and_then(|body| ScoutStart::of(self.app).autostart(&body, true))
        });
        // The page says at once whether its process waits for a restart: until the board reads the save back it could only guess. And it goes on from the
        // build as it is saved now, not as it sent it: its next save is typed over this one (`read`).
        let pending = RunEngine::pending_of(self.app, &id);
        let saved = self.app.admin.read(|doc| OpenedBuild::of(doc, &self.app.runners, &slot).json());
        let state = StatusDesk::of(self.app).state();
        let mut doc =
            json!({"ok": true, "hostId": host_id, "cellId": id, "restartPending": pending, "saved": saved, "state": state});
        match autostart {
            Some(Ok(said)) => {
                let mut shown = json!({"ok": Coerce::truthy(said.get("ok"))});
                if let Some(error) = said.get("error").filter(|error| Coerce::truthy(Some(*error))) {
                    Coerce::put(&mut shown, "error", error.clone());
                }
                Coerce::put(&mut doc, "autostart", shown);
            }
            Some(Err(error)) => Coerce::put(&mut doc, "autostart", ScoutCall::failed(json!({}), &error)),
            None => {}
        }
        Ok(doc)
    }

    /// What the save of `body` marks on the record beside the settings (`BuildSave::marks`): whether its machine keeps its models, and the set it was taken from.
    fn save_marks(&self, body: &Value) -> Map<String, Value> {
        let mut marks = Map::new();
        marks.insert("cacheModels".to_string(), json!(Coerce::truthy(body.get("cacheModels"))));
        // The last set this launch was taken from (issue #205): metadata of the cell's record beside its config, never a field
        // of it — the command, the ENV and the assembly rule read the config, and the mark is none of their business. A save
        // that names no set keeps the mark already there: the owner's word is to remember the last set launched from, and only
        // a launch from another set overwrites it (SetProvenance).
        if let Some(mark) = SetProvenance::asked(body, self.app.now_whole()) {
            marks.insert("setProvenance".to_string(), mark);
        }
        marks
    }

    /// What the board's buttons ask: start, stop, restart, enable, disable — of the cell `cellId` names.
    pub fn action(&self, body: &Value) -> Result<Value, AppError> {
        self.act(body, true)
    }

    /// Stops made as part of a swap or restart do not cancel the restart itself.
    pub(crate) fn act(&self, body: &Value, by_hand: bool) -> Result<Value, AppError> {
        self.acted(body, by_hand, None)
    }

    /// Starts cell `id` as its on-demand group starts it, with `other` passes than its build's own: the start of a check of the nominations (#778).
    pub(crate) fn start_passes(&self, id: &str, other: &OtherPasses) -> Result<Value, AppError> {
        self.acted(&json!({"cellId": id, "action": "start"}), false, Some(other))
    }

    fn acted(&self, body: &Value, by_hand: bool, other: Option<&OtherPasses>) -> Result<Value, AppError> {
        let action = Coerce::stripped(body.get("action")).to_lowercase();
        if !matches!(action.as_str(), "start" | "stop" | "restart" | "enable" | "disable") {
            return Err(AppError::new("action must be start, stop, restart, enable, or disable"));
        }
        let id = ServerCells::asked_id(body)?;
        // A manual stop takes this same turn. It must follow even a start the scout has not yet
        // registered. A restart during an engine move already owns the turn.
        let manual = (by_hand && matches!(action.as_str(), "start" | "restart")).then(|| self.app.engine_moves.for_cell(&id));
        let _turn = manual.as_ref().map(|lock| lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let (id, host_id, saved) = self.slot_by_id(id)?;
        // A group may put this launch on another card. A restart compares the saved build on both sides.
        let slot = OnDemandGroups::of(self.app).placed_slot(&id, &saved);
        ServerCells::refuse_controller_host(&host_id)?;
        // Whoever presses it wants the build as it is saved, or none of it: a check of it is over (#778), once nothing refuses the press.
        let check_over = || by_hand.then(|| self.app.on_demand.wishes.over(&id, "hand"));
        let start = ScoutStart::of(self.app);
        let answered = |result: Value| json!({"ok": Coerce::truthy(result.get("ok")), "hostId": host_id, "cellId": id, "action": action, "result": result});
        let stop_body = json!({"hostId": host_id, "cellId": id});
        if action == "stop" {
            check_over();
            let asked = self.app.now();
            let stop = || start.stop(&stop_body);
            let result = if by_hand { super::engine_moves::EngineMoves::of(self.app).stop_by_hand(&id, stop)? } else { stop()? };
            if by_hand && Coerce::truthy(result.get("ok")) {
                OnDemandGroups::of(self.app).stopped_by_hand(&id, asked);
            }
            return Ok(answered(result));
        }
        let starts = matches!(action.as_str(), "start" | "restart");
        // The start is let through, and made, before the memory is weighed and before a restart stops anything: the cards of an
        // on-demand group switched on are its own, whatever the start forces (issues #333, #344).
        let made = if starts { Some(self.start_body(&host_id, &id, &slot)?) } else { None };
        // What its runs held at most, against what the machine has free now — before a restart stops the copy that holds it: a warning the
        // answer of the start carries, nothing more (#712).
        let peak = if starts { PeakWarning::of_slot(self.app, &host_id, &id, &slot) } else { None };
        if starts && body.get("force") != Some(&json!(true)) {
            let host = self.app.admin.change(|doc| Topology::of(doc).hosts().get(&HostIds::canonical(&host_id)).cloned());
            if let Some(short) = EngineCellFit::short(self.app, host.as_ref(), slot.get("config")) {
                return Ok(json!({"ok": false, "hostId": host_id, "cellId": id, "action": action, "short": short}));
            }
        }
        let start_body = match made {
            Some(made) => made,
            None => self.scout_start_body(&host_id, &id, &slot, action != "disable")?,
        };
        if matches!(action.as_str(), "enable" | "disable") {
            return Ok(answered(start.autostart(&start_body, action == "enable")?));
        }
        check_over();
        // The run of a check is none of the build's: a person's start takes its place, where the machine would say that the cell runs already.
        let again = action == "restart" || (by_hand && VariantRun::kept(&slot).is_some());
        match self.launch((&host_id, &id), (&start_body, other), (&slot, &saved), again)? {
            Launch::Asked(started) => Ok(PeakWarning::beside(answered(started), peak)),
            Launch::StillRuns(refusal) => Ok(answered(refusal)),
        }
    }

    /// `os.path.realpath`: a path that is not there resolves as far as it goes.
    fn real_path(path: &Path) -> PathBuf {
        if let Ok(real) = path.canonicalize() {
            return real;
        }
        match (path.parent(), path.file_name()) {
            (Some(parent), Some(name)) => Self::real_path(parent).join(name),
            _ => path.to_path_buf(),
        }
    }

    /// A read-only peek at a script a command cell's line names.
    pub fn script_preview(&self, raw_path: &str) -> Result<Value, AppError> {
        let said = Coerce::strip(raw_path).trim_matches(['"', '\'']);
        if said.is_empty() {
            return Err(AppError::new("path required"));
        }
        let home = self.app.env.home();
        let expanded = self.app.env.expand(said);
        let expanded = if expanded.is_absolute() { expanded } else { home.join(expanded) };
        let real = Self::real_path(&expanded);
        let real_home = Self::real_path(home);
        if !real.starts_with(&real_home) {
            return Err(AppError::new("only scripts under the home directory are readable"));
        }
        let extension = real.extension().map_or_else(String::new, |word| word.to_string_lossy().to_lowercase());
        if !matches!(extension.as_str(), "sh" | "bash" | "py") {
            return Err(AppError::new("only .sh / .bash / .py scripts are readable"));
        }
        if !Path::new(&real).is_file() {
            return Err(AppError::with_status("script not found", 404));
        }
        let raw = std::fs::read(&real).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        let text = String::from_utf8_lossy(&raw);
        let meta = std::fs::metadata(&real).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        let modified =
            // absent-ok: a file with no time reads as old.
            meta.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |since| since.as_secs());
        let content: String = text.chars().take(Self::SCRIPT_MOST).collect();
        let truncated = text.chars().count() > Self::SCRIPT_MOST;
        Ok(
            json!({"path": real.to_string_lossy(), "size": meta.len(), "mtime": modified, "content": content, "truncated": truncated}),
        )
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        reason = "a helper of a test may stop where it found something wrong"
    )]

    use super::*;
    use crate::tests::{PinsHeld, TestApp, TestFolder};

    #[test]
    fn a_machine_is_told_the_start_of_a_cell_as_it_is_saved_now() {
        let folder = TestFolder::new("cell-start");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        PinsHeld::on(&app, "box");
        let ops = CellOps::of(&app);
        assert_eq!(ops.start_request("box", "c5"), json!({"ok": true, "request": null}), "no such cell");
        let made = ops
            .save_config(
                &json!({"hostId": "box", "values": {"parallel": "2"}, "config": {"MODEL_FILE": "a/b.gguf", "PARALLEL": "2", "PORT": "5"}, "cacheModels": true}),
                "",
            )
            .unwrap();
        let id = made["cellId"].as_str().unwrap().to_string();
        assert!(CellId::is_name(&id), "a save with no cell makes one, and the answer names it: {made}");
        // What the machine was told is kept until it names the run (#793).
        let told = |id: &str| app.admin.read(|doc| doc["topology"].get(RunEngine::SENT)?.get(id).cloned());
        assert_eq!(told("c5"), None, "nothing was told of no cell");
        let first = ops.start_request("box", &id);
        let before = told(&id).unwrap();
        assert_eq!(
            (&before["host"], &before["port"], before["print"].is_string()),
            (&json!("box"), &Value::Null, true),
            "{before}"
        );
        assert_eq!(first["ok"], true);
        assert_eq!(first["request"]["cellId"], json!(id));
        assert_eq!(first["request"].get("port"), None, "negative: a request holds no port — the scout leases one");
        assert_eq!(first["request"]["config"].get("PORT"), None, "nor does the config it carries");
        assert_eq!(first["request"]["modelPath"], "a/b.gguf");
        assert_eq!(first["request"]["config"]["PARALLEL"], "2");
        let args = first["request"]["args"].as_array().cloned().unwrap_or_default();
        assert!(args.contains(&json!("--parallel")), "the same request a start from the board sends: {first}");
        assert!(
            args.windows(2).any(|pair| pair[0] == json!("--port") && pair[1] == json!("{{PORT}}")),
            "the port is the scout's to fill: {args:?}"
        );
        ops.save_config(&json!({"cellId": id, "values": {"parallel": "7"}, "config": {"MODEL_FILE": "a/b.gguf", "PARALLEL": "7"}, "cacheModels": true}), "")
            .unwrap();
        assert_eq!(told(&id).unwrap(), before, "a save is not told by itself");
        assert_eq!(ops.start_request("box", &id)["request"]["config"]["PARALLEL"], "7", "what was saved a moment ago");
        assert_ne!(told(&id).unwrap()["print"], before["print"]);
        assert_eq!(ops.start_request("box", "c6")["request"], Value::Null, "another id is another cell");
        assert_eq!(ops.start_request("other", &id)["request"], Value::Null, "and another machine");
        assert_eq!(
            ops.save_config(&json!({"cellId": "c6", "values": {}, "config": {}}), "").unwrap_err().status,
            404,
            "negative: no saving into a cell that is not kept"
        );
    }

    /// A page may still show a build that another tab deleted (#787): every door that takes its id says that it is gone, by one key and so in the language of
    /// the reader, and makes nothing of it again.
    #[test]
    fn every_door_of_a_deleted_build_says_that_it_is_gone() {
        let folder = TestFolder::new("cell-gone");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        PinsHeld::on(&app, "box");
        let ops = CellOps::of(&app);
        let made = |file: &str| {
            let body = json!({"hostId": "box", "values": {}, "config": {"MODEL_FILE": file}});
            ops.save_config(&body, "").unwrap()["cellId"].as_str().unwrap().to_string()
        };
        let (stays, id) = (made("a/other.gguf"), made("a/b.gguf"));
        let act = |action: &str| ops.action(&json!({"cellId": id, "action": action}));
        let save = |id: &str| ops.save_config(&json!({"cellId": id, "values": {}, "config": {"MODEL_FILE": "a/b.gguf"}}), "");
        let cells = ServerCells::of(&app);
        assert!(save(&id).is_ok(), "the condition: it is there");
        assert_eq!(ops.slot_delete(&json!({"cellId": id})).unwrap()["removed"], true, "the condition: the other tab deletes it");
        let before = app.admin.read(|doc| doc["topology"].clone());
        for (door, answer) in [
            ("stop", act("stop")),
            ("start", act("start")),
            ("restart", act("restart")),
            ("enable", act("enable")),
            ("disable", act("disable")),
            ("delete", ops.slot_delete(&json!({"cellId": id}))),
            ("save", save(&id)),
            ("note", cells.set_note(&id, Some(&json!("mine")))),
            ("peak", cells.forget_peak(&id)),
            ("log", crate::fleet::llama_node::LlamaNode::of(&app).cell_log(&id, "", "")),
        ] {
            let refused = answer.expect_err(door);
            assert_eq!(refused.status, 404, "{door}: {refused:?}");
            let said = json!({"error": format!("no cell {id}"), "key": "cellGone", "params": {}});
            assert_eq!(refused.answer(), said, "{door}: who asks the API reads which one");
        }
        assert_eq!(app.admin.read(|doc| doc["topology"].clone()), before, "nothing is made of it");
        assert!(save(&stays).is_ok(), "negative: the one beside it is there");
    }

    #[test]
    fn fields_cannot_restart_from_the_scout_cache() {
        let folder = TestFolder::new("cell-start-no-values");
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "box");
        let id = "c00000001";
        let slot = json!({"id": id, "hostId": "box", "config": {"RUNNER": "llama-server", "MODEL_FILE": "a.gguf"},
            "valuesRefused": ["TOP_P = \"SEC-r6\": no alias reads it", "no alias for CTX_SIZE","SEC-r7 opaque reason"]});
        app.admin.saving(|doc| Topology::of(doc).put_slot(id, slot.clone()));
        let ops = CellOps::of(&app);
        let answer = ops.start_request("box", id);
        assert_eq!(answer["refused"], true, "{answer}");
        assert!(answer.get("request").is_none());
        let reason = answer["error"].as_str().unwrap();
        let slots = app.admin.change(|doc| Topology::of(doc).slots().clone());
        let cells = crate::fleet::machine_cells::MachineCells::of(&app, &slots, "box");
        assert_eq!(cells[0]["startRefused"], reason);
        let error = ops.action(&json!({"hostId":"box","cellId":id,"action":"start"})).unwrap_err().answer();
        assert_eq!(error["key"], "buildStartNeedsValues");
        assert_eq!(error["error"], reason);
        assert_eq!(error["params"]["reasons"], " (TOP_P, CTX_SIZE)");
        for output in [&error, &answer, &cells[0]] {
            assert!(!output.to_string().contains("SEC-"), "{output}");
        }
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        ops.save_config(&json!({"hostId":"box","cellId":id,"config":slot["config"],"values":{"context":"4096"}}), "").unwrap();
        let fixed = app.admin.change(|doc| Topology::of(doc).slots().clone());
        let next = crate::fleet::machine_cells::MachineCells::of(&app, &fixed, "box");
        assert_eq!(next[0]["startRefused"], Value::Null);
        let start = ops.start_request("box", id);
        assert!(start["request"].is_object(), "{start}");
        assert!(reason.contains("TOP_P") && reason.contains("CTX_SIZE") && reason.contains("Settings"), "{reason}");
    }

    /// The review's I1 on 03f2ef762 (the coordinator's boundary): a save by its cell's id, the cell deleted after the request read it — 404,
    /// and the cell stays deleted; the request's save into a cell it makes is made as before.
    #[test]
    fn a_save_by_its_id_of_a_cell_deleted_after_it_was_read_is_refused() {
        let folder = TestFolder::new("cell-save-deleted");
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "box");
        let ops = CellOps::of(&app);
        let made = ops.save_config(&json!({"hostId": "box", "values":{}, "config": {"MODEL_FILE": "a/b.gguf"}}), "").unwrap();
        let id = made["cellId"].as_str().unwrap().to_string();
        let body = json!({"cellId": id, "config": {"MODEL_FILE": "a/b.gguf", "PARALLEL": "7"}, "cacheModels": true});
        let target = ops.save_target(&body).unwrap();
        assert!(ServerCells::of(&app).delete_slot(&id), "the condition: deleted between the reading and the save");
        assert_eq!(ops.save_to(&body, "", &target).unwrap_err().status, 404, "a kept cell gone is not saved into");
        assert_eq!(app.admin.change(|doc| Topology::of(doc).find_slot(&id).cloned()), None, "the cell stays deleted");
        let new = json!({"hostId": "box", "values":{}, "config": {"MODEL_FILE": "c/d.gguf"}});
        let target = ops.save_target(&new).unwrap();
        assert!(ops.save_to(&new, "", &target).unwrap()["cellId"].is_string(), "a new cell is made as before");
    }

    /// Issue #424: a start with no version of its package in use on its machine is refused as the on-demand groups refuse one (#344):
    /// the machine's ask before its watchdog's or its boot's start hears `refused`, and the answer to its heartbeat keeps the words in
    /// `startRefused` (#355). Its scout then starts nothing — not the request it kept either, which would run what the machine ran before
    /// the package —, even while the controller does not answer. The version in use lets the start through, and both say so.
    #[test]
    fn a_start_with_no_version_in_use_is_refused_to_its_machine_and_kept_as_its_last_word() {
        let folder = TestFolder::new("cell-start-no-version");
        let app = TestApp::over(&folder.path, &[]);
        let ops = CellOps::of(&app);
        let made = ops.save_config(&json!({"hostId": "box", "values": {}, "config": {"MODEL_FILE": "a/b.gguf"}}), "").unwrap();
        let id = made["cellId"].as_str().unwrap().to_string();
        let machine = |installed: Value| {
            app.admin.saving(|doc| {
                let record = json!({"id": "box", "name": "Box", "scoutVersion": "2.63.0", "installedEngines": installed});
                Topology::of(doc).hosts().insert("box".to_string(), record);
            });
        };
        let last_word = || {
            let slots = app.admin.change(|doc| Topology::of(doc).slots().clone());
            let cells = crate::fleet::machine_cells::MachineCells::of(&app, &slots, "box");
            cells.iter().find(|row| row["id"] == json!(id)).map(|row| row["startRefused"].clone())
        };
        machine(json!([]));
        let said = ops.start_request("box", &id);
        assert_eq!((&said["ok"], &said["refused"]), (&json!(false), &json!(true)), "{said}");
        let words = said["error"].as_str().unwrap_or_default().to_string();
        assert!(words.contains("runs only from a version of its package") && words.contains("Box"), "{words}");
        assert_eq!(last_word(), Some(json!(words)), "the machine keeps the same words as the controller's last word");
        let told = || app.admin.read(|doc| doc["topology"].get(RunEngine::SENT).cloned());
        assert_eq!(told(), None, "a start refused goes by nothing (#793)");
        let pin = app.runners.plan("llama-server").unwrap().version().to_string();
        let home = format!("/home/u/engines/llama-server/{pin}");
        machine(json!([{"engine": "llama-server", "version": pin, "state": "installed", "path": home}]));
        let said = ops.start_request("box", &id);
        assert_eq!(
            (&said["ok"], &said["request"]["engineHome"]),
            (&json!(true), &json!(home)),
            "negative: the version in use: {said}"
        );
        assert_eq!(said.get("refused"), None);
        assert_eq!(last_word(), Some(Value::Null), "negative: a start let through is refused by nothing");
    }

    #[test]
    fn a_launch_from_a_set_keeps_the_mark_of_the_last_set_only() {
        let folder = TestFolder::new("cell-set-provenance");
        let clock = crate::tests::HandClock::at(1_700_000_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let ops = CellOps::of(&app);
        let config = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096"});
        let mark = |id: &str, name: &str| json!({"id": id, "name": name});
        let made = ops
            .save_config(&json!({"hostId": "box", "values": {}, "config": config, "setProvenance": mark("cool", "Cool set")}), "")
            .unwrap();
        let id = made["cellId"].as_str().unwrap().to_string();
        let slot = app.admin.change(|doc| Topology::of(doc).slot(&id));
        assert_eq!(
            slot["setProvenance"],
            json!({"id": "cool", "name": "Cool set", "takenAt": 1_700_000_000}),
            "the save keeps the set's id and name, stamped with the moment of the taking: {slot}"
        );
        assert_eq!(
            slot["config"], config,
            "negative: the mark is no field of the config — the command and the assembly rule read that"
        );
        assert!(slot.get("setProvenanceHistory").is_none(), "negative: only the last set is kept, no history beside it");
        // What a start sends the scout is the config as saved: the mark rides beside it, never in it, and no command says it.
        let body = ops.scout_start_body("box", &id, &slot, true).unwrap();
        assert_eq!(body["config"], config, "negative: the start request carries no mark in its config");
        assert!(
            body.get("setProvenance").is_none(),
            "negative: nor beside it — the scout runs the config, not the memory of a set"
        );
        let command = app.runners.for_config(&BuildFields::of_value(&config)).command(&BuildFields::of_value(&config)).unwrap();
        assert!(!command.contains("cool") && !command.contains("Cool set"), "negative: the command names no set: {command}");
        // A launch from another set overwrites the mark: the last one, not a second beside the first.
        clock.pass(100);
        ops.save_config(&json!({"cellId": id, "values": {}, "config": config, "setProvenance": mark("warm", "Warm set")}), "")
            .unwrap();
        let slot = app.admin.change(|doc| Topology::of(doc).slot(&id));
        assert_eq!(
            slot["setProvenance"],
            json!({"id": "warm", "name": "Warm set", "takenAt": 1_700_000_100}),
            "a launch from another set keeps that set, the last: {slot}"
        );
        // A save that names no set — an Apply of edits, a plain restart's save — keeps the mark already there: the memory is of
        // the last set launched from, and a launch not from a set does not erase it.
        ops.save_config(&json!({"cellId": id, "values": {}, "config": config}), "").unwrap();
        let slot = app.admin.change(|doc| Topology::of(doc).slot(&id));
        assert_eq!(slot["setProvenance"]["id"], "warm", "negative: a save with no set keeps the last set's mark");
        // The mark is no part of the assembly: the same config from another set is the same assembly, and a second copy is
        // refused as before (issue #110) — the mark never made two assemblies of one.
        let again = ops
            .save_config(&json!({"hostId": "box", "values": {}, "config": config, "setProvenance": mark("third", "Third")}), "");
        assert_eq!(again.unwrap_err().status, 409, "negative: one assembly is one copy, whatever set it was taken from");
        // A cell made with no set keeps no mark: absence, not an empty one.
        let bare = ops.save_config(&json!({"hostId": "far", "values": {}, "config": config}), "").unwrap();
        let bare_id = bare["cellId"].as_str().unwrap();
        let slot = app.admin.change(|doc| Topology::of(doc).slot(bare_id));
        assert!(slot.get("setProvenance").is_none(), "negative: a launch not from a set creates no mark");
        assert_eq!(SetProvenance::kept(Some(&slot)), Value::Null);
    }

    #[test]
    fn a_save_writes_what_the_runner_finds_in_the_library_into_the_cell() {
        let folder = TestFolder::new("cell-save-finds");
        let app = TestApp::over(&folder.path, &[]);
        let set = "D/I/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        for file in
            [set, "D/I/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", "U/u/Q8_0/dspark-DeepSeek-V4.1-Flash-1017-Q8_0.gguf"]
        {
            let path = app.models_dir().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        let ops = CellOps::of(&app);
        let save = |config: Value| {
            let made = ops.save_config(&json!({"hostId": "box", "values": {}, "config": config}), "").unwrap();
            made["cellId"].as_str().unwrap().to_string()
        };
        let saved = |id: &str| app.admin.change(|doc| Topology::of(doc).slot(id)).get("config").cloned().unwrap_or(Value::Null);
        let strata = save(json!({"RUNNER": "strata-ds", "MODEL_FILE": set, "SPEC_DRAFT_MODEL_FILE": "mine/d.gguf"}));
        assert_eq!(
            saved(&strata)["STRATA_ENGRAM_FILE"],
            "D/I/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
            "found in the library and saved"
        );
        assert_eq!(saved(&strata)["SPEC_DRAFT_MODEL_FILE"], "mine/d.gguf", "what the operator named stays");
        assert_eq!(saved(&strata).get("STRATA_META_FILE"), None, "a file the library lacks is not made up");
        let plain = save(json!({"MODEL_FILE": set}));
        assert_ne!(plain, strata, "a second save with no cell makes a second cell");
        assert_eq!(saved(&plain).get("STRATA_ENGRAM_FILE"), None, "another runner finds nothing");
    }

    #[test]
    fn a_deepseek_cell_keeps_its_selected_card_and_carries_it_to_the_scout() {
        let folder = TestFolder::new("cell-save-deepseek-gpu");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.saving(|doc| {
            let record = json!({"scoutVersion": "2.59.0", "modelCache": {"work": {"chosen": true}},
                                "gpus": [{"index": 0, "memoryFreeMiB": 24000}, {"index": 1, "memoryFreeMiB": 27700}]});
            Topology::of(doc).hosts().insert("box".to_string(), PinsHeld::in_record(&app.runners, record));
        });
        let ops = CellOps::of(&app);
        let mut config = json!({
            "RUNNER": "strata-ds", "MODEL_FILE": "D/I/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf",
            "STRATA_ENGRAM_FILE": "D/e.gguf", "STRATA_META_FILE": "D/m.gguf", "SPEC_DRAFT_MODEL_FILE": "D/d.gguf",
            "ENV": "CUDA_VISIBLE_DEVICES=0",
        });
        let save = |config: &Value, cell: Option<&str>| {
            ops.save_config(&json!({"hostId": "box", "cellId": cell, "values": {}, "config": config}), "")
        };
        let first = save(&config, None).unwrap();
        let cell = first["cellId"].as_str().unwrap();
        let start = || ops.start_request("box", cell);
        let old = start();
        assert!(!old["request"]["command"].as_str().unwrap().contains("--cards"));
        config["STRATA_DEVICES"] = json!("CUDA1");
        save(&config, Some(cell)).unwrap();
        let chosen = start();
        assert_eq!(chosen["request"]["config"]["STRATA_DEVICES"], "CUDA1");
        assert!(chosen["request"]["shellLine"].as_str().unwrap().contains("--family deepseek41 --cards 1 "));
        config["STRATA_DEVICES"] = json!("CUDA1,CUDA1");
        assert_eq!(save(&config, Some(cell)).unwrap_err().status, 400);
        assert_eq!(start()["request"]["config"]["STRATA_DEVICES"], "CUDA1");
        config.as_object_mut().unwrap().remove("STRATA_DEVICES");
        save(&config, Some(cell)).unwrap();
        assert_eq!(start()["request"]["command"], old["request"]["command"]);
    }

    #[test]
    fn a_machine_keeps_one_saved_launch_of_an_assembly() {
        let folder = TestFolder::new("cell-same-assembly");
        let app = TestApp::over(&folder.path, &[]);
        let ops = CellOps::of(&app);
        let config = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "coder", "MAIN_GPU": "0"});
        let first = ops.save_config(&json!({"hostId": "box", "values": {}, "config": config}), "").unwrap()["cellId"]
            .as_str()
            .unwrap()
            .to_string();
        let again = json!({"hostId": "box", "values": {}, "config": {"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "chat", "MAIN_GPU": "1"}});
        let refused = ops.save_config(&again, "").unwrap_err();
        assert_eq!(refused.status, 409, "the same assembly by another name and on another card is no second cell");
        assert!(refused.message.contains(&first), "the refusal names the cell to start instead: {}", refused.message);
        assert_eq!(app.admin.change(|doc| Topology::of(doc).slots().len()), 1, "and nothing of it was kept");
        let other = ops
            .save_config(&json!({"hostId": "box", "values": {}, "config": {"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "8192"}}), "")
            .unwrap();
        assert_ne!(other["cellId"], json!(first), "negative: another setting is another assembly, kept as a cell of its own");
        let far = ops.save_config(&json!({"hostId": "far", "values": {}, "config": config}), "").unwrap();
        assert_ne!(far["cellId"], json!(first), "negative: another machine keeps its own copy");
        let moved =
            json!({"cellId": first, "values": {}, "config": {"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "MAIN_GPU": "1"}});
        assert_eq!(
            ops.save_config(&moved, "").unwrap()["cellId"],
            json!(first),
            "negative: a save into the cell itself is no second copy"
        );
    }

    #[test]
    fn the_page_asks_which_kept_cell_a_save_would_repeat_and_hears_what_the_save_would_refuse() {
        let folder = TestFolder::new("cell-same-asked");
        let app = TestApp::over(&folder.path, &[]);
        let ops = CellOps::of(&app);
        let kept = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "CACHE_PROMPT": "", "ENABLE_THINKING": ""});
        let first = ops.save_config(&json!({"hostId": "box", "values": {}, "config": kept}), "").unwrap()["cellId"]
            .as_str()
            .unwrap()
            .to_string();
        let asked =
            |config: Value, host: &str| ops.same_assembly(&json!({"hostId": host, "values": {}, "config": config}), "").unwrap();
        let renamed =
            json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "chat", "MAIN_GPU": "1", "CACHE_PROMPT": ""});
        assert_eq!(
            asked(renamed.clone(), "box"),
            json!({"ok": true, "hostId": "box", "cellId": first}),
            "the same engine, model and settings by another name and on another card: the kept cell, by its id"
        );
        assert_eq!(
            ops.save_config(&json!({"hostId": "box", "values": {}, "config": renamed}), "").unwrap_err().status,
            409,
            "and the save refuses that very config: one rule for the question and the save"
        );
        let zeros = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "CACHE_PROMPT": "0", "ENABLE_THINKING": "0"});
        assert_eq!(
            asked(zeros, "box")["cellId"],
            Value::Null,
            "negative (issue #122): a switch said off is a value, and no cell keeps that assembly — the engine deciding is not «0»"
        );
        assert_eq!(asked(kept.clone(), "far")["cellId"], Value::Null, "negative: another machine keeps none of it");
        assert_eq!(
            ops.same_assembly(&json!({"values": {}, "config": kept}), "").unwrap_err().status,
            400,
            "negative: a question that names no machine is refused, not answered with none"
        );
        let page =
            json!({"hostId": "box", "values": {}, "config": {"RUNNER": "personaplex", "PAGE_URL": "https://board.example.org"}});
        assert_eq!(
            ops.save_config(&page, "board.example.org").unwrap_err().status,
            400,
            "a page by the board's own name is refused"
        );
        assert_eq!(
            ops.same_assembly(&page, "board.example.org").unwrap_err().status,
            400,
            "and the question reads the config as the save does: refused the same, not answered"
        );
        assert_eq!(app.admin.change(|doc| Topology::of(doc).slots().len()), 1, "asking keeps nothing");
    }

    /// Issue #127: an assembly moved from the cards into RAM is the one it was — the threads the place gives it are where it lies.
    #[test]
    fn a_kept_assembly_moved_into_ram_is_still_the_one_a_draft_of_its_settings_finds() {
        let folder = TestFolder::new("cell-same-moved");
        let app = TestApp::over(&folder.path, &[]);
        let ops = CellOps::of(&app);
        let on_cards = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "DEVICE": "CUDA0", "PLACE_THREADS": "1"});
        let first = ops.save_config(&json!({"hostId": "box", "values": {}, "config": on_cards}), "").unwrap()["cellId"]
            .as_str()
            .unwrap()
            .to_string();
        let into_ram =
            json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "DEVICE": "", "FIT_TARGET": "1024,1024", "PLACE_THREADS": "16"});
        ops.save_config(&json!({"cellId": first, "values": {}, "config": into_ram}), "").unwrap();
        let asked = |config: Value| {
            ops.same_assembly(&json!({"hostId": "box", "values": {}, "config": config}), "").unwrap()["cellId"].clone()
        };
        assert_eq!(
            asked(json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096"})),
            json!(first),
            "a draft of the same settings finds the moved assembly: its place's threads are no setting"
        );
        assert_eq!(
            asked(json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "THREADS": "4"})),
            Value::Null,
            "negative: threads the operator set are a setting, and no kept cell has them"
        );
    }

    /// Issue #128, as the live machine had it: c22007 kept a stale VLLM_MODEL beside its MODEL_FILE and a TEMPERATURE of "1.0", and a draft
    /// of its set — the same file in VLLM_MODEL, "1" — was answered "none", and its Power would have made a seventh copy.
    #[test]
    fn a_draft_of_a_kept_assembly_s_set_finds_it_whatever_its_runner_does_not_run_and_however_a_number_is_written() {
        let folder = TestFolder::new("cell-same-model-field");
        let app = TestApp::over(&folder.path, &[]);
        let ops = CellOps::of(&app);
        let q5 = "bartowski/gemma-4-12B-it-GGUF/Q5_K_M/gemma-4-12B-it-Q5_K_M.gguf";
        let kept = json!({"RUNNER": "llama-server", "MODEL_FILE": q5, "VLLM_MODEL": "/home/caravan/llama.cpp/models/Q8_0/gemma-4-12B-it-Q8_0.gguf",
                          "CTX_SIZE": "5000", "PARALLEL": "3", "TEMPERATURE": "1.0", "MIN_P": "0.050"});
        let first = ops.save_config(&json!({"hostId": "box", "values": {}, "config": kept}), "").unwrap()["cellId"]
            .as_str()
            .unwrap()
            .to_string();
        let draft = |temperature: &str| {
            json!({"RUNNER": "llama-server", "MODEL_FILE": q5, "VLLM_MODEL": q5, "CTX_SIZE": "5000", "PARALLEL": "3",
                   "TEMPERATURE": temperature, "MIN_P": "0.05"})
        };
        let asked = |config: Value| {
            ops.same_assembly(&json!({"hostId": "box", "values": {}, "config": config}), "").unwrap()["cellId"].clone()
        };
        assert_eq!(asked(draft("1")), json!(first), "the draft of its set is the kept assembly: the question names it");
        assert_eq!(
            ops.save_config(&json!({"hostId": "box", "values": {}, "config": draft("1")}), "").unwrap_err().status,
            409,
            "and the save refuses a second copy of it"
        );
        assert_eq!(asked(draft("1.5")), Value::Null, "negative: another temperature is another assembly");
        let other_quant = json!({"RUNNER": "llama-server", "MODEL_FILE": "bartowski/gemma-4-12B-it-GGUF/Q8_0/gemma-4-12B-it-Q8_0.gguf",
                                 "VLLM_MODEL": q5, "CTX_SIZE": "5000", "PARALLEL": "3", "TEMPERATURE": "1", "MIN_P": "0.05"});
        assert_eq!(asked(other_quant), Value::Null, "negative: the file it runs is its model, whatever VLLM_MODEL says");
    }

    #[test]
    fn a_kept_copy_of_an_assembly_is_named_with_the_cell_it_repeats() {
        let folder = TestFolder::new("cell-repeats");
        let app = TestApp::over(&folder.path, &[]);
        let ops = CellOps::of(&app);
        let save = |config: Value| {
            ops.save_config(&json!({"hostId": "box", "values": {}, "config": config}), "").unwrap()["cellId"].clone()
        };
        let first = save(json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096"}));
        let other = save(json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "8192"}));
        let far = ops
            .save_config(&json!({"hostId": "far", "values": {}, "config": {"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096"}}), "")
            .unwrap();
        let cells = ServerCells::of(&app);
        assert!(
            cells.repeated_assemblies().unwrap().is_empty(),
            "negative: two assemblies on one machine, and another machine's copy of one is its own: no copy"
        );
        assert!(!cells.repeated_assemblies().unwrap().contains_key(far["cellId"].as_str().unwrap()));
        // A copy saved before the page started the kept one: written into a second cell by its id, as a save of the cell itself may.
        let copy = ops.save_config(&json!({"hostId": "box", "values": {}, "config": {}}), "").unwrap()["cellId"].clone();
        ops.save_config(
            &json!({"cellId": copy, "values": {}, "config": {"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "x"}}),
            "",
        )
        .unwrap();
        let repeats = cells.repeated_assemblies().unwrap();
        assert_eq!(repeats.get(first.as_str().unwrap()).map(String::as_str), copy.as_str(), "the kept cell names its copy");
        assert_eq!(repeats.get(copy.as_str().unwrap()).map(String::as_str), first.as_str(), "and the copy names it");
        assert_eq!(repeats.get(other.as_str().unwrap()), None, "negative: the cell of another setting repeats none");
        // The board's answer carries it on each row of the machine, which is what the page marks the copy by (issue #122).
        crate::fleet::reports::FleetReads::of(&app)
            .record(&json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.5"}}), false)
            .unwrap();
        let board = crate::topology::TopologyState::of(&app).state(false).unwrap();
        let row = |id: &Value| {
            let rows = board["nodes"][0]["servers"].as_array().cloned().unwrap_or_default();
            rows.into_iter().find(|row| row["cellId"] == *id).unwrap_or(Value::Null)
        };
        assert_eq!(row(&first)["sameAs"], copy, "the kept cell's row names the cell it repeats");
        assert_eq!(row(&copy)["sameAs"], first, "and the copy's row the kept one");
        assert_eq!(row(&other)["sameAs"], Value::Null, "negative: a row that repeats none says so, null");
    }

    /// Issue #724: a build is kept on an engine ID, and two versions of one engine run side by side on one machine (the owner,
    /// 08.12.2026, epic #626: «Сборка выбирает айдишник движка, а не движок»). The same engine, model file and settings on another engine
    /// ID are another assembly: no kept cell is named for it, its save keeps a cell of its own, and neither is a copy of the other. On the
    /// same ID they are the kept cell — named, and a second copy refused. A save or a question that names no ID is of the ID a save keeps
    /// such a build on: the first ID of its engine.
    #[test]
    fn another_engine_id_is_another_assembly_and_the_same_one_is_the_kept_cell() {
        let folder = TestFolder::new("cell-same-engine-id");
        let app = TestApp::over(&folder.path, &[]);
        let (first_id, next_id) = app.admin.saving(|doc| {
            let first =
                crate::domain::engine_ids::EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap();
            let body = json!({"name": "next", "engine": "llama-server", "version": {"kind": "exact", "value": "b12854"}});
            let next = crate::domain::engine_ids::EngineIds::put(doc, &app.runners, &body).unwrap();
            (first.number, next["engineId"]["number"].as_str().unwrap().to_string())
        });
        assert_ne!(first_id, next_id, "two engine IDs of one engine");
        let ops = CellOps::of(&app);
        let config = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096"});
        let on = |id: &str| json!({"hostId": "box", "values": {}, "config": config, "engineId": id});
        let asked = |body: &Value| ops.same_assembly(body, "").unwrap()["cellId"].clone();
        let kept = ops.save_config(&on(&first_id), "").unwrap()["cellId"].clone();
        assert_eq!(asked(&on(&first_id)), kept, "the same engine ID, model file and settings: the kept cell, by its id");
        assert_eq!(ops.save_config(&on(&first_id), "").unwrap_err().status, 409, "and its save is refused as a second copy");
        assert_eq!(
            asked(&on(&next_id)),
            Value::Null,
            "negative: on another engine ID of the same engine no kept cell is that assembly"
        );
        let next = ops.save_config(&on(&next_id), "").unwrap()["cellId"].clone();
        assert_ne!(next, kept, "and its save keeps a cell of its own beside the kept one");
        let slot = |id: &Value| app.admin.change(|doc| Topology::of(doc).slot(id.as_str().unwrap()));
        assert_eq!(slot(&next)["engineId"], json!(next_id), "on the engine ID it was saved on");
        assert_eq!(asked(&on(&next_id)), next, "asked again, the build on that ID is the cell just saved");
        assert!(
            ServerCells::of(&app).repeated_assemblies().unwrap().is_empty(),
            "negative: two builds apart only by their engine ID are no copy of each other"
        );
        let unsaid = json!({"hostId": "box", "values": {}, "config": config});
        assert_eq!(
            asked(&unsaid),
            kept,
            "a question that names no ID asks of the first ID of its engine, which a save keeps it on"
        );
        assert_eq!(
            ops.save_config(&unsaid, "").unwrap_err().status,
            409,
            "and a save that names none is refused by that very cell"
        );
        assert_eq!(app.admin.change(|doc| Topology::of(doc).slots().len()), 2, "two builds kept, nothing else");
    }

    #[test]
    fn a_cell_that_cannot_start_as_it_stands_is_said_so_and_the_machine_goes_by_what_it_has() {
        let folder = TestFolder::new("cell-start-no");
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "box");
        let ops = CellOps::of(&app);
        let made = ops.save_config(&json!({"hostId": "box", "values": {}, "config": {}, "cacheModels": true}), "").unwrap();
        let said = ops.start_request("box", made["cellId"].as_str().unwrap());
        assert_eq!((&said["ok"], said.get("refused")), (&json!(false), None), "{said}");
        assert!(said["error"].as_str().is_some_and(|words| words.contains("no saved model")), "{said}");
    }
}
