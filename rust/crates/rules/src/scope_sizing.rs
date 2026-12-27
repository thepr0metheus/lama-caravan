//! The two facts a cell's memory scope is sized by, carried together: what its start will hold of the machine's memory
//! (`MemoryNeed`, issue #189), and the ceiling its operator wrote for it (`MEMORY_CEILING_GB`, issue #192). They travel as one
//! because every place that sizes a scope reads both — the form before the start, the scout at the start, the launch it keeps
//! for a restart — and a scope sized by one of them alone is the defect of #192 again: the number the operator wrote, dropped
//! at the next start.
//!
//! The pair also owns the shape a launch remembers itself by, so a restart repeats the sizing of the launch it repeats and not
//! the settings as they stand afterwards: what the operator changed in the meantime is the next start's business.

use crate::promise_room::RoomGap;
use crate::{Coerce, MemoryNeed, NeedFit, ScopeBound, ScopeCeiling};
use serde_json::{Map, Value, json};

/// What one cell's memory scope is sized by.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScopeSizing {
    /// What the start will hold of the machine's memory, part by part: the weights the machine keeps, the cache of the window,
    /// the engine's buffers, a draft. Nothing weighed: the promise alone, as `MemoryNeed` says.
    pub need: MemoryNeed,
    /// The soft ceiling the cell's operator wrote for it, in MiB. `None`: nobody wrote one, and the scope is sized by the
    /// arithmetic of `ScopeCeiling` — which is the difference an operator has to be able to see on the card and in the log,
    /// because their figure is the one they chose (issue #192).
    pub named_high_mib: Option<f64>,
}

impl ScopeSizing {
    /// The key a launch keeps the operator's figure under, beside `ramMiB` and `ramNeed` — the sizing of that launch, read back
    /// when the same launch is repeated (issue #192).
    pub const NAMED_HIGH_KEY: &'static str = "namedHighMiB";

    /// A start's own sizing: the need the controller sent as `ram.need` (its promise where no parts came with it), and the
    /// ceiling the cell's config names. Both are read here, once, so the launch and the form cannot mean two numbers of one field.
    pub fn carried(need_said: Option<&Value>, promised_mib: f64, config: &Map<String, Value>) -> Self {
        Self { need: MemoryNeed::carried(need_said, promised_mib), named_high_mib: ScopeCeiling::named_high_mib(config) }
    }

    /// The sizing a launch wrote down for itself, as `kept` wrote it: a restart repeats the launch it repeats.
    ///
    /// The absences are the absences of an older scout's launch, each named by what it means: a launch that carried no parts is
    /// sized by its promise, as every launch was before the parts began to be weighed (issue #189), and a launch that named no
    /// figure of its operator's named none — every launch made before the field of issue #192 existed is of that kind, and none
    /// of them was squeezed by a number anybody wrote.
    pub fn repeated(spec: &Value) -> Self {
        // absent-ok: a launch that said no promise promised nothing, and its need is what its parts say.
        let promised = spec.get("ramMiB").and_then(Value::as_f64).unwrap_or(0.0);
        let need = MemoryNeed::carried(spec.get("ramNeed"), promised);
        let named = Self::named_from(spec);
        Self { need, named_high_mib: named }
    }

