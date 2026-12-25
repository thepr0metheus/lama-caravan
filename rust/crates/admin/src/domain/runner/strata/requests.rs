//! Strata's rule of the requests a Qwen4-35B-A3B build holds at once where nobody chose a number (#580): `parallel_default` and
//! `parallel_free_gib`, `qwen4_family.py:289-332` at v0.2.28. Its numbers are the table's `slots`, which
//! `scripts/test_strata_qwen4_files.py` holds to Strata's own lines at the commit the table names.

use rules::Coerce;
use serde_json::Value;
use std::collections::BTreeMap;

/// The rule, with its numbers. Its arithmetic is Strata's, step for step in Strata's order and with Python's floor of a float division:
/// a start tells Strata the count (`BuildStart::PARALLEL_ENV`), Strata takes it over its own choice, and a count one apart from that
/// choice would change how many requests a build holds.
pub(super) struct RequestRule {
    /// The card's free GiB after the trunk at the least size of card the table names: (GiB of the card, GiB free).
    least_card: (f64, f64),
    /// The same at the sizes over it, rising.
    more_cards: Vec<(f64, f64)>,
    /// Under the least size: the card less so many GiB.
    free_under_least_gib: f64,
    /// Over the greatest size: the free GiB of that size, and so many more a GiB of card.
    free_over_most_per_gib: f64,
    /// The GiB of each build's experts, by Strata's name of the build (`PARALLEL_EXPERT_GIB`).
    experts_gib: BTreeMap<String, f64>,
    /// The engine's floor, which stays free on the card.
    floor_gib: f64,
    /// A request's own state ("mixers' state 108 MiB"): what each request over the first takes on the card.
    slot_base_gib: f64,
    /// The least K/V a request is planned with.
    slot_min_kv_gib: f64,
    /// A request's K/V a thousand tokens of window.
    slot_kv_gib_per_k: f64,
    /// The most requests the rule gives.
    cap: u32,
}

impl RequestRule {
    /// The rule of the table's `slots`; a refusal names the key that does not say its number.
    pub(super) fn read(slots: &Value) -> Result<Self, String> {
        let number = |key: &str| {
            let said = slots.get(key).and_then(Value::as_f64).filter(|said| *said > 0.0);
            said.ok_or_else(|| format!("slots.{key} must be a number over 0"))
        };
        let pair = |said: &Value| Some((said.get(0)?.as_f64()?, said.get(1)?.as_f64()?));
        let pairs = slots.get("free_by_card_gib").and_then(Value::as_array);
        let free_by_card: Option<Vec<(f64, f64)>> = pairs.and_then(|pairs| pairs.iter().map(pair).collect());
        let rising = |said: &Vec<(f64, f64)>| said.windows(2).all(|two| matches!(two, [(less, _), (more, _)] if less < more));
        let free_by_card = free_by_card.filter(rising);
        let (least_card, more_cards) = free_by_card
            .as_deref()
            .and_then(<[(f64, f64)]>::split_first)
            .ok_or("slots.free_by_card_gib must list sizes of card rising, each with its free GiB")?;
        let experts = slots.get("experts_gib").and_then(Value::as_object);
        let experts_gib: Option<BTreeMap<String, f64>> =
            experts.and_then(|experts| experts.iter().map(|(build, gib)| Some((build.clone(), gib.as_f64()?))).collect());
        let cap = slots.get("cap").and_then(Value::as_u64).and_then(|cap| u32::try_from(cap).ok()).filter(|cap| *cap > 0);
        Ok(Self {
            least_card: *least_card,
            more_cards: more_cards.to_vec(),
            free_under_least_gib: number("free_under_least_gib")?,
            free_over_most_per_gib: number("free_over_most_per_gib")?,
            experts_gib: experts_gib.ok_or("slots.experts_gib must give each build its GiB")?,
            floor_gib: number("floor_gib")?,
            slot_base_gib: number("slot_base_gib")?,
            slot_min_kv_gib: number("slot_min_kv_gib")?,
            slot_kv_gib_per_k: number("slot_kv_gib_per_k")?,
            cap: cap.ok_or("slots.cap must be a whole number over 0")?,
        })
    }

    /// The GiB of the experts of the build Strata names `build`; none for a build the rule does not know.
    pub(super) fn experts_gib(&self, build: &str) -> Option<f64> {
        self.experts_gib.get(build).copied()
    }

