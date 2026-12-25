//! Which card an assembly of an on-demand group runs on (issue #317, the owner's decisions of 2026-11-30). The cards of a group are the
//! cards of its machine marked for on-demand models. An assembly goes on the
//! card of its last run where that card is free and it fits there, else on the smallest free card of the group it fits — by what its last
//! run held of its card. Not moved, and so only on the card its settings name: an assembly whose last run was not measured as it stands,
//! one whose settings land on several cards or on none, one whose runner a pin does not move (vLLM, Strata · DeepSeek: `Runner::on_card`).
//! The first of them, where the group does not hold that card, goes back on the one the group put it on last (#760): a new engine version makes
//! every measurement another's, and a model that answered on the group's card goes on answering there.
//! A model of NVFP4 goes only on a card of the RTX 50 series, which alone computes it. What the machine's memory allows is the start's own
//! check (`swap.rs`, the reserve of issue #316): it is one memory for every card.
//!
//! The rule is `Mover::fit`, over values, card by card (issue #356): `Mover::choose` and the refusal of a start go by it, and the group's
//! list says it in each assembly's row (`CardFit::json`). Reading a mover off the document is `GroupRules::mover`. Why one is not moved
//! is `Fixed`, a code the page says in its six languages and the words a refusal carries (issue #375): an assembly never measured says
//! «not measured», never «fits».
use super::OnDemandGroups;
use super::admission::GroupRules;
use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::server_cells::RunMeasure;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// One card of a machine, as its last report said it.
#[derive(Debug, Clone, PartialEq)]
pub struct CardRoom {
    /// Its number on the board.
    pub card: u32,
    /// Its name, as `nvidia-smi` says it.
    pub name: String,
    /// Its memory, MiB; none where the report did not say it.
    pub total_mib: Option<f64>,
    /// What the last report left free, MiB; none where the report did not say it.
    pub free_mib: Option<f64>,
}

impl CardRoom {
    /// The names of the cards that compute NVFP4: the RTX 50 series, Blackwell. A part of the name, as `nvidia-smi` writes it.
    const FP4_CARDS: [&'static str; 1] = ["GeForce RTX 50"];

    /// The cards machine `record`'s last report names, by their numbers.
    pub fn of_record(record: &Value) -> Vec<Self> {
        let gpus = record.get("gpus").and_then(Value::as_array).into_iter().flatten();
        let mut rooms: Vec<Self> = gpus
            .filter(|gpu| gpu.get("available") != Some(&Value::Bool(false)))
            .filter_map(|gpu| {
                let card = Coerce::strip(&Coerce::str_of(gpu.get("index"))).parse::<u32>().ok()?;
                let total_mib = gpu.get("memoryTotalMiB").and_then(Coerce::float).filter(|total| *total > 0.0);
                let free_mib = gpu.get("memoryFreeMiB").and_then(Coerce::float);
                Some(Self { card, name: Coerce::text(gpu.get("name")), total_mib, free_mib })
            })
            .collect();
        rooms.sort_by_key(|room| room.card);
        rooms.dedup_by_key(|room| room.card);
        rooms
    }

    fn computes_fp4(&self) -> bool {
        Self::FP4_CARDS.iter().any(|name| self.name.contains(name))
    }
}

/// Why an assembly is not moved off the card of its settings (issue #375): the group puts it there, whatever its size, and no figure
/// says whether it fits. A code for the page, which says it in its six languages; words for the refusal of its start, which carries them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fixed {
    /// Its settings land on several cards, on none, or do not say.
    Cards,
    /// Its runner, by its id, is not moved by a pin (vLLM, Strata · DeepSeek: `Runner::on_card`).
    Runner(String),
    /// Its last run was not measured as it stands: never, or before its settings or its machine changed.
    Unmeasured,
    /// Its last run was measured, and did not say what it held of one card.
    Unsaid,
}

