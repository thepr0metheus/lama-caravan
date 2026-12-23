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
use super::view::GroupView;
use crate::app::App;
use plumbing::log::Log;
use rules::YieldWhy;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Where the swap of one card of a group stands.
#[derive(Debug, Clone, PartialEq)]
pub enum SwapPhase {
    /// No swap under way.
    Steady,
    /// Those that make room are held, and the answers of all of them end before any stops (issue #751).
    Draining {
        /// The assemblies that leave, the longest silent first.
        from: Vec<String>,
        /// The next one.
        to: String,
        /// Why they give the card up.
        why: YieldWhy,
        /// When they were held.
        since: f64,
    },
    /// The next assembly's start.
    Starting {
        /// The assembly started.
        to: String,
        /// Those that left the card for it; none where it was free.
        from: Vec<String>,
        /// When the start was first asked for, or is to be.
        since: f64,
        /// The controller's and scout's refusals while the card was still taken.
        tries: u32,
        /// The controller saw too little free VRAM after the stop. Placement still needs a measured fit.
        waiting_vram: bool,
        /// When the next try is due, while it is not asked yet.
        next_try: f64,
        /// Whether the machine took the start.
        asked: bool,
    },
    /// The card leaves the group, or the group is switched off (issue #333): the assembly on it is held, and its answers end before it
    /// stops; none comes next.
    Leaving {
        /// The assembly on the card.
        from: String,
        /// When it was held.
        since: f64,
    },
}

/// One card of a group: who has it, and its swap under way (issue #317).
#[derive(Debug, Clone)]
pub struct Lane {
    /// Where its swap stands.
    pub phase: SwapPhase,
    /// The assemblies on it and when each arrived, ordered by cell ID.
    pub holders: Vec<(String, f64)>,
    /// When its swap under way began: the hold, or the start on it free.
    pub began: Option<f64>,
    /// The assembly started on it with no request waiting, a group switched on taking its cards (issue #333), until it is ready or fails.
    pub idle: Option<String>,
    /// The journal's entry of its swap under way, said whole when it closes.
    pub note: Option<Value>,
    /// When a run was last seen to leave the card, whoever stopped it: its driver gives the memory back a moment after.
    pub left_at: Option<f64>,
}

impl Default for Lane {
    fn default() -> Self {
        Self { phase: SwapPhase::Steady, holders: Vec::new(), began: None, idle: None, note: None, left_at: None }
    }
}

impl Lane {
    /// The assemblies the lane's swap moves — those it holds, the one it starts, last, the one it lets go; none while it is steady.
    pub fn moving(&self) -> Vec<&str> {
        match &self.phase {
            SwapPhase::Steady => Vec::new(),
            SwapPhase::Draining { from, to, .. } => from.iter().chain([to]).map(String::as_str).collect(),
            SwapPhase::Starting { to, .. } => vec![to],
            SwapPhase::Leaving { from, .. } => vec![from],
        }
    }

    /// Whether `cell` is on the lane or comes onto it.
    pub fn has(&self, cell: &str) -> bool {
        self.held(cell).is_some() || self.moving().contains(&cell)
    }

    /// When `cell` arrived, if it is on the card.
    pub fn held(&self, cell: &str) -> Option<f64> {
        self.holders.iter().find_map(|(on, since)| (on == cell).then_some(*since))
    }

    /// Record `cell`'s arrival, preserving the time of a resident already recorded.
    pub fn keep(&mut self, cell: &str, now: f64) {
        if let Err(at) = self.holders.binary_search_by(|(on, _)| on.as_str().cmp(cell)) {
            self.holders.insert(at, (cell.to_string(), now));
        }
    }
}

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

    /// Whether a swap moves `cell` now: held, started or let go.
    pub fn moves(&self, cell: &str) -> bool {
        self.lanes.values().any(|lane| lane.moving().contains(&cell))
    }

    /// Whether a start is under way on any card of the group.
    pub fn starting(&self) -> bool {
        self.lanes.values().any(|lane| matches!(lane.phase, SwapPhase::Starting { .. }))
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
    /// The marks the outputs were last written with: written again only when they change.
    pub(crate) published: Mutex<BTreeMap<String, Value>>,
    /// When each machine was last asked for its word (`word.rs`).
    pub(super) asked: Mutex<BTreeMap<String, f64>>,
    membership: Mutex<()>,
}

impl OnDemandMemory {
    /// Serializes the switch's passes with changes to the groups and their membership.
    pub(crate) fn membership(&self) -> MutexGuard<'_, ()> {
        self.membership.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The swaps, under their lock.
    pub(crate) fn swaps(&self) -> MutexGuard<'_, BTreeMap<String, GroupSwap>> {
        self.swaps.lock().unwrap_or_else(PoisonError::into_inner)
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
}

impl<'app> OnDemandSwitch<'app> {
    /// How long a proxy has, after the hold is written, to say the requests that came before it: a request let in just before the
    /// proxy read the hold is an answer the drain waits for.
    pub(super) const HOLD_SEEN: f64 = 1.0;