    /// The GiB of the card Strata sizes the requests by: the first `nvidia-smi` names (`card_vram_gib(None)`, `qwen4_family.py:303-316`),
    /// the machine's card 0, whatever card the start runs on — the launcher passes Strata no `--device`. None where the machine's report
    /// names no card 0 with its memory.
    pub(super) fn card_gib(gpus: &[Value]) -> Option<f64> {
        let first = gpus.iter().find(|gpu| Coerce::str_of(gpu.get("index")) == "0")?;
        Some(first.get("memoryTotalMiB").and_then(Coerce::float).filter(|mib| *mib > 0.0)? / 1024.0)
    }

    /// The requests a build whose experts take `experts_gib` holds at once on a card of `card_gib` GiB with a window of `window` tokens
    /// (`parallel_default`).
    pub(super) fn held(&self, experts_gib: f64, card_gib: f64, window: i64) -> u32 {
        let free = self.free_gib(card_gib);
        if free <= 0.0 {
            return 1;
        }
        let more = Self::floor_div(free - experts_gib - self.floor_gib, self.slot_gib(window));
        // The bounds hold the value in `1..=cap`, so it converts whole.
        (1.0 + more).clamp(1.0, f64::from(self.cap)) as u32
    }

    /// What `requests` take on the card over the one request its build's figure weighs (`vram_mib`), MiB rounded up: each a state of its own.
    pub(super) fn over_one_mib(&self, requests: u32) -> i64 {
        (f64::from(requests.saturating_sub(1)) * self.slot_base_gib * 1024.0).ceil() as i64
    }

    /// The card's free GiB after the trunk (`parallel_free_gib`): a straight line between the two sizes the card lies between, and
    /// past the greatest size, that size's free GiB and so many more a GiB of card.
    fn free_gib(&self, card_gib: f64) -> f64 {
        if card_gib <= 0.0 {
            return 0.0;
        }
        let (mut size, mut free) = self.least_card;
        if card_gib < size {
            return f64::max(0.0, card_gib - self.free_under_least_gib);
        }
        for &(next_size, next_free) in &self.more_cards {
            if card_gib <= next_size {
                return free + (next_free - free) * (card_gib - size) / (next_size - size);
            }
            (size, free) = (next_size, next_free);
        }
        free + (card_gib - size) * self.free_over_most_per_gib
    }

    /// The GiB of one request at a window of `window` tokens (`parallel_slot_gib`).
    fn slot_gib(&self, window: i64) -> f64 {
        let thousands = window as f64 / 1024.0;
        self.slot_base_gib + f64::max(self.slot_min_kv_gib, self.slot_kv_gib_per_k * thousands)
    }