impl Fixed {
    /// The code the group's list says (`cardFit.fixedReason`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cards => "cards",
            Self::Runner(_) => "runner",
            Self::Unmeasured => "unmeasured",
            Self::Unsaid => "unsaid",
        }
    }

    /// The words the list says (`cardFit.fixed`), and a refusal of its start carries.
    pub fn words(&self) -> String {
        match self {
            Self::Cards => "its settings land on several cards, on none, or do not say".to_string(),
            Self::Runner(id) => format!("its runner, {id}, is not moved by a pin"),
            Self::Unmeasured => "its last run was not measured as it stands".to_string(),
            Self::Unsaid => "its last run did not say what it held of one card".to_string(),
        }
    }
}

/// What the card of one assembly is chosen by.
#[derive(Debug, Clone, PartialEq)]
pub struct Mover {
    /// Both physical boards required by a single start, in model order.
    pub pair: Option<[u32; 2]>,
    /// Its cell's id.
    pub cell: String,
    /// The one card its settings land on; none where they land on several, on none, or do not say.
    pub set_card: Option<u32>,
    /// The one card its group put it on last (`OnDemandGroups::put_card`).
    pub put_card: Option<u32>,
    /// Why it is not moved off `set_card`; none for one that is.
    pub fixed: Option<Fixed>,
    /// What its last run held of its card, MiB: 0 for a run found on no card, where the cards were read.
    pub card_mib: Option<f64>,
    /// The card of its last run.
    pub last_card: Option<u32>,
    /// Whether its model is of NVFP4.
    pub fp4: bool,
    /// Confirmed pair of the installed pack adapter, absent on other runners.
    pack_supported: Option<bool>,
}

/// Where an assembly goes now.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    /// On this free card.
    On(u32),
    /// Only cards another assembly holds now take it: these, by their numbers. It waits for one of them.
    Busy(Vec<u32>),
    /// No card of the group takes it, in words.
    Refused(String),
}

/// Why a card of the group does not take an assembly (issue #356): one reason a card, with its figures, which the page says in its six
/// languages.
#[derive(Debug, Clone, PartialEq)]
pub enum CardMiss {
    /// The assembly is not moved, and the card of its settings is another (none where its settings name no one card).
    Settings(Option<u32>),
    /// Its machine's report does not name the card.
    Unreported,
    /// Its machine did not say how much memory the card has.
    Unsized,
    /// The card has less memory, MiB, than the assembly needs.
    Small(f64),
    /// The model is of NVFP4, and the card, by its name, is of no RTX 50.
    Fp4(String),
}

impl CardMiss {
    /// `{card, reason, …its figures}`.
    fn json(&self, card: u32) -> Value {
        match self {
            Self::Settings(set) => json!({"card": card, "reason": "settings", "setCard": set}),
            Self::Unreported => json!({"card": card, "reason": "unreported"}),
            Self::Unsized => json!({"card": card, "reason": "unsized"}),
            Self::Small(total) => json!({"card": card, "reason": "small", "totalMiB": total}),
            Self::Fp4(name) => json!({"card": card, "reason": "fp4", "name": name}),
        }
    }

    /// The card in the words of a refusal.
    fn words(&self, card: u32) -> String {
        match self {
            Self::Small(total) => format!("GPU {card} {:.1} GiB", total / 1024.0),
            Self::Unsized => format!("GPU {card} of a size its machine did not say"),
            Self::Unreported => format!("GPU {card} its machine's report does not name"),
            Self::Settings(_) | Self::Fp4(_) => format!("GPU {card}"),
        }
    }
}

