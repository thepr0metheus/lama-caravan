//! The switch of the on-demand groups (issue #302, epic #299): who has each card of a group, and the swap that gives it to another. A
//! pass every second (`OnDemandSwitch::tick`): `CardShare` reads the available memory and the requests the proxy reports
//! (`ProxyDemand`). A swap holds a resident — its new requests wait in its queue —, waits for its answers to end,
//! stops it, starts the next one, again while its machine still sees the card taken, and opens it when it answers its health. What it
//! decided goes to the proxy as the marks on the assemblies' outputs (`marks.rs`). The core knows no engine: «stop», «start» and «ready».
//!
//! Each card of a group has a lane (issue #317) and holds as many of its assemblies as fit (issue #468). A pair shares a single start and stop (#659). An assembly that runs on a card outside its group — when it joined or after the group's card changed — stops there
//! once its answers end, and goes on with its work on the group's card at once (`swap.rs`, the coordinator's decision of 2026-12-02).
//! Which card an assembly goes on is `placement.rs`; what a pass decides on the steady cards is `plan.rs`; the steps of a swap are
//! `swap.rs`; the lanes kept to the group's card and its machine's word are `lanes.rs`. A machine has a group on each card it gives one (#454): the starts of the machine's other groups are weighed with a group's
//! own (`beside.rs`).
//!
//! Only the assemblies of a group are started here, and stopped but for one: an assembly of no group that came onto the cards of a group
//! switched on past its rule, on them alone, is stopped too (`evict.rs`, issue #355). A proxy that does not say what its requests do
//! (its state file gone or stale) decides nothing: the cards stay as they are, and the marks with them.
//!
//! A group switched on starts its assemblies without requests where they fit (issues #333 and #470). A card an assembly of no group
//! holds is given nobody — the operator stops that one, but for the one `evict.rs` stops — and waiting requests
//! hear which one holds it. A group switched off holds and stops its residents one by one after their answers end.

use super::beside::MachineStarts;
use super::demand::{Demand, DemandMemory, ProxyDemand};
use super::evict::Eviction;
use super::failures::StartFailure;
use super::hands::{CardHands, ScoutHands};
use super::holders::CardHolder;
pub use super::lane::{Lane, SwapPhase};
use super::view::GroupView;
use super::wishes::Wishes;
use crate::app::App;
use crate::topology::RouterOutputs;
use plumbing::log::Log;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A group's cards and their swaps, kept by this controller between two passes. Lost with its process: the next one reads the cards off
/// the reports.
#[derive(Debug, Clone, Default)]
pub struct GroupSwap {
    /// Each card of the group, by its number; a card that left the group stays until the assembly on it stopped.
    pub lanes: BTreeMap<u32, Lane>,
    /// When this controller last changed one of the group's cards: a report older than that is not the cards' word any more.
    pub settled_at: f64,
    /// The card and time an idle resident yielded for lack of room. A new report or a waiting request lets go of the record.
    pub(super) yielded: BTreeMap<String, (u32, f64)>,
    /// The residents that did not stop for another when last asked, with the process each had then (issue #751).
    pub(super) unstopped: BTreeMap<String, Option<i64>>,
    /// The last refusal for each assembly that has yet to start.
    pub failed: BTreeMap<String, StartFailure>,
    /// Reports may repeat the same failed run after the group's switch or card changes.
    pub(super) failures_reset_at: Option<i64>,
    /// When an assembly joined or started, so a repeated scout report cannot bring back an older failure.
    pub(super) cell_failure_reset_at: BTreeMap<String, i64>,
    /// No new swap is decided before this: a stop that failed is not asked again every second.
    pub pause_until: f64,
    /// The last swaps, newest last.
    pub history: VecDeque<Value>,
    /// The assemblies whose start with no request waiting failed: none of them is started so again until the group is switched on anew,
    /// or a start of it is ready — a broken one is not tried every half a minute for nobody. A request still starts it by the rule.
    pub idle_refused: BTreeSet<String>,
    /// What this controller last said in its journal of what holds the group's cards: said again only when it changes.
    pub held_said: String,
    /// The assemblies of no group it stops on the group's cards (issue #355, `evict.rs`), by cell: when it first saw each, and asked.
    pub evicting: BTreeMap<String, Eviction>,
    /// The residents a check of the nominations brought and nobody who works with the models used since, with the arrival of each (#778).
    pub(super) brought: BTreeMap<String, f64>,
}

