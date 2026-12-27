//! How a pass goes by what the checks of the nominations ask (#778). A check is one more request of its build, and gives way to everybody who works with the
//! models: while a request of theirs waits in the group no check has a share in its demand, a run with a check's passes leaves the card at once, and so
//! does a start made for a check alone. What a check brought keeps its place for nobody else (`GroupSwap::brought`). The other way about a check is
//! patient: it takes a card only once nobody was answered there for as long as the group's slice, for who writes to a model thinks between two messages.
//!
//! The line of a start is chosen as the machine is asked: a check's while the check, and nobody else, asks for the build then, and the saved one always
//! else. A run with a check's passes has its card to itself, for nobody measured what it takes, and it answers nobody but the check (`marks.rs`).

use super::admission::GroupRules;
use super::demand::{Demand, OutputDemand};
use super::silence::Silence;
use super::switch::{GroupSwap, Lane, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use super::wishes::{Swept, Wish};
use crate::domain::runner::OtherPasses;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::server_cells::{AssemblyRuns, VariantRun};
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::on_demand::Stay;
use rules::{AfterFailure, AppError, Coerce, OnDemandMark, OnDemandState};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{MutexGuard, PoisonError};

mod rest;

/// A run of a build with the passes of a check, as the slot and the machine's last report say it (`VariantRun`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OtherRun {
    pub(super) run: crate::domain::runner::CheckRun,
    /// When it was asked for, by this controller's clock.
    pub(super) at: i64,
    /// Whether it fell, as it loaded or at work.
    pub(super) fell: bool,
    /// Whether nobody can say that it runs with those passes: another process came in the place of the check's (`VariantRun::unsure`).
    pub(super) unsure: bool,
}

impl OtherRun {
    /// The run `node` of the build in `slot`, or the start its machine is asked for, where a check of the nominations asked for it.
    pub(super) fn of(slot: &Value, node: Option<&Value>) -> Option<Self> {
        let run = VariantRun::kept(slot)?;
        let named = node.filter(|node| VariantRun::marked(node).is_some());
        let fell = named.is_some_and(AssemblyRuns::failed);
        (run.is_asked() || named.is_some()).then_some(Self { run: run.run, at: run.at, fell, unsure: run.unsure })
    }
}

/// What a check asks of an assembly at one pass.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Wished {
    wish: Wish,
    /// Whether it asks for a start now: the build has no run and none on its way, and nobody who works with the models waits in the group.
    starts: bool,
}

impl CellView {
    /// Whether a check, and nobody else, asks for its next start.
    pub(super) fn for_check(&self) -> bool {
        self.wished.as_ref().is_some_and(|wished| wished.starts)
    }

    /// The passes that start is asked with; none where it goes by the saved line.
    pub(super) fn next_by(&self) -> Option<&OtherPasses> {
        self.wished.as_ref().filter(|wished| wished.starts)?.wish.other.as_ref()
    }

    /// Whether what its machine says of it is of another line than its saved one: of the run, or of the start asked at this pass. No word on the build.
    pub(crate) fn not_its_own(&self) -> bool {
        self.other_run.is_some() || self.next_by().is_some()
    }

    /// Whether its run is the one `wish` asks for. A run of settings that are saved no more is not: it would be marked as what the build is now. Nor is one
    /// whose passes nobody can say.
    fn stands_as(&self, wish: &Wish) -> bool {
        if self.other_run.is_some_and(|run| run.unsure) {
            return false;
        }
        let passes = wish.other.as_ref().map(|other| other.run);
        self.other_run.map(|run| run.run) == passes && (passes.is_some() || !self.of_old_settings())
    }

    /// Whether the run a check asked for fell. A `temporary` one, with passes of the check's own, reports its fall outside the saved build's record, and a fall
    /// of the build is none of its; nor is the fall of a run nobody can say the passes of.
    pub(crate) fn check_fell(&self, temporary: bool) -> bool {
        if temporary { self.other_run.is_some_and(|run| run.fell && !run.unsure) } else { self.error.is_some() }
    }

