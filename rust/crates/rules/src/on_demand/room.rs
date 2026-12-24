//! The memory of a card and of its machine as a start of an on-demand group is weighed against it (issues #468 and #755): what there is, what
//! is too little, and what a stop gives back. Either figure may be unknown, and then it says nothing.

use super::{ShareFacts, YieldWhy};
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
        /// What the last run held, or what it takes at work (`SharedRoom::short_at_work`).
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

    /// `{of, needMiB, leftMiB}`: never less than nothing is left.
    pub fn json(&self) -> Value {
        let (Self::Card { need, left } | Self::Ram { need, left }) = self;
        json!({"of": self.of(), "needMiB": need, "leftMiB": left.max(0.0)})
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
        json!({"lacks": self.lacks.iter().map(RoomShortage::json).collect::<Vec<_>>(), "without": self.without})
    }
}

/// The room of a card for one more beside those that stay on it (issue #761). A model takes more of its card as it answers than as it starts: two that stood
/// side by side by what their starts took fell in turn for want of memory. So beside somebody one needs room twice: for its start, by what is free now, and
/// with all of them at work. Alone on the card it needs the first only: what a model takes at work refuses nobody.
#[derive(Debug, Clone, Copy)]
pub struct SharedRoom {
    now: Room,
    /// What of the card is left once each of them has grown to what it takes at work.
    at_work: Option<f64>,
    /// How many of them are in the way: hold something of the card, or may, or come to at work.
    others: usize,
}

impl SharedRoom {
    /// `now` free beside those of `staying`.
    pub fn of<'a>(now: Room, staying: impl IntoIterator<Item = &'a ShareFacts>) -> Self {
        staying.into_iter().fold(Self { now, at_work: now.card, others: 0 }, |room, on| Self {
            at_work: room.at_work.map(|left| left - on.grows()),
            others: room.others + usize::from(on.in_the_way()),
            ..room
        })
    }

    /// Whether `next` has room there. Where nobody knows what its start takes of the card, nothing says it fits beside anybody.
    pub fn takes(&self, next: &ShareFacts) -> bool {
        let known = self.others == 0 || next.card_mib.is_some();
        known && self.now.shortage(next.start()).is_none() && self.short_at_work(next).is_none()
    }

    /// What `next` takes of the card at work and what the others leave of it then, where that is too little. Beside nobody it never is, and one that
    /// takes nothing of the card is in nobody's way.
    pub fn short_at_work(&self, next: &ShareFacts) -> Option<RoomShortage> {
        let (left, need) = self.at_work.zip(next.work_mib)?;
        (self.others > 0 && need > 0.0 && left < need).then_some(RoomShortage::Card { need, left })
    }

    /// Why somebody leaves for `next`, which has no room there: its start finds too little memory, or it would start, and they would not fit at work.
    pub fn why(&self, next: &ShareFacts) -> YieldWhy {
        let starts = self.now.shortage(next.start()).is_none();
        if starts && self.short_at_work(next).is_some() { YieldWhy::AtWork } else { YieldWhy::NoRoom }
    }

    /// The room once so much is given back.
    pub(super) fn with(self, back: GivenBack) -> Self {
        Self {
            now: self.now.freed(Some(back.card), Some(back.ram)),
            at_work: self.at_work.map(|left| left + back.at_work),
            others: self.others.saturating_sub(back.others),
        }
    }
}

/// What residents give back when they stop, MiB: of the card, of the machine, of the card with everybody at work; and how many of them were in the way.
#[derive(Debug, Clone, Copy)]
pub(super) struct GivenBack {
    card: f64,
    ram: f64,
    at_work: f64,
    others: usize,
}

impl GivenBack {
    /// What `on` gives back.
    pub(super) fn of(on: &ShareFacts) -> Self {
        // absent-ok: an amount nobody knows adds nothing known to the room.
        let (card, ram) = (on.card_mib.unwrap_or(0.0), on.ram_mib.unwrap_or(0.0));
        Self { card, ram, at_work: card + on.grows(), others: usize::from(on.in_the_way()) }
    }

    /// The most that `count` of `residents` give back, each figure by itself: no so many of them give more of any.
    pub(super) fn most<'a>(residents: impl Iterator<Item = &'a ShareFacts>, count: usize) -> Self {
        let all: Vec<Self> = residents.map(Self::of).collect();
        let most = |figure: fn(&Self) -> f64| {
            let mut figures: Vec<f64> = all.iter().map(figure).collect();
            figures.sort_by(|a, b| b.total_cmp(a));
            figures.into_iter().take(count).sum()
        };
        let others = all.iter().map(|one| one.others).sum::<usize>().min(count);
        Self { card: most(|one| one.card), ram: most(|one| one.ram), at_work: most(|one| one.at_work), others }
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
