//! A transfer checks both groups, the report and the switch's reservations against one document (#734).
//! The list and confirmation share the rule. Only confirmation commits both memberships.

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use super::placement::CardRoom;
use super::reported_run::ReportedRun;
use super::switch::GroupSwap;
use super::view::CellView;
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::server_cells::{AssemblyRuns, ServerCells};
use crate::paths::HostIds;
use crate::store::base::{CommitError, Document};
use crate::store::topology::Topology;
use net::Randomness;
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Only a checked source can waive the ordinary ownership refusal.
pub(super) enum Admission<'a> {
    Add,
    Transfer(&'a TransferPlan, &'a AssemblyFields<'a>),
}

impl Admission<'_> {
    pub(super) fn leaves(&self, group: &str, cell: &str, to: &str) -> bool {
        matches!(self, Self::Transfer(plan, _) if plan.from.id == group && plan.cell == cell && plan.to.id == to)
    }
}

/// The confirmation echoes the exact, ordered snapshot the operator saw.
pub(super) struct TransferRequest {
    from: String,
    to: String,
    cell: String,
    expected: Value,
}

impl TransferRequest {
    pub(super) fn read(body: &Value) -> Result<Self, AppError> {
        let expected = &body["expected"];
        let invalid = || AppError::new("a transfer requires cellId, fromGroupId, toGroupId and the complete expected snapshot");
        let text = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
        let revision = expected.get("revision").is_some_and(|v| v.is_null() || text(v));
        let card = expected.get("runningCard").is_some_and(|v| v.is_null() || Self::index(v).is_some());
        if !body.as_object().is_some_and(|map| map.len() == 4)
            || !body["cellId"].as_str().is_some_and(CellId::is_name)
            || !text(&body["fromGroupId"])
            || !text(&body["toGroupId"])
            || !expected.as_object().is_some_and(|map| map.len() == 5)
            || !text(&expected["hostId"])
            || !revision
            || !card
            || !Self::group(&expected["from"])
            || !Self::group(&expected["to"])
        {
            return Err(invalid());
        }
        Ok(Self {
            cell: ServerCells::asked_id(body)?,
            from: body["fromGroupId"].as_str().ok_or_else(invalid)?.to_string(),
            to: body["toGroupId"].as_str().ok_or_else(invalid)?.to_string(),
            expected: expected.clone(),
        })
    }

    fn index(value: &Value) -> Option<u32> {
        u32::try_from(value.as_u64()?).ok()
    }

    fn group(value: &Value) -> bool {
        let Some(cards) = value["cards"].as_array() else { return false };
        value.as_object().is_some_and(|map| map.len() == 3)
            && value["on"].is_boolean()
            && (matches!(cards.as_slice(), [_]) || matches!(cards.as_slice(), [a,b] if a != b))
            && cards.iter().all(|v| Self::index(v).is_some())
            && value["cellIds"].as_array().is_some_and(|cells| cells.iter().all(|v| v.as_str().is_some_and(CellId::is_name)))
    }

    pub(super) fn check(
        &self,
        rules: &GroupRules,
        swaps: &BTreeMap<String, GroupSwap>,
        fields: &AssemblyFields,
    ) -> Result<TransferPlan, AppError> {
        let plan = rules.transfer(&self.from, &self.to, &self.cell, swaps, fields)?;
        if self.expected != plan.expected() {
            return Err(TransferPlan::changed(&self.cell));
        }
        Ok(plan)
    }
}

/// Both original groups, before the assembly leaves one and joins the other.
pub(super) struct TransferPlan {
    from: OnDemandGroup,
    to: OnDemandGroup,
    cell: String,
    running_card: Option<u32>,
    revision: Option<String>,
}

impl TransferPlan {
    pub(super) const REVISION: &'static str = "onDemandTransferRevision";