    /// Whether the run that `wish` asked for fell. One asked for before it was another check's.
    fn fell_for(&self, wish: &Wish) -> bool {
        self.other_run.is_some_and(|run| run.fell && run.at as f64 >= wish.since.floor()) && self.stands_as(wish)
    }
}

impl GroupView {
    /// How long its residents stay while a check waits: as long after their last answer as the least time on the card.
    fn patience(&self) -> Stay {
        let stay = self.group.stay();
        Stay { wait: stay.wait.max(stay.slice), ..stay }
    }

    /// How long its residents stay for who waits by `demand`: a check has its share only while nobody else waits.
    pub(super) fn stay_for(&self, demand: &Demand) -> Stay {
        let checked = demand.checks.values().any(|said| said.waiting > 0);
        if checked { self.patience() } else { self.group.stay() }
    }

    /// Whether somebody who works with the models waits for one of its assemblies.
    fn is_waited_for(&self, demand: &Demand) -> bool {
        self.cells.iter().any(|cell| demand.live(cell).waiting > 0)
    }
}

impl GroupSwap {
    /// Keeps `brought`: one that left its place, has another run there, or was asked by somebody who works with the models since is a resident as any.
    fn keep_brought(&mut self, view: &GroupView, demand: &Demand) {
        let mut brought = std::mem::take(&mut self.brought);
        brought.retain(|cell, since| {
            let unused =
                |live: OutputDemand| live.waiting == 0 && live.running == 0 && live.last_done.is_none_or(|done| done < *since);
            self.holds(cell).is_some_and(|(_, held)| held <= *since)
                && view.cell(cell).is_some_and(|cell| unused(demand.live(cell)))
        });
        self.brought = brought;
    }

    /// Since when resident `cell`, which arrived at `since`, has its place, as the rule weighs it: one a check brought has none.
    pub(super) fn place_since(&self, cell: &str, since: f64) -> f64 {
        if self.brought.contains_key(cell) { 0.0 } else { since }
    }

    /// Whether the last start of `cell` by its saved line failed so that a request is refused for longer than a moment.
    fn gave_up_on(&self, view: &GroupView, cell: &CellView, now: f64) -> bool {
        self.refusal(view, cell, now).is_some_and(|refusal| refusal.retry_at.is_none() || refusal.after.retry_at.is_some())
    }

    /// The card the run of `cell` is on or comes onto, while no other step of the switch moves it there.
    fn run_on(&self, view: &GroupView, cell: &CellView) -> Option<u32> {
        let steady = |lane: &Lane| lane.phase == SwapPhase::Steady;
        match self.lane_of(&cell.cell) {
            Some((card, lane)) => {
                let comes = matches!(&lane.phase, SwapPhase::Starting { to, .. } if *to == cell.cell);
                (steady(lane) || comes).then_some(card)
            }
            // One the group did not start: its machine's word says where it comes.
            None => cell.card.filter(|card| {
                let heard = view.reported_at.is_some_and(|at| at > self.settled_at);
                heard && cell.arriving() && self.lanes.get(card).is_none_or(steady)
            }),
        }
    }
}

