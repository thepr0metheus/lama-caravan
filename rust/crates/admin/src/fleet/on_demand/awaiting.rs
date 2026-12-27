//! A start under way on a machine, whoever asked it (issue #755): what the machine says of it, a word a second, until the card opens to it or the
//! requests that wait for it hear why not. One the group did not ask — its machine's own after a fall, a person's, an agent's — is waited for the
//! same way from the moment a request waits for it (`GroupSwap::adopt`): before, the group asked for the start again, was refused, and told the
//! requests so while the machine loaded their model.

use super::demand::Demand;
use super::failures::Ended;
use super::hands::Readiness;
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::GroupView;
use crate::fleet::server_cells::VariantRun;
use plumbing::log::Log;
use serde_json::json;

impl GroupSwap {
    /// `card` of a machine that is silent (issue #761). The machine is asked nothing: each question would hold up the pass of every group for seconds,
    /// and what it does not answer is no failure. A start under way there is waited for once it is heard, and the time nobody hears it is not
    /// counted against the start: the machine may have begun it anew meanwhile.
    pub(super) fn unheard(&mut self, card: u32, now: f64) {
        if let SwapPhase::Starting { since, asked: true, .. } = &mut self.lanes.entry(card).or_default().phase {
            *since = now;
        }
    }

    /// The starts the machine makes without the group's asking, each on the card it goes on, where a request waits for it. By a report newer than
    /// this controller's last change alone: the one of before names a start that is over.
    pub(super) fn adopt(&mut self, view: &GroupView, demand: &Demand, now: f64) {
        if view.reported_at.is_none_or(|at| at <= self.settled_at) {
            return;
        }
        for cell in view.cells.iter().filter(|cell| !cell.restarting && cell.arriving() && demand.of_cell(cell).waiting > 0) {
            if self.moves(&cell.cell) || self.blocks_retry(view, cell, now) {
                continue;
            }
            // A card outside the group has no steady lane (`keep_to`).
            let lane = cell.card.and_then(|card| self.lanes.get_mut(&card)).filter(|lane| lane.phase == SwapPhase::Steady);
            let Some(lane) = lane else {
                continue;
            };
            // It comes onto the card, and is on it once it is ready.
            lane.holders.retain(|(on, _)| *on != cell.cell);
            let since = cell.started_at.filter(|_| cell.loading).map_or(now, |at| at as f64);
            lane.phase = SwapPhase::Starting {
                to: cell.cell.clone(),
                from: Vec::new(),
                since,
                tries: 0,
                waiting_vram: false,
                next_try: now,
                asked: true,
            };
        }
    }
}

impl OnDemandSwitch<'_> {
    /// For so long the machine names no run of a start it took before that is a fact, in two answers at least. A person who starts a model again
    /// presses «Stop» and «Start» a second or two apart, and nobody hears a refusal between the two.
    const GONE_FOR: f64 = 5.0;

    /// The start of `to` on card `card`, taken by the machine at `since`, as the machine says it now.
    pub(super) fn awaited(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        card: u32,
        (to, from, since): (&str, &[String], f64),
        now: f64,
    ) {
        let said = self.hands.readiness(&view.group.host, to);
        let adopted = swap.lanes.get(&card).is_some_and(super::switch::Lane::adopted);
        // Settling the lane forgets who asked, and the check may already have ended.
        let for_check = swap.lanes.get(&card).is_some_and(|lane| lane.for_check);
        let ran = said.ran().filter(|_| !for_check);
        if said.ran().is_some() || matches!(said, Readiness::Ready(_)) {
            swap.lanes.entry(card).or_default().gone_since = None;
        }
        match said {
            Readiness::Ready(on) => self.opened(view, swap, (card, on), to, from, now),
            Readiness::Failed(_) | Readiness::Unmade(_) | Readiness::FellAgain(_) if self.is_of_a_boot(view, to) => {
                self.lost(view, swap, card, to, now);
            }
            Readiness::Failed(words) | Readiness::Unmade(words) => {
                self.failed(view, swap, card, to, (Ended::Failed, words), now);
                swap.bar(view, to, ran, now);
            }
            Readiness::FellAgain(words) => {
                self.failed(view, swap, card, to, (Ended::FellAgain, words), now);
                swap.bar(view, to, ran, now);
            }
            Readiness::Stopped if self.gone(view, swap, card, to, now) => {
                self.failed(view, swap, card, to, (Ended::Stopped, format!("{to} was stopped while it was loading")), now);
            }
            Readiness::Lost if self.gone(view, swap, card, to, now) => self.lost(view, swap, card, to, now),
            // A machine of before does not say who was stopped. A start the group asked is waited for as ever; one it did not is let go of, and
            // the rule gives the card anew.
            Readiness::Absent if adopted && self.gone(view, swap, card, to, now) => self.lost(view, swap, card, to, now),
            _ if now - since > Self::START_LIMIT => {
                let words = format!("{to} did not answer its health in {} min", (Self::START_LIMIT / 60.0) as i64);
                self.failed(view, swap, card, to, (Ended::Late, words), now);
                // One that is there no more a person stopped.
                swap.bar(view, to, ran, now);
            }
            Readiness::NotYet
            | Readiness::Coming
            | Readiness::Absent
            | Readiness::Stopped
            | Readiness::Lost
            | Readiness::Silent => {}
        }
    }

    /// Whether the run of `to` that came to nothing is not the one with a check's passes that was asked for: the machine rebooted, and brought the build up by its
    /// saved line (#787). Its word on a start does not say so, its whole report does.
    fn is_of_a_boot(&self, view: &GroupView, to: &str) -> bool {
        if VariantRun::now(self.app, to).is_none() {
            return false;
        }
        self.hands.report(&view.group.host);
        VariantRun::now(self.app, to).is_some_and(|run| run.unsure)
    }

    /// Whether the machine has named no run of `to` for long enough (`GONE_FOR`): not while a start of it is being asked of the machine now. An
    /// answer that did not come neither adds to it nor ends it.
    fn gone(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, to: &str, now: f64) -> bool {
        let lane = swap.lanes.entry(card).or_default();
        if self.app.on_demand.by_hand.being_asked(&view.group.host, to) {
            lane.gone_since = None;
            return false;
        }
        now - *lane.gone_since.get_or_insert(now) >= Self::GONE_FOR
    }

    /// The start of `to` on card `card` is no more, and nobody stopped it: the program of the machine was started again while it copied the files,
    /// and nobody there goes on with it. The rule gives the card anew, and the request that still waits has it started again.
    fn lost(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, to: &str, now: f64) {
        Log::line(&format!("[on-demand] {}: the start of {to} on GPU {card} is gone, and nobody stopped it", view.group.id));
        if !swap.lanes.entry(card).or_default().adopted() {
            swap.note(
                card,
                json!({"to": to, "failedAt": now, "error": "its machine lost the start: the program there was started again"}),
            );
            swap.close(card);
        }
        swap.lanes.entry(card).or_default().settle();
        swap.settled_at = now;
    }
}