impl GroupSwap {
    /// The card `cell` is on or comes onto, and its lane.
    pub fn lane_of(&self, cell: &str) -> Option<(u32, &Lane)> {
        self.lanes.iter().find(|(_, lane)| lane.has(cell)).map(|(card, lane)| (*card, lane))
    }

    /// The card `cell` holds and when it arrived there.
    pub fn holds(&self, cell: &str) -> Option<(u32, f64)> {
        self.lanes.iter().find_map(|(card, lane)| Some((*card, lane.held(cell)?)))
    }

    /// Whether `cell` is on its way now: a swap holds, starts or lets it go, or its machine stops it since before the group had it (#793).
    pub fn moves(&self, cell: &str) -> bool {
        self.being_stopped(cell) || self.lanes.values().any(|lane| lane.moving().contains(&cell))
    }

    /// Whether a change of any of its cards is under way.
    fn changes(&self) -> bool {
        self.lanes.values().any(|lane| !lane.moving().is_empty())
    }

    /// Whether `from`, which leaves card `card`, does so whether or not its group is switched on: nobody asked for its start, or a check is why (#778).
    fn goes_for_good(&self, card: u32, from: &str) -> bool {
        self.idle_refused.contains(from) || self.lanes.get(&card).is_some_and(|lane| lane.for_check)
    }

    /// Whether somebody is about to leave any of its cards for another.
    fn drains(&self) -> bool {
        self.lanes.values().any(|lane| matches!(lane.phase, SwapPhase::Draining { .. }))
    }

    /// Whether a start of the group's own is under way on any of its cards. One it did not ask holds up no other: it may hang as it loads.
    pub fn starting(&self) -> bool {
        self.lanes.values().any(|lane| matches!(lane.phase, SwapPhase::Starting { .. }) && !lane.adopted())
    }
}

/// What this controller keeps of the on-demand groups between its passes.
#[derive(Default)]
pub struct OnDemandMemory {
    /// The proxy's state, as last read.
    pub(crate) demand: DemandMemory,
    pub(super) stops: super::stopped::TransferStops,
    pub(super) by_hand: super::by_hand::StartsByHand,
    /// What people write on the machines' pages to the groups' assemblies, and the answers under way to them (issue #746).
    pub(super) pages: std::sync::Arc<super::page_messages::PageMessages>,
    swaps: Mutex<BTreeMap<String, GroupSwap>>,
    /// When each machine was last asked for its word (`word.rs`).
    pub(super) asked: Mutex<BTreeMap<String, f64>>,
    pub(super) membership: Mutex<()>,
    /// Whose copies are spoken of with a machine now, one change at a time (issue #763).
    pub(super) turns: super::turns::Turns,
    /// What the machines last said of the assemblies that wait for them (`joins.rs`).
    pub(super) looks: super::joins::Looks,
    /// How often each group's switch was pressed (`switching.rs`).
    pub(super) presses: super::switching::Presses,
    /// What the checks of the nominations ask for (#778).
    pub(crate) wishes: Wishes,
    /// The looks at the files of the libraries, which nobody waits for with the groups in the hand (#793).
    pub(super) disk: super::disk_look::DiskLooks,
}

impl OnDemandMemory {
    /// Serializes the switch's passes with changes to the groups and their membership.
    pub(crate) fn membership(&self) -> MutexGuard<'_, ()> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("OnDemandMemory.membership");
        self.membership.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The swaps, under their lock.
    pub(crate) fn swaps(&self) -> MutexGuard<'_, BTreeMap<String, GroupSwap>> {
        self.swaps.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The groups that change a card now. A copy, for who writes the document next: under the document's lock no other lock is asked for.
    pub(crate) fn changing(&self) -> BTreeSet<String> {
        self.swaps().iter().filter(|(_, swap)| swap.changes()).map(|(id, _)| id.clone()).collect()
    }

