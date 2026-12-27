//! What an assembly of a group takes of its card at work (issue #761). A model takes more of its card as it answers than as it starts. Two stood side by side by
//! what their starts had taken, and one of them fell for want of memory five times in a night. So who goes beside whom is weighed by the most each was seen to
//! hold (`PeakKeep`), and where nobody saw it at work, by its start with the margin of #712 (`PeakWarning::needed`): 5 %, not under 1 GiB. That decides «side by
//! side or in turn» and nothing else. The start itself is weighed by the last start, as ever, and one that takes more than its whole card gets the card alone.

use super::beside::MachineStarts;
use super::switch::GroupSwap;
use super::view::{CellView, GroupView};
use crate::domain::assembly::AssemblyFields;
use crate::fleet::ram_plan::peak::PeakWarning;
use crate::fleet::server_cells::PeakKeep;
use rules::on_demand::{Room, ShareFacts, SharedRoom};
use serde_json::Value;

/// The most an assembly was seen to hold of a card, MiB; none where nobody saw it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AtWork(Option<f64>);

impl AtWork {
    /// Of the runs with the settings `slot` keeps now, and of the run under way, whatever was saved since it began; `node` is what its machine's last
    /// report says of it.
    pub(super) fn of(fields: &AssemblyFields, slot: &Value, node: Option<&Value>) -> Self {
        let said = PeakKeep::of(fields, slot);
        let own = said.get("state").and_then(Value::as_str) == Some("measured");
        let counts = own || node.is_some_and(|node| PeakKeep::is_of_run(slot, node));
        let cards = said.get("vramMiB").and_then(Value::as_array).filter(|_| counts);
        // On whichever card: a group moves an assembly between its cards, and it takes as much on each.
        Self(cards.map(|cards| cards.iter().filter_map(|card| card.get("mib")?.as_f64()).fold(0.0, f64::max)))
    }

    /// What one whose start took `start` comes to take. One seen to hold no more than that has not answered yet, as after a change of its settings: nobody saw
    /// it at work. One that takes nothing of the card has no margin: it is not there.
    fn over(self, start: f64) -> f64 {
        let unseen = if start > 0.0 { PeakWarning::needed(start.ceil() as i64) as f64 } else { 0.0 };
        self.0.filter(|most| *most > start).unwrap_or(unseen)
    }
}

impl CellView {
    /// Other passes need a card to themselves (#778). For sharing only, treat their card demand as unknown. RAM is still shared.
    pub(super) fn sharing_need(&self) -> Room {
        let need = self.start_need();
        Room { card: need.card.filter(|_| self.next_by().is_none()), ..need }
    }

    /// One that waits, as the card's rule weighs it: by what its start needs, and what it takes at work. Its own requests change nothing in the rule: who is
    /// next is decided before it.
    pub(super) fn waiting(&self) -> ShareFacts {
        let need = self.sharing_need();
        ShareFacts {
            cell: self.cell.clone(),
            running: 0,
            waiting_since: None,
            last_done: None,
            card_mib: need.card,
            ram_mib: need.ram,
            work_mib: need.card.map(|start| self.at_work.over(start)),
        }
    }

    /// One on card `card`, by what it holds there now, and what its run comes to take: a start of it anew may cost another figure. What it does now the
    /// caller adds.
    pub(super) fn standing_on(&self, card: u32) -> ShareFacts {
        let held = self.holds(card);
        // absent-ok: a run nobody measured as it got ready is weighed by what it holds now, and its margin is of that.
        let work = |held: f64| self.at_work.over(self.took_of_card().unwrap_or(held));
        ShareFacts { card_mib: held.card, ram_mib: held.ram, work_mib: held.card.map(work), ..self.waiting() }
    }
}

impl GroupSwap {
    /// The room of card `card` for one more beside those on it, once those of `gone` left: what is free now, and with the others at work.
    pub(super) fn shared_room(&self, view: &GroupView, card: u32, gone: &[String], beside: &MachineStarts) -> SharedRoom {
        let back: Vec<&str> = gone.iter().map(String::as_str).collect();
        let stay = self.lanes.get(&card).into_iter().flat_map(|lane| &lane.holders).filter(|(cell, _)| !gone.contains(cell));
        let staying: Vec<ShareFacts> = stay.filter_map(|(cell, _)| Some(view.cell(cell)?.standing_on(card))).collect();
        SharedRoom::of(self.room_of(view, card, &back, beside), &staying)
    }
}
