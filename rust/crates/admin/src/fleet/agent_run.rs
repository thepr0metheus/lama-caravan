//! An agent's start, stop and restart of an assembly (issue #289, docs/agent-access.md «Запуск и повторы»). A request is taken in three
//! turns. It is accepted under the document's lock and the agent's live grants: the key is matched, the target resolved by the
//! controller and checked against one grant, the plan's conditions read, and the operation recorded before anything goes to a scout.
//! It is checked again under the same locks just before it goes — a token revoked, a grant withdrawn or a draft changed in between
//! refuses it, named. Then the board's own action hands it to the scout (`CellOps`), and an answer that was lost is reconciled with
//! the scout's state instead of being guessed. Every turn writes the operation's state, so a retry, a parallel request and a reader
//! of the operation see one operation.

mod check;
mod hand;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use super::reports::FleetReads;
use crate::app::App;
use crate::domain::agent_assembly::{
    AgentDrafts, AgentOperations, DraftAsk, FleetView, KeptAssembly, LiveAssembly, OperationState,
};
use crate::domain::param_entries::ParamEntries;
use crate::models::model_list::ModelList;
use crate::store::agent_access::{AgentCall, AgentIdentity, AgentRequest};
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, CellId, Coerce};
use serde_json::{Value, json};

/// An answer of the controller's: its status and its body.
pub type Said = (u16, Value);

/// What an agent asks of an assembly, its shape checked before any grant is read.
pub struct RunAsk {
    kind: &'static str,
    /// The grant action the request asks for, as its refusal is journalled.
    action: &'static str,
    key: String,
    fingerprint: String,
    draft: Option<(String, u64)>,
    cell: Option<String>,
}

impl RunAsk {
    /// A start: of the agent's own draft at the revision it read (`draftId`, `revision`), or of an assembly kept on a machine (`cellId`).
    /// A body naming a cell and no draft asks `assemblies.startAssigned`; any other start asks `assemblies.start`, read or not.
    pub fn start(body: &Value) -> Result<Self, Unread> {
        let kept = body.get("cellId").is_some() && body.get("draftId").is_none();
        let action = if kept { AgentRun::ACTIONS[1] } else { AgentRun::ACTIONS[0] };
        let ask = Self::read("start", action, body, &["key", "draftId", "revision", "cellId"])?;
        if ask.draft.is_some() == ask.cell.is_some() {
            return Err(Unread::of(action, AppError::new("name a draftId with its revision, or a cellId")));
        }
        Ok(ask)
    }

    /// A stop of a kept assembly.
    pub fn stop(body: &Value) -> Result<Self, Unread> {
        Self::kept("stop", AgentRun::ACTIONS[2], body)
    }

    /// A restart of a kept assembly.
    pub fn restart(body: &Value) -> Result<Self, Unread> {
        Self::kept("restart", AgentRun::ACTIONS[3], body)
    }

    fn kept(kind: &'static str, action: &'static str, body: &Value) -> Result<Self, Unread> {
        let ask = Self::read(kind, action, body, &["key", "cellId"])?;
        if ask.cell.is_none() {
            return Err(Unread::of(action, AppError::new("cellId is required")));
        }
        Ok(ask)
    }

    /// What the request named for its journal: the draft at its revision, or the assembly. Never the key or the whole body.
    fn target(&self) -> Value {
        match (&self.draft, &self.cell) {
            (Some((draft, revision)), _) => json!({"draftId": draft, "revision": revision}),
            (None, cell) => json!({"cellId": cell}),
        }
    }

    fn read(kind: &'static str, action: &'static str, body: &Value, fields: &[&str]) -> Result<Self, Unread> {
        Self::fields(kind, action, body, fields).map_err(|error| Unread::of(action, error))
    }

    fn fields(kind: &'static str, action: &'static str, body: &Value, fields: &[&str]) -> Result<Self, AppError> {
        let said = body.as_object().ok_or_else(|| AppError::new("Expected an object"))?;
        if let Some(unknown) = said.keys().find(|key| !fields.contains(&key.as_str())) {
            return Err(AppError::new(format!("unknown field: {unknown}")));
        }
        let key = AgentOperations::key(body)?;
        let cell = match body.get("cellId") {
            None => None,
            Some(said) => Some(CellId::read(said).ok_or_else(|| AppError::new("cellId must be a cell's ID"))?),
        };
        let draft = match body.get("draftId") {
            None => None,
            Some(said) => {
                let id = AgentRequest::resource_id(said, "draftId")?;
                ParamEntries::id(&id)?;
                let revision = body.get("revision").and_then(Value::as_u64).filter(|revision| *revision > 0);
                Some((id, revision.ok_or_else(|| AppError::new("revision of the draft is required"))?))
            }
        };
        Ok(Self { kind, action, key, fingerprint: AgentOperations::fingerprint(kind, body), draft, cell })
    }
}

