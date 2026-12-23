//! The start of the next assembly on a card of a group, once the card is given to it (issues #302, #317, #741, #751): what stands in its way
//! by the machine's last word, asked of the machine, asked again while the driver gives the memory back, its health waited for, and the card
//! opened to it — or the refusal its requests hear in words. The stops before it are `swap.rs`.

use super::beside::MachineStarts;
use super::hands::Readiness;
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use crate::fleet::reports::FleetReads;
use plumbing::log::Log;
use rules::on_demand::RoomShortage;
use rules::{Coerce, ScopeBound};
use serde_json::json;

/// Why a start is not asked yet, in words.
enum StartBlock {
    /// The next word of the machine may say the room: the driver returns the memory of a card just vacated with a delay, and the word of
    /// before a stop does not say it freed.
    Unsaid(String),
    /// The machine's word of now has too little.
    Refused(String),
}

impl OnDemandSwitch<'_> {
    /// The next assembly's start on card `card`: its card kept on it, asked, again while the card is still taken, then its health
    /// waited for; `beside` the starts under way on the machine's other groups, which its memory is weighed with.
    pub(super) fn starting(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, beside: &MachineStarts, now: f64) {
        let Some(SwapPhase::Starting { to, from, since, tries, waiting_vram, next_try, asked }) =
            swap.lanes.get(&card).map(|lane| lane.phase.clone())
        else {
            return;
        };
        if asked {
            match self.hands.readiness(&view.group.host, &to) {
                Readiness::Ready => self.opened(view, swap, card, &to, &from, now),
                Readiness::Failed(words) => {
                    self.failed(view, swap, card, &to, words, now);
                    swap.bar(view, &to, || true);
                }
                late @ (Readiness::NotYet | Readiness::Absent | Readiness::Silent) if now - since > Self::START_LIMIT => {
                    let words = format!("{to} did not answer its health in {} min", (Self::START_LIMIT / 60.0) as i64);
                    self.failed(view, swap, card, &to, words, now);
                    // One that is there no more a person stopped.
                    swap.bar(view, &to, || late == Readiness::NotYet);
                }
                Readiness::NotYet | Readiness::Absent | Readiness::Silent => {}
            }
            return;
        }
        if now < next_try {
            return;
        }
        if self.outdated(view, swap, card) {
            swap.lanes.entry(card).or_default().settle();
            return;
        }
        let pair = view.cell(&to).and_then(|cell| cell.mover.pair);
        if tries == 0 || waiting_vram || pair.is_some() {
            if let Some(block) = self.short_of_ram(view, swap, card, beside) {
                return self.blocked(view, swap, card, block, now);
            }
            if let Err(words) = super::OnDemandGroups::of(self.app).place(&to, card) {
                return self.failed(view, swap, card, &to, words, now);
            }
        }
        let phase = match self.hands.start(&to) {
            Ok(()) => SwapPhase::Starting { to, from, since, tries, waiting_vram: false, next_try, asked: true },
            Err(words) if words.contains("VRAM") && Self::retry_vram(swap, card, now, false) => return,
            Err(words) => {
                self.failed(view, swap, card, &to, words, now);
                // A machine that is silent refused nothing, and one that has a run of it already did not refuse it for its settings.
                let said = || self.hands.readiness(&view.group.host, &to);
                return swap.bar(view, &to, || matches!(said(), Readiness::Failed(_) | Readiness::Absent));
            }
        };
        swap.lanes.entry(card).or_default().phase = phase;
    }

    /// Whether the start planned on card `card` goes by a word of the machine that is not its word any more: the rule gives the card anew.
    fn outdated(&self, view: &GroupView, swap: &GroupSwap, card: u32) -> bool {
        let Some(SwapPhase::Starting { to, from, since, tries, waiting_vram, .. }) =
            swap.lanes.get(&card).map(|lane| &lane.phase)
        else {
            return false;
        };
        let next = view.cell(to);
        // After a transfer, place would erase the only evidence of the old GPU when computeApps is missing.
        let old_run = (*tries == 0 || *waiting_vram) && next.is_some_and(|cell| cell.transfer_running == Some(true));
        // Another of the group came onto the card past the switch since this start was planned (#751), or the word it was planned by was
        // replaced by one that weighs nothing.
        let came = |cell: &CellView| cell.arriving() || cell.started_at.is_some_and(|at| at as f64 >= since.floor());
        let taken = view.cells.iter().any(|cell| cell.cell != *to && cell.card == Some(card) && came(cell));
        let unweighed = from.is_empty() && !waiting_vram && !swap.weighs(view, card);
        // The report may have expired after selection, including while waiting to retry VRAM.
        let expired = next.is_some_and(|cell| cell.mover.pair.is_some())
            && !GroupView::current_report(self.app, view.reported_at, self.app.now());
        old_run || taken || unweighed || expired
    }

    /// The start planned on card `card` finds too little memory: asked again while a card just left gives it back, back to the queue where
    /// residents may make room, else refused in words.
    fn blocked(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, block: StartBlock, now: f64) {
        let Some(SwapPhase::Starting { to, from, since, .. }) = swap.lanes.get(&card).map(|lane| lane.phase.clone()) else {
            return;
        };
        let cards = view.cell(&to).and_then(|cell| cell.mover.pair).map_or_else(|| vec![card], |pair| pair.to_vec());
        let left_lately = |card: &u32| swap.lanes.get(card).is_some_and(|lane| lane.left_lately(since));
        let returning = !from.is_empty() || cards.iter().any(left_lately);
        match block {
            StartBlock::Unsaid(_) if returning && Self::retry_vram(swap, card, now, true) => {}
            // It has residents to wait for: the rule weighs it against them by the same figures.
            _ if from.is_empty() && swap.lanes.get(&card).is_some_and(|lane| !lane.holders.is_empty()) => {
                swap.lanes.entry(card).or_default().settle();
            }
            StartBlock::Unsaid(words) | StartBlock::Refused(words) => self.failed(view, swap, card, &to, words, now),
        }
    }

    /// One budget for the controller before placement and the scout after placement.
    fn retry_vram(swap: &mut GroupSwap, card: u32, now: f64, before_place: bool) -> bool {
        let Some(SwapPhase::Starting { tries, waiting_vram, next_try, .. }) =
            swap.lanes.get_mut(&card).map(|lane| &mut lane.phase)
        else {
            return false;
        };
        if *tries + 1 >= Self::TRIES {
            return false;
        }
        *tries += 1;
        *waiting_vram = before_place;
        *next_try = now + Self::RETRY_EVERY;
        true
    }

    /// The refusal when the last run's VRAM or RAM does not fit. The RAM available excludes the machine's reserve.
    /// The scout applies its normal start checks, including for assemblies without a measurement.
    fn short_of_ram(&self, view: &GroupView, swap: &GroupSwap, card: u32, beside: &MachineStarts) -> Option<StartBlock> {
        let SwapPhase::Starting { to, from, waiting_vram, since, .. } = &swap.lanes.get(&card)?.phase else { return None };
        let next = view.cell(to)?;
        if let Some(words) = next.short_pair(view) {
            return Some(StartBlock::Unsaid(words));
        }
        let anew = view.reported_at.is_some_and(|at| at > *since)
            && swap.weighs(view, card)
            && GroupView::current_report(self.app, view.reported_at, self.app.now());
        let moved = next.up.then_some(to.as_str());
        let back: Vec<&str> = from.iter().map(String::as_str).chain(moved).collect();
        // Once the controller has seen a shortage, count only measured free space. Never credit the stop twice.
        let room = swap.room_of(view, card, if *waiting_vram { &[] } else { &back }, beside);
        let need = next.start_need();
        // What a pair holds of each of its cards is weighed above.
        let unsaid = next.mover.pair.is_none() && (room.card.is_none() || need.card.is_none());
        if *waiting_vram && (unsaid || !anew) {
            return Some(StartBlock::Unsaid(format!("{to} needs a fresh reading of free VRAM on GPU {card} after the stop")));
        }
        match room.shortage(need)? {
            RoomShortage::Ram { need, left } => {
                let words = format!(
                    "{to} needs {:.1} GiB of RAM as its last start took, and {} has {:.1} GiB free once {:.1} GiB is kept for the machine",
                    need / 1024.0,
                    view.group.host,
                    left.max(0.0) / 1024.0,
                    ScopeBound::RESERVE_MIB / 1024.0
                );
                // An old scout's word of before the stop refuses as ever: a newer one may be a minute away.
                let of_now = anew || view.cards_read_at.is_none();
                Some(if of_now { StartBlock::Refused(words) } else { StartBlock::Unsaid(words) })
            }
            RoomShortage::Card { need, left } => Some(StartBlock::Unsaid(format!(
                "{to} needs {:.1} GiB of VRAM as its last start took, and GPU {card} has {:.1} GiB free",
                need / 1024.0,
                left.max(0.0) / 1024.0
            ))),
        }
    }

    /// Card `card` opened to `to`: its turn begins, and the swap is said.
    fn opened(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, to: &str, from: &[String], now: f64) {
        let lane = swap.lanes.entry(card).or_default();
        let began = lane.began.unwrap_or(now); // absent-ok: a swap of no beginning took no time that was counted.
        lane.keep(to, now);
        (lane.phase, lane.began, lane.idle) = (SwapPhase::Steady, None, None);
        swap.note(card, Self::from_words(from));
        swap.note(card, json!({"to": to, "readyAt": now, "seconds": Coerce::rounded(now - began, 1)}));
        swap.close(card);
        swap.started(to, self.app.now_whole());
        let gave = if from.is_empty() { "the free".to_string() } else { format!("{}'s", from.join(", ")) };
        Log::line(&format!("[on-demand] {}: {to} took {gave} GPU {card} in {:.1} s", view.group.id, now - began));
        // Its machine's last report is of before the start, and a message of a page goes to a cell its machine reports running (issue #746).
        FleetReads::of(self.app).pull_after(&view.group.host, "the start");
        // That report may still say the card as it stood before the load, for a scout of before #751 reads the cards every 10 s at most: no
        // card is given by it, but by one made after it.
        swap.settled_at = self.app.now();
    }

    /// The start of `to` on card `card` failed: the requests that wait for it hear why, and the card is the group's to give again.
    fn failed(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, to: &str, words: String, now: f64) {
        Log::line(&format!("[on-demand] {}: {to} did not start on GPU {card}: {words}", view.group.id));
        swap.note(card, json!({"to": to, "failedAt": now, "error": words}));
        swap.close(card);
        swap.record_failure(to, words, now);
        swap.settled_at = now;
        let lane = swap.lanes.entry(card).or_default();
        // A process that began may have taken memory, which its driver gives back as after a stop.
        if matches!(lane.phase, SwapPhase::Starting { asked: true, .. }) {
            lane.leave(to, now);
        }
        (lane.phase, lane.began) = (SwapPhase::Steady, None);
        if lane.idle.take().is_some_and(|idle| idle == to) {
            swap.idle_refused.insert(to.to_string());
        }
    }
}
