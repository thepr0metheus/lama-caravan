//! The memory of a card and of its machine as a start of an on-demand group is weighed against it (issues #468 and #755): what there is, what
//! is too little, and what a stop gives back. Either figure may be unknown, and then it says nothing.

use serde_json::{Value, json};

/// Memory available for a start, or required by one, in MiB. Each figure can be unknown independently.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Room {
    /// Memory of the GPU.
    pub card: Option<f64>,
    /// Memory of the machine.
    pub ram: Option<f64>,
}

/// Which memory a measured start exceeds, with its need and the space left in MiB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoomShortage {
    /// The card has too little memory.
    Card {
        /// What the last run held.
        need: f64,
        /// The memory available on the card.
        left: f64,
    },
    /// The machine has too little memory.
    Ram {
        /// What the last run held.
        need: f64,
        /// What the machine leaves after its reserve.
        left: f64,
    },
}

impl RoomShortage {
    /// Which memory it is, as the group's list says it: the `card`'s, or the machine's, `ram`.
    pub fn of(&self) -> &'static str {
        match self {
            Self::Card { .. } => "card",
            Self::Ram { .. } => "ram",
        }
    }
}

impl Room {
    /// Each measured shortage, the machine's memory before the card's.
    pub fn shortages(self, need: Self) -> impl Iterator<Item = RoomShortage> {
        let short = |left: Option<f64>, need: Option<f64>| left.zip(need).filter(|(left, need)| left < need);
        let ram = short(self.ram, need.ram).map(|(left, need)| RoomShortage::Ram { need, left });
        let card = short(self.card, need.card).map(|(left, need)| RoomShortage::Card { need, left });
        ram.into_iter().chain(card)
    }

    /// The first of them: a start's refusal names one.
    pub fn shortage(self, need: Self) -> Option<RoomShortage> {
        self.shortages(need).next()
    }

    /// Whether a start fits all the measured pairs. None where no pair was measured.
    pub fn takes(&self, card_need: Option<f64>, ram_need: Option<f64>) -> Option<bool> {
        let weighed = self.card.zip(card_need).is_some() || self.ram.zip(ram_need).is_some();
        weighed.then(|| self.shortage(Self { card: card_need, ram: ram_need }).is_none())
    }

    /// The room after a stop. An unknown amount freed adds nothing known to a measured figure.
    pub fn freed(&self, card_held: Option<f64>, ram_held: Option<f64>) -> Self {
        let add = |left: Option<f64>, back: Option<f64>| left.map(|left| back.map_or(left, |back| left + back));
        Self { card: add(self.card, card_held), ram: add(self.ram, ram_held) }
    }
}

/// The memory that stays too little for an assembly with every resident gone (issue #755): what the page says of its wait.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shortfall {
    /// Each memory that stays short, the machine's before the card's: what the start needs, and what there would be of it.
    pub lacks: Vec<RoomShortage>,
    /// Those that would have left, by cell ID, the longest silent first.
    pub without: Vec<String>,
}

impl Shortfall {
    /// As the group's list says it: `lacks`, `{of, needMiB, leftMiB}` for each memory, and `without`, those who would have left.
    pub fn json(&self) -> Value {
        let said = |short: &RoomShortage| {
            let (RoomShortage::Card { need, left } | RoomShortage::Ram { need, left }) = short;
            json!({"of": short.of(), "needMiB": need, "leftMiB": left.max(0.0)})
        };
        json!({"lacks": self.lacks.iter().map(said).collect::<Vec<_>>(), "without": self.without})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_grows_by_what_a_stopped_assembly_held() {
        let room = Room { card: Some(1_024.0), ram: Some(4_096.0) };
        assert_eq!(room.freed(Some(8_192.0), Some(2_048.0)), Room { card: Some(9_216.0), ram: Some(6_144.0) });
        assert_eq!(room.freed(Some(8_192.0), None), Room { card: Some(9_216.0), ram: Some(4_096.0) });
        assert_eq!(Room::default().freed(Some(8_192.0), Some(2_048.0)), Room::default());
    }

    /// A machine below its reserve leaves less than nothing: the page says 0 of it, not a figure under it.
    #[test]
    fn what_there_would_be_is_never_said_below_nothing() {
        let short = Shortfall { lacks: vec![RoomShortage::Ram { need: 8_192.0, left: -2_048.0 }], without: Vec::new() };
        assert_eq!(short.json(), json!({"lacks": [{"of": "ram", "needMiB": 8_192.0, "leftMiB": 0.0}], "without": []}));
    }
}
