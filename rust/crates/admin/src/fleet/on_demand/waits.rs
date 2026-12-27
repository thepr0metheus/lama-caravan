//! Why the requests of an assembly of a group wait, and what its card does for it (issues #302 and #751): `waits` and `place` of the group's
//! list, by the same weighing as the pass (`plan.rs`, `place.rs`).

use super::beside::MachineStarts;
use super::course::Course;
use super::demand::Demand;
use super::failures::StartFailure;
use super::place::{Place, SharedCard};
use super::placement::Choice;
use super::switch::{GroupSwap, SwapPhase};
use super::view::{CellView, GroupView};
use rules::on_demand::{NoPlace, Room, RoomShortage, Shortfall};
use rules::{Coerce, YieldWhy};
use serde_json::{Value, json};

/// What one assembly's wait is read against: its group, the swaps of its cards, and the requests of its assemblies.
pub(super) struct Line<'a> {
    pub(super) view: &'a GroupView,
    pub(super) swap: &'a GroupSwap,
    /// None where the proxy does not say.
    pub(super) demand: Option<&'a Demand>,
    pub(super) beside: &'a MachineStarts,
    /// Whether the machine's last report is its word still.
    pub(super) heard: bool,
    pub(super) now: f64,
}

impl CellView {
    /// How long its last start took, from the launch to the first healthy answer; none where that run was not measured as the assembly stands.
    pub(crate) fn start_seconds(&self) -> Option<f64> {
        let measured = self.last_run.get("state").and_then(Value::as_str) == Some("measured");
        self.last_run.get("healthSeconds").and_then(Value::as_f64).filter(|_| measured)
    }
}