/// Which cards of the group take one assembly, and why the others do not (issue #356): the rule `Mover::choose` and the start's refusal
/// go by, laid out card by card. It is read off the group's cards, the machine's cards and the assembly's last run — each kept in the
/// admin document —, and so it is said the same after a restart of the controller, before the machine's next report; nothing of it is
/// kept apart.
#[derive(Debug, Clone, PartialEq)]
pub struct CardFit {
    /// Its cell's id.
    cell: String,
    /// Why it is not moved off the card of its settings; none for one moved by its last run.
    fixed: Option<Fixed>,
    /// The card of its settings, for one not moved.
    set_card: Option<u32>,
    /// What it needs of a card, MiB: what its last run held; none for one not moved, which no figure decides.
    need_mib: Option<f64>,
    /// The cards that take it, in the order it goes on them as they free: the card of its last run, then the smallest — the least
    /// memory, then the lowest number —, the big cards left to the big models.
    takes: Vec<u32>,
    /// The other cards of the group, each with why it does not take it, in the group's order.
    misses: Vec<(u32, CardMiss)>,
    /// The cards of the group, in its order.
    group: Vec<u32>,
    /// Whether its model is of NVFP4.
    fp4: bool,
}

impl CardFit {
    /// Only these cards failed the pair check. Never name its usable member in the translated refusal.
    pub(super) fn missed_cards(&self) -> String {
        OnDemandGroup::words_of(&self.misses.iter().map(|(card, _)| *card).collect::<Vec<_>>())
    }

    /// The refusal in words where no card of the group takes it; none where one does.
    pub fn refusal(&self) -> Option<String> {
        if !self.takes.is_empty() {
            return None;
        }
        let cell = &self.cell;
        if self.group.len() == 2 && self.fixed == Some(Fixed::Cards) && !self.misses.is_empty() {
            let names = self.misses.iter().map(|(card, why)| why.words(*card)).collect::<Vec<_>>().join(", ");
            return Some(format!("{cell} needs a compatible pair: {names} unavailable or incompatible"));
        }
        if let Some(fixed) = &self.fixed {
            let why = fixed.words();
            return Some(match self.set_card {
                Some(card) => format!(
                    "{cell} runs on GPU {card} by its settings, which is no card of the group ({}), and is not moved: {why}",
                    OnDemandGroup::words_of(&self.group)
                ),
                None => format!("{cell} is not moved, and its settings name no one card of the group: {why}"),
            });
        }
        let cards: Vec<String> = self.misses.iter().map(|(card, miss)| miss.words(*card)).collect();
        let fp4 = if self.fp4 { ", and NVFP4 computes only on a card of the RTX 50 series" } else { "" };
        // absent-ok: `need_mib` is none only for one not moved, said above.
        let need = self.need_mib.unwrap_or_default();
        Some(format!(
            "{cell} needs {:.1} GiB of a card as its last run held, and no card of the group takes it: {}{fp4}",
            need / 1024.0,
            cards.join(", ")
        ))
    }

    /// As `GET /api/on-demand/groups` says it in the assembly's row: `{by, fixed, fixedReason, needMiB, takes, refused, words}` — `by`
    /// `lastRun` or `settings`, and for `settings` why in words and as a code (`Fixed`); `takes` an empty list where no card does, and
    /// `words` then the refusal; always said for an assembly the group keeps.
    pub fn json(&self) -> Value {
        let by = if self.fixed.is_some() { "settings" } else { "lastRun" };
        let refused: Vec<Value> = self.misses.iter().map(|(card, miss)| miss.json(*card)).collect();
        let (fixed, reason) = (self.fixed.as_ref().map(Fixed::words), self.fixed.as_ref().map(Fixed::code));
        json!({"by": by, "fixed": fixed, "fixedReason": reason, "needMiB": self.need_mib, "takes": self.takes, "refused": refused,
            "words": self.refusal()})
    }
}

impl Mover {
    /// The card of the group one that is not moved goes on: the card of its settings; where the group does not hold that one and the assembly is only not
    /// measured as it stands, the card the group put it on last (#760).
    fn unmoved_on(&self, fixed: &Fixed, group_cards: &[u32]) -> Option<u32> {
        let held = |card: &u32| group_cards.contains(card);
        let put = self.put_card.filter(|_| *fixed == Fixed::Unmeasured);
        self.set_card.filter(held).or(put.filter(held))
    }

