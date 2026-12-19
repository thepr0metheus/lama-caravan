//! The most a cell's run held (issue #712): the machine's memory its processes took at their largest, and the most each card held for
//! them, with the moment each figure was last seen to rise. The scout that runs the cell measures it from the launch of its process,
//! says it in the run's view (`peak`), and the controller keeps the largest of the runs with the assembly. One shape for both
//! programs: what one says, the other reads by the same rule, and what the scout does with its samples and the controller with its
//! runs is one operation, `raised_by`.
//!
//! Absence is said, never drawn as a figure: a memory the scout could not read is no `ramMiB` (`null`), which is not 0, and cards it
//! could not read are no `vramMiB` at all (`null`), which is not an empty list — an empty list is a run read to hold nothing on any
//! card.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One figure of the peak and the moment it was last seen to rise, epoch seconds of the scout's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeakFigure {
    /// MiB.
    pub mib: i64,
    /// When a sample first saw this much.
    pub at: i64,
}

impl PeakFigure {
    /// The larger of two; the one that stood first where they are the same, so that the moment moves only when the figure grows.
    fn larger(self, other: Self) -> Self {
        if other.mib > self.mib { other } else { self }
    }
}

/// The most one card held for the run's processes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardPeak {
    /// The board's number of the card.
    pub card: i64,
    /// The figure.
    pub figure: PeakFigure,
}

/// The peak of a run, or of the runs of one assembly.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunPeak {
    /// The machine's memory the run's processes held at their largest; none where it could not be read.
    pub ram: Option<PeakFigure>,
    /// What each card held at its largest, in the order of the numbers, the cards that held nothing left out; none where the cards
    /// could not be read.
    pub cards: Option<Vec<CardPeak>>,
}

impl RunPeak {
    /// The most cards a peak names: a machine has a few, and a list longer than this is no machine's.
    const MOST_CARDS: usize = 16;

    /// Whether anything was read: a peak of nothing says nothing and is not kept.
    pub fn is_read(&self) -> bool {
        self.ram.is_some() || self.cards.is_some()
    }

    /// This peak, and what `sample` saw above it: each figure the larger of the two with its own moment, the moment moving only where
    /// the figure grew. A figure only one of them read is that figure; a card only one of them names is that card.
    pub fn raised_by(&self, sample: &Self) -> Self {
        let ram = match (self.ram, sample.ram) {
            (Some(held), Some(seen)) => Some(held.larger(seen)),
            (held, seen) => held.or(seen),
        };
        let cards = match (&self.cards, &sample.cards) {
            (Some(held), Some(seen)) => {
                let mut all: BTreeMap<i64, PeakFigure> = held.iter().map(|card| (card.card, card.figure)).collect();
                for card in seen {
                    all.entry(card.card).and_modify(|held| *held = held.larger(card.figure)).or_insert(card.figure);
                }
                Some(all.into_iter().map(|(card, figure)| CardPeak { card, figure }).collect())
            }
            (held, seen) => held.clone().or_else(|| seen.clone()),
        };
        Self { ram, cards }
    }

    /// The peak as both programs say it: `{ramMiB, ramAt, vramMiB: [{card, mib, at}] | null}`.
    pub fn json(&self) -> Value {
        let cards = self.cards.as_ref().map(|cards| {
            cards
                .iter()
                .map(|card| json!({"card": card.card, "mib": card.figure.mib, "at": card.figure.at}))
                .collect::<Vec<Value>>()
        });
        json!({
            "ramMiB": self.ram.map(|ram| ram.mib),
            "ramAt": self.ram.map(|ram| ram.at),
            "vramMiB": cards,
        })
    }

    /// A peak as another program said it; `None` for what is no peak: a figure that is no count, a memory without its moment (or a
    /// moment without its memory), a list of cards that does not read. A list that does not read is not taken in part: half a reading
    /// of the cards would draw the other half as empty.
    pub fn read(said: &Value) -> Option<Self> {
        if !said.is_object() {
            return None;
        }
        let ram = match (said.get("ramMiB"), said.get("ramAt")) {
            (None | Some(Value::Null), None | Some(Value::Null)) => None,
            (Some(mib), Some(at)) => Some(Self::figure(mib, at)?),
            _ => return None,
        };
        let cards = match said.get("vramMiB") {
            None | Some(Value::Null) => None,
            Some(Value::Array(cards)) if cards.len() <= Self::MOST_CARDS => Some(Self::cards(cards)?),
            Some(_) => return None,
        };
        Some(Self { ram, cards })
    }

    fn cards(cards: &[Value]) -> Option<Vec<CardPeak>> {
        let mut read: Vec<CardPeak> = cards
            .iter()
            .map(|card| {
                Some(CardPeak { card: Self::count(card.get("card")?)?, figure: Self::figure(card.get("mib")?, card.get("at")?)? })
            })
            .collect::<Option<_>>()?;
        read.sort_unstable_by_key(|card| card.card);
        let before = read.len();
        read.dedup_by_key(|card| card.card);
        (read.len() == before).then_some(read)
    }

    fn figure(mib: &Value, at: &Value) -> Option<PeakFigure> {
        Some(PeakFigure { mib: Self::count(mib)?, at: Self::count(at)? })
    }