    /// Whose figure the scope's soft ceiling is: `ScopeCeiling::SAID_BY_OPERATOR` where this cell names one, `SAID_BY_RULE`
    /// where it does not — said by this pair and not by the ceiling, so a cell that is running can say who wrote its ceiling
    /// from the launch it was started by, without re-weighing anything (issue #192).
    pub fn high_said(&self) -> &'static str {
        if self.named_high_mib.is_some() { ScopeCeiling::SAID_BY_OPERATOR } else { ScopeCeiling::SAID_BY_RULE }
    }

    /// The ceiling this sizing gives a scope on a machine whose bound is `bound`: the one call of `ScopeCeiling`, so no place
    /// that sizes a scope can pass half of what it was told.
    pub fn ceiling(&self, bound: &ScopeBound) -> Option<ScopeCeiling> {
        ScopeCeiling::of_bound(&self.need, bound, self.named_high_mib)
    }

    /// The words a start of this sizing is refused with on a machine bounded as `bound` measured it, or `None` where it may start:
    /// a need past the machine's bound (`NeedFit::refusal_words`, issue #203 step A3b), or a cell that promises nothing on a machine
    /// with less free than such a cell is given at least (`ScopeCeiling::free_refusal_words`, issue #316). A cell whose operator named
    /// a figure is held to that figure and refused by its need alone (issue #192). The one call the start and the restart
    /// refuse by, so the two cannot refuse by two rules.
    pub fn refusal(&self, bound: &ScopeBound) -> Option<String> {
        self.short(bound)?;
        bound.weigh(&self.need).refusal_words().or_else(|| ScopeCeiling::free_refusal_words(&self.need, bound))
    }

    /// What a start of this sizing lacks on that machine, in figures: `refusal` says the same decision in words, and the controller asks it
    /// of the machine's last report before anybody presses (#753). `None` where the start may go.
    pub fn short(&self, bound: &ScopeBound) -> Option<RoomGap> {
        if let NeedFit::Above { need_mib, room_mib, bound_mib } = bound.weigh(&self.need) {
            return Some(RoomGap { need_mib: need_mib + room_mib, room_mib: bound_mib });
        }
        if self.named_high_mib.is_some() || !self.need.needs_free_limit() {
            return None;
        }
        let gap = RoomGap { need_mib: ScopeCeiling::FREE_LEAST_MIB, room_mib: bound.free_mib()? };
        (gap.mib() > 0.0).then_some(gap)
    }

    /// What a launch keeps of its sizing, to be read back by `repeated`: the promise, the parts where they were weighed (they
    /// say more than the promise does, and only then), and the figure the operator wrote. A key is written where its fact is
    /// there and not where it is not: an absence kept as a zero would be read back as a fact by the next start.
    pub fn kept(&self) -> Map<String, Value> {
        let mut kept = Map::new();
        if self.need.weights_mib != 0.0 {
            kept.insert("ramMiB".to_string(), json!(self.need.weights_mib.trunc() as i64));
        }
        if self.need.keeps_parts() {
            kept.insert("ramNeed".to_string(), self.need.to_json());
        }
        if let Some(named) = self.named_high_mib {
            kept.insert(Self::NAMED_HIGH_KEY.to_string(), json!(named.trunc() as i64));
        }
        kept
    }

    /// The figure a kept launch names, in MiB: `None` where it names none, and where what it names does not read as a figure
    /// or stands under nought — never a ceiling of nought drawn for a cell (issue #192).
    fn named_from(spec: &Value) -> Option<f64> {
        spec.get(Self::NAMED_HIGH_KEY).and_then(Coerce::float).filter(|mib| *mib > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::ScopeSizing;
    use crate::{MemoryNeed, ScopeBound, ScopeCeiling};
    use serde_json::json;

    /// A machine of 64 GiB, its residents and its neighbour's promise: the bound of issue #203 the lifted ceiling stops at.
    const MACHINE: f64 = 65_536.0;
    const BOUND: f64 = MACHINE - 8_192.0 - 8_192.0 - 2_048.0;

    fn bound() -> ScopeBound {
        ScopeBound {
            total_mib: Some(MACHINE),
            residents_mib: Some(8_192.0),
            promised_mib: 8_192.0,
            own_scope_mib: None,
            coming_mib: None,
        }
    }

    /// The pair is read from the two places a start carries its sizing by: the need comes in `ram.need` as the controller weighed
    /// it, the ceiling comes out of the cell's config, and neither is guessed from the other.
    #[test]
    fn a_start_carries_its_need_and_its_operators_figure_as_one_sizing() {
        let config = json!({"MEMORY_CEILING_GB": "46", "CTX_SIZE": "262144"});
        let said = ScopeSizing::carried(
            Some(&json!({"weightsMiB": 47_104, "kvMiB": 4_096, "buffersMiB": 512, "draftMiB": 0})),
            47_104.0,
            config.as_object().unwrap(),
        );
        assert_eq!(said.named_high_mib, Some(47_104.0), "GiB of the operator's, read as MiB for the scope");
        assert_eq!(said.need.kv_mib, Some(4_096.0), "and the parts the controller weighed, unread by the field");
        // The promise alone, and nobody's number: both absences stay absences of their own, not each other's.
        let plain = ScopeSizing::carried(None, 8_192.0, json!({"CTX_SIZE": "4096"}).as_object().unwrap());
        assert_eq!(plain.named_high_mib, None, "no field is no figure, never a ceiling of nought");
        assert_eq!(plain.need, MemoryNeed::promised(8_192.0), "and no parts is the promise alone");
    }

    /// The sizing a launch keeps is the sizing its restart repeats: written by `kept`, read back by `repeated`, and the ceiling
    /// it gives the scope is the ceiling the first start drew — which is the whole point of keeping it (issue #192).
    #[test]
    fn a_repeated_launch_repeats_the_sizing_of_the_launch_it_repeats() {
        let config = json!({"MEMORY_CEILING_GB": 46});
        let first = ScopeSizing::carried(
            Some(&json!({"weightsMiB": 47_104, "kvMiB": 4_096, "buffersMiB": 512, "draftMiB": 0})),
            47_104.0,
            config.as_object().unwrap(),
        );
        let mut spec = json!({"argv": ["llama-server"]});
        spec.as_object_mut().unwrap().extend(first.kept());
        let again = ScopeSizing::repeated(&spec);
        assert_eq!(again, first, "the same pair, read back whole");
        assert_eq!(again.ceiling(&bound()), first.ceiling(&bound()), "and the same scope drawn from it");
        // A launch that named nothing keeps no key of it, and its restart says so: the rule's own arithmetic, not a ceiling of nought.
        let plain = ScopeSizing::carried(None, 8_192.0, json!({}).as_object().unwrap());
        assert!(!plain.kept().contains_key(ScopeSizing::NAMED_HIGH_KEY), "an absence is not written as a figure");
        assert_eq!(ScopeSizing::repeated(&json!({"ramMiB": 8_192, "ramNeed": plain.need.to_json()})).named_high_mib, None);
    }

    #[test]
    fn cache_review_keeps_free_limits_beside_an_all_card_model() {
        let bound =
            ScopeBound { total_mib: Some(MACHINE), residents_mib: Some(51_200.), coming_mib: Some(0.), ..Default::default() };
        let first = ScopeSizing::carried(Some(&json!({"weightsMiB":0,"cacheMiB":8192,"totalMiB":null})), 0., &Default::default());
        for sizing in [first, ScopeSizing::repeated(&json!(first.kept()))] {
            assert_eq!(sizing.refusal(&bound), None);
            let scope = sizing.ceiling(&bound).unwrap();
            assert_eq!(scope.top_mib, 12_288.);
            assert!(scope.held_free && scope.written_as_figures());
            assert!(sizing.refusal(&ScopeBound { residents_mib: Some(55_000.), ..bound }).is_some());
            let named = ScopeSizing { named_high_mib: Some(14_000.), ..sizing };
            assert_eq!(named.ceiling(&bound).unwrap().high_mib, 14_000.);
        }
    }

    #[test]
    fn cache_review_unlimited_keeps_a_lower_bound_through_restart() {
        let parts = json!({"weightsMiB":27545,"kvMiB":81920,"buffersMiB":6528,"draftMiB":0,"cacheMiB":null,"totalMiB":null});
        let first = ScopeSizing::carried(Some(&parts), 27_545., &Default::default());
        let bound = ScopeBound { total_mib: Some(MACHINE), residents_mib: Some(23_488.), ..Default::default() };
        assert_eq!(bound.highest_mib(), Some(40_000.));
        for sizing in [first, ScopeSizing::repeated(&json!(first.kept()))] {
            assert_eq!(sizing.need.total_mib(), None);
            assert!(sizing.refusal(&bound).is_some());
            let scope = sizing.ceiling(&ScopeBound::machine(Some(140_000.))).unwrap();
            assert_eq!(scope.need_mib, Some(115_993.));
            assert!(!scope.measured);
        }
    }

    /// The older controller omitted cacheMiB. A partial need with no extra cost is still the
    /// promise alone on disk (the Linux scout comparison, issue #212).
    #[test]
    fn an_unweighed_legacy_launch_without_a_cache_keeps_just_the_promise() {
        let parts = json!({"weightsMiB":50000, "kvMiB":null, "buffersMiB":1024, "draftMiB":512});
        let first = ScopeSizing::carried(Some(&parts), 50_000., &Default::default());
        assert_eq!(json!(first.kept()), json!({"ramMiB":50000}));
        let again = ScopeSizing::repeated(&json!(first.kept()));
        assert_eq!(again.ceiling(&bound()), first.ceiling(&bound()));
        assert_eq!(again.refusal(&bound()), first.refusal(&bound()));
    }

    /// A crash must not lower MemoryHigh by the budget or turn unknown experts into a measured zero (#660).
    #[test]
    fn a_restart_keeps_the_conversation_budget_and_the_kind_of_need() {
        let machine = ScopeBound::machine(Some(64_102.4));
        for parts in [
            json!({"weightsMiB":43074,"cacheMiB":6144,"totalMiB":null}),
            json!({"weightsMiB":43074,"cacheMiB":8192,"kvMiB":512,"draftMiB":0,"buffersMiB":512,"totalMiB":null}),
        ] {
            let first = ScopeSizing::carried(Some(&parts), 43_074., &Default::default());
            let again = ScopeSizing::repeated(&json!(first.kept()));
            assert_eq!(again.ceiling(&machine), first.ceiling(&machine));
            assert!(!again.need.measured());
            assert_eq!(again.need.cache_mib, first.need.cache_mib);
        }
    }

    /// What an older scout kept — a promise, or a promise with its parts, and never a word of an operator's figure — reads back
    /// as it was: sized by the rule, which is the truth of every launch before issue #192.
    #[test]
    fn a_launch_kept_before_the_field_existed_is_sized_by_the_rule() {
        let old = ScopeSizing::repeated(&json!({"ramMiB": 47_104}));
        assert_eq!(old.named_high_mib, None, "no key is no operator's figure");
        assert_eq!(old.need, MemoryNeed::promised(47_104.0), "and no parts is the promise, as it was before issue #189");
        let parts = ScopeSizing::repeated(
            &json!({"ramMiB": 47_104, "ramNeed": {"weightsMiB": 47_104, "kvMiB": 4_096, "buffersMiB": 512, "draftMiB": 0}}),
        );
        assert!(parts.need.measured(), "and a launch that kept its parts restarts sized by them");
        // A key that does not read, or reads under nought, is no figure: a scope of nought GiB would be a death sentence.
        assert_eq!(ScopeSizing::repeated(&json!({ScopeSizing::NAMED_HIGH_KEY: "wide"})).named_high_mib, None);
        assert_eq!(ScopeSizing::repeated(&json!({ScopeSizing::NAMED_HIGH_KEY: 0})).named_high_mib, None);
        assert_eq!(ScopeSizing::repeated(&json!({ScopeSizing::NAMED_HIGH_KEY: -46})).named_high_mib, None);
    }

    /// The scope the sizing gives: the operator's number where they wrote one, and the rule's arithmetic clamped to the bound
    /// where they did not — said by the same two calls, so a caller cannot pass one of the two facts and forget the other.
    #[test]
    fn the_ceiling_of_a_sizing_is_the_ceiling_of_both_its_facts() {
        let need = MemoryNeed::from_json(&json!({"weightsMiB": 34_000, "kvMiB": 18_000, "buffersMiB": 1_000, "draftMiB": 0}));
        let rule = ScopeSizing { need, named_high_mib: None };
        let said = rule.ceiling(&bound()).unwrap();
        assert!((said.high_mib - BOUND).abs() < 1.0, "the rule clamps the need to the bound the machine draws");
        let named = ScopeSizing { need, named_high_mib: Some(20.0 * 1024.0) };
        let said = named.ceiling(&bound()).unwrap();
        assert_eq!(said.high_mib, 20_480.0, "and the operator's figure stands where they put it");
        assert_eq!(said.named_high_mib, Some(20_480.0), "said as theirs, so the card can tell where the ceiling came from");
        assert_eq!(ScopeCeiling::named_high_mib(json!({"MEMORY_CEILING_GB": "20"}).as_object().unwrap()), Some(20_480.0));
    }

    /// Issue #316: a start of no promise on a machine with less than a GiB free beside the reserve is refused, in words that say what is
    /// free. A start whose operator named a figure is held to that figure and refused by its need alone (#192), and a machine whose
    /// cells on their way up nobody counted refuses nothing it did not measure.
    #[test]
    fn a_start_of_no_promise_on_a_machine_with_no_room_is_refused_in_words() {
        let full = ScopeBound {
            total_mib: Some(MACHINE),
            residents_mib: Some(MACHINE - 2_500.0),
            promised_mib: 0.0,
            own_scope_mib: None,
            coming_mib: Some(0.0),
        };
        let plain = ScopeSizing { need: MemoryNeed::default(), named_high_mib: None };
        assert_eq!(
            plain.refusal(&full).unwrap(),
            "an engine that promises no memory has 0.4 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free, less than the 1.0 GiB such an engine is given at least — this start is refused (issue #316)"
        );
        let room = ScopeBound { residents_mib: Some(MACHINE - 3_100.0), ..full };
        assert_eq!(plain.refusal(&room), None, "negative: a GiB free beside the reserve is room enough");
        let named = ScopeSizing { named_high_mib: Some(4_096.0), ..plain };
        assert_eq!(named.refusal(&full), None, "the operator's figure stands on its own (issue #192)");
        assert_eq!(plain.refusal(&ScopeBound { coming_mib: None, ..full }), None, "negative: nothing measured, nothing refused");
        // A weighed need is refused by the bound, in the words of issue #203, and never by the words of a cell of no promise.
        let weighed = ScopeSizing { need: MemoryNeed::promised(8_192.0), named_high_mib: None };
        assert!(weighed.refusal(&full).unwrap().ends_with("this start is refused (issue #203)"));
    }

    /// The figures and the words are one decision (#753): the page closes its button by the one, the scout refuses the start by the other.
    #[test]
    fn what_a_start_lacks_is_said_in_figures_exactly_where_it_is_refused() {
        let machine = |left: f64, coming_mib| ScopeBound {
            total_mib: Some(MACHINE),
            residents_mib: Some(MACHINE - left),
            coming_mib,
            ..Default::default()
        };
        let heavy = ScopeSizing { need: MemoryNeed::promised(8_192.0), named_high_mib: None };
        let plain = ScopeSizing { need: MemoryNeed::default(), named_high_mib: None };
        let named = |sizing: ScopeSizing| ScopeSizing { named_high_mib: Some(4_096.0), ..sizing };
        // 8 GiB with two of room over a promise, beside the two the machine keeps: 12 GiB hold it to the last MiB.
        for (what, sizing, bound, short) in [
            ("a need that just fits", heavy, machine(12_288.0, None), None),
            ("a need a MiB past it", heavy, machine(12_287.0, None), Some(1.0)),
            ("the same with the operator's figure", named(heavy), machine(12_287.0, None), Some(1.0)),
            ("no promise beside a free GiB", plain, machine(3_072.0, Some(0.0)), None),
            ("no promise beside less", plain, machine(3_071.0, Some(0.0)), Some(1.0)),
            ("a neighbour still loading takes that GiB", plain, machine(4_096.0, Some(1_500.0)), Some(476.0)),
            ("the operator's figure alone", named(plain), machine(3_071.0, Some(0.0)), None),
            ("neighbours nobody counted", plain, machine(3_071.0, None), None),
            ("a machine that says nothing", heavy, ScopeBound::machine(Some(MACHINE)), None),
        ] {
            assert_eq!(sizing.short(&bound).map(|gap| gap.mib()), short, "{what}");
            assert_eq!(sizing.refusal(&bound).is_some(), short.is_some(), "{what}: the words");
        }
    }
}
