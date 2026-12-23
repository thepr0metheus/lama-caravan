//! What the switch says outward (issues #302, #317): the mark on each output of an assembly of a group, which the proxy reads
//! (`rules::OnDemandMark`), and the swaps of the group's cards as `GET /api/on-demand/groups` says them — the state of each card and,
//! for each assembly, the card it is on, where a request would take it now (`goes`, issue #375) and why its requests wait — for the
//! group's window (#304, #329). The waits are said as reasons and figures, not sentences: the page says them in its six languages.

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::beside::MachineStarts;
use super::course::{Course, Goes};
use super::demand::{Demand, ProxyDemand};
use super::placement::Choice;
use super::switch::{GroupSwap, Lane, OnDemandSwitch, SwapPhase};
use super::transfer::TransferPlan;
use super::view::{CellView, GroupView, ReportedRun};
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::server_cells::RunMeasure;
use rules::{Coerce, OnDemandMark, OnDemandState, YieldWhy};
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl OnDemandSwitch<'_> {
    /// Process evidence for the panel. Neither membership nor an open route proves health.
    fn run(view: &GroupView, swap: &GroupSwap, cell: &CellView, slot: &Value, rules: &GroupRules) -> Value {
        let revision = slot.get(TransferPlan::REVISION).and_then(Value::as_str);
        let say = |state: &str, card: Option<u32>, error: Option<&str>| json!({"revision":revision,"state":state,"card":card,"error":error});
        if cell.unconfirmed {
            return say("unknown", None, None);
        }
        let fresh = rules.current_transfer_report(view.reported_at) && view.reported_at.is_some_and(|at| at > swap.settled_at);
        let observation = rules
            .kept
            .section("hosts")
            .and_then(|hosts| hosts.get(&view.group.host))
            .filter(|_| fresh)
            .map_or(ReportedRun::Unknown, |record| ReportedRun::of(record, &cell.cell));
        let card = observation.card(cell);
        // Leaving can be on a GPU outside the destination. A neighbour on that GPU owns neither this phase nor its error.
        for lane in swap.lanes.values() {
            match &lane.phase {
                SwapPhase::Leaving { from, .. } if from == &cell.cell => {
                    let error = lane
                        .note
                        .as_ref()
                        .filter(|note| note.get("from").and_then(Value::as_str) == Some(from))
                        .and_then(|note| note.get("error"))
                        .and_then(Value::as_str);
                    return say("leaving", card, error);
                }
                SwapPhase::Draining { from, .. } if from == &cell.cell => return say("leaving", card, None),
                _ => {}
            }
        }
        if let Some((asked, since)) = swap.lanes.values().find_map(|lane| match &lane.phase {
            SwapPhase::Starting { to, asked, since, .. } if to == &cell.cell => Some((*asked, *since)),
            _ => None,
        }) {
            let actual = card.filter(|_| asked && view.reported_at.is_some_and(|at| at > since));
            return say("starting", actual, None);
        }
        if matches!(observation, ReportedRun::Running(_)) && cell.ready {
            return say("ready", card, None);
        }
        if (swap.failed.contains_key(&cell.cell) || matches!(observation, ReportedRun::Stopped))
            && let Some(error) = swap.failure_words(cell)
        {
            return say("failed", None, Some(error).filter(|s| !s.is_empty()));
        }
        match observation {
            ReportedRun::Stopped => say("stopped", None, None),
            ReportedRun::Running(_) => say("running", card, None),
            ReportedRun::Starting => say("starting", None, None),
            ReportedRun::Unknown => say("unknown", None, None),
        }
    }

    /// The mark of every output of an assembly of a group, by the output's id; and of every assembly that holds the cards of a group
    /// switched on past its rule (issue #355): `failed`, in the words of why it takes no requests (`CardHolder::barred`). A request to
    /// it hears them at once and is not let through to a card the group holds. The group's own assembly keeps its own mark.
    pub fn marks(&self) -> BTreeMap<String, Value> {
        let swaps = self.app.on_demand.swaps().clone();
        let now = self.app.now();
        let mut marks = BTreeMap::new();
        let views = GroupView::all(self.app);
        for view in &views {
            let swap = swaps.get(&view.group.id);
            for cell in &view.cells {
                let state = Self::state_of(view, swap, cell, now);
                marks.insert(cell.output.clone(), OnDemandMark { group: view.group.id.clone(), state }.json());
            }
        }
        for view in &views {
            for holder in &view.held_by {
                if let Some(words) = &holder.barred {
                    let mark = OnDemandMark { group: view.group.id.clone(), state: OnDemandState::Failed(words.clone()) };
                    marks.entry(holder.output.clone()).or_insert_with(|| mark.json());
                }
            }
        }
        marks
    }

    /// The machines' outputs, those of an assembly of a group with its mark: what the routers are written with.
    pub fn marked(&self, mut outputs: Vec<Value>) -> Vec<Value> {
        let marks = self.marks();
        for output in &mut outputs {
            let mark = output.get("id").and_then(Value::as_str).and_then(|id| marks.get(id)).cloned();
            if let (Some(mark), Some(fields)) = (mark, output.as_object_mut()) {
                fields.insert(OnDemandMark::FIELD.to_string(), mark);
            }
        }
        outputs
    }

    /// What a request of `cell` finds now. Off while its group is switched off (issue #333); failed while its failure is said; held while
    /// a swap moves it — gives its card up, or is being started; open while it has a card — as the switch knows it, else as a report
    /// newer than the switch's last change says.
    pub(super) fn state_of(view: &GroupView, swap: Option<&GroupSwap>, cell: &CellView, now: f64) -> OnDemandState {
        if !view.group.on {
            return OnDemandState::Off(view.group.off_words());
        }
        let Some(swap) = swap else {
            return if cell.up { OnDemandState::Open } else { OnDemandState::Held };
        };
        let reported_up = swap.reported_up(view, cell);
        let failed = swap.failed.contains_key(&cell.cell) && !swap.reported_ready(view, cell);
        if failed {
            return swap
                .blocking_failure(&cell.cell, now)
                .map_or(OnDemandState::Held, |failure| OnDemandState::Failed(failure.words.clone()));
        }
        if !swap.moves(&cell.cell) && (swap.holds(&cell.cell).is_some() || reported_up) {
            return OnDemandState::Open;
        }
        OnDemandState::Held
    }

    /// The swaps of the group's cards and each assembly's queue, as the API says them: `(switch, cells)` — `cells` by the cell's id. The
    /// fields of `switch` itself are those of the group's first card, which a group of one card says whole: the screen of #304 reads
    /// them; `lanes` says every card.
    pub(super) fn said(&self, view: &GroupView, swap: &GroupSwap, beside: &MachineStarts) -> (Value, BTreeMap<String, Value>) {
        let demand = ProxyDemand::of(self.app).read();
        let lanes: Vec<Value> = view
            .group
            .cards()
            .iter()
            .map(|card| {
                let lane = swap.pair_lane(view, *card).or_else(|| swap.lanes.get(card)).cloned().unwrap_or_default(); // absent-ok: a card never passed over is steady and free.
                let mut said = Self::lane_said(&lane, demand.is_some());
                rules::Coerce::put(&mut said, "card", json!(card));
                said
            })
            .collect();
        let mut switch = lanes.first().cloned().unwrap_or_else(|| Self::lane_said(&Lane::default(), demand.is_some()));
        rules::Coerce::take(&mut switch, "card");
        rules::Coerce::put(&mut switch, "lanes", Value::Array(lanes));
        rules::Coerce::put(&mut switch, "history", json!(swap.history));
        let line = Line { view, swap, demand: demand.as_ref(), beside, now: self.app.now() };
        let cells = view.cells.iter().map(|cell| (cell.cell.clone(), Self::cell_said(cell, &line))).collect();
        (switch, cells)
    }

    /// One card's swap: `{state, holders, next, since}`.
    fn lane_said(lane: &Lane, proxy_says: bool) -> Value {
        let state = match &lane.phase {
            _ if !proxy_says => "no-proxy",
            SwapPhase::Steady => "steady",
            SwapPhase::Draining { .. } => "draining",
            SwapPhase::Starting { .. } => "starting",
            SwapPhase::Leaving { .. } => "leaving",
        };
        let (next, since) = match &lane.phase {
            SwapPhase::Steady => (None, None),
            SwapPhase::Leaving { since, .. } => (None, Some(*since)),
            SwapPhase::Draining { to, since, .. } | SwapPhase::Starting { to, since, .. } => (Some(to.clone()), Some(*since)),
        };
        let holders: Vec<Value> = lane.holders.iter().map(|(cell, since)| json!({"cellId": cell, "since": since})).collect();
        json!({"state": state, "holders": holders, "next": next, "since": since})
    }

    /// One assembly: the output its machine's entry names it by, its mark, the card it is on or comes onto (null for none), where a
    /// request that came now would take it (`goes`, issue #375), its queue (null where the proxy does not say), why
    /// its requests wait, and which cards of the group take it and why the others do not (`cardFit`, issue #356). `goes` and `cardFit`
    /// are said whether a request waits or not: the page decides when to draw them. The output is said because the page reads the same
    /// model on Routing by that id: joining it by the name would keep the rule of the id (`MachineOutputs::output_id`) in two programs
    /// (issue #304). The queue is what the rule of turns reads: the programs' requests and the messages of the machines' pages together.
    /// The pages' share is said apart in it (`page`, issue #746), for Routing reads the programs' own from the proxy; no `page` where no
    /// page's message waits or is answered.
    fn cell_said(cell: &CellView, line: &Line<'_>) -> Value {
        let state = Self::state_of(line.view, Some(line.swap), cell, line.now);
        let serving = state == OnDemandState::Open;
        let queue = line.demand.map_or(Value::Null, |demand| {
            let (all, page) = (demand.of_cell(cell), demand.of_page(&cell.cell));
            let mut said =
                json!({"waiting": all.waiting, "waitingSince": all.waiting_since, "running": all.running, "lastDoneAt": all.last_done});
            if page.waiting > 0 || page.running > 0 {
                let share = json!({"waiting": page.waiting, "waitingSince": page.waiting_since, "running": page.running});
                Coerce::put(&mut said, "page", share);
            }
            said
        });
        let mark = OnDemandMark { group: line.view.group.id.clone(), state }.json();
        let card = line.swap.lane_of(&cell.cell).map(|(card, _)| card);
        let goes = Goes::of(line.view, line.swap, cell, line.now).json();
        let mut fit = cell.mover.fit(&line.view.rooms, line.view.group.cards()).json();
        if let Some(pair) = cell.mover.pair {
            Coerce::put(&mut fit, "pair", json!(pair));
        }
        json!({"output": cell.output, "mark": mark.get("state"), "card": card, "goes": goes, "queue": queue,
            "waits": Self::wait_reason(cell, line, serving), "cardFit": fit})
    }

    /// Why the assembly failed to start, or why its requests wait, as a reason and its figures:
    /// `failed` (its words), `starting` (on `card`, since when, and
    /// the seconds its last start took), `draining` (a resident gives up its place: `why`), `leaving` (it gives its place to `next`),
    /// `held` (an assembly of no group holds the card, issue #333), `free` (the card has a place), `behind` (another is ahead of it),
    /// or `no-room` (too little memory on the card or the machine).
    fn wait_reason(cell: &CellView, line: &Line<'_>, serving: bool) -> Value {
        let swap = line.swap;
        if line.view.group.on
            && !serving
            && !swap.reported_ready(line.view, cell)
            && let Some(words) = swap.failure_words(cell)
        {
            return json!({"reason": "failed", "error": words});
        }
        let measured = cell.last_run.get("state").and_then(Value::as_str) == Some("measured");
        let took = cell.last_run.get("healthSeconds").cloned().filter(|_| measured);
        for (card, lane) in &swap.lanes {
            match &lane.phase {
                SwapPhase::Starting { to, since, .. } if to == &cell.cell => {
                    return json!({"reason": "starting", "card": card, "since": since, "expectSeconds": took});
                }
                SwapPhase::Draining { from, to, why, since } if to == &cell.cell => {
                    return json!({"reason": "draining", "card": card, "holder": from, "since": since, "why": why.code(), "expectSeconds": took});
                }
                SwapPhase::Draining { from, to, since, .. } if from == &cell.cell => {
                    return json!({"reason": "leaving", "card": card, "next": to, "since": since});
                }
                _ => {}
            }
        }
        if !line.view.group.on || serving || line.waiting_since(cell).is_none() || swap.lane_of(&cell.cell).is_some() {
            return Value::Null;
        }
        Self::card_reason(cell, line, took)
    }

    /// Why an assembly off the card waits for its place. On a card with residents, the oldest waiting request goes first,
    /// and the same room calculation as the scheduler determines whether it fits.
    fn card_reason(cell: &CellView, line: &Line<'_>, took: Option<Value>) -> Value {
        let (view, swap) = (line.view, line.swap);
        let card = match Course::of(view, swap, cell) {
            Course::Refused(words) => return json!({"reason": "failed", "error": words}),
            Course::Free(card) => return json!({"reason": "free", "card": card, "expectSeconds": took}),
            Course::Held => {
                let held: Vec<Value> = view.held_by.iter().map(super::holders::CardHolder::json).collect();
                return json!({"reason": "held", "heldBy": held});
            }
            Course::Behind { card, first } => return json!({"reason": "behind", "card": card, "first": first}),
            Course::Sharing(card) => card,
        };
        let free = swap.free_for(view, Some(&cell.cell));
        let takes = |other: &&CellView| {
            swap.lane_of(&other.cell).is_none()
                && !swap.stands(view, other)
                && !swap.blocks_retry(&other.cell, line.now)
                && matches!(other.mover.choose(&view.rooms, view.group.cards(), &free), Choice::Busy(cards) if cards.contains(&card))
        };
        let first = view
            .cells
            .iter()
            .filter(takes)
            .filter_map(|other| Some((other.cell.clone(), line.waiting_since(other)?)))
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(first, _)| first);
        if first.as_deref().is_some_and(|first| first != cell.cell) {
            return json!({"reason": "behind", "card": card, "first": first});
        }
        let room = swap.room_of(view, card, &[], line.beside);
        let need = cell.start_need();
        if room.takes(need.card, need.ram) == Some(false) {
            return json!({"reason": YieldWhy::NoRoom.code(), "card": card});
        }
        json!({"reason": "free", "card": card, "expectSeconds": took})
    }
}

