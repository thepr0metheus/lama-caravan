//! What the switch says outward (issues #302, #317): the mark on each output of an assembly of a group, which the proxy reads
//! (`rules::OnDemandMark`), and the swaps of the group's cards as `GET /api/on-demand/groups` says them — the state of each card and,
//! for each assembly, the card it is on, where a request would take it now (`goes`, issue #375) and why its requests wait (`waits.rs`) — for the
//! group's window (#304, #329). The waits are said as reasons and figures, not sentences: the page says them in its six languages.

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::beside::MachineStarts;
use super::course::Goes;
use super::demand::Demand;
use super::reported_run::ReportedRun;
use super::switch::{GroupSwap, Lane, OnDemandSwitch, SwapPhase};
use super::transfer::TransferPlan;
use super::view::{CellView, GroupView};
use super::waits::Line;
use super::wishes::Wishes;
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use rules::{AfterFailure, Coerce, OnDemandMark, OnDemandState};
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
                SwapPhase::Draining { from, .. } if from.contains(&cell.cell) => return say("leaving", card, None),
                _ => {}
            }
        }
        if swap.being_stopped(&cell.cell) {
            return say("leaving", card, None);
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
                marks.insert(cell.output.clone(), Self::mark_of(view, swap, cell, now).json());
            }
        }
        for view in &views {
            // The name of one just taken out of the group may be another's too, that runs: what it says then is below (#793).
            let shares = |cell: &str| swaps.get(&view.group.id).is_some_and(|swap| swap.leaves_a_shared_name(cell));
            for holder in &view.held_by {
                if let Some(words) = holder.barred.as_ref().filter(|_| !shares(&holder.cell)) {
                    let state = OnDemandState::Failed(words.clone());
                    let mark = OnDemandMark { group: view.group.id.clone(), state, after: AfterFailure::default() };
                    marks.entry(holder.output.clone()).or_insert_with(|| mark.json());
                }
            }
        }
        for (group, swap) in swaps {
            for run in swap.evicting.values().filter_map(|eviction| eviction.removal.as_ref()) {
                let Some(state) = run.mark() else { continue };
                let holds = state == OnDemandState::Held;
                let mark = OnDemandMark { group: group.clone(), state, after: AfterFailure::default() }.json();
                let said = marks.entry(run.output.clone()).or_insert_with(|| mark.clone());
                // The other of its name may be another group's: open there, and held all the same until this one has stopped (#793).
                if holds && said.get("state").and_then(Value::as_str) == Some("open") {
                    *said = mark;
                }
            }
        }
        self.mark_apart(&views, &mut marks);
        crate::fleet::engine_moves::EngineMoves::of(self.app).marks(&mut marks);
        marks
    }

    /// The machines' outputs, those of an assembly of a group with its mark of `marks`: what the routers are written with.
    pub fn marked(marks: &BTreeMap<String, Value>, mut outputs: Vec<Value>) -> Vec<Value> {
        for output in &mut outputs {
            let mark = output.get("id").and_then(Value::as_str).and_then(|id| marks.get(id)).cloned();
            if let (Some(mark), Some(fields)) = (mark, output.as_object_mut()) {
                fields.insert(OnDemandMark::FIELD.to_string(), mark);
            }
        }
        outputs
    }

    /// The mark of `cell`: what a request of it finds now, and what one that hears a refusal is told beside its words.
    fn mark_of(view: &GroupView, swap: Option<&GroupSwap>, cell: &CellView, now: f64) -> OnDemandMark {
        // absent-ok: where nothing is refused, nothing is told beside it.
        let after = swap.and_then(|swap| swap.refusal(view, cell, now)).map(|refusal| refusal.after).unwrap_or_default();
        OnDemandMark { group: view.group.id.clone(), state: Self::state_of(view, swap, cell, now), after }
    }

    /// What a request of `cell` finds now. Off while its group is switched off (issue #333); silent while its machine is (#761), whatever
    /// was known of it before; failed while its failure is said; held while a swap moves it — gives its card up, or is being started —, and
    /// while it loads, whoever started it (#755); open while it has a card — as a report newer than the switch's last change says, else as
    /// the switch knows it: the next pass goes by the same (`GroupSwap::keep_to`).
    pub(crate) fn state_of(view: &GroupView, swap: Option<&GroupSwap>, cell: &CellView, now: f64) -> OnDemandState {
        if !view.group.on {
            return OnDemandState::Off(view.group.off_words());
        }
        if let Some(silence) = &view.silence {
            return OnDemandState::Silent(silence.words());
        }
        // With a check's passes it answers nobody who works with the models (#778): another model than the one asked would.
        let own = cell.other_run.is_none();
        // Before the first pass after a restart the report alone speaks, including its loading flag (#772).
        if let Some(words) = view.lost(cell) {
            return OnDemandState::Failed(words);
        }
        let serving = cell.up && !cell.loading;
        let Some(swap) = swap else {
            return if serving && own { OnDemandState::Open } else { OnDemandState::Held };
        };
        let failed = swap.failed.contains_key(&cell.cell) && !swap.reported_ready(view, cell);
        if failed {
            return swap.refusal(view, cell, now).map_or(OnDemandState::Held, |refusal| OnDemandState::Failed(refusal.words));
        }
        let heard = view.reported_at.is_some_and(|at| at > swap.settled_at);
        let there = if heard { serving } else { swap.holds(&cell.cell).is_some() };
        if there && own && !swap.moves(&cell.cell) { OnDemandState::Open } else { OnDemandState::Held }
    }

    /// The swaps of the group's cards and each assembly's queue, as the API says them: `(switch, cells)` — `cells` by the cell's id. The
    /// fields of `switch` itself are those of the group's first card, which a group of one card says whole: the screen of #304 reads
    /// them; `lanes` says every card.
    fn said(
        &self,
        view: &GroupView,
        swap: &GroupSwap,
        beside: &MachineStarts,
        demand: Option<&Demand>,
    ) -> (Value, BTreeMap<String, Value>) {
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
        let now = self.app.now();
        let heard = GroupView::current_report(self.app, view.reported_at, now);
        let line = Line { view, swap, demand, beside, heard, now };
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
    /// page's message waits or is answered. Who leaves an occupied card for it, and when, is said apart (`place`, issue #751), only for one
    /// that needs such a card. `check` is there while its run is a check's own (#778, `Wishes::said`); of one by the saved line `listing` says it.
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
        let mark = Self::mark_of(line.view, Some(line.swap), cell, line.now).json();
        let card = line.swap.lane_of(&cell.cell).map(|(card, _)| card);
        let goes = Goes::of(line.view, line.swap, cell, line.now);
        let mut fit = cell.mover.fit(&line.view.rooms, line.view.group.cards()).json();
        if let Some(words) = line.view.lost(cell) {
            Coerce::put(&mut fit, "words", json!(words));
        }
        if let Some(pair) = cell.mover.pair {
            Coerce::put(&mut fit, "pair", json!(pair));
        }
        let mut said = json!({"output": cell.output, "mark": mark.get("state"), "card": card, "goes": goes.json(), "queue": queue,
            "waits": line.wait_reason(cell, serving), "cardFit": fit});
        if matches!(goes, Goes::Busy(_))
            || (!matches!(goes, Goes::Silent) && line.swap.barred(line.view, cell, line.now).is_some())
        {
            Coerce::put(&mut said, "place", line.place_said(cell));
        }
        // One that fell is on no card, though its machine keeps it until it is told to let go (`sweep`).
        let there = cell.up || cell.arriving() || line.swap.moves(&cell.cell);
        if let Some(run) = cell.other_run.filter(|_| there) {
            Coerce::put(&mut said, "check", Wishes::said_of_run(run.run, run.unsure));
        }
        said
    }
}