    pub(super) fn expected(&self) -> Value {
        let snapshot = |g: &OnDemandGroup| json!({"cards":g.cards(),"on":g.on,"cellIds":g.cells});
        json!({"hostId":self.from.host,"from":snapshot(&self.from),"to":snapshot(&self.to),
               "runningCard":self.running_card,"revision":self.revision})
    }

    pub(super) fn transition(&self) -> &'static str {
        match self.running_card {
            None => "none",
            Some(_) if self.to.on => "pending",
            Some(_) => "stopping",
        }
    }

    fn changed(cell: &str) -> AppError {
        AppError::with_status("The groups changed. Refresh the groups.", 409).said("onDemandTransferChanged", [("cell", cell)])
    }

    fn busy(cell: &str) -> AppError {
        AppError::with_status("The assembly is changing cards. Refresh the groups.", 409)
            .said("onDemandTransferBusy", [("cell", cell)])
    }

    /// No lane is legitimate for a stopped assembly. After a restart a running one may have no lane yet.
    fn reservations(&self, swaps: &BTreeMap<String, GroupSwap>) -> Result<(), AppError> {
        for (id, swap) in swaps {
            if swap.moves(&self.cell) || swap.evicting.contains_key(&self.cell) {
                return Err(Self::busy(&self.cell));
            }
            for (card, lane) in &swap.lanes {
                if lane.held(&self.cell).is_some()
                    && (id != &self.from.id || Some(*card) != self.running_card || swap.booked(&self.cell) != Some(*card))
                {
                    return Err(Self::busy(&self.cell));
                }
            }
        }
        Ok(())
    }
}

impl Kept<'_> {
    /// A damaged group may still identify its members. Reuse a readable group without making a second list of its cells.
    pub(super) fn membership<'a>(
        &self,
        id: &str,
        read: &'a Result<OnDemandGroup, String>,
    ) -> Result<(Cow<'a, str>, Cow<'a, [String]>), AppError> {
        match read {
            Ok(group) => Ok((Cow::Borrowed(&group.host), Cow::Borrowed(&group.cells))),
            Err(why) => {
                let named = self
                    .section(OnDemandGroups::SECTION)
                    .and_then(|groups| groups.get(id))
                    .and_then(|raw| OnDemandGroup::named(raw).ok());
                let (host, cells) =
                    named.ok_or_else(|| AppError::with_status(format!("the on-demand group {id} does not read: {why}"), 500))?;
                Ok((Cow::Owned(host), Cow::Owned(cells)))
            }
        }
    }
}