    /// The swap of group `id`, as it stands; a group never seen has a steady one.
    pub fn swap_of(&self, id: &str) -> GroupSwap {
        // absent-ok: a group this controller has not passed over yet has no swap under way.
        self.swaps().get(id).cloned().unwrap_or_default()
    }
}

/// The switch.
pub struct OnDemandSwitch<'app> {
    pub(super) app: &'app App,
    /// What it does to the machines (`hands.rs`).
    pub(super) hands: Box<dyn CardHands + 'app>,
    /// Whether what it decides is said in the journal: what it would decide is no decision.
    aloud: bool,
}

impl<'app> OnDemandSwitch<'app> {
    /// The switch of `app`, with the scout's hands.
    pub fn of(app: &'app App) -> Self {
        Self::with_hands(app, Box::new(ScoutHands { app }))
    }

    /// The switch of `app` asked what it would decide (`after_fall.rs`).
    pub(super) fn asked(app: &'app App) -> Self {
        Self { aloud: false, ..Self::of(app) }
    }

    /// The switch of `app` with these hands: a test's.
    pub fn with_hands(app: &'app App, hands: Box<dyn CardHands + 'app>) -> Self {
        Self { app, hands, aloud: true }
    }

    /// A decision said in the journal.
    pub(super) fn says(&self, words: &str) {
        if self.aloud {
            Log::line(words);
        }
    }

    /// The switch on a thread of its own: a pass every `on_demand_tick` (`CARAVAN_ON_DEMAND_TICK`), a second unless the environment
    /// says another — the controller's comparison says a day, so that no pass falls between two of its requests (issue #375). The desk of
    /// the pages' messages has its pass right after: what the rule just opened takes its messages at once (issue #746).
    pub fn watch(app: &std::sync::Arc<App>) {
        crate::nominations::checks::Checks::recover(app);
        let every = std::time::Duration::from_secs_f64(app.paths.on_demand_tick);
        let app = std::sync::Arc::clone(app);
        plumbing::Ticking::in_background("on-demand", every, move || {
            crate::nominations::checks::Checks::tick(&app);
            OnDemandSwitch::of(&app).tick();
            // The answers go on by themselves: nobody waits for their threads.
            drop(super::PageTalk::of(&app).pass());
        });
    }

    /// One pass over every group, the marks written where they changed, and the machines asked for the word a request waits for.
    pub fn tick(&self) {
        self.ask(self.pass());
    }