    /// Each card of the group, of `rooms`, taken or not: one card alone for one that is not moved (`unmoved_on`); else every card of the
    /// group its machine names, of a said size its last run's card memory fits, of the RTX 50 series for NVFP4.
    pub fn fit(&self, rooms: &[CardRoom], group_cards: &[u32]) -> CardFit {
        let mut fit = CardFit {
            cell: self.cell.clone(),
            fixed: self.fixed.clone(),
            set_card: self.set_card,
            need_mib: None,
            takes: Vec::new(),
            misses: Vec::new(),
            group: group_cards.to_vec(),
            fp4: self.fp4,
        };
        if let Some(pair) = self.pair {
            for card in pair {
                match rooms.iter().find(|r| r.card == card && group_cards.contains(&card)) {
                    None => fit.misses.push((card, CardMiss::Unreported)),
                    Some(_) if self.pack_supported == Some(false) => fit.misses.push((card, CardMiss::Settings(self.set_card))),
                    Some(r) if self.pack_supported.is_none() && self.fp4 && !r.computes_fp4() => {
                        fit.misses.push((card, CardMiss::Fp4(r.name.clone())))
                    }
                    Some(_) => fit.takes.push(card),
                }
            }
            if !fit.misses.is_empty() {
                fit.takes.clear();
            }
            return fit;
        }
        if let Some(fixed) = &self.fixed {
            let goes = self.unmoved_on(fixed, group_cards);
            let others = group_cards.iter().filter(|card| goes != Some(**card));
            fit.misses = others.map(|card| (*card, CardMiss::Settings(self.set_card))).collect();
            fit.takes = goes.into_iter().collect();
            return fit;
        }
        // absent-ok: `fixed` is none only where the last run said what it held (`GroupRules::mover`).
        let need = self.card_mib.unwrap_or_default();
        fit.need_mib = Some(need);
        let mut takes: Vec<(u32, f64)> = Vec::new();
        for card in group_cards {
            let Some(room) = rooms.iter().find(|room| room.card == *card) else {
                fit.misses.push((*card, CardMiss::Unreported));
                continue;
            };
            match room.total_mib {
                None => fit.misses.push((*card, CardMiss::Unsized)),
                Some(total) if need > total => fit.misses.push((*card, CardMiss::Small(total))),
                Some(_) if self.fp4 && !room.computes_fp4() => fit.misses.push((*card, CardMiss::Fp4(room.name.clone()))),
                Some(total) => takes.push((*card, total)),
            }
        }
        let first = |card: &u32| Some(*card) != self.last_card;
        takes.sort_by(|left, right| {
            first(&left.0).cmp(&first(&right.0)).then(left.1.total_cmp(&right.1)).then(left.0.cmp(&right.0))
        });
        fit.takes = takes.into_iter().map(|(card, _)| card).collect();
        fit
    }