impl OnDemandGroups<'_> {
    /// A group as the API says it: its record, the swap of its card (`switch`, issue #302), and in place of its ids its assemblies —
    /// each its id, the output of its machine's entry (`output`, the id Routing reads its model by), the name it answers to, what its
    /// last run took (`RunMeasure::of`), its mark, its queue and why its requests wait (`OnDemandSwitch::said`); an id whose slot is
    /// gone, or is another machine's now, says so in words (`gone`). Those that wait to join it, and those it did not take, are `joining`, where
    /// there are any (issue #763). And whether the add would take each assembly of its machine outside it, before any transfer (`admits`, issue
    /// #454).
    pub(super) fn shown(
        rules: &GroupRules<'_, '_>,
        fields: &AssemblyFields,
        view: &GroupView,
        views: &[GroupView],
        swaps: &BTreeMap<String, GroupSwap>,
        demand: Option<&Demand>,
        transfers: bool,
    ) -> Value {
        let group = &view.group;
        let beside = MachineStarts::of(views, view, swaps);
        let empty = GroupSwap::default();
        let swap = swaps.get(&group.id).unwrap_or(&empty);
        let (switch, said) = OnDemandSwitch::of(rules.app).said(view, swap, &beside, demand);
        let cells: Vec<Value> = group
            .cells
            .iter()
            .map(|cell| {
                let slot = match rules.kept.standing(group, cell) {
                    Ok(here) => here.slot,
                    Err(gone) => return json!({"cellId": cell, "gone": gone.words()}),
                };
                let mut row = json!({"cellId": cell, "name": rules.name(cell, slot), "lastRun": rules.measurement(fields, slot)});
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
        let joining = rules.joining(group);
        if !joining.is_empty() {
            Coerce::put(&mut shown, "joining", Value::Array(joining));
        }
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