    /// `a // b` of two floats as Python computes it (`_float_div_mod`, CPython's `Objects/floatobject.c`): `(a - fmod(a, b)) / b`, one
    /// lower where the remainder's sign is not the divisor's, snapped to the nearest whole number. `(a / b).floor()` says 10 for 1.0 // 0.1,
    /// where Python says 9: one request more than Strata chooses.
    fn floor_div(a: f64, b: f64) -> f64 {
        let rest = a % b;
        let mut quotient = (a - rest) / b;
        if rest != 0.0 && (b < 0.0) != (rest < 0.0) {
            quotient -= 1.0;
        }
        if quotient == 0.0 {
            return 0.0;
        }
        let floor = quotient.floor();
        if quotient - floor > 0.5 { floor + 1.0 } else { floor }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
    use serde_json::json;

    /// The table of the builds the controller's Strata runner carries.
    fn table() -> Value {
        let registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap();
        serde_json::from_str(registry.get("strata").weights_table().unwrap()).unwrap()
    }

    /// The rule as that table says it.
    fn rule() -> RequestRule {
        RequestRule::read(&table()["slots"]).unwrap()
    }

    /// Issue #580: the rule gives what Strata's own tests of it say (`terminal/serve/test_qwen4_parallel.py:44-62` at v0.2.28) and what
    /// its quoted lines give at the cards and windows of the fleet, a 3090 of 24 576 MiB and a 5090 of 32 607 MiB among them.
    #[test]
    fn the_rule_gives_the_requests_strata_gives() {
        let rule = rule();
        let held =
            |build: &str, card_mib: f64, window: i64| rule.held(rule.experts_gib(build).unwrap(), card_mib / 1024.0, window);
        assert_eq!(held("Balanced", 24_576.0, 8192), 9, "Strata's test: Balanced 24 GB at 8K");
        assert_eq!(held("Balanced", 24_576.0, 32_768), 4, "Strata's test: Balanced 24 GB at 32K");
        assert_eq!(held("Compact", 24_576.0, 32_768), 16, "Strata's test: Compact 24 GB, at its cap");
        assert_eq!(held("Compact", 12_288.0, 4096), 3, "Strata's test: Compact 12 GB at 4K");
        assert_eq!(held("Compact", 49_152.0, 32_768), 16, "Strata's test: a 48 GB card");
        assert_eq!(held("Compact", 24_576.0, 131_072), 9, "by its window");
        assert_eq!(held("Compact", 24_576.0, 524_288), 3);
        assert_eq!(held("Compact", 16_384.0, 32_768), 10, "between two sizes of card, by a straight line");
        assert_eq!(held("Compact", 32_607.0, 131_072), 14);
        assert_eq!(held("Balanced", 32_607.0, 65_536), 12);
        assert_eq!(held("Compact", 65_536.0, 524_288), 10, "over the greatest size, 0.96 GiB free a GiB of card");
        assert_eq!(held("Compact", 8192.0, 4096), 1, "negative: under the least size, the experts do not leave a second request");
        assert_eq!(
            held("Balanced", 24_576.0, 524_288),
            1,
            "negative: one request where the room for it is under one request's GiB"
        );
        assert_eq!(rule.held(23.3, 24.0, 32_768), 1, "negative: experts over the card's free GiB hold one request, not none");
        assert_eq!(rule.held(8.0, 0.0, 32_768), 1, "negative: a card of no size");
    }

    /// Issue #580: Strata floors its division as Python does; one request more than Strata chooses is a count it did not choose.
    #[test]
    fn its_division_is_floored_as_python_floors_it() {
        assert_eq!(RequestRule::floor_div(1.0, 0.1), 9.0, "Python's 1.0 // 0.1");
        assert_eq!(RequestRule::floor_div(11.875, 0.4474), 26.0);
        assert_eq!(RequestRule::floor_div(-3.425, 0.183), -19.0, "below zero, a floor, not a cut toward it");
        assert_eq!(RequestRule::floor_div(0.1, 0.183), 0.0);
    }

    /// Issue #580: each request over the first takes its own state on the card, rounded up to a MiB; one request takes nothing more.
    #[test]
    fn each_request_over_the_first_takes_its_state() {
        let rule = rule();
        assert_eq!(rule.over_one_mib(16), 1613, "15 states of 107.52 MiB: 1 612.8");
        assert_eq!(rule.over_one_mib(9), 861, "8 states: 860.16");
        assert_eq!(rule.over_one_mib(1), 0, "negative: one request is the one its build's figure weighs");
    }

    /// Issue #580: Strata sizes the requests by the first card `nvidia-smi` names, card 0 of the machine's report, whatever its index
    /// is written as; a report that names no card 0 with its memory names no size.
    #[test]
    fn the_card_the_rule_reads_is_card_0() {
        let gpus = [json!({"index": "1", "memoryTotalMiB": "32607"}), json!({"index": "0", "memoryTotalMiB": "24576"})];
        assert_eq!(RequestRule::card_gib(&gpus), Some(24.0), "card 0, not the first of the list");
        assert_eq!(RequestRule::card_gib(&[json!({"index": 0, "memoryTotalMiB": 24_576})]), Some(24.0));
        assert_eq!(RequestRule::card_gib(&gpus[..1]), None, "negative: no card 0");
        assert_eq!(RequestRule::card_gib(&[json!({"index": "0", "vendor": "nvidia", "driverStatus": "missing"})]), None);
    }

    /// Issue #580: a table that does not say a number of the rule is refused by the key that lacks it, not run on a number of none.
    #[test]
    fn a_rule_without_its_numbers_is_refused() {
        let table = table();
        let without = |key: &str| {
            let mut slots = table["slots"].clone();
            slots.as_object_mut().unwrap().remove(key);
            RequestRule::read(&slots).err()
        };
        assert_eq!(without("slot_base_gib").as_deref(), Some("slots.slot_base_gib must be a number over 0"));
        assert_eq!(without("cap").as_deref(), Some("slots.cap must be a whole number over 0"));
        let sizes = "slots.free_by_card_gib must list sizes of card rising, each with its free GiB";
        assert_eq!(without("free_by_card_gib").as_deref(), Some(sizes));
        let with_sizes = |said: Value| {
            let mut slots = table["slots"].clone();
            slots["free_by_card_gib"] = said;
            RequestRule::read(&slots).err()
        };
        assert_eq!(with_sizes(json!([[24.0, 20.5], [12.0, 9.0]])).as_deref(), Some(sizes), "sizes that fall");
        assert_eq!(with_sizes(json!([])).as_deref(), Some(sizes), "no size");
        assert!(RequestRule::read(&table["slots"]).is_ok(), "negative: the table the package holds is read");
    }
}