    /// The pass itself: the machines whose word a request waits for.
    fn pass(&self) -> BTreeSet<String> {
        super::OnDemandGroups::of(self.app).read_pairs(None);
        // A pass must not put a refusal back after a switch, a card change, or a removal cleared it.
        let _membership = self.app.on_demand.membership();
        super::OnDemandGroups::of(self.app).settle_unswitched();
        // The word a check hears is as old as this reading, however long the machines take over what the groups ask of them.
        let read_at = self.app.now();
        let mut views = GroupView::all(self.app);
        let kept: Vec<String> = views.iter().map(|view| view.group.id.clone()).collect();
        for view in &views {
            if let Some(swap) = self.app.on_demand.swaps().get_mut(&view.group.id) {
                swap.keep_failures(view);
            }
        }
        let (mut awaited, mut ready) = (BTreeSet::new(), BTreeSet::new());
        let wishes = Wishes::live(self.app);
        // Else nobody is asked to come or to go: the requests would go on to the one that left, and wait for the one that came (issue #769).
        let may = RouterOutputs::stand(self.app);
        // No group, no reading: the proxy's state file is the board's whole picture of the requests, and is read only for a group.
        if !views.is_empty()
            && let Some(demand) = ProxyDemand::of(self.app).read()
        {
            for id in &kept {
                // A removal still owns its turn until it sends the stop or hands it to the switch.
                if self.app.on_demand.turns.busy(id) {
                    continue;
                }
                let mut swap = self.app.on_demand.swap_of(id);
                // Somebody may be stopped at this turn, and at a turn before it another group's start may have ended: it took its memory since the
                // machine was read (#755).
                if swap.drains() {
                    views = GroupView::all(self.app);
                }
                let Some(view) = views.iter().find(|view| view.group.id == *id) else {
                    continue;
                };
                if self.waits_for_stop(view, &mut swap) {
                    self.app.on_demand.swaps().insert(id.clone(), swap);
                    continue;
                }
                let beside = MachineStarts::of(&views, view, &self.app.on_demand.swaps());
                let (view, demand) = self.with_wishes((view, &demand), &mut swap, &wishes);
                self.step(&view, &demand, &mut swap, &beside, may);
                ready.extend(Self::seated(&view, &demand, &swap, self.app.now()));
                if self.needs_word(&view, &demand, &swap, &beside) {
                    awaited.insert(view.group.host.clone());
                }
                self.app.on_demand.swaps().insert(view.group.id.clone(), swap);
            }
        }
        self.app.on_demand.swaps().retain(|id, _| kept.contains(id));
        self.app.on_demand.wishes.seat(&ready, read_at);
        if may {
            self.sweep(&views);
        }
        self.publish();
        awaited
    }

    /// The marks written to the proxy when they changed since the last write. One the file did not take `RouterOutputs` makes good.
    pub(crate) fn publish(&self) {
        if RouterOutputs::stand(self.app) && !self.app.outputs.marked(&self.marks()) {
            self.hands.publish();
        }
    }

    /// One group's pass; `beside` the starts under way on the other groups of its machine. Unless it `may` change what runs, it follows what the machine
    /// and a person do, and asks nobody to come or to go.
    fn step(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, beside: &MachineStarts, may: bool) {
        let now = self.app.now();
        let Some(restarting) = view.restart_cards() else { return };
        let on = view.group.on;
        let silent = view.silence.is_some();
        swap.keep_to(view, now, may);
        if on && may && !silent {
            self.let_go(view, demand, swap, now);
        }
        swap.adopt(view, demand, now);
        self.say_held(view, swap);
        if may {
            self.evict(view, demand, swap, now);
        }
        let cards: Vec<u32> = swap.lanes.keys().copied().filter(|card| !restarting.contains(card)).collect();
        for card in cards {
            let ours = view.group.cards().contains(&card);
            match swap.lanes.entry(card).or_default().phase.clone() {
                _ if silent && on => swap.unheard(card, now),
                phase if on && !may && phase.asks() => {}
                SwapPhase::Steady if on => {}
                SwapPhase::Steady => self.off(view, swap, card, now),
                SwapPhase::Draining { from, since, .. } if !on => Self::off_as_it_drains(view, swap, card, from, since),
                // Another group may have planned a start while this lane was draining.
                SwapPhase::Draining { .. } if beside.any() && !swap.stops_on(card) => {}
                SwapPhase::Draining { .. } => self.draining(view, demand, swap, card, beside),
                SwapPhase::Starting { to, asked: true, .. } if !on => {
                    Log::line(&format!("[on-demand] {}: switched off while {to} starts on GPU {card} — it stops", view.group.id));
                    let lane = swap.lanes.entry(card).or_default();
                    lane.began = lane.began.or(Some(now));
                    lane.phase = SwapPhase::Leaving { from: to, since: now };
                }
                SwapPhase::Starting { to, .. } if !on => {
                    Log::line(&format!("[on-demand] {}: switched off — {to} is not started", view.group.id));
                    swap.note(card, json!({"to": to, "failedAt": now, "error": "the group was switched off"}));
                    swap.close(card);
                    swap.lanes.entry(card).or_default().settle();
                }
                SwapPhase::Starting { ref to, asked: true, .. } if may && swap.revoked(view, card, to, demand) => {
                    swap.idle_refused.insert(to.clone());
                    swap.lanes.entry(card).or_default().phase = SwapPhase::Leaving { from: to.clone(), since: now };
                }
                SwapPhase::Starting { ref to, asked: false, .. } if swap.revoked(view, card, to, demand) => {
                    swap.lanes.entry(card).or_default().settle();
                    swap.idle_refused.insert(to.clone());
                }
                SwapPhase::Starting { .. } => self.starting(view, swap, card, beside, now),
                // A machine that is silent is asked nothing, whether the group is on or off (#772): its stop took 40 s of every minute.
                SwapPhase::Leaving { .. } if silent => {}
                SwapPhase::Leaving { from, .. } if on && ours && !swap.goes_for_good(card, &from) && !swap.stops_on(card) => {
                    Log::line(&format!("[on-demand] {}: switched on again — {from} keeps GPU {card}", view.group.id));
                    swap.lanes.entry(card).or_default().settle();
                }
                SwapPhase::Leaving { from, since } => self.leaving(view, demand, swap, card, (&from, since), now),
            }
        }
        if on && may {
            self.plan(view, demand, swap, beside, now);
        }
    }

