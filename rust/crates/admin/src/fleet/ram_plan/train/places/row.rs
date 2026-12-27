//! One place of a machine for one build: what the build takes there by its engine's own rule, what is left, and whether a start there would
//! go. The figures are the train's (its lanes, its need), the word «would go» is the start's gate (`Train::room_word`).

use super::super::*;
use crate::domain::aliases::Destination;
use rules::ShareRoom;

/// How a build stands at one place: the word the page draws its row by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fit {
    /// It fits there whole.
    Whole,
    /// A part of it goes to the machine's memory, which has the room.
    Spills,
    /// It lies in the machine's memory whole, and the processor computes it.
    Processor,
    /// The machine's memory is short of what it needs there.
    RamShort,
    /// The card is short of it.
    CardShort,
    /// Nobody knows what it takes: its first start shows.
    Unsized,
    /// Its engine or its group does not let it there.
    Never,
    /// It runs there now.
    Runs,
}

impl Fit {
    fn word(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Spills => "spills",
            Self::Processor => "processor",
            Self::RamShort => "ramShort",
            Self::CardShort => "cardShort",
            Self::Unsized => "unsized",
            Self::Never => "never",
            Self::Runs => "runs",
        }
    }
}

/// What a build takes of a card, as far as its engine's own rule says it, in MiB.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Takes {
    /// The layers, the cache and what is put beside them, `over` of it past the card. `yields`: its engine puts that in the machine's memory,
    /// unless it was told how much goes where.
    Layers { all: f64, over: f64, yields: bool },
    /// All that is free but what it leaves itself (`leaves`), and no less than `least`.
    Rest { least: f64, leaves: f64 },
    /// This much, whatever is free.
    Fixed(f64),
    /// What its last runs held at the most, and the same with a margin (`PeakWarning`): a warning, never a refusal (#712).
    Peak { most: f64, need: f64 },
}

/// The row of one place, in MiB.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    pub(super) at: Destination,
    pub(super) fit: Fit,
    /// Whether a start there would go, as far as the machine's last report says: the page closes its buttons by this word alone.
    pub(super) starts: bool,
    /// Whether the figures are of its past runs, and not of its engine's rule.
    pub(super) by_peak: bool,
    /// What it takes there.
    pub(super) takes: Option<f64>,
    /// What is left there beside it.
    pub(super) leaves: Option<f64>,
    /// What does not go on the card and lies in the machine's memory.
    pub(super) spills: Option<f64>,
    /// What it keeps in the machine's memory by its engine's design or its settings, beside a card.
    pub(super) ram: Option<f64>,
    /// Where it is short: what it needs, and how much is missing.
    pub(super) need: Option<f64>,
    pub(super) short: Option<f64>,
    /// The share of the card its engine takes whatever its model, in per cent, and what the files of that model weigh.
    pub(super) percent: Option<f64>,
    pub(super) model: Option<f64>,
    /// How much more the place could give it: what the best of the places is chosen by, and no figure of the answer.
    pub(super) spare: f64,
    /// What the place had free as the row was weighed; none where nobody weighed it.
    pub(super) free: Option<f64>,
    /// Why it does not go there: `{error, key?, params?}`.
    pub(super) refusal: Option<Value>,
}

impl Row {
    /// A place nothing is known of but whether a start there goes.
    pub(super) fn bare(at: Destination, fit: Fit, starts: bool) -> Self {
        Self {
            at,
            fit,
            starts,
            by_peak: false,
            takes: None,
            leaves: None,
            spills: None,
            ram: None,
            need: None,
            short: None,
            percent: None,
            model: None,
            spare: 0.,
            free: None,
            refusal: None,
        }
    }

    /// A place the build cannot take.
    pub(super) fn never(at: Destination, why: &AppError) -> Self {
        Self { refusal: Some(why.answer()), ..Self::bare(at, Fit::Never, false) }
    }

    /// The whole of the build as it would stand there; none where nobody knows it.
    pub(super) fn size(&self) -> Option<f64> {
        // absent-ok: a part nobody spoke of is no part of it.
        self.takes.map(|takes| takes + self.spills.unwrap_or(0.) + self.ram.unwrap_or(0.))
    }

    /// Its fields of the answer. The memory of the place itself is the caller's to say.
    pub(super) fn json(&self) -> Value {
        let mib = |said: Option<f64>| said.map(|mib| mib.round() as i64);
        json!({"fit": self.fit.word(), "starts": self.starts, "byPeak": self.by_peak, "sizeMiB": mib(self.size()),
            "takesMiB": mib(self.takes), "leavesMiB": mib(self.leaves), "spillsMiB": mib(self.spills), "ramMiB": mib(self.ram),
            "needMiB": mib(self.need), "shortMiB": mib(self.short), "percent": mib(self.percent), "modelMiB": mib(self.model),
            "refusal": self.refusal})
    }