impl GroupRules<'_, '_> {
    /// A running assembly changing cards must fit and find no outside holder (#454). A stopped one waits for demand.
    pub(super) fn moves_in(
        &self,
        group: &OnDemandGroup,
        cell: &str,
        slot: &Value,
        machine: &[u32],
        mode: Admission<'_>,
    ) -> Result<(), AppError> {
        let Some(record) = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host)) else {
            return Ok(());
        };
        let loaded;
        let fields = match mode {
            Admission::Add => {
                let up = AssemblyRuns::nodes(record).into_iter().any(|(id, node)| id == cell && AssemblyRuns::up(node));
                let lands = self.placed(slot).on(machine);
                if !up || lands.is_none_or(|cards| cards.iter().all(|card| group.cards().contains(card))) {
                    return Ok(());
                }
                loaded = AssemblyFields::read(&self.app.runners)?;
                &loaded
            }
            Admission::Transfer(plan, fields) => {
                // The actual board belongs to the source and cards_free proved the target disjoint.
                if plan.running_card.is_none() {
                    return Ok(());
                }
                fields
            }
        };
        let fit =
            self.mover(cell, slot, machine, &self.measurement(fields, slot)).fit(&CardRoom::of_record(record), group.cards());
        if let Some(words) = fit.refusal() {
            let params = [("cell", cell.to_string()), ("cards", OnDemandGroup::words_of(group.cards()))];
            return Err(AppError::with_status(words, 409).said("onDemandJoinCardFit", params));
        }
        let mut joined = group.clone();
        joined.cells.push(cell.to_string());
        self.cards_clear(&joined)
    }

    pub(super) fn transfer(
        &self,
        from: &str,
        to: &str,
        cell: &str,
        swaps: &BTreeMap<String, GroupSwap>,
        fields: &AssemblyFields,
    ) -> Result<TransferPlan, AppError> {
        let source = self.kept.group(from)?;
        let target = self.kept.group(to)?;
        if from == to || HostIds::canonical(&source.host) != HostIds::canonical(&target.host) {
            return Err(AppError::with_status("a transfer needs two different groups on the same machine", 409));
        }
        self.sole_owner(&source, cell)?;
        let slot = self.kept.candidate(&source, cell)?;
        let record = self
            .kept
            .section("hosts")
            .and_then(|hosts| hosts.get(&source.host))
            .ok_or_else(|| AppError::with_status(format!("no machine {}", source.host), 404))?;
        let at = record.get("lastSeen").and_then(Value::as_f64).ok_or_else(|| TransferPlan::busy(cell))?;
        if !self.current_transfer_report(Some(at)) || self.app.on_demand.stops.unconfirmed(&source.host, cell) {
            return Err(TransferPlan::busy(cell));
        }
        for group in [&source, &target] {
            self.cards_free(group)?;
            let on =
                self.kept.section(OnDemandGroups::SECTION).and_then(|groups| groups.get(&group.id)).and_then(|v| v.get("on"));
            if !on.is_some_and(Value::is_boolean) || swaps.get(&group.id).is_some_and(|swap| at <= swap.settled_at) {
                return Err(TransferPlan::busy(cell));
            }
        }
        let running_card = self.running_card(&source, cell, slot, record)?;
        let revision = match slot.get(TransferPlan::REVISION) {
            None => None,
            Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
            Some(_) => return Err(AppError::with_status(format!("unreadable transfer revision for {cell}"), 500)),
        };
        let plan = TransferPlan { from: source, to: target, cell: cell.to_string(), running_card, revision };
        plan.reservations(swaps)?;
        self.admit_for(&plan.to, cell, Admission::Transfer(&plan, fields))?;
        Ok(plan)
    }

    /// Unlike ordinary admission the first owner alone is insufficient. A broken group can still name its members.
    fn sole_owner(&self, source: &OnDemandGroup, cell: &str) -> Result<(), AppError> {
        if source.cells.iter().filter(|id| *id == cell).count() != 1 {
            return Err(TransferPlan::changed(cell));
        }
        for (id, read) in self.kept.readings() {
            if id == &source.id {
                continue;
            }
            let (_, cells) = self.kept.membership(id, read)?;
            if cells.iter().any(|name| name == cell) {
                return Err(TransferPlan::changed(cell));
            }
        }
        Ok(())
    }

    /// An observed PID must agree with the controller's placement.
    fn running_card(&self, source: &OnDemandGroup, cell: &str, slot: &Value, record: &Value) -> Result<Option<u32>, AppError> {
        let busy = || TransferPlan::busy(cell);
        let found = match ReportedRun::of(record, cell) {
            ReportedRun::Stopped => return Ok(None),
            ReportedRun::Running(found) if source.on => found,
            _ => return Err(busy()),
        };
        let machine = self.kept.machine(&source.host)?;
        let mover = self.mover(cell, slot, &machine, &Value::Null);
        if mover.pair.is_none() && slot.get(OnDemandGroups::PLACED).is_some_and(|v| TransferRequest::index(v).is_none()) {
            return Err(busy());
        }
        let card = CellView::current_card(slot, &mover, None).ok_or_else(busy)?;
        let cards = mover.pair.as_ref().map_or(std::slice::from_ref(&card), |pair| pair.as_slice());
        if cards.iter().any(|gpu| !source.cards().contains(gpu))
            || found.is_some_and(|seen| seen.len() != cards.len() || seen.iter().any(|gpu| !cards.contains(gpu)))
        {
            return Err(busy());
        }
        Ok(Some(card))
    }
}