impl Line<'_> {
    /// Why the assembly failed to start, or why its requests wait, as a reason and its figures: `silent` (its `machine` does not report
    /// `since` a moment, issue #761: they are refused, whatever is known of it), `failed` (its words; `stopped` where a person stopped it as
    /// it loaded; `retryAt`, the second its requests are refused till, null where that does not end by itself, and not there once a request
    /// is tried again), `starting` (on `card`, since when, and the seconds its last start took), `draining` (a resident gives up its place:
    /// `why`), `leaving` (it gives its place to `next`), `held` (an assembly of no group holds the card, issue #333), `free` (the card has a
    /// place), `behind` (another is ahead of it), `no-room` (too little memory on the card or the machine), or `at-work` (there is memory for its
    /// start, and the card would not hold it and those of `beside` at work, issue #761). `draining`, `no-room` and `at-work` name the memory
    /// that is short (`lacks`).
    pub(super) fn wait_reason(&self, cell: &CellView, serving: bool) -> Value {
        let (view, swap) = (self.view, self.swap);
        if let Some(silence) = view.silence.as_ref().filter(|_| view.group.on) {
            return silence.json();
        }
        if view.group.on
            && let Some(words) = view.lost(cell)
        {
            return json!({"reason":"failed", "error":words});
        }
        if view.group.on
            && !serving
            && !swap.reported_ready(view, cell)
            && !swap.lanes.values().any(|lane| lane.adopted() && lane.moving().contains(&cell.cell.as_str()))
            && let Some(words) = swap.failure_words(cell)
        {
            let mut said = json!({"reason": "failed", "error": words});
            let failure = swap.failed.get(&cell.cell);
            if let Some(answer) = failure.and_then(StartFailure::keyed) {
                Coerce::extend(&mut said, &answer);
            }
            if failure.is_some_and(StartFailure::stopped) {
                Coerce::put(&mut said, "stopped", json!(true));
            }
            if let Some(refusal) = swap.refusal(view, cell, self.now) {
                Coerce::put(&mut said, "retryAt", json!(refusal.retry_at));
            }
            return said;
        }
        let took = cell.start_seconds();
        for (card, lane) in &swap.lanes {
            match &lane.phase {
                SwapPhase::Starting { to, since, .. } if to == &cell.cell => {
                    return json!({"reason": "starting", "card": card, "since": since, "expectSeconds": took});
                }
                SwapPhase::Draining { from, to, why, since } if to == &cell.cell => {
                    let mut said = json!({"reason": "draining", "card": card, "holder": from.first(), "since": since, "why": why.code(), "expectSeconds": took});
                    if from.len() > 1 {
                        Coerce::put(&mut said, "holders", json!(from));
                    }
                    Coerce::extend(&mut said, &self.short_now(cell, *card, *why));
                    return said;
                }
                SwapPhase::Draining { from, to, since, .. } if from.contains(&cell.cell) => {
                    return json!({"reason": "leaving", "card": card, "next": to, "since": since});
                }
                _ => {}
            }
        }
        if !view.group.on || serving || self.waiting_since(cell).is_none() || swap.lane_of(&cell.cell).is_some() {
            return Value::Null;
        }
        self.card_reason(cell, took)
    }

    /// Why an assembly off the card waits for its place. On a card with residents the oldest waiting request goes first of those that can
    /// have the card, by the same weighing as the pass (`place.rs`).
    fn card_reason(&self, cell: &CellView, took: Option<f64>) -> Value {
        let (view, swap) = (self.view, self.swap);
        let card = match Course::of(view, swap, cell) {
            Course::Unreported(card) => return json!({"reason":"unreported", "card":card}),
            Course::Refused(words) => return json!({"reason": "failed", "error": words}),
            Course::Free(card) => return json!({"reason": "free", "card": card, "expectSeconds": took}),
            Course::Held => {
                let held: Vec<Value> = view.held_by.iter().map(super::holders::CardHolder::json).collect();
                return json!({"reason": "held", "heldBy": held});
            }
            Course::Behind { card, first } => return json!({"reason": "behind", "card": card, "first": first}),
            Course::Sharing(card) => card,
        };
        // absent-ok: a request waits by the word of a proxy, which says what the residents do; the course found one of the cards shared.
        let (card, place) = self.soonest(cell).unwrap_or((card, Place::Never(NoPlace::NoRoom(Shortfall::default()))));
        let ahead = |other: &&CellView| {
            swap.lane_of(&other.cell).is_none()
                && !swap.stands(view, other)
                && !swap.blocks_retry(view, other, self.now)
                && self.shared(other).iter().any(|shared| shared.card == card && shared.place(other).keeps())
        };
        let queue = view.cells.iter().filter(ahead).filter_map(|other| Some((other.cell.clone(), self.waiting_since(other)?)));
        let first = queue.min_by(|left, right| left.1.total_cmp(&right.1)).map(|(first, _)| first);
        if place.keeps() && first.as_deref().is_some_and(|first| first != cell.cell) {
            return json!({"reason": "behind", "card": card, "first": first});
        }
        if place == Place::After(Vec::new()) {
            return json!({"reason": "free", "card": card, "expectSeconds": took});
        }
        let why = swap.shared_room(view, card, &[], self.beside).why(&cell.waiting());
        let mut said = json!({"reason": why.code(), "card": card});
        let lacks = match &place {
            Place::Never(NoPlace::NoRoom(short)) if self.told(card) => short.json(),
            Place::Never(NoPlace::NoRoom(short)) => Self::named(short.lacks.iter().copied()),
            _ => self.short_now(cell, card, why),
        };
        Coerce::extend(&mut said, &lacks);
        said
    }

    /// What is too little for `cell` on `card` as it stands, `why` those there make room for it, while they may leave. Nothing where no figure says
    /// it: what it needs is not measured, or it takes two cards, which are cleared for it by no figure (`release_for_pair`).
    fn short_now(&self, cell: &CellView, card: u32, why: YieldWhy) -> Value {
        if why == YieldWhy::AtWork {
            return self.short_at_work(cell, card);
        }
        let room = self.swap.room_of(self.view, card, &[], self.beside);
        let need = if cell.mover.pair.is_some() { Room::default() } else { cell.start_need() };
        Self::named(room.shortages(need))
    }

    /// The card's memory with everybody at work, too little for `cell` and those of `beside`: what it takes of it then and what they leave, by a word
    /// of now.
    fn short_at_work(&self, cell: &CellView, card: u32) -> Value {
        let (view, swap) = (self.view, self.swap);
        let short = swap.shared_room(view, card, &[], self.beside).short_at_work(&cell.waiting()).filter(|_| self.told(card));
        let lacks = short.map_or_else(|| json!({"of": "card"}), |short| short.json());
        json!({"lacks": [lacks], "beside": swap.in_the_way(view, card)})
    }

    /// `lacks` with no figure: each memory by its name alone, `{of}`.
    fn named(short: impl Iterator<Item = RoomShortage>) -> Value {
        json!({"lacks": short.map(|one| json!({"of": one.of()})).collect::<Vec<_>>()})
    }

    /// Whether what `card` does can be said with figures: the words of its machine and of the proxy are of now.
    fn told(&self, card: u32) -> bool {
        self.heard && self.swap.tells(self.view, card)
    }

    /// The occupied cards of the group `cell` may go on; none where it needs none of them.
    fn occupied(&self, cell: &CellView) -> Vec<u32> {
        let (view, swap) = (self.view, self.swap);
        match cell.mover.choose(&view.rooms, view.group.cards(), &swap.free_for(view, Some(&cell.cell))) {
            Choice::Busy(cards) => cards,
            Choice::Unreported(_) | Choice::On(_) | Choice::Refused(_) => Vec::new(),
        }
    }

    /// Those of them it may share, as the pass weighs them; none while the proxy does not say.
    fn shared(&self, cell: &CellView) -> Vec<SharedCard> {
        let (view, swap) = (self.view, self.swap);
        let Some(demand) = self.demand else {
            return Vec::new();
        };
        let held = view.held_cards();
        let cards = self.occupied(cell).into_iter().filter(|card| cell.mover.pair.is_none() && !held.contains(card));
        cards.filter_map(|card| SharedCard::of(view, demand, swap, card, self.beside, self.now)).collect()
    }

    /// The one of them `cell` gets first, and what that one does for it.
    fn soonest(&self, cell: &CellView) -> Option<(u32, Place)> {
        let places = self.shared(cell).into_iter().map(|shared| (shared.card, shared.place(cell)));
        places.min_by(|left, right| left.1.sooner(&right.1))
    }

    /// That, while it can be promised: not by a word of its machine or of the proxy that is not of now, nor while the card is in a swap already.
    pub(super) fn promised(&self, cell: &CellView) -> Option<(u32, Place)> {
        self.soonest(cell).filter(|(card, _)| self.told(*card))
    }

    /// That, as the list says it; null where nothing is promised.
    pub(super) fn place_said(&self, cell: &CellView) -> Value {
        let alone = cell.sharing_need().card.is_none();
        if let Some(unfit) = self.swap.barred(self.view, cell, self.now) {
            // Nobody leaves for a while: nothing is promised, and its requests hear till when.
            let card = self.occupied(cell).first().copied().filter(|_| unfit.for_good());
            return card.map_or(Value::Null, |card| Place::Failed.json(card, alone));
        }
        self.promised(cell).map_or(Value::Null, |(card, place)| place.json(card, alone))
    }

    /// Since when the oldest request of `cell` waits; none while none does, or the proxy does not say.
    fn waiting_since(&self, cell: &CellView) -> Option<f64> {
        let queue = self.demand?.of_cell(cell);
        queue.waiting_since.filter(|_| queue.waiting > 0)
    }
}
