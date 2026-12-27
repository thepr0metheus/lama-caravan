//! One card of an on-demand group (issue #317): who is on it, and where its swap stands. What moves it is `switch.rs` and the steps beside it.

use super::stopping::Stopping;
#[cfg(test)]
use super::switch::OnDemandMemory;
use rules::YieldWhy;
use serde_json::Value;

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

impl SwapPhase {
    /// Whether its next step asks a machine to stop an assembly for another or to start one. A start already asked is only waited for, and one that leaves
    /// for nobody does so by a person's order.
    pub(super) const fn asks(&self) -> bool {
        matches!(self, Self::Draining { .. } | Self::Starting { asked: false, .. })
    }
}

/// One card of a group: who has it, and its swap under way (issue #317).
#[derive(Debug, Clone)]
pub struct Lane {
    /// Where its swap stands.
    pub phase: SwapPhase,
    /// The assemblies on it and when each arrived, ordered by cell ID.
    pub holders: Vec<(String, f64)>,
    /// When its swap under way began: the hold, or the start on it free. None while it is steady, and of a start the group did not ask
    /// (`Lane::adopted`): the group began no swap there.
    pub began: Option<f64>,
    /// The assembly started on it with no request waiting, a group switched on taking its cards (issue #333), until it is ready or fails.
    pub idle: Option<String>,
    /// The journal's entry of its swap under way, said whole when it closes.
    pub note: Option<Value>,
    /// When a run was last seen to leave the card, whoever stopped it: its driver gives the memory back a moment after.
    pub left_at: Option<f64>,
    /// Since when the machine names no run of the start it took; none while it names one (`awaiting.rs`, issue #755).
    pub(super) gone_since: Option<f64>,
    /// Whether the start under way is made for a check of the nominations and nobody else, or the one that leaves does for such a check (#778).
    pub(super) for_check: bool,
    /// The stop its swap waits for (issue #772).
    pub(super) stopping: Option<Stopping>,
    /// Those of its drain that stopped already, in their order: another's stop is still under way.
    pub(super) stopped: Vec<String>,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            phase: SwapPhase::Steady,
            holders: Vec::new(),
            began: None,
            idle: None,
            note: None,
            left_at: None,
            gone_since: None,
            for_check: false,
            stopping: None,
            stopped: Vec::new(),
        }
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

    /// Whether the start under way on it is not the group's own (issue #755): its machine's after a fall, a person's, an agent's. The group waits
    /// for it, and does not take it back.
    pub(super) fn adopted(&self) -> bool {
        self.began.is_none() && matches!(self.phase, SwapPhase::Starting { .. })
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

#[cfg(test)]
impl OnDemandMemory {
    pub(crate) fn fixture_leaving(&self, group: &str, card: u32, cell: &str, since: f64) {
        self.swaps().entry(group.into()).or_default().lanes.entry(card).or_default().phase =
            SwapPhase::Leaving { from: cell.into(), since };
    }
}