    /// Short of `need` by `short`, on the card or in the memory.
    fn short_of(self, fit: Fit, need: f64, short: f64) -> Self {
        Self { fit, need: Some(need), short: Some(short), ..self }
    }

    /// The same row under the word of the start's gate (`start`, `Lack::json`). What the machine's memory lacks stands over what the card has room
    /// for: the whole start is refused by it. A refusal that comes before the machine is asked is no figure: the build does not go there.
    fn gated(self, start: Option<&Value>) -> Self {
        // absent-ok: a machine nobody heard from has no gate, and the question of its places is refused before (`BuildPlaces::of`).
        let Some(start) = start.filter(|start| start.is_object()) else { return self };
        let starts = start.get("starts") == Some(&Value::Bool(true));
        if let Some(why) = start.get("refusal").filter(|why| why.is_object()) {
            return Self { refusal: Some(why.clone()), ..Self::bare(self.at, Fit::Never, false) };
        }
        let gap = |key: &str| {
            Some((start.pointer(&format!("/{key}/needMiB"))?.as_f64()?, start.pointer(&format!("/{key}/shortMiB"))?.as_f64()?))
        };
        match (gap("ram"), gap("card")) {
            (Some((need, short)), _) => Self { starts, ..self.short_of(Fit::RamShort, need, short) },
            (None, Some((need, short))) => Self { starts, ..self.short_of(Fit::CardShort, need, short) },
            (None, None) => Self { starts, ..self },
        }
    }
}

/// What the preview of a placed build says, as its row reads it.
struct Said<'p>(&'p Value);

impl Said<'_> {
    fn number(&self, path: &str) -> Option<f64> {
        self.0.pointer(path).and_then(Value::as_f64)
    }

    fn lane(&self, card: u32) -> Option<&Value> {
        let lanes = self.0.pointer("/train/memory/cards").and_then(Value::as_array)?;
        lanes.iter().find(|lane| lane.get("card").and_then(Value::as_u64) == Some(u64::from(card)))
    }
}