    /// The card it goes on now, of the `free` cards of the group: the first of `fit`'s cards that is free. `Busy` where only cards
    /// another assembly holds now take it, by their numbers; the refusal in words where none of the group does.
    pub fn choose(&self, rooms: &[CardRoom], group_cards: &[u32], free: &BTreeSet<u32>) -> Choice {
        let fit = self.fit(rooms, group_cards);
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

impl GroupRules<'_, '_> {
    /// The mover of the assembly `cell` of `slot`, on a machine of `machine` cards; `last_run` what its last run took (`RunMeasure::of`).
    pub(super) fn mover(&self, cell: &str, slot: &Value, machine: &[u32], last_run: &Value) -> Mover {
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        let runner = self.app.runners.for_config(&config);
        // absent-ok: neither an unnamed device nor the CPU has a board the group can reserve.
        let cards = self.placed(slot).on(machine).unwrap_or_default();
        let pair = match cards.as_slice() {
            [a, b] => Some([*a, *b]),
            _ => None,
        };
        let set_card = cards.first().copied().filter(|_| cards.len() <= 2);
        let measured = last_run.get("state").and_then(Value::as_str) == Some("measured");
        let row = |row: &Value| {
            let card = row.get("card").and_then(Value::as_u64).and_then(|card| u32::try_from(card).ok());
            (card, row.get("mib").and_then(Value::as_f64))
        };
        let (last_card, card_mib) = match last_run.get("vramMiB").and_then(Value::as_array).map(Vec::as_slice) {
            Some([only]) => row(only),
            Some([]) => (None, Some(0.0)),
            Some(_) | None => (None, None),
        };
        let fixed = match set_card {
            _ if pair.is_some() => Some(Fixed::Cards),
            None => Some(Fixed::Cards),
            Some(card) if runner.on_card(&config, card).is_none() => Some(Fixed::Runner(runner.row().id.to_string())),
            Some(_) if !measured => Some(Fixed::Unmeasured),
            Some(_) if card_mib.is_none() || last_card.is_none() => Some(Fixed::Unsaid),
            Some(_) => None,
        };
        let model = format!("{} {}", crate::fleet::machine_cells::SlotModel::path(self.app, slot), self.name(cell, slot));
        let fp4 = model.to_ascii_uppercase().contains("NVFP4");
        // The model name may require an extra check. It never proves the installed build or the GPU order.
        let pack_supported = (pair.is_some() && crate::fleet::ram_plan::CellRamPlan::basalt_weighs(runner.row())).then(|| {
            self.kept.section("hosts").and_then(|h| h.get(&Coerce::text(slot.get("hostId")))).is_some_and(|host| {
                crate::fleet::ram_plan::train::Train::pack_pair_supported(self.app, self.kept.doc(), slot, &config, host)
            })
        });
        let put_card = OnDemandGroups::put_card(slot);
        Mover { pair, cell: cell.to_string(), set_card, put_card, fixed, card_mib, last_card, fp4, pack_supported }
    }
}

impl OnDemandGroups<'_> {
    /// Which cards of its group take the assembly `cell` once it is as `slot` says it, and why the others do not (`CardFit::json`): the rule its start will
    /// go by, asked before the change is written (#760). Null for one of no group.
    pub(crate) fn card_fit(app: &App, doc: &Document, fields: &AssemblyFields, cell: &str, slot: &Value) -> Value {
        let rules = GroupRules::of(app, doc);
        let Some(group) = rules.kept.group_of(cell) else {
            return Value::Null;
        };
        // absent-ok: a machine of no record names no card, and no card then takes it.
        let machine = rules.kept.machine(&group.host).unwrap_or_default();
        let record = rules.kept.section("hosts").and_then(|hosts| hosts.get(&group.host));
        let rooms = record.map_or_else(Vec::new, CardRoom::of_record);
        rules.mover(cell, slot, &machine, &RunMeasure::of(fields, slot)).fit(&rooms, group.cards()).json()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_room_reads_what_the_report_leaves_free() {
        let report = json!({"gpus": [
            {"index": 0, "memoryTotalMiB": 32_607, "memoryFreeMiB": 12_000},
            {"index": 1, "memoryTotalMiB": 32_607},
            {"index": 2, "memoryTotalMiB": 32_607, "memoryFreeMiB": "0"}
        ]});
        let cards = CardRoom::of_record(&report);
        assert_eq!(cards.iter().map(|card| card.free_mib).collect::<Vec<_>>(), [Some(12_000.0), None, Some(0.0)]);
    }

    fn rooms() -> Vec<CardRoom> {
        vec![
            CardRoom { card: 0, name: "NVIDIA GeForce RTX 3090".to_string(), total_mib: Some(24_576.0), free_mib: None },
            CardRoom { card: 1, name: "NVIDIA GeForce RTX 5090".to_string(), total_mib: Some(32_607.0), free_mib: None },
        ]
    }

    fn mover(card_mib: f64, last_card: u32) -> Mover {
        Mover {
            pair: None,
            cell: "c0a1b2c3d".to_string(),
            set_card: Some(1),
            put_card: None,
            fixed: None,
            card_mib: Some(card_mib),
            last_card: Some(last_card),
            fp4: false,
            pack_supported: None,
        }
    }

    fn free(cards: &[u32]) -> BTreeSet<u32> {
        cards.iter().copied().collect()
    }

    /// The card a run stands on: where the group put it last, for its machine's word may be of before that; else the one card its process
    /// is found on (#751); else the card of its settings. Found on two, it names no one card.
    #[test]
    fn a_run_stands_where_it_was_put_else_where_it_is_found_else_by_its_settings() {
        let card = |placed: Option<u32>, found: Option<&[u32]>| {
            let slot = json!({(OnDemandGroups::PLACED): placed});
            super::super::view::CellView::current_card(&slot, &mover(9_000.0, 1), found)
        };
        assert_eq!(card(Some(0), Some(&[1])), Some(0));
        assert_eq!(card(None, Some(&[0])), Some(0));
        assert_eq!(card(None, Some(&[0, 1])), Some(1));
        assert_eq!(card(None, None), Some(1));
    }

    #[test]
    fn an_assembly_goes_on_its_last_card_else_on_the_smallest_free_card_it_fits() {
        let small = mover(9_000.0, 1);
        assert_eq!(
            small.choose(&rooms(), &[0, 1], &free(&[0, 1])),
            Choice::On(1),
            "the card of its last run, free and taking it"
        );
        assert_eq!(small.choose(&rooms(), &[0, 1], &free(&[0])), Choice::On(0), "its own card busy: the RTX 3090 takes it");
        let moved = mover(9_000.0, 2);
        assert_eq!(
            moved.choose(&rooms(), &[0, 1], &free(&[0, 1])),
            Choice::On(0),
            "the smallest card it fits, the RTX 5090 left free"
        );
        assert_eq!(small.choose(&rooms(), &[0, 1], &free(&[])), Choice::Busy(vec![0, 1]), "both busy: it waits for either");
        let big = mover(31_000.0, 1);
        assert_eq!(
            big.choose(&rooms(), &[0, 1], &free(&[0])),
            Choice::Busy(vec![1]),
            "negative: Basalt does not fit the RTX 3090"
        );
        assert_eq!(big.choose(&rooms(), &[0, 1], &free(&[0, 1])), Choice::On(1));
        assert_eq!(
            mover(24_576.0, 1).choose(&rooms(), &[0, 1], &free(&[0])),
            Choice::On(0),
            "boundary: the last run held exactly the card's capacity"
        );
        assert_eq!(mover(24_577.0, 1).choose(&rooms(), &[0, 1], &free(&[0])), Choice::Busy(vec![1]), "boundary: a MiB over");
    }

    #[test]
    fn what_no_card_of_the_group_takes_is_refused_in_words() {
        assert_eq!(
            mover(31_000.0, 1).choose(&rooms(), &[0], &free(&[0])),
            Choice::Refused(
                "c0a1b2c3d needs 30.3 GiB of a card as its last run held, and no card of the group takes it: GPU 0 24.0 GiB"
                    .to_string()
            )
        );
        let mut fp4 = mover(9_000.0, 1);
        fp4.fp4 = true;
        assert_eq!(fp4.choose(&rooms(), &[0, 1], &free(&[0])), Choice::Busy(vec![1]), "NVFP4: the RTX 5090 alone, busy or not");
        assert!(
            matches!(fp4.choose(&rooms(), &[0], &free(&[0])), Choice::Refused(words) if words.ends_with("NVFP4 computes only on a card of the RTX 50 series")),
            "negative: the RTX 3090, however much room it has"
        );
        let nameless = [CardRoom { card: 0, name: "GPU".to_string(), total_mib: None, free_mib: None }];
        assert!(
            matches!(mover(1.0, 0).choose(&nameless, &[0], &free(&[0])), Choice::Refused(words) if words.contains("of a size its machine did not say")),
            "negative: a card of no said size takes nothing"
        );
    }

    /// Issue #356: every card of the group is said — taken, in the order the assembly goes on them, or not, with why; the start's refusal
    /// is the same reading in words.
    #[test]
    fn each_card_of_the_group_is_said_taken_or_why_not() {
        let mut rooms = rooms();
        rooms.push(CardRoom { card: 2, name: "NVIDIA GeForce RTX 5090".to_string(), total_mib: Some(32_607.0), free_mib: None });
        rooms.push(CardRoom { card: 3, name: "GPU".to_string(), total_mib: None, free_mib: None });
        let fit = mover(9_000.0, 2).fit(&rooms, &[0, 1, 2, 3, 4]);
        assert_eq!(fit.takes, vec![2, 0, 1], "the card of its last run, then the smallest, then the lowest number");
        assert_eq!(
            fit.misses,
            vec![(3, CardMiss::Unsized), (4, CardMiss::Unreported)],
            "negative: a card no report names is said"
        );
        assert_eq!(fit.refusal(), None);
        let mut fp4 = mover(9_000.0, 1);
        fp4.fp4 = true;
        let fit = fp4.fit(&rooms, &[0, 4]);
        assert_eq!(fit.misses, vec![(0, CardMiss::Fp4("NVIDIA GeForce RTX 3090".to_string())), (4, CardMiss::Unreported)]);
        assert_eq!(
            fit.json()["words"],
            serde_json::json!(
                "c0a1b2c3d needs 8.8 GiB of a card as its last run held, and no card of the group takes it: GPU 0, GPU 4 its machine's report does not name, and NVFP4 computes only on a card of the RTX 50 series"
            )
        );
        assert_eq!(
            fp4.choose(&rooms, &[0, 4], &free(&[0])),
            Choice::Refused(fit.refusal().unwrap()),
            "the start goes by the same"
        );
        let mut fixed = mover(9_000.0, 1);
        fixed.fixed = Some(Fixed::Unmeasured);
        let said = fixed.fit(&rooms, &[0, 1]).json();
        assert_eq!(
            said,
            serde_json::json!({"by": "settings", "fixed": "its last run was not measured as it stands", "fixedReason": "unmeasured",
                "needMiB": null, "takes": [1], "refused": [{"card": 0, "reason": "settings", "setCard": 1}], "words": null}),
            "not moved: its settings' card, whatever its size; no figure decides — «not measured», never «fits»"
        );
    }

    /// One not measured as it stands is weighed by nothing (#760: its engine ID was changed, and its measurement is another version's): the card of its
    /// settings, else the one its group put it on last. One fixed for another reason has its settings alone.
    #[test]
    fn an_assembly_not_measured_goes_back_where_its_group_put_it_when_its_settings_name_no_card_of_the_group() {
        let takes = |set: u32, put: Option<u32>, fixed: Fixed, group: &[u32]| {
            let said = Mover { set_card: Some(set), put_card: put, fixed: Some(fixed), ..mover(9_000.0, 1) };
            said.fit(&rooms(), group)
        };
        let fit = takes(0, Some(1), Fixed::Unmeasured, &[1, 2]);
        assert_eq!((fit.takes.as_slice(), fit.refusal()), ([1].as_slice(), None));
        assert_eq!(fit.misses, [(2, CardMiss::Settings(Some(0)))]);
        assert_eq!(takes(1, Some(0), Fixed::Unmeasured, &[0, 1]).takes, [1], "the card of its settings goes first");
        assert!(takes(0, Some(0), Fixed::Unmeasured, &[1]).takes.is_empty(), "negative: the group holds that card no more");
        assert!(takes(0, None, Fixed::Unmeasured, &[1]).takes.is_empty(), "negative: its group never put it anywhere");
        for fixed in [Fixed::Cards, Fixed::Runner("vllm".to_string()), Fixed::Unsaid] {
            assert!(takes(0, Some(1), fixed.clone(), &[1]).takes.is_empty(), "negative: {fixed:?}");
        }
    }

    #[test]
    fn an_assembly_that_is_not_moved_runs_on_the_card_of_its_settings_alone() {
        let mut fixed = mover(9_000.0, 1);
        fixed.fixed = Some(Fixed::Unmeasured);
        assert_eq!(fixed.choose(&rooms(), &[0, 1], &free(&[0, 1])), Choice::On(1), "its settings' card");
        assert_eq!(fixed.choose(&rooms(), &[0, 1], &free(&[0])), Choice::Busy(vec![1]), "negative: not onto the free RTX 3090");
        assert_eq!(
            fixed.choose(&rooms(), &[0], &free(&[0])),
            Choice::Refused(
                "c0a1b2c3d runs on GPU 1 by its settings, which is no card of the group (GPU 0), and is not moved: its last run was not measured as it stands"
                    .to_string()
            )
        );
    }

    /// Issue #375: why one is not moved is said as a code the page says in its six languages, and in the words its refusal carries —
    /// one reading of one `Fixed`.
    #[test]
    fn why_an_assembly_is_not_moved_is_a_code_and_the_words_its_refusal_carries() {
        let all = [Fixed::Cards, Fixed::Runner("vllm".to_string()), Fixed::Unmeasured, Fixed::Unsaid];
        assert_eq!(all.iter().map(Fixed::code).collect::<Vec<_>>(), ["cards", "runner", "unmeasured", "unsaid"]);
        assert_eq!(Fixed::Runner("vllm".to_string()).words(), "its runner, vllm, is not moved by a pin");
        for fixed in all {
            let mut held = mover(9_000.0, 1);
            held.fixed = Some(fixed.clone());
            let said = held.fit(&rooms(), &[0]).json();
            assert_eq!((said["fixed"].clone(), said["fixedReason"].clone()), (json!(fixed.words()), json!(fixed.code())));
            assert!(said["words"].as_str().is_some_and(|words| words.ends_with(&fixed.words())), "its refusal says why: {said}");
        }
        let moved = mover(9_000.0, 1).fit(&rooms(), &[0, 1]).json();
        assert_eq!(
            (moved["by"].clone(), moved["fixed"].clone(), moved["fixedReason"].clone()),
            (json!("lastRun"), Value::Null, Value::Null),
            "negative: one moved by its last run is fixed by nothing"
        );
    }

    #[test]
    fn the_runners_a_group_does_not_move_say_so() {
        use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
        let defaults = RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() };
        let registry = RunnerRegistry::new(&defaults).unwrap();
        let config = |said: serde_json::Value| said.as_object().cloned().unwrap_or_default();
        let on = |said: serde_json::Value| {
            let config = config(said);
            let runner = registry.for_config(&BuildFields::of_map(config.clone()));
            runner.on_card(&crate::domain::aliases::BuildRoles::before(runner.row(), &BuildFields::of_map(config.clone())), 0)
        };
        assert!(on(serde_json::json!({"RUNNER": "vllm", "VLLM_MODEL": "a/", "ENV": "CUDA_VISIBLE_DEVICES=1"})).is_none(), "vLLM");
        assert!(on(serde_json::json!({"MODEL_FILE": "a.gguf", "N_GPU_LAYERS": "0"})).is_none(), "llama.cpp on the processor");
        let moved = on(serde_json::json!({"MODEL_FILE": "a.gguf", "DEVICE": "CUDA1", "MAIN_GPU": "1"})).unwrap();
        assert_eq!((moved["DEVICE"].clone(), moved["MAIN_GPU"].clone()), (serde_json::json!("CUDA0"), serde_json::json!("0")));
    }

    #[test]
    fn a_report_s_cards_are_read_by_their_numbers() {
        let record = serde_json::json!({"gpus": [
            {"index": "1", "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": "32607"},
            {"index": 0, "name": "NVIDIA GeForce RTX 3090", "memoryTotalMiB": 24576},
            {"index": "x", "name": "nothing"},
        ]});
        assert_eq!(
            CardRoom::of_record(&record),
            rooms(),
            "sorted, the strings of nvidia-smi read; negative: an index that is no number"
        );
    }
}
