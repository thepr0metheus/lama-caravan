//! The third turn of an agent's operation: the board's own action hands it to the scout, an answer that was lost is reconciled with the
//! scout's state, and the answer says the operation and what the assembly is doing.

use super::super::cell_ops::CellOps;
use super::super::machine_models::MachineModels;
use super::super::on_demand::OnDemandSwitch;
use super::super::reports::FleetReads;
use super::super::scout::ScoutCall;
use super::super::server_cells::RunEngine;
use super::{AgentRun, Hand, Said, Topology};
use crate::domain::agent_assembly::{AgentDrafts, AgentOperations, LiveAssembly, OperationState};
use crate::domain::engine_ids::EngineIds;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl AgentRun<'_> {
    /// How long the scout's state is waited for while an answer is reconciled.
    const STATE_SECONDS: u64 = 5;
    /// The board's action of each kind of operation.
    const BOARD: [(&'static str, &'static str); 3] = [("start", "start"), ("stop", "stop"), ("restart", "restart")];

    fn text(op: &Value, key: &str) -> String {
        Coerce::text(op.get(key))
    }

    /// The operation with these fields written; what it was where it is no longer kept.
    fn finish(&self, op: &Value, fields: Value) -> Value {
        let now = self.app.now_whole();
        let id = Self::text(op, "id");
        self.app.admin.saving(|doc| AgentOperations::change(doc, &id, &fields, now)).unwrap_or_else(|| op.clone())
    }

    /// An operation read again: reconciled with its scout while its answer is lost, else as it stands.
    pub(super) fn settle(&self, op: Value) -> Value {
        if op.get("state").and_then(Value::as_str) == Some(OperationState::RECONCILING) { self.reconcile(op) } else { op }
    }

    /// Hands the operation to its scout by the board's own action on its cell, which makes the cell of a draft's first start.
    pub(super) fn hand(&self, op: Value, hand: Hand) -> Value {
        let cell = match hand {
            Hand::Cell { cell } => cell,
            Hand::Draft { draft, body, cell } => match self.draft_cell(body, cell.as_deref()) {
                Ok(cell) => {
                    self.app.admin.saving(|doc| AgentDrafts::assign_cell(doc, &draft, &cell));
                    cell
                }
                Err(error) => {
                    let code = if error.status == 409 { "assembly_kept" } else { "assembly_refused" };
                    return self.finish(
                        &op,
                        json!({"state": OperationState::FAILED, "reason": {"code": code, "message": error.message}}),
                    );
                }
            },
        };
        let op = self.finish(&op, json!({"cellId": cell}));
        let kind = Self::text(&op, "kind");
        let board = Self::BOARD.iter().find(|(said, _)| *said == kind).map_or("start", |(_, action)| *action); // absent-ok: `RunAsk` names only these kinds
        let now = self.app.now_whole();
        let fields = match CellOps::of(self.app).action(&json!({"action": board, "cellId": cell})) {
            Ok(answer) if Coerce::truthy(answer.get("ok")) => {
                let scout = answer.get("result").and_then(|result| result.get("result")).cloned().unwrap_or(Value::Null); // absent-ok: a stop's answer says no phase
                json!({"state": OperationState::HANDED, "handedAt": now, "scout": scout, "reason": null})
            }
            Ok(answer) => json!({"state": OperationState::FAILED, "reason": Self::refused_by(&answer)}),
            // The scout did not answer usably: what it did is its state's to say, not the controller's to guess.
            Err(error) if error.status == 502 && !ScoutCall::blocked(&error) => {
                let reason = json!({"code": "answer_lost", "message": error.message});
                let op = self.finish(&op, json!({"state": OperationState::RECONCILING, "handedAt": now, "reason": reason}));
                return self.reconcile(op);
            }
            Err(error) => json!({"state": OperationState::FAILED, "reason": {"code": "start_refused", "message": error.message}}),
        };
        self.finish(&op, fields)
    }

    /// The draft's assembly with the draft's config: its own cell kept up to date, or a new cell on its machine. A cell an operator
    /// deleted since is made again; a machine that keeps the same assembly already refuses a second copy, naming it.
    fn draft_cell(&self, original: Value, cell: Option<&str>) -> Result<String, AppError> {
        let ops = CellOps::of(self.app);
        let mut body = original.clone();
        if let Some(cell) = cell {
            Coerce::put(&mut body, "cellId", json!(cell));
        }
        let saved = match ops.save_config(&body, &self.board) {
            Err(error) if error.status == 404 && cell.is_some() => ops.save_config(&original, &self.board)?,
            other => other?,
        };
        Ok(Coerce::text(saved.get("cellId")))
    }

    /// Why the board's action answered no: the memory the machine lacks, or the scout's own words.
    fn refused_by(answer: &Value) -> Value {
        if let Some(short) = answer.get("short").filter(|short| Coerce::truthy(Some(*short))) {
            return json!({"code": "short_of_memory", "message": Coerce::str_of(Some(short))});
        }
        let result = answer.get("result");
        let words = result
            .and_then(|result| result.get("error").or_else(|| result.get("result")?.get("error")))
            .filter(|words| Coerce::truthy(Some(*words)))
            .map_or_else(|| "the scout refused it".to_string(), |words| Coerce::str_of(Some(words)));
        json!({"code": "scout_refused", "message": words})
    }

    /// What came of an operation whose answer was lost, by the scout's own state of the cell: a start that runs or is on its way was
    /// handed, one with no run did not happen; a stop with no run left was handed. A scout that still does not answer leaves it
    /// reconciling, and the next read asks again: one start, never a second one to find out.
    fn reconcile(&self, op: Value) -> Value {
        let host = Self::text(&op, "hostId");
        let cell = Self::text(&op, "cellId");
        let state = ScoutCall::of_host(self.app, &host).and_then(|scout| scout.state(Self::STATE_SECONDS));
        let Some(nodes) = state.ok().and_then(|state| state.get("llamaNodes").filter(|nodes| nodes.is_array()).cloned()) else {
            let reason = json!({"code": "scout_unanswered", "message": "the scout's answer was lost and its state cannot be read now: ask the operation again"});
            return self.finish(&op, json!({"state": OperationState::RECONCILING, "reason": reason}));
        };
        let node = LiveAssembly::node(Some(&nodes), &cell);
        let up = LiveAssembly::up(node);
        let seen = MachineModels::with_loading(LiveAssembly::of(node), node.and_then(|row| row.get(MachineModels::LOADING)));
        let fields = match (Self::text(&op, "kind").as_str(), up) {
            ("stop", true) => {
                let reason =
                    json!({"code": "still_running", "message": "the scout still runs the cell: ask the operation again"});
                json!({"state": OperationState::RECONCILING, "reason": reason})
            }
            ("stop", false) => json!({"state": OperationState::HANDED, "reason": null, "scout": seen}),
            (_, true) => json!({"state": OperationState::HANDED, "reason": null, "scout": seen}),
            (_, false) => {
                let words = seen.get("error").and_then(Value::as_str).unwrap_or("the scout's state has no run of the cell"); // absent-ok: no error is the plain absence of a run
                json!({"state": OperationState::FAILED, "reason": {"code": "not_started", "message": words}, "scout": seen})
            }
        };
        self.finish(&op, fields)
    }

    /// The answer: the operation, what its assembly is doing, and whether it is ready.
    pub(super) fn answer(&self, op: Value) -> Said {
        let started = matches!(Self::text(&op, "kind").as_str(), "start" | "restart")
            && op.get("state").and_then(Value::as_str) == Some(OperationState::HANDED);
        let live = self.live(&op, started);
        let ready = started && live.get("state").and_then(Value::as_str) == Some("ready");
        let mut shown = op;
        if let Some(fields) = shown.as_object_mut() {
            fields.shift_remove("request");
        }
        (200, json!({"ok": true, "operation": shown, "assembly": live, "ready": ready}))
    }

    /// A health timeout belongs to this observation. The scout took the operation and a later report can still say ready.
    fn health_wait(&self, cell: &str, since: Option<i64>, live: &mut Value) {
        let engine = self.app.admin.read(|doc| {
            let saved = Topology::slots_in(doc)?.get(cell)?;
            let slot = RunEngine::slot_of_run(doc, &self.app.runners, saved);
            EngineIds::kept_number(&slot).as_str().map(|id| format!("engine ID {id}"))
        });
        let engine = engine.unwrap_or_else(|| format!("cell {cell}")); // absent-ok: a removed cell no longer names an engine ID
        let limit = OnDemandSwitch::START_LIMIT;
        let late = since.is_some_and(|at| self.app.now() - at as f64 > limit);
        let words = if late {
            Coerce::put(live, "state", json!("failed"));
            format!("{engine} did not answer at its health address in {} min", (limit / 60.0) as u64)
        } else {
            format!("{engine}: waiting for its health address to answer")
        };
        Coerce::put(live, "error", json!(words));
    }

    /// What the assembly is doing: by the machine's last report once it came after the operation was handed, else by what the scout
    /// said when it took it. `unknown` for a machine whose report is not fresh, `awaitingReport` before any word of the run at all.
    fn live(&self, op: &Value, started: bool) -> Value {
        let Some(cell) = op.get("cellId").and_then(Value::as_str) else {
            return json!({"state": "none", "source": null});
        };
        let host = Self::text(op, "hostId");
        let record = FleetReads::of(self.app).hosts().into_iter().find(|record| Coerce::text(record.get("id")) == host);
        let Some(record) = record.filter(|record| record.get("state").and_then(Value::as_str) == Some("online")) else {
            return json!({"state": "unknown", "source": null});
        };
        let reported = record.get("lastSeen").and_then(Value::as_i64);
        let handed = op.get("handedAt").and_then(Value::as_i64);
        let (mut live, since) = match (handed, reported) {
            (Some(handed), Some(reported)) if reported <= handed => {
                let live = match op.get("scout").filter(|scout| scout.get("phase").is_some()) {
                    Some(scout) => Self::sourced(LiveAssembly::of(Some(scout)), "scout"),
                    None => json!({"state": "awaitingReport", "phase": null, "error": null, "source": null}),
                };
                (live, Some(handed))
            }
            _ => {
                let node = LiveAssembly::node(record.get("llamaNodes"), cell);
                // Copying can take the entire wait, and a later restart is a new process on the same operation.
                let began = node.and_then(|node| node.get("startedAt")).and_then(Value::as_i64);
                (Self::sourced(LiveAssembly::of(node), "report"), handed.max(began))
            }
        };
        if started
            && live.get("phase").and_then(Value::as_str) == Some("running")
            && live.get("state").and_then(Value::as_str) == Some("starting")
        {
            self.health_wait(cell, since, &mut live);
        }
        Coerce::put(&mut live, "reportedAt", json!(reported));
        live
    }

    fn sourced(mut live: Value, source: &str) -> Value {
        Coerce::put(&mut live, "source", json!(source));
        live
    }
}