impl Train<'_> {
    /// The row of `at` for the build as it is laid there. `plan`: its own preview. `free`: MiB free on the card once the copy the start replaces is
    /// gone. `peak`: the block of its past runs (`PeakWarning`), where its engine has no rule of its own.
    pub(super) fn row(&self, at: Destination, plan: &Value, free: Option<f64>, peak: Option<&Value>) -> Row {
        let said = Said(plan);
        let bare = Row::bare(at, Fit::Unsized, true);
        let row = match at {
            Destination::Card(card) => match (self.takes(card, &said, peak), free) {
                (Some(takes), Some(free)) => self.on_card(bare, takes, free, &said, peak),
                _ => bare,
            },
            _ => Self::in_ram(bare, &said, peak),
        };
        row.gated(plan.get("start"))
    }

    fn takes(&self, card: u32, said: &Said<'_>, peak: Option<&Value>) -> Option<Takes> {
        let runner = self.app.runners.for_config(&self.fields);
        let lane = said.lane(card);
        let of_lane = |key: &str| lane?.get(key)?.as_f64();
        if runner.row().llama_config {
            let (all, over) = (of_lane("totalBytes")? / CellRamPlan::MIB, of_lane("shortGiB")? * 1024.);
            return Some(Takes::Layers { all, over, yields: self.yields() });
        }
        let reserved = said.number("/vram/reserveMiB");
        if let Some(leaves) = runner.leaves_on_card(&self.fields) {
            let dense = of_lane("lowerBytes").map(|bytes| bytes / CellRamPlan::MIB);
            // absent-ok: an engine whose package names no least starts on whatever is free.
            return Some(Takes::Rest { least: dense.or(reserved).unwrap_or(0.), leaves });
        }
        reserved.map(Takes::Fixed).or_else(|| {
            let rows = peak?.get("cards")?.as_array()?;
            let row = rows.iter().find(|row| row.get("card").and_then(Value::as_u64) == Some(u64::from(card)))?;
            Some(Takes::Peak { most: row.get("mib")?.as_f64()?, need: row.get("needMiB")?.as_f64()? })
        })
    }

    fn on_card(&self, bare: Row, takes: Takes, free: f64, said: &Said<'_>, peak: Option<&Value>) -> Row {
        // What it keeps in the machine's memory by design: the experts of a pack, the weights a share leaves there.
        let kept = said.number("/needVsBound/needMiB").filter(|_| said.number("/ram/reserveMiB").is_some());
        let whole = |takes: f64, ram: Option<f64>| Row {
            fit: Fit::Whole,
            takes: Some(takes),
            leaves: Some(free - takes),
            ram: ram.filter(|mib| *mib > 0.),
            spare: free - takes,
            ..bare.clone()
        };
        match takes {
            Takes::Layers { all, over, yields } => {
                let by_hand = said.number("/train/memory/ramWeightsBytes").map(|bytes| bytes / CellRamPlan::MIB);
                if over <= 0. {
                    return whole(all, by_hand);
                }
                let row = Row { takes: Some(all - over), ram: by_hand.filter(|mib| *mib > 0.), ..bare };
                if yields { Row { fit: Fit::Spills, spills: Some(over), ..row } } else { row.short_of(Fit::CardShort, all, over) }
            }
            Takes::Rest { least, .. } if least > free => bare.short_of(Fit::CardShort, least, least - free),
            Takes::Rest { least, leaves } => Row { spare: free - least, ..whole((free - leaves).max(0.), kept) },
            Takes::Fixed(mib) => {
                let row = self.of_share(whole(mib, kept), mib);
                if mib > free {
                    return Row { leaves: None, ..row }.short_of(Fit::CardShort, mib, mib - free);
                }
                match self.share_room().filter(ShareRoom::is_over) {
                    // The card has room for the share and the share has none for the model: its engine says so itself, minutes into the start.
                    Some(room) => {
                        let need = room.needs() * 1024.;
                        Row { leaves: None, ..row }.short_of(Fit::CardShort, need, need - room.budget * 1024.)
                    }
                    None => row,
                }
            }
            Takes::Peak { most, need } => {
                let in_ram = |key: &str| peak?.get("ram")?.get(key)?.as_f64();
                let row = Row { by_peak: true, ..whole(most, in_ram("mib")) };
                match (in_ram("needMiB"), in_ram("boundMiB")) {
                    _ if need > free => Row { leaves: None, ..row }.short_of(Fit::CardShort, need, need - free),
                    (Some(need), Some(bound)) if need > bound => row.short_of(Fit::RamShort, need, need - bound),
                    _ => row,
                }
            }
        }
    }

    /// `row` of an engine that takes a share of its card, `mib` of it, whatever its model: the share, what the model itself weighs, and the weights it
    /// leaves in the machine's memory, which are no design of its engine but what did not go into the share. The row of any other engine as it is.
    fn of_share(&self, row: Row, mib: f64) -> Row {
        let Destination::Card(card) = row.at else { return row };
        let rule = self.app.runners.for_config(&self.fields).row().memory.rule();
        if !matches!(rule, Some(crate::domain::runner::MemoryRule::Share(_))) {
            return row;
        }
        let total = self.gpu(card).and_then(|gpu| gpu.get("memoryTotalMiB")).and_then(Coerce::float).filter(|total| *total > 0.);
        let fit = if row.ram.is_some() { Fit::Spills } else { row.fit };
        let model = self.checkpoint_bytes().map(|bytes| bytes as f64 / CellRamPlan::MIB);
        Row { fit, percent: total.map(|total| mib / total * 100.), model, spills: row.ram, ram: None, ..row }
    }

    /// The build in the machine's memory whole. An engine with no rule of its own is weighed there by all that its last runs held, on a card and
    /// beside it.
    fn in_ram(bare: Row, said: &Said<'_>, peak: Option<&Value>) -> Row {
        let figure = |key: &str| said.number(&format!("/needVsBound/{key}"));
        let by_rule = || Some((figure("needMiB")?, figure("needMiB")? + figure("roomMiB")?, figure("boundMiB")?));
        let by_peak = || {
            let ram = peak?.get("ram")?;
            let cards = peak?.get("cards").and_then(Value::as_array).into_iter().flatten();
            let most = cards.filter_map(|row| row.get("mib")?.as_i64()).sum::<i64>() + ram.get("mib")?.as_i64()?;
            Some((most as f64, super::super::super::peak::PeakWarning::needed(most) as f64, ram.get("boundMiB")?.as_f64()?))
        };
        let ruled = by_rule();
        let is_ruled = ruled.is_some();
        let Some((takes, need, bound)) = ruled.or_else(by_peak) else { return bare };
        let row = Row { fit: Fit::Processor, takes: Some(takes), by_peak: !is_ruled, ..bare };
        if need > bound { row.short_of(Fit::RamShort, need, need - bound) } else { Row { leaves: Some(bound - takes), ..row } }
    }
}