impl OnDemandSwitch<'_> {
    /// How long a check is told of an answer somebody who works with the models had. A pass a second sees a request that is there as it looks; one that came
    /// and went between two is known by the end of its answer alone, a pass later. A check asks once a second, and last of all 3 s after its own answer:
    /// told for less, it would keep an answer that shared the card.
    const ANSWERED_SECONDS: f64 = 5.0;

    /// The group and the demand of its assemblies as a pass reads them, with what the checks ask of them in both: `wishes`, by the build's cell. The
    /// pass goes by them as by any request; the ones who work with the models are told apart by `Demand::live`.
    pub(super) fn with_wishes<'a>(
        &self,
        (view, demand): (&'a GroupView, &'a Demand),
        swap: &mut GroupSwap,
        wishes: &BTreeMap<String, Wish>,
    ) -> (Cow<'a, GroupView>, Cow<'a, Demand>) {
        swap.keep_brought(view, demand);
        let (turn, now) = (view.group.on && !view.is_waited_for(demand), self.app.now());
        let (mut wished, mut shares) = (Cow::Borrowed(view), Cow::Borrowed(demand));
        // A departing build is absent from both the view and the live wishes. Its last question can still be on the wire, and gives way as any.
        for id in swap.evicting.keys().filter(|id| turn && self.app.on_demand.wishes.answering(id)) {
            shares.to_mut().checks.insert(id.clone(), OutputDemand { running: 1, ..OutputDemand::default() });
        }
        for (at, cell) in view.cells.iter().enumerate() {
            let Some(wish) = wishes.get(&cell.cell) else { continue };
            let under_way = |lane: &Lane| matches!(&lane.phase, SwapPhase::Starting { to, asked: true, .. } if *to == cell.cell);
            let loads = swap.lanes.values().any(under_way);
            // Of a start under way the machine is asked itself, and says why it came to nothing (`awaiting.rs`).
            let fell = !loads && cell.fell_for(wish);
            if fell {
                Log::line(&format!("[on-demand] {}: {} fell as it ran for a check", view.group.id, cell.cell));
            }
            if fell || (wish.other.is_none() && swap.gave_up_on(view, cell, now)) {
                self.app.on_demand.wishes.close(&cell.cell, wish.number, "load");
                continue;
            }
            let up = cell.up && !cell.loading;
            let comes = !up && (cell.up || cell.arriving() || loads);
            if let Some(cell) = wished.to_mut().cells.get_mut(at) {
                cell.wished = Some(Wished { wish: wish.clone(), starts: turn && !up && !comes });
            }
            let share = match (up, cell.stands_as(wish)) {
                (false, _) => OutputDemand { waiting: 1, waiting_since: Some(wish.since), ..OutputDemand::default() },
                (true, true) => OutputDemand { running: 1, ..OutputDemand::default() },
                (true, false) => continue,
            };
            if turn {
                shares.to_mut().checks.insert(cell.cell.clone(), share);
            }
        }
        (wished, shares)
    }

    /// The runs and the starts of the group nobody asks for as they are: each leaves its card, and who is next by the rule has it.
    pub(super) fn let_go(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, now: f64) {
        for cell in &view.cells {
            let Some(card) = swap.run_on(view, cell) else { continue };
            let Some(why) = self.unwanted(view, demand, swap, (cell, card), now) else { continue };
            Log::line(&format!("[on-demand] {}: {} leaves GPU {card}: {why}", view.group.id, cell.cell));
            let lane = swap.lanes.entry(card).or_default();
            if lane.phase.asks() {
                lane.settle();
                continue;
            }
            lane.began = lane.began.or(Some(now));
            lane.for_check = true;
            lane.phase = SwapPhase::Leaving { from: cell.cell.clone(), since: now };
        }
    }

    /// Why the run or the start of `cell` on card `card` goes, in the words of the journal; none where it stays.
    fn unwanted(
        &self,
        view: &GroupView,
        demand: &Demand,
        swap: &GroupSwap,
        (cell, card): (&CellView, u32),
        now: f64,
    ) -> Option<String> {
        let waited = view.is_waited_for(demand);
        let gives_way = || "a request waits, and a check gives way to it".to_string();
        let wish = cell.wished.as_ref().map(|wished| &wished.wish);
        let lane = swap.lanes.get(&card);
        let phase = lane.map(|lane| &lane.phase);
        let for_check = lane.is_some_and(|lane| lane.for_check);
        if let Some(SwapPhase::Starting { asked: false, .. }) = phase {
            let nobody = for_check && demand.of_cell(cell).waiting == 0;
            return nobody.then(|| if waited { gives_way() } else { "its check is over".to_string() });
        }
        let live = demand.live(cell);
        if let Some(run) = cell.other_run {
            // The check of the program before has not named its models yet: this may be one of them.
            return if wish.is_none_or(|wish| !cell.stands_as(wish)) && !self.app.checks.is_resuming() {
                Some(if run.unsure {
                    "another process came in the place of a check's, and nobody can say with how many passes it runs".to_string()
                } else {
                    format!("no check asks for it with {} any more", run.run)
                })
            } else {
                waited.then(gives_way)
            };
        }
        if let Some(SwapPhase::Starting { .. }) = phase {
            return (for_check && waited && live.waiting == 0).then(gives_way);
        }
        let wish = wish.filter(|wish| !cell.stands_as(wish))?;
        let since = lane?.held(&cell.cell)?;
        let rested = swap.brought.contains_key(&cell.cell) || view.patience().quiet_at(live.last_done, since) <= now;
        let free = !waited && live.running == 0 && !cell.arriving() && !view.held_cards().contains(&card);
        let words = || match &wish.other {
            Some(other) => format!("a check asks for it with {}", other.run),
            None => "a check asks for it by its saved settings, and it runs by older ones".to_string(),
        };
        (rested && free && view.group.cards().contains(&card)).then(words)
    }

    /// The wishes of the group whose models may be asked a question at `now`, by their numbers: each stands on its card as it was asked for, and nobody who
    /// works with the models waits for one of the group, is being answered by one or was a moment ago, for they share the machine.
    pub(super) fn seated(view: &GroupView, demand: &Demand, swap: &GroupSwap, now: f64) -> Vec<u64> {
        let quiet = |cell: &CellView| {
            let live = demand.live(cell);
            let answered = live.last_done.is_some_and(|done| now - done < Self::ANSWERED_SECONDS);
            live.waiting == 0 && live.running == 0 && !answered
        };
        if !view.group.on || view.silence.is_some() || !view.cells.iter().all(quiet) {
            return Vec::new();
        }
        // A restart owns its cards through the stop and start, even if the last report still shows a ready resident.
        let Some(restarting) = view.restart_cards() else { return Vec::new() };
        let heard = view.reported_at.is_some_and(|at| at > swap.settled_at);
        // As its mark goes (`state_of`): by a report newer than the switch's last change, else as the switch knows it.
        let stands = |cell: &&CellView| {
            swap.holds(&cell.cell).is_some_and(|(card, _)| !restarting.contains(&card))
                && !swap.moves(&cell.cell)
                && (!heard || (cell.up && !cell.loading))
        };
        let seated = |cell: &CellView| {
            let wish = &cell.wished.as_ref()?.wish;
            cell.stands_as(wish).then_some(wish.number)
        };
        view.cells.iter().filter(stands).filter_map(seated).collect()
    }

    /// The start of `to` came to nothing, and the check that asked for that very line hears so. Whether the line was another than the build's saved one: that
    /// start is no word on the build, and nothing is kept of it.
    pub(super) fn check_heard(&self, view: &GroupView, to: &str) -> bool {
        let Some(cell) = view.cell(to) else { return false };
        let other = cell.not_its_own();
        if let Some(wished) = cell.wished.as_ref().filter(|wished| wished.wish.other.is_some() == other) {
            self.app.on_demand.wishes.close(to, wished.wish.number, "load");
        }
        other
    }

    /// Holds the outputs of the builds in no group any more that still run with a check's passes: until such a run stops (`sweep`), a request of the
    /// build would hear another model than the one it asked.
    pub(super) fn mark_apart(&self, views: &[GroupView], marks: &mut BTreeMap<String, Value>) {
        let left: Vec<String> = self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let slots = Topology::slots_in(doc).into_iter().flatten();
            let checked = slots.filter(|(_, slot)| VariantRun::kept(slot).is_some());
            let apart = checked.filter(|(cell, _)| !views.iter().any(|view| view.cell(cell).is_some()));
            let output = |(cell, slot): (&String, &Value)| {
                MachineOutputs::output_id(&Coerce::stripped(slot.get("hostId")), &rules.name(cell, slot))
            };
            apart.map(output).collect()
        });
        for output in left {
            let (group, state) = (OnDemandMark::MOVE.to_string(), OnDemandState::Held);
            marks.insert(output, OnDemandMark { group, state, after: AfterFailure::default() }.json());
        }
    }

    /// Stops the runs with a check's passes that no lane of a group lets go of: of a build in no group any more — one deleted leaves its builds
    /// running —, and one that failed, which its machine keeps as a cell that fell. Each is asked once, and again only `PAUSE` after its machine
    /// answered.
    pub(super) fn sweep(&self, views: &[GroupView]) {
        let swaps = self.app.on_demand.swaps().clone();
        // The views are of the beginning of this pass, and the machine is read again as a start ends in it (`opened`): one that is up is its lanes' by the
        // word that is younger than they are.
        let by_lanes = |cell: &str, failed: bool| {
            let of_group = views.iter().find_map(|view| view.cell(cell));
            of_group.is_some_and(|cell| !failed || cell.up || cell.arriving())
                || swaps.values().any(|swap| swap.moves(cell) || swap.evicting.contains_key(cell))
        };
        let left: Vec<(String, String)> = self.app.admin.read(|doc| {
            let slots = Topology::slots_in(doc).into_iter().flatten();
            let left = slots.filter(|(cell, _)| self.stands_for_a_check(doc, cell).is_some_and(|failed| !by_lanes(cell, failed)));
            left.map(|(cell, slot)| (Coerce::stripped(slot.get("hostId")), cell.clone())).collect()
        });
        for (host, cell) in left {
            if self.may_sweep(&cell) {
                let stop = self.hands.stop(&host, &cell);
                self.swept().insert(cell, Swept::Asked(stop));
            }
        }
        self.hear_swept();
    }

    fn swept(&self) -> MutexGuard<'_, BTreeMap<String, Swept>> {
        self.app.on_demand.wishes.swept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a stop of `cell` that `sweep` asked is under way: a start asked now may reach the machine before it does.
    pub(super) fn is_swept(&self, cell: &str) -> bool {
        matches!(self.swept().get(cell), Some(Swept::Asked(_)))
    }

    fn may_sweep(&self, cell: &str) -> bool {
        match self.swept().get(cell) {
            None => true,
            Some(Swept::Asked(_)) => false,
            Some(Swept::Rests(until)) => self.app.now() >= *until,
        }
    }

    /// What became of the stops `sweep` asked, said in the journal as each ends. It rests from its end: a machine may take longer than the rest to say no.
    fn hear_swept(&self) {
        let now = self.app.now();
        let mut swept = self.swept();
        swept.retain(|_, stop| !matches!(stop, Swept::Rests(until) if now >= *until));
        for (cell, stop) in swept.iter_mut() {
            let Swept::Asked(asked) = stop else { continue };
            let Some((said, at)) = asked.end(now) else { continue };
            match said {
                Ok(()) => Log::line(&format!("[on-demand] {cell} stopped: a check's run no group keeps")),
                Err(AppError { message, .. }) => {
                    Log::line(&format!("[on-demand] {cell}, a check's run no group keeps, did not stop: {message}"));
                }
            }
            *stop = Swept::Rests(at + Self::PAUSE);
        }
    }

    /// Whether the run with a check's passes that the machine of build `cell` names failed; none where it names none, and where nobody hears that machine.
    fn stands_for_a_check(&self, doc: &Document, cell: &str) -> Option<bool> {
        let slot = Topology::slots_in(doc)?.get(cell).filter(|slot| VariantRun::kept(slot).is_some())?;
        let host = Coerce::stripped(slot.get("hostId"));
        let node = Topology::hosts_in(doc)?.get(&host).and_then(|record| AssemblyRuns::node(record, cell))?;
        let failed = AssemblyRuns::failed(node);
        let there = VariantRun::marked(node).is_some() && (failed || AssemblyRuns::up(node));
        (there && Silence::of_host(self.app, doc, &host, self.app.now()).is_none()).then_some(failed)
    }
}
