//! The start of the next assembly on a card of a group, once the card is given to it (issues #302, #317, #741, #751): what stands in its way
//! by the machine's last word, asked of the machine, asked again while the driver gives the memory back, and the card opened to it — or the
//! refusal its requests hear in words. The stops before it are `swap.rs`; what the machine says of it once it took it is `awaiting.rs`.

use super::beside::MachineStarts;
use super::failures::Ended;
use super::hands::{FilesSay, Readiness};
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use crate::fleet::reports::FleetReads;
use crate::fleet::scout::ScoutCall;
use plumbing::log::Log;
use rules::on_demand::RoomShortage;
use rules::{AppError, Coerce, ScopeBound};
use serde_json::json;

/// Why a start is not asked yet, in words.
pub(super) enum StartBlock {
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
            return self.awaited(view, swap, card, (&to, &from, since), now);
        }
        if now < next_try || self.is_swept(&to) {
            return;
        }
        if self.outdated(view, swap, card) {
            swap.lanes.entry(card).or_default().settle();
            return;
        }
        let pair = view.cell(&to).and_then(|cell| cell.mover.pair);
        // A retry may have been planned before the engine took its place. Do not gamble
        // on unmeasured RAM in the gap between its stop and its return.
        if view.cells.iter().any(|cell| cell.restarting)
            && swap.room_of(view, card, &[], beside).takes(None, view.cell(&to).and_then(CellView::ram_mib)) != Some(true)
        {
            swap.lanes.entry(card).or_default().settle();
            return;
        }
        let weighed = tries == 0 || waiting_vram || pair.is_some();
        if !self.may_be_asked(view, swap, (card, &to), weighed.then_some(beside), now) {
            return;
        }
        let next = view.cell(&to);
        swap.lanes.entry(card).or_default().for_check = next.is_some_and(CellView::for_check);
        match next.and_then(CellView::next_by).map_or_else(|| self.hands.start(&to), |other| self.hands.start_passes(&to, other))
        {
            Ok(()) => {}
            // An identity refusal proves there was no start. The other machine's state cannot confirm it.
            Err(why) if ScoutCall::wrong_machine(&why) => {
                return self.end_start(view, swap, card, &to, (Ended::Failed, why), now);
            }
            Err(words) if words.message.contains("VRAM") && Self::retry_vram(swap, card, now, false) => return,
            // A machine that has a run of it already made another start of it, a moment before (#755): that one is waited for. Its words are English,
            // and one of before says nothing else.
            Err(words) => match self.hands.readiness(&view.group.host, &to) {
                Readiness::Ready(_) | Readiness::NotYet | Readiness::Coming => {}
                said => {
                    self.failed(view, swap, card, &to, (Ended::Failed, words.message), now);
                    // This start made no process, whatever is said of the one before it. And a machine that is silent refused nothing.
                    let refused = said != Readiness::Silent && !next.is_some_and(CellView::for_check);
                    return swap.bar(view, &to, refused.then_some(false), now);
                }
            },
        }
        swap.lanes.entry(card).or_default().phase =
            SwapPhase::Starting { to, from, since, tries, waiting_vram: false, next_try, asked: true };
    }

    /// Whether the start of `to` on card `card` may be asked now: weighed against `beside`, where it is weighed, it has room, and its card is written down;
    /// and what it reads of its files was read a moment ago. The start reads them again under the lock of the groups, and their disk may hang (#793).
    fn may_be_asked(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        (card, to): (u32, &str),
        beside: Option<&MachineStarts>,
        now: f64,
    ) -> bool {
        if let Some(beside) = beside {
            if let Some(block) = self.short_of_ram(view, swap, card, beside) {
                self.blocked(view, swap, card, block, now);
                return false;
            }
            if let Err(words) = super::OnDemandGroups::of(self.app).place(to, card) {
                self.failed(view, swap, card, to, (Ended::Failed, words), now);
                return false;
            }
        }
        match self.hands.can_start(to, card) {
            // What they say against the start it says itself.
            FilesSay::Seen(_) => true,
            FilesSay::NotYet => false,
            FilesSay::Silent(why) => {
                Log::line(&format!("[on-demand] {}: {to} was not started on GPU {card}: {why}", view.group.id));
                self.end_start(view, swap, card, to, (Ended::Failed, why), now);
                false
            }
        }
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
        // What the start takes of the card is not known any more, for its settings changed since, and somebody is still on it (#755).
        let beside_somebody =
            next.is_some_and(|cell| cell.sharing_need().card.is_none()) && !swap.in_the_way(view, card).is_empty();
        // The report may have expired after selection, including while waiting to retry VRAM.
        let expired = next.is_some_and(|cell| cell.mover.pair.is_some())
            && !GroupView::current_report(self.app, view.reported_at, self.app.now());
        let elsewhere = next.is_some_and(|cell| cell.elsewhere(card));
        old_run || taken || unweighed || beside_somebody || expired || elsewhere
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
            StartBlock::Unsaid(words) | StartBlock::Refused(words) => {
                self.failed(view, swap, card, &to, (Ended::Failed, words), now);
            }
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
    pub(super) fn short_of_ram(
        &self,
        view: &GroupView,
        swap: &GroupSwap,
        card: u32,
        beside: &MachineStarts,
    ) -> Option<StartBlock> {
        let SwapPhase::Starting { to, from, waiting_vram, since, .. } = &swap.lanes.get(&card)?.phase else { return None };
        let next = view.cell(to)?;
        if let Some(words) = next.short_pair(|on| view.rooms.iter().find(|r| r.card == on)?.free_mib) {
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

    /// Card `card` opened to `to`: its turn begins, and the swap is said — or the card `on` its machine found it on, where that is another of the
    /// group's (#755): the machine went on with a run of before the card was chosen. The next report would put it on the card written down.
    pub(super) fn opened(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        (chosen, on): (u32, Option<u32>),
        to: &str,
        from: &[String],
        now: f64,
    ) {
        let single = view.cell(to).is_some_and(|cell| cell.mover.pair.is_none());
        let other = on.filter(|on| *on != chosen && single && view.group.cards().contains(on));
        let card = other.unwrap_or(chosen);
        if other.is_some()
            && let Err(words) = super::OnDemandGroups::of(self.app).place(to, card)
        {
            Log::line(&format!("[on-demand] {}: {to} is on GPU {card}, and is not written down there: {words}", view.group.id));
        }
        let lane = swap.lanes.entry(chosen).or_default();
        let (began, adopted, for_check) = (lane.began, lane.adopted(), lane.for_check);
        lane.settle();
        swap.lanes.entry(card).or_default().keep(to, now);
        if for_check {
            swap.brought.insert(to.to_string(), now);
        }
        // absent-ok: a swap of no beginning took no time that was counted.
        let took = now - began.unwrap_or(now);
        if !adopted {
            swap.note(chosen, Self::from_words(from));
            swap.note(chosen, json!({"card": card, "to": to, "readyAt": now, "seconds": Coerce::rounded(took, 1)}));
            swap.close(chosen);
        }
        // A run with a check's passes says nothing of the build's own start: its failure stays as it was (#778).
        if view.cell(to).is_none_or(|cell| !cell.not_its_own()) {
            swap.started(to, self.app.now_whole());
        }
        let gave = if from.is_empty() { "the free".to_string() } else { format!("{}'s", from.join(", ")) };
        Log::line(&if adopted {
            format!("[on-demand] {}: {to} is ready on GPU {card}, started past the switch", view.group.id)
        } else {
            format!("[on-demand] {}: {to} took {gave} GPU {card} in {took:.1} s", view.group.id)
        });
        // Its machine's last report is of before the start, and a message of a page goes to a cell its machine reports running (issue #746).
        FleetReads::of(self.app).pull_after(&view.group.host, "the start");
        // That report may still say the card as it stood before the load, for a scout of before #751 reads the cards every 10 s at most: no
        // card is given by it, but by one made after it.
        swap.settled_at = self.app.now();
    }

    /// The start of `to` on card `card` came to nothing, as `ended` says: the requests that wait for it hear why, and the card is the group's to
    /// give again.
    pub(super) fn failed(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        card: u32,
        to: &str,
        (ended, words): (Ended, String),
        now: f64,
    ) {
        Log::line(&format!("[on-demand] {}: {to} did not start on GPU {card}: {words}", view.group.id));
        self.end_start(view, swap, card, to, (ended, AppError::with_status(words, 503)), now);
    }

    fn end_start(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        card: u32,
        to: &str,
        (ended, error): (Ended, AppError),
        now: f64,
    ) {
        let lane = swap.lanes.entry(card).or_default();
        if !lane.adopted() {
            if let SwapPhase::Starting { from, .. } = &lane.phase
                && !from.is_empty()
            {
                let previous = Self::from_words(from);
                swap.note(card, previous);
            }
            swap.note(card, json!({"to": to, "failedAt": now, "error": error.message}));
            swap.close(card);
        }
        let lane = swap.lanes.entry(card).or_default();
        // A process that began may have taken memory, which its driver gives back as after a stop.
        if matches!(lane.phase, SwapPhase::Starting { asked: true, .. }) {
            lane.leave(to, now);
        }
        // Started for nobody, it is not tried so again. Nor is one a person stopped, or one that falls every time.
        let idle = lane.idle.as_deref() == Some(to);
        lane.settle();
        swap.settled_at = now;
        // With a check's passes the saved line was not tried: it is no word on the build (#778).
        if self.check_heard(view, to) {
            return;
        }
        if idle || matches!(ended, Ended::Stopped | Ended::FellAgain) {
            swap.idle_refused.insert(to.to_string());
        }
        swap.fail(view, to, ended, error, now);
    }
}
