//! The addressee of a controller's request to a known machine (#771). The fleet token alone is shared by all the machines.

use crate::Coerce;

/// The wire names and the identity the board keeps from a report.
pub struct ScoutTarget;

impl ScoutTarget {
    /// The percent-encoded UTF-8 id, with the same spelling on both ends.
    pub const HEADER: &'static str = "X-Caravan-Host";
    /// The scout says in its report that it checks the header.
    pub const CHECKS: &'static str = "checksHostId";
    /// A scout of before matches POST paths whole. If one takes over this address it must see an unknown path, never an order.
    pub const MARK: &'static str = "?addressed";
    /// The refusal and the machine that answered it.
    pub const WRONG: u16 = 421;
    /// Present only on a refusal of the addressee.
    pub const ACTUAL: &'static str = "scoutHostId";

    /// The id as the controller keys a host record, including its length limit.
    pub fn id(raw: &str) -> &str {
        Coerce::first_letters(Coerce::strip(raw), 120)
    }
}