    /// The switch of `app`, with the scout's hands.
    pub fn of(app: &'app App) -> Self {
        Self { app, hands: Box::new(ScoutHands { app }) }
    }

    /// The switch of `app` with these hands: a test's.
    pub fn with_hands(app: &'app App, hands: Box<dyn CardHands + 'app>) -> Self {
        Self { app, hands }
    }

    /// The switch on a thread of its own: a pass every `on_demand_tick` (`CARAVAN_ON_DEMAND_TICK`), a second unless the environment
    /// says another — the controller's comparison says a day, so that no pass falls between two of its requests (issue #375). The desk of
    /// the pages' messages has its pass right after: what the rule just opened takes its messages at once (issue #746).
    pub fn watch(app: &std::sync::Arc<App>) {
        let every = std::time::Duration::from_secs_f64(app.paths.on_demand_tick);
        let app = std::sync::Arc::clone(app);
        plumbing::Ticking::in_background("on-demand", every, move || {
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
        // A pass must not put a refusal back after a switch, a card change, or a removal cleared it.
        let _membership = self.app.on_demand.membership();
        super::OnDemandGroups::of(self.app).settle_unswitched();
        let views = GroupView::all(self.app);
        for view in &views {
            if let Some(swap) = self.app.on_demand.swaps().get_mut(&view.group.id) {
                swap.keep_failures(view);
            }
        }
        let mut awaited = BTreeSet::new();
        // No group, no reading: the proxy's state file is the board's whole picture of the requests, and is read only for a group.
        if !views.is_empty()
            && let Some(demand) = ProxyDemand::of(self.app).read()
        {
            for view in &views {
                let mut swap = self.app.on_demand.swap_of(&view.group.id);
                let beside = MachineStarts::of(&views, view, &self.app.on_demand.swaps());
                self.step(view, &demand, &mut swap, &beside);
                if self.needs_word(view, &demand, &swap, &beside) {
                    awaited.insert(view.group.host.clone());
                }
                self.app.on_demand.swaps().insert(view.group.id.clone(), swap);
            }
        }
        let kept: Vec<String> = views.iter().map(|view| view.group.id.clone()).collect();
        self.app.on_demand.swaps().retain(|id, _| kept.contains(id));
        self.publish();
        awaited
    }

    /// The marks written to the proxy when they changed since the last write.
    pub(super) fn publish(&self) {
        let marks = self.marks();
        if *self.app.on_demand.published.lock().unwrap_or_else(PoisonError::into_inner) == marks {
            return;
        }
        self.hands.publish();
        *self.app.on_demand.published.lock().unwrap_or_else(PoisonError::into_inner) = marks;
    }

    /// One group's pass; `beside` the starts under way on the other groups of its machine.
    fn step(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, beside: &MachineStarts) {
        let now = self.app.now();
        swap.keep_to(view, now);
        self.say_held(view, swap);
        self.evict(view, demand, swap, now);
        let on = view.group.on;
        let cards: Vec<u32> = swap.lanes.keys().copied().collect();
        for card in cards {
            let ours = view.group.cards().contains(&card);
            match swap.lanes.entry(card).or_default().phase.clone() {
                SwapPhase::Steady if on => {}
                SwapPhase::Steady => self.off(view, swap, card, now),
                SwapPhase::Draining { from, since, .. } if !on => {
                    let names = from.join(", ");
                    Log::line(&format!("[on-demand] {}: switched off — {names} gives GPU {card} to none", view.group.id));
                    // The others leave after the first, one by one (`off`).
                    let first = from.into_iter().next();
                    let leaving = first.map_or(SwapPhase::Steady, |from| SwapPhase::Leaving { from, since });
                    swap.lanes.entry(card).or_default().phase = leaving;
                }
                // Another group may have planned a start while this lane was draining.
                SwapPhase::Draining { .. } if beside.any() => {}
                SwapPhase::Draining { .. } => self.draining(view, demand, swap, card, now),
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
                SwapPhase::Starting { ref to, asked: true, .. } if swap.revoked(view, card, to, demand) => {
                    swap.idle_refused.insert(to.clone());
                    swap.lanes.entry(card).or_default().phase = SwapPhase::Leaving { from: to.clone(), since: now };
                }
                SwapPhase::Starting { ref to, asked: false, .. } if swap.revoked(view, card, to, demand) => {
                    swap.lanes.entry(card).or_default().settle();
                    swap.idle_refused.insert(to.clone());
                }
                SwapPhase::Starting { .. } => self.starting(view, swap, card, beside, now),
                SwapPhase::Leaving { from, .. } if on && ours && !swap.idle_refused.contains(&from) => {
                    Log::line(&format!("[on-demand] {}: switched on again — {from} keeps GPU {card}", view.group.id));
                    let lane = swap.lanes.entry(card).or_default();
                    lane.phase = SwapPhase::Steady;
                    lane.began = None;
                }
                SwapPhase::Leaving { from, since } => self.leaving(view, demand, swap, card, (&from, since), now),
            }
        }
        if on {
            self.plan(view, demand, swap, beside, now);
        }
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

#[cfg(test)]
mod tests;