    /// The group switched off while `from` end their answers for another: they give the card to none, and leave one by one (`off`).
    fn off_as_it_drains(view: &GroupView, swap: &mut GroupSwap, card: u32, from: Vec<String>, since: f64) {
        Log::line(&format!("[on-demand] {}: switched off — {} gives GPU {card} to none", view.group.id, from.join(", ")));
        let lane = swap.lanes.entry(card).or_default();
        // Finish the stop already sent. The others leave one by one, except those that have stopped.
        let first = lane
            .stopping
            .as_ref()
            .map(|stop| stop.cell.clone())
            .or_else(|| from.into_iter().find(|cell| !lane.stopped.contains(cell)));
        lane.stopped.clear();
        // The check it left for, if one did, ended with the group's switch.
        lane.for_check = false;
        let leaving = first.map_or(SwapPhase::Steady, |from| SwapPhase::Leaving { from, since });
        lane.phase = leaving;
    }

    /// What holds the group's cards apart from its own assemblies, said in the journal when it changes (issue #333).
    fn say_held(&self, view: &GroupView, swap: &mut GroupSwap) {
        let held = CardHolder::all_words(&view.held_by);
        if held == swap.held_said {
            return;
        }
        let barred: Vec<&str> = view.held_by.iter().filter_map(|holder| holder.barred.as_deref()).collect();
        if held.is_empty() {
            Log::line(&format!("[on-demand] {}: no assembly outside the group holds its cards any more", view.group.id));
        } else if !barred.is_empty() {
            // Issue #355: it came onto the cards of the group switched on past the rule, and takes no requests; who stops it, the words say.
            Log::line(&format!("[on-demand] {}: {}", view.group.id, barred.join("; ")));
        } else {
            Log::line(&format!(
                "[on-demand] {}: {held} — an assembly outside the group holds its cards; the group waits for the operator to stop it",
                view.group.id
            ));
        }
        swap.held_said = held;
    }

    /// The group is switched off, card `card` steady: the assembly on it, or one its machine names up there, is held and stops once its
    /// answers end. Nothing is started.
    fn off(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, now: f64) {
        if now < swap.pause_until {
            return;
        }
        let fresh = view.reported_at.is_some_and(|at| at > swap.settled_at);
        let up = view.cells.iter().find(|cell| fresh && (cell.up || cell.coming) && cell.card == Some(card));
        let lane = swap.lanes.entry(card).or_default();
        let Some(from) = lane.holders.first().map(|(cell, _)| cell.clone()).or_else(|| up.map(|cell| cell.cell.clone())) else {
            return;
        };
        Log::line(&format!("[on-demand] {}: switched off — {from} gives GPU {card} up once its answers end", view.group.id));
        lane.began = Some(now);
        lane.phase = SwapPhase::Leaving { from, since: now };
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