impl TransferPlan {
    /// Change only the candidate. The switch will see the old physical placement until its own next start.
    fn apply(mut self, doc: &mut Document, random: Option<Vec<u8>>) -> Result<Value, AppError> {
        let bytes = random
            .and_then(|v| <[u8; 8]>::try_from(v).ok())
            .ok_or_else(|| AppError::with_status("Could not generate the transfer revision.", 500))?;
        let revision = format!("{:016x}", u64::from_be_bytes(bytes));
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(&self.cell).ok_or_else(|| Self::changed(&self.cell))?;
        Coerce::put(slot, Self::REVISION, json!(revision));
        if let Some(card) = self.running_card {
            Coerce::put(slot, OnDemandGroups::PLACED, json!(card));
        } else {
            Coerce::take(slot, OnDemandGroups::PLACED);
        }
        self.from.cells.retain(|id| id != &self.cell);
        self.to.cells.push(self.cell.clone());
        OnDemandGroups::put(doc, &self.from);
        OnDemandGroups::put(doc, &self.to);
        let group = |g: &OnDemandGroup| json!({"groupId":g.id,"cellIds":g.cells,"on":g.on});
        Ok(json!({"ok":true,"committed":true,"cellId":self.cell,"revision":revision,
            "from":group(&self.from),"to":group(&self.to),"transition":self.transition()}))
    }
}

impl OnDemandGroups<'_> {
    /// One confirmation, one file replacement. The shelf holds copies by cell id across both groups.
    pub fn transfer(&self, body: &Value) -> Result<Value, AppError> {
        let request = TransferRequest::read(body)?;
        let fields = AssemblyFields::read(&self.app.runners)?;
        self.read_pairs(None);
        let _membership = self.app.on_demand.membership();
        crate::fleet::engine_moves::EngineMoves::of(self.app).reserved(&request.from)?;
        crate::fleet::engine_moves::EngineMoves::of(self.app).reserved(&request.to)?;
        let result = self.app.admin.commit(
            |doc| {
                let swaps = self.app.on_demand.swaps().clone();
                let plan = request.check(&GroupRules::of(self.app, doc), &swaps, &fields)?;
                Ok((plan.apply(doc, Randomness::bytes(8))?, self.app.now_whole()))
            },
            |(_, now)| {
                self.app.on_demand.left(&request.from, &request.cell);
                self.app.on_demand.joined(&request.to, &request.cell, *now);
            },
        );
        match result {
            Ok((answer, _)) => Ok(answer),
            Err(CommitError::Rejected(why)) => Err(why),
            Err(CommitError::Write(why)) => {
                Log::line(&format!("[on-demand] could not save the transfer of {}: {why}", request.cell));
                Err(AppError::with_status("Could not save the groups. No transfer was made.", 500)
                    .said("onDemandTransferSave", [("cell", request.cell.as_str())]))
            }
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_missing_randomness_leaves_the_candidate_untouched() {
        let raw = json!({"hostId":"hotel","cards":[1],"cellIds":["c12345678"],"sliceMinutes":5,"waitSeconds":10});
        let from = OnDemandGroup::read("g11111111", &raw).unwrap();
        let empty = json!({"hostId":"hotel","cards":[0],"cellIds":[],"sliceMinutes":5,"waitSeconds":10});
        let to = OnDemandGroup::read("g22222222", &empty).unwrap();
        let plan = TransferPlan { from, to, cell: "c12345678".into(), running_card: None, revision: None };
        let mut doc = Document::new();
        assert_eq!(plan.apply(&mut doc, None).unwrap_err().status, 500);
        assert!(doc.is_empty());
    }
}