/// What one assembly's wait is read against: its group, the swaps of its cards, and the requests of its assemblies.
struct Line<'a> {
    view: &'a GroupView,
    swap: &'a GroupSwap,
    /// None where the proxy does not say.
    demand: Option<&'a Demand>,
    beside: &'a MachineStarts,
    now: f64,
}

impl Line<'_> {
    /// Since when the oldest request of `cell` waits; none while none does, or the proxy does not say.
    fn waiting_since(&self, cell: &CellView) -> Option<f64> {
        let queue = self.demand?.of_cell(cell);
        queue.waiting_since.filter(|_| queue.waiting > 0)
    }
}

impl OnDemandGroups<'_> {
    /// A group as the API says it: its record, the swap of its card (`switch`, issue #302), and in place of its ids its assemblies —
    /// each its id, the output of its machine's entry (`output`, the id Routing reads its model by), the name it answers to, what its
    /// last run took (`RunMeasure::of`), its mark, its queue and why its requests wait (`OnDemandSwitch::said`); an id whose slot is
    /// gone, or is another machine's now, says so in words (`gone`). And whether the add would take each assembly of its machine outside
    /// it, before any transfer (`admits`, issue #454).
    pub(super) fn shown(
        &self,
        rules: &GroupRules<'_, '_>,
        fields: &AssemblyFields,
        view: &GroupView,
        views: &[GroupView],
        swaps: &BTreeMap<String, GroupSwap>,
        transfers: bool,
    ) -> Value {
        let group = &view.group;
        let beside = MachineStarts::of(views, view, swaps);
        let empty = GroupSwap::default();
        let swap = swaps.get(&group.id).unwrap_or(&empty);
        let (switch, said) = OnDemandSwitch::of(self.app).said(view, swap, &beside);
        let cells: Vec<Value> = group
            .cells
            .iter()
            .map(|cell| {
                let slot = match rules.kept.standing(group, cell) {
                    Ok(here) => here.slot,
                    Err(gone) => return json!({"cellId": cell, "gone": gone.words()}),
                };
                let mut row = json!({"cellId": cell, "name": rules.name(cell, slot), "lastRun": RunMeasure::of(fields, slot)});
                // absent-ok: every assembly kept here is one of the view's; one that is not is said with no mark, queue or wait.
                Coerce::extend(&mut row, said.get(cell).unwrap_or(&Value::Null));
                if transfers && let Some(member) = view.cell(cell) {
                    Coerce::put(&mut row, "run", OnDemandSwitch::run(view, swap, member, slot, rules));
                }
                row
            })
            .collect();
        let mut shown = group.json();
        Coerce::take(&mut shown, "cellIds");
        Coerce::put(&mut shown, "cells", Value::Array(cells));
        Coerce::put(&mut shown, "switch", switch);
        Coerce::put(&mut shown, "heldBy", Value::Array(view.held_by.iter().map(super::holders::CardHolder::json).collect()));
        Coerce::put(&mut shown, "admits", Value::Array(rules.admits(group, fields)));
        if transfers {
            Coerce::put(&mut shown, "transfers", Value::Array(rules.transfers(group, swaps, fields)));
        }
        shown
    }

    /// Read the group views from the same document as the API answer.
    pub(super) fn showing_views<'a>(
        rules: &GroupRules<'_, '_>,
        fields: &AssemblyFields,
        groups: impl Iterator<Item = &'a OnDemandGroup>,
    ) -> Vec<GroupView> {
        groups.map(|group| GroupView::of(rules, fields, group.clone())).collect()
    }
}
