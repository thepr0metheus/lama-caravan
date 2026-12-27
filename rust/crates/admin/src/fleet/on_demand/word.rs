//! The machine's word a group waits for (issue #751). A machine reports once a minute, and every 5 s only while a start it knows of is under
//! way: after a load, a stop or a restart the next assembly waited that long for the figures its start is weighed by, or was started by
//! those of before. While a request waits for them the controller asks the machine itself: one question at a time, once in
//! `RETRY_EVERY`, after the pass and with no lock held.

use super::beside::MachineStarts;
use super::demand::Demand;
use super::switch::{GroupSwap, OnDemandMemory, OnDemandSwitch, SwapPhase};
use super::view::GroupView;
use std::collections::BTreeSet;
use std::sync::PoisonError;

impl GroupSwap {
    /// Whether the memory the machine's last report says is that of now, for a start on `card` (#751): the cards were read after every run
    /// that report calls ready, no run it has there is one stopped since, and it came after the last run seen to leave the card — one that
    /// names a resident no more may as well be of before its start. Its two times are of the machine's own clock, and are weighed against
    /// each other only. A scout that does not say when it read its cards is weighed by when its report came, as before.
    pub(super) fn weighs(&self, view: &GroupView, card: u32) -> bool {
        if view.cards_read_at.is_none() {
            return true;
        }
        let left_at = self.lanes.get(&card).and_then(|lane| lane.left_at);
        left_at.is_none_or(|left| view.reported_at.is_some_and(|heard| heard > left))
            && view.cells.iter().all(|cell| !cell.unconfirmed && !cell.stopped_since && !view.ready_since(cell))
    }

    /// Whether who leaves `card`, and when, can be said by that report: it weighs the card, and is of after this controller's own last start
    /// there — it names every resident up. Of an old scout, by when it came.
    pub(super) fn tells(&self, view: &GroupView, card: u32) -> bool {
        let up = |cell: &str| view.cell(cell).is_some_and(|cell| cell.up);
        let named = match view.cards_read_at {
            Some(_) => self.lanes.get(&card).is_some_and(|lane| lane.holders.iter().all(|(cell, _)| up(cell))),
            None => view.reported_at.is_some_and(|at| at > self.settled_at),
        };
        named && self.weighs(view, card)
    }
}

impl OnDemandSwitch<'_> {
    /// Whether a request of the group waits for a word of its machine newer than the last: its start waits for the card's memory to come
    /// back, or no card can be given by that report — it is of before the switch's last change, does not weigh a card, or says a run there
    /// still loads. Not of a scout that does not say when it read its cards: heard early, it would say an older reading again. Not of a
    /// machine silent for long either, which would hold up every pass.
    pub(super) fn needs_word(&self, view: &GroupView, demand: &Demand, swap: &GroupSwap, beside: &MachineStarts) -> bool {
        let now = self.app.now();
        if !view.group.on || view.cards_read_at.is_none() || !GroupView::current_report(self.app, view.reported_at, now) {
            return false;
        }
        // A report's moment is a whole second: one heard within the second of a change is not after it.
        let anew = |change: f64| now.floor() > change;
        let returning = swap.lanes.values().find_map(|lane| match lane.phase {
            SwapPhase::Starting { waiting_vram: true, since, .. } if lane.idle.is_none() => Some(since),
            _ => None,
        });
        if let Some(since) = returning {
            return anew(since);
        }
        let heard = view.reported_at.is_some_and(|at| at > swap.settled_at);
        let waits = view.cells.iter().any(|cell| {
            demand.of_cell(cell).waiting > 0
                && swap.lane_of(&cell.cell).is_none()
                // The report of before may name a start on its way that is over (#755).
                && !(heard && swap.stands(view, cell))
                && !swap.blocks_retry(view, cell, now)
        });
        let deciding = now >= swap.pause_until && !swap.starting() && !beside.any();
        let given =
            |card: &u32| swap.weighs(view, *card) && !view.cells.iter().any(|cell| cell.card == Some(*card) && cell.arriving());
        let another =
            !heard && !swap.idle_refused.is_empty() && view.cells.iter().any(|cell| swap.idle_candidate(view, demand, cell, now));
        (waits || another) && deciding && anew(swap.settled_at) && !(heard && view.group.cards().iter().all(given))
    }

    /// Asks the machines of `hosts` for their word, each no sooner than `RETRY_EVERY` after the last time.
    pub(super) fn ask(&self, hosts: BTreeSet<String>) {
        for host in hosts {
            let now = self.app.now();
            if self.app.on_demand.may_ask(&host, now) {
                self.hands.report(&host);
            }
        }
    }
}

impl OnDemandMemory {
    fn may_ask(&self, host: &str, now: f64) -> bool {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let due = asked.get(host).is_none_or(|last| now >= last + OnDemandSwitch::RETRY_EVERY);
        if due {
            asked.insert(host.to_string(), now);
        }
        due
    }
}