/// A request whose body did not read: the action its route asks and why. It is refused `invalid_parameter` and journalled with no
/// target, since nothing in it named one that reads.
#[derive(Debug)]
pub struct Unread {
    action: &'static str,
    error: AppError,
}

impl Unread {
    fn of(action: &'static str, error: AppError) -> Self {
        Self { action, error }
    }
}

/// How an accepted operation goes to its scout.
enum Hand {
    /// A draft's plan: its machine and config, and its assembly once a start of it made one.
    Draft { draft: String, body: Value, cell: Option<String> },
    /// A kept assembly: the board's own action on its cell.
    Cell { cell: String },
}

/// What a request resolved to under the grants: the operation's record before it is opened, and how it goes.
struct Resolved {
    row: Value,
    hand: Hand,
}

/// The starts, stops and restarts of agents.
pub struct AgentRun<'app> {
    app: &'app App,
    /// The `Host` the request came by: a kept page's address may not be the board's own (`CellOps::save_config`).
    board: String,
}

impl<'app> AgentRun<'app> {
    /// The grant actions an operation may name, as the table of rights holds them.
    const ACTIONS: [&'static str; 4] = ["assemblies.start", "assemblies.startAssigned", "assemblies.stop", "assemblies.restart"];

    /// The runs of `app`, for a request that came by `board`.
    pub fn of(app: &'app App, board: &str) -> Self {
        Self { app, board: board.to_string() }
    }

    fn view(&self) -> FleetView {
        let hosts = FleetReads::of(self.app).hosts();
        let models = ModelList::of(self.app).rows();
        let slots = self.app.admin.change(|doc| Topology::of(doc).slots().clone());
        FleetView::new(hosts, models, slots)
    }

    /// A refusal: its status, a code a program reads and words a person reads.
    fn refusal(status: u16, code: &str, message: &str) -> Said {
        (status, json!({"ok": false, "error": message, "code": code}))
    }

    /// A refusal of the controller's own kind, with the code its status means to an agent.
    fn refused(error: AppError) -> Said {
        let code = match error.status {
            403 => "insufficient_scope",
            404 => "not_found",
            409 => "conflict",
            400 => "invalid_parameter",
            _ => "operation_failed",
        };
        Self::refusal(error.status, code, &error.message)
    }

    /// A request whose body did not read, refused `invalid_parameter` and journalled. `None`: the token is not current.
    pub fn unread(&self, agent: &AgentIdentity, unread: Unread) -> Result<Option<Said>, AppError> {
        let said = Self::refusal(unread.error.status, "invalid_parameter", &unread.error.message);
        self.app.agent_access.with_current(agent, self.app.now_whole(), |call| {
            call.refuse(unread.action, Value::Null, "invalid_parameter");
            Ok(said)
        })
    }

    /// The request whole: accepted, checked again, handed, and said. `None`: the token is not current. A refusal at the acceptance
    /// opens no operation and is journalled as a refusal event (issue #350).
    pub fn run(&self, agent: &AgentIdentity, ask: &RunAsk) -> Result<Option<Said>, AppError> {
        let view = self.view();
        let now = self.app.now_whole();
        let accepted = self.app.admin.saving(|doc| {
            self.app.agent_access.with_current(agent, now, |call| {
                let accepted = self.accept(doc, call, ask, &view, now);
                if let Err((_, said)) = &accepted {
                    call.refuse(ask.action, ask.target(), &Coerce::text(said.get("code")));
                }
                Ok(accepted)
            })
        })?;
        let (op, hand) = match accepted {
            None => return Ok(None),
            Some(Err(said)) => return Ok(Some(said)),
            Some(Ok((op, None))) => return Ok(Some(self.answer(self.settle(op)))),
            Some(Ok((op, Some(hand)))) => (op, hand),
        };
        let op = self.recheck(agent, op);
        if op.get("state").and_then(Value::as_str) != Some(OperationState::HANDING) {
            return Ok(Some(self.answer(op)));
        }
        Ok(Some(self.answer(self.hand(op, hand))))
    }

    /// The operation and, for a new one, how it goes; a retry of the same request answers the operation it made, and no hand.
    fn accept(
        &self,
        doc: &mut Document,
        call: &mut AgentCall<'_>,
        ask: &RunAsk,
        view: &FleetView,
        now: i64,
    ) -> Result<(Value, Option<Hand>), Said> {
        let agent = call.identity().id.clone();
        if let Some(op) = AgentOperations::by_key(doc, &agent, ask.kind, &ask.key) {
            if op.get("request").and_then(Value::as_str) == Some(ask.fingerprint.as_str()) {
                return Ok((op.clone(), None));
            }
            return Err(Self::refusal(
                409,
                "key_reused",
                "this key named another request: use a key of its own for each request",
            ));
        }
        let resolved = match (&ask.draft, &ask.cell) {
            (Some((draft, revision)), _) => self.draft_start(doc, call, view, draft, *revision)?,
            (None, Some(cell)) => self.kept_run(doc, call, view, ask.kind, cell)?,
            (None, None) => return Err(Self::refusal(400, "invalid_parameter", "name a draftId or a cellId")),
        };
        let mut row = resolved.row;
        let cell = row.get("cellId").and_then(Value::as_str);
        let draft = row.get("draftId").and_then(Value::as_str);
        if let Some(busy) = AgentOperations::busy(doc, cell, draft) {
            let words = format!("operation {} on this assembly is under way", Coerce::text(busy.get("id")));
            return Err(Self::refusal(409, "busy", &words));
        }
        for (key, value) in
            [("agentId", json!(agent)), ("kind", json!(ask.kind)), ("key", json!(ask.key)), ("request", json!(ask.fingerprint))]
        {
            Coerce::put(&mut row, key, value);
        }
        let op = AgentOperations::open(doc, row, now).map_err(Self::refused)?;
        let action = Coerce::text(op.get("action"));
        call.journal(&Coerce::text(op.get("id")), &action, op.get("target").cloned().unwrap_or(Value::Null), "accepted", None); // absent-ok: `open` keeps the target it was given
        Ok((op, Some(resolved.hand)))
    }

    /// A start of the agent's own draft at the revision it read, planned again under the grants of `assemblies.start`.
    fn draft_start(
        &self,
        doc: &Document,
        call: &AgentCall<'_>,
        view: &FleetView,
        draft: &str,
        revision: u64,
    ) -> Result<Resolved, Said> {
        let row =
            AgentDrafts::owned(doc, draft, call).map_err(Self::refused)?.ok_or_else(|| Self::refused(AgentCall::denied()))?;
        let kept = row.get("revision").and_then(Value::as_u64);
        if kept != Some(revision) {
            let words = format!(
                "the draft is at revision {}: read it and plan again",
                kept.map_or_else(String::new, |at| at.to_string())
            );
            return Err(Self::refusal(409, "revision_changed", &words));
        }
        let ask = DraftAsk::of_kept(row).map_err(Self::refused)?;
        let plan = ask.plan_as("assemblies.start", doc, &self.app.runners, call, view).map_err(Self::refused)?;
        let config = match plan.config {
            Some(config) if plan.reasons.is_empty() => config,
            _ => return Err(Self::unavailable(plan.reasons)),
        };
        let cell = row.get("cellId").and_then(Value::as_str).map(str::to_string);
        if let Some(cell) = &cell {
            Self::not_up(doc, view, &plan.host_id, cell)?;
        }
        let row = json!({"action": "assemblies.start", "target": ask.target(), "hostId": plan.host_id, "cellId": cell,
            "draftId": draft, "revision": revision});
        let mut body = plan.build;
        let fields =
            body.as_object_mut().ok_or_else(|| Self::refusal(409, "revision_changed", "read the draft and plan again"))?;
        fields.insert("hostId".into(), json!(plan.host_id));
        fields.insert("config".into(), json!(config));
        Ok(Resolved { row, hand: Hand::Draft { draft: draft.to_string(), body, cell } })
    }

    /// A start, stop or restart of a kept assembly: its own right, and for a start or a restart the right to start what it runs.
    fn kept_run(&self, doc: &Document, call: &AgentCall<'_>, view: &FleetView, kind: &str, cell: &str) -> Result<Resolved, Said> {
        let registry = &self.app.runners;
        let base = json!({"cellId": cell, "draftId": null, "revision": null});
        if kind == "stop" {
            let host = view
                .slot(cell)
                .map(|slot| Coerce::stripped(slot.get("hostId")))
                .ok_or_else(|| Self::refused(AgentCall::denied()))?;
            let target = json!({"hostId": host, "cellId": cell});
            call.require("assemblies.stop", &target).map_err(Self::refused)?;
            let mut row = json!({"action": "assemblies.stop", "target": target, "hostId": host});
            Self::merge(&mut row, &base);
            return Ok(Resolved { row, hand: Hand::Cell { cell: cell.to_string() } });
        }
        let kept = KeptAssembly::of(view, registry, cell).map_err(Self::refused)?;
        let (action, target, start) = if kind == "restart" {
            call.require("assemblies.restart", &kept.cell_target()).map_err(Self::refused)?;
            (Self::ACTIONS[3], kept.cell_target(), Some(self.start_right(doc, call, &kept)?))
        } else {
            call.require("assemblies.startAssigned", &kept.assigned()).map_err(Self::refused)?;
            (Self::ACTIONS[1], kept.assigned(), None)
        };
        let reasons = kept.reasons(doc, registry, view).map_err(Self::refused)?;
        if !reasons.is_empty() {
            return Err(Self::unavailable(reasons));
        }
        if kind == "start" {
            Self::not_up(doc, view, &kept.host, cell)?;
        }
        let mut row = json!({"action": action, "target": target, "hostId": kept.host});
        if let Some((start_action, start_target)) = start {
            Coerce::put(&mut row, "startAction", json!(start_action));
            Coerce::put(&mut row, "startTarget", start_target);
        }
        Self::merge(&mut row, &base);
        Ok(Resolved { row, hand: Hand::Cell { cell: cell.to_string() } })
    }

    /// The right a restart starts by: `assemblies.startAssigned` of the assembly, or, for the assembly of the agent's own draft,
    /// `assemblies.start` of what it runs. Neither: refused.
    fn start_right(&self, doc: &Document, call: &AgentCall<'_>, kept: &KeptAssembly) -> Result<(&'static str, Value), Said> {
        if call.allows("assemblies.startAssigned", &kept.assigned()).map_err(Self::refused)? {
            return Ok((Self::ACTIONS[1], kept.assigned()));
        }
        let placement = Value::Object(kept.placement.clone());
        if AgentDrafts::owns_cell(doc, &call.identity().id, &kept.cell)
            && call.allows("assemblies.start", &placement).map_err(Self::refused)?
        {
            return Ok((Self::ACTIONS[0], placement));
        }
        Err(Self::refused(AgentCall::denied()))
    }

    fn merge(row: &mut Value, more: &Value) {
        for (key, value) in more.as_object().into_iter().flatten() {
            Coerce::put(row, key, value.clone());
        }
    }

    /// Refused when the machine's report says the assembly runs or is on its way, or when a start of it went and no report has come
    /// since: a start now would be a second one.
    fn not_up(doc: &Document, view: &FleetView, host: &str, cell: &str) -> Result<(), Said> {
        let record = view.host(host).record();
        let nodes = record.and_then(|record| record.get("llamaNodes"));
        let reported = record.and_then(|record| record.get("lastSeen")?.as_i64());
        let unconfirmed = AgentOperations::latest_on(doc, cell).is_some_and(|op| {
            matches!(op.get("kind").and_then(Value::as_str), Some("start" | "restart"))
                && op.get("state").and_then(Value::as_str) == Some(OperationState::HANDED)
                && op.get("handedAt").and_then(Value::as_i64).is_some_and(|handed| reported.is_none_or(|seen| seen <= handed))
        });
        if unconfirmed || LiveAssembly::up(LiveAssembly::node(nodes, cell)) {
            return Err(Self::refusal(
                409,
                "already_running",
                &format!("{cell} runs or is starting: stop it first, or restart it"),
            ));
        }
        Ok(())
    }

    /// Refused for the reasons the plan names: the machine, its engine, the model or the cards are not as the plan needs them now.
    fn unavailable(reasons: Vec<Value>) -> Said {
        let mut said = Self::refusal(409, "plan_unavailable", "the plan cannot run now: see reasons");
        Coerce::put(&mut said.1, "reasons", json!(reasons));
        said
    }
}
