//! Choose among cards a build fits. A missing reading leaves the decision open until the next report.
use super::{CardRoom, Mover};
use std::collections::BTreeSet;

/// Where an assembly goes now.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    /// On this free card.
    On(u32),
    /// Only cards another assembly holds now take it: these, by their numbers. It waits for one of them.
    Busy(Vec<u32>),
    /// A report skipped a card. A new reading may still place it.
    Unreported(u32),
    /// No card of the group takes it, in words.
    Refused(String),
}

impl Mover {
    /// The card it goes on now, of the `free` cards of the group: the first of `fit`'s cards that is free. `Busy` where only cards
    /// another assembly holds now take it, by their numbers; the refusal in words where none of the group does.
    pub fn choose(&self, rooms: &[CardRoom], group_cards: &[u32], free: &BTreeSet<u32>) -> Choice {
        let fit = self.fit(rooms, group_cards);
        if let Some(card) = fit.unreported() {
            return Choice::Unreported(card);
        }
        if let Some(words) = fit.refusal() {
            return Choice::Refused(words);
        }
        if let Some([first, second]) = self.pair {
            return if free.contains(&first) && free.contains(&second) {
                Choice::On(first)
            } else {
                Choice::Busy(vec![first, second])
            };
        }
        if let Some(card) = fit.takes.iter().copied().find(|card| free.contains(card)) {
            return Choice::On(card);
        }
        let mut taken = fit.takes;
        taken.sort_unstable();
        Choice::Busy(taken)
    }
}
