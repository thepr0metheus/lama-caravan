//! What the memory of a machine has left for one more promise of its cells: the two checks its scout makes before it leases a port
//! (`MemoryLedger`), and the controller asks of the machine's last report before anybody presses (#753). One copy of the arithmetic, so
//! a button is closed exactly where the machine would refuse.

use crate::ScopeBound;

/// The memory of a machine as a start finds it, in MiB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PromiseRoom {
    /// The whole of it.
    pub total_mib: f64,
    /// What is free for new work.
    pub available_mib: f64,
    /// What the other cells of the machine promised, loaded yet or not.
    pub promised_mib: f64,
}

impl PromiseRoom {
    /// Left for the system and the other cells' own growth: never promised. The same two GiB as the bound's own reserve (issue #316).
    pub const HEADROOM_MIB: f64 = ScopeBound::RESERVE_MIB;
    /// The part of the machine's memory all the promises together may be.
    pub const BUDGET: f64 = 0.90;

    /// The most a promise may be by what is free now.
    pub fn free_mib(&self) -> f64 {
        self.available_mib - Self::HEADROOM_MIB
    }

    /// The most it may be beside the promises made already: the check that sees a cell still loading.
    pub fn budget_mib(&self) -> f64 {
        self.total_mib * Self::BUDGET - self.promised_mib
    }

    /// The most it may be by both.
    pub fn room_mib(&self) -> f64 {
        self.free_mib().min(self.budget_mib())
    }

    /// What a promise of `mib` lacks here; `None` where it may be made, and for a start that promises nothing.
    pub fn short(&self, mib: f64) -> Option<RoomGap> {
        let gap = RoomGap { need_mib: mib, room_mib: self.room_mib() };
        (mib > 0.0 && gap.mib() > 0.0).then_some(gap)
    }
}

/// A start that does not go for want of memory: how much it needs there, and how much there is for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomGap {
    /// What the start needs, with the room it is sized with.
    pub need_mib: f64,
    /// What there is for it.
    pub room_mib: f64,
}

impl RoomGap {
    /// How much is missing.
    pub fn mib(&self) -> f64 {
        self.need_mib - self.room_mib
    }
}

#[cfg(test)]
mod tests {
    use super::{PromiseRoom, RoomGap};

    #[test]
    fn a_promise_is_held_to_the_free_memory_and_to_the_promises_beside_it() {
        let quiet = PromiseRoom { total_mib: 60_000., available_mib: 50_000., promised_mib: 0. };
        assert_eq!(quiet.free_mib(), 47_952., "two GiB stay for the system");
        assert_eq!(quiet.room_mib(), 47_952., "nobody promised: the free memory decides");
        // A neighbour that is still loading holds nothing yet: the free memory does not see it, its promise does.
        let loading = PromiseRoom { promised_mib: 40_000., ..quiet };
        assert_eq!(loading.free_mib(), quiet.free_mib());
        assert_eq!(loading.budget_mib(), 14_000.);
        assert_eq!(loading.room_mib(), 14_000.);
        // A full machine has no room, and says so by a figure under nought.
        assert!(PromiseRoom { available_mib: 1_000., ..quiet }.room_mib() < 0.);
        assert_eq!(loading.short(14_000.), None, "to the last MiB");
        assert_eq!(loading.short(14_001.), Some(RoomGap { need_mib: 14_001., room_mib: 14_000. }));
        assert_eq!(loading.short(14_001.).unwrap().mib(), 1.);
        // A start that promises nothing is refused no promise, a machine with no room at all among them.
        assert_eq!(PromiseRoom { available_mib: 0., ..quiet }.short(0.), None);
    }
}