    fn count(figure: &Value) -> Option<i64> {
        figure.as_i64().filter(|count| *count >= 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figure(mib: i64, at: i64) -> PeakFigure {
        PeakFigure { mib, at }
    }

    fn card(card: i64, mib: i64, at: i64) -> CardPeak {
        CardPeak { card, figure: figure(mib, at) }
    }

    fn peak(ram: Option<(i64, i64)>, cards: Option<Vec<CardPeak>>) -> RunPeak {
        RunPeak { ram: ram.map(|(mib, at)| figure(mib, at)), cards }
    }

    #[test]
    fn a_peak_reads_as_it_is_said() {
        let run = peak(Some((45_440, 1_795_000_100)), Some(vec![card(0, 22_630, 1_795_000_050), card(1, 8_000, 1_795_000_100)]));
        assert_eq!(
            run.json(),
            json!({"ramMiB": 45_440, "ramAt": 1_795_000_100,
                "vramMiB": [{"card": 0, "mib": 22_630, "at": 1_795_000_050}, {"card": 1, "mib": 8_000, "at": 1_795_000_100}]})
        );
        assert_eq!(RunPeak::read(&run.json()), Some(run.clone()));
        let unread = RunPeak::default();
        assert_eq!(unread.json(), json!({"ramMiB": null, "ramAt": null, "vramMiB": null}), "what was not read is said as none");
        assert_eq!(RunPeak::read(&unread.json()), Some(unread), "and read as none");
        let empty = peak(Some((1, 2)), Some(Vec::new()));
        assert_eq!(
            RunPeak::read(&empty.json()).and_then(|back| back.cards),
            Some(Vec::new()),
            "negative: read and empty is a run that held nothing on any card, not a reading that did not come"
        );
        assert_eq!(
            RunPeak::read(&json!({"vramMiB": [{"card": 1, "mib": 5, "at": 1}, {"card": 0, "mib": 6, "at": 2}]})).unwrap().cards,
            Some(vec![card(0, 6, 2), card(1, 5, 1)]),
            "the cards come in the order of their numbers"
        );
    }

    #[test]
    fn what_is_no_peak_is_not_read_as_one() {
        for (said, why) in [
            (json!({"ramMiB": 5}), "a memory with no moment"),
            (json!({"ramAt": 5}), "a moment with no memory"),
            (json!({"ramMiB": -4, "ramAt": 5}), "a memory below nothing"),
            (json!({"ramMiB": 2.5, "ramAt": 5}), "a memory that is no count"),
            (json!({"ramMiB": "2", "ramAt": 5}), "a memory that is text"),
            (json!({"ramMiB": 2, "ramAt": -5}), "a moment before the epoch"),
            (json!({"vramMiB": {"0": 1}}), "cards that are no list"),
            (json!({"vramMiB": [{"card": 0, "mib": 1}]}), "a card with no moment"),
            (json!({"vramMiB": [{"card": 0, "at": 1}]}), "a card of no figure"),
            (json!({"vramMiB": [{"card": 0, "mib": 1, "at": 1}, {"card": 0, "mib": 2, "at": 2}]}), "one card twice"),
            (json!("peak"), "no object"),
        ] {
            assert_eq!(RunPeak::read(&said), None, "negative: {why}");
        }
        let many: Vec<Value> = (0..17).map(|card| json!({"card": card, "mib": 1, "at": 1})).collect();
        assert_eq!(RunPeak::read(&json!({"vramMiB": many})), None, "negative: no machine's list of cards");
    }

    #[test]
    fn a_peak_only_rises_and_its_moment_moves_with_the_figure() {
        let held = peak(Some((40_000, 100)), Some(vec![card(0, 20_000, 100)]));
        let lower = peak(Some((30_000, 200)), Some(vec![card(0, 10_000, 200)]));
        assert_eq!(held.raised_by(&lower), held, "negative: a smaller sample lowers nothing and moves no moment");
        let same = peak(Some((40_000, 300)), Some(vec![card(0, 20_000, 300)]));
        assert_eq!(held.raised_by(&same), held, "negative: the same figure again keeps the moment it was first seen");
        let higher = peak(Some((41_000, 400)), Some(vec![card(0, 21_000, 400)]));
        assert_eq!(held.raised_by(&higher), higher, "a larger sample takes both the figure and its moment");
        let mixed = peak(Some((39_000, 500)), Some(vec![card(0, 22_000, 500)]));
        assert_eq!(
            held.raised_by(&mixed),
            peak(Some((40_000, 100)), Some(vec![card(0, 22_000, 500)])),
            "each figure by itself: the memory stays, the card rises"
        );
    }

    #[test]
    fn what_one_did_not_read_is_what_the_other_read() {
        let held = peak(Some((40_000, 100)), Some(vec![card(0, 20_000, 100)]));
        let blind = RunPeak::default();
        assert_eq!(held.raised_by(&blind), held, "negative: a sample that read nothing takes nothing away");
        assert_eq!(blind.raised_by(&held), held, "the first reading is the peak");
        assert!(!blind.is_read() && held.is_read());
        let ram_only = peak(Some((10, 1)), None);
        assert_eq!(held.raised_by(&ram_only).cards, held.cards, "negative: cards not read now are not cards that held nothing");
        let held_nothing = peak(None, Some(Vec::new()));
        assert!(held_nothing.is_read(), "an empty list is a reading");
        let other_cards = peak(None, Some(vec![card(1, 7_000, 9)]));
        assert_eq!(
            held.raised_by(&other_cards).cards,
            Some(vec![card(0, 20_000, 100), card(1, 7_000, 9)]),
            "a card only the sample names is added, the one only the peak names stays"
        );
    }
}
