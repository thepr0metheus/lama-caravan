//! Basalt's single-pack server. VRAM is a cache budget of the selected card, not the pack's disk size.

use super::{BuildFields, FileSizes, PackageRunner, PinnedCard, RunCards, Runner, RunnerRow};
use crate::domain::aliases::{BuildRoles, LauncherDefault, ServiceText};
use crate::domain::build_fields::Field;
use crate::domain::build_fields::PackCards;
use rules::{AliasRole, AppError, BasaltPromise, CacheRam, ExpertBudget, MemoryNeed, NAMED_HIGH_FIELD};
use serde_json::{Value, json};

/// A Blackwell primary and one `.basalt` model, on the release its package installs (`engines/basalt/engine.toml`, #229): its row is the
/// package's, its line read by `PackageRunner`, what a start takes on its card the package's rule (`rule = "free"`, #410). What stays
/// the program's is what a start of a pack weighs: its settings' bounds and the memory it promises.
pub struct BasaltRunner {
    package: PackageRunner,
}

impl BasaltRunner {
    /// What the start tells the engine of its experts' budget in RAM, in MiB (`engines/basalt/basalt_launch.py`, #327).
    pub const BUDGET_ENV: &'static str = "CARAVAN_RESIDENT_EXPERTS_MIB";
    /// The room a weighed need keeps under its ceiling (`ScopeCeiling`, issue #189).
    const ROOM_MIB: f64 = 1024.0;
    /// The field of the images the pack reads (no role): its package names the choices the form offers.
    const IMAGE_FIELD: &'static str = "BASALT_VISION";
    /// The roles whose number the engine takes within bounds, and the bounds; a window of nought is the pack's own.
    const BOUNDED: [(AliasRole, i64, i64); 2] = [(AliasRole::Context, 256, 1048576), (AliasRole::Parallel, 1, 8)];
    /// The flag its launcher takes at a word of its own where the line names it not (`Runner::launcher_defaults`): the budget of
    /// experts, `auto` — `engines/basalt/run_basalt.sh` begins with `BUDGET=auto` and hands it on, and `basalt_launch.py` tells the
    /// engine nothing at `auto` (`ExpertBudget::Auto`). The other words its line of fields always says are no such words: without its
    /// flag the window is 32768, not the `0` of a field left empty, so the move writes each as a value.
    const LAUNCHER_DEFAULTS: [LauncherDefault; 1] = [LauncherDefault { flag: "--resident-budget-gib", word: "auto" }];

    /// The runner, with its package's row.
    pub fn new(package: PackageRunner) -> Self {
        Self { package }
    }

    fn validate(&self, config: &BuildFields) -> Result<(), AppError> {
        // Any file a build names is tried, whatever its ending (#720): what Basalt cannot read fails its start, in its log, where a guess
        // by the name would have kept the owner from trying. A build that names no file has nothing to start.
        if config.word(Field::MODEL_FILE).is_empty() {
            return Err(AppError::new("Basalt cell has no model — configure it first"));
        }
        let roles = BuildRoles::of(self.row(), config);
        let words = roles.words();
        for (role, min, max) in Self::BOUNDED {
            let Some(value) = words.word(role) else {
                continue;
            };
            if value.parse::<i64>().ok().is_none_or(|n| !(min..=max).contains(&n) && !(role == AliasRole::Context && n == 0)) {
                return Err(AppError::new(format!("{} must be {min}..{max}", roles.said_as(role))));
            }
        }
        // The operator's budget of experts in RAM (#328): a word that is no whole GiB within the bounds is refused here, never
        // started as "nothing asked".
        if ExpertBudget::of(&words) == ExpertBudget::Unread {
            return Err(AppError::new(format!(
                "{} must be {}..{} (GiB of experts in RAM)",
                roles.said_as(AliasRole::ExpertsInRamGib),
                ExpertBudget::LEAST_GIB,
                ExpertBudget::MOST_GIB
            )));
        }
        // The conversation cache (#618): MiB of RAM the engine keeps for parked conversations, 0 for none. The alias's -1, «no limit»,
        // is llama.cpp's word, and Basalt takes no such budget: refused here, before the scout is asked, as any word that is no budget.
        if BasaltPromise::cache_mib(&words).is_none() {
            return Err(AppError::new(format!(
                "{} must be 0..{} for Basalt (MiB of RAM for its conversation cache, 0 for none): -1, no limit, is llama.cpp's word",
                roles.said_as(AliasRole::CacheRam),
                CacheRam::MOST_MIB
            )));
        }
        if let Some(kind) = words.word(AliasRole::KvCache) {
            Self::chosen(&roles.said_as(AliasRole::KvCache), kind, roles.choices(AliasRole::KvCache))?;
        }
        // A build on values says its images by the value of the alias that carries them, which its template held to its words
        // (`BuildValues::check`): the field its move left says nothing of its start.
        let image = if roles.on_values() { String::new() } else { config.word_named(Self::IMAGE_FIELD) };
        if !image.is_empty() {
            Self::chosen(Self::IMAGE_FIELD, &image, self.row().choices_of(Self::IMAGE_FIELD))?;
        }
        Ok(())
    }

    /// Refuses `value` of what a refusal names `name` where its package's `choices` do not hold it; a build on values has no package
    /// choices for a role, its alias's template held its word.
    fn chosen(name: &str, value: &str, choices: &[&str]) -> Result<(), AppError> {
        if choices.is_empty() || choices.contains(&value) {
            return Ok(());
        }
        let (last, rest) = choices.split_last().map_or(("", &[][..]), |(last, rest)| (*last, rest));
        Err(AppError::new(format!("{name} must be {} or {last} for Basalt", rest.join(", "))))
    }
}

impl Runner for BasaltRunner {
    fn row(&self) -> &RunnerRow {
        self.package.row()
    }
    /// The row as its package's runner says it: Basalt has a panel of its own (#400). The line its form edits, of a build on its fields
    /// (#651 step 3), carries a group since #618 — the conversation cache —, and a line of groups has no flat launcher words to keep the
    /// panel by (#399), so the marker does.
    fn as_json(&self) -> Value {
        self.package.as_json()
    }
    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        self.validate(&BuildRoles::before(self.row(), config))?;
        self.package.command(config)
    }
    /// Its builds start from the commands of their aliases, by its package's line (`{commands}`, #651 step 3).
    fn starts_from_commands(&self) -> bool {
        self.package.starts_from_commands()
    }

    /// Required limits and switches for a version trial, independent of owner aliases.
    fn trial_roles(&self) -> &'static [rules::AliasRole] {
        &[AliasRole::Context, AliasRole::Parallel]
    }
    /// The launcher with the cell's port, and the pack after the commands, where the launcher reads it: held to the pack's bounds as the
    /// line of fields is. What the start weighs of the experts stays the caravan's (`BUDGET_ENV`).
    fn command_service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        self.validate(config)?;
        let mut service = self.package.command_service(config)?;
        if let Some(pair) = PackCards::read(config)? {
            service.head.push_str(&pair.options());
        }
        Ok(service)
    }
    fn cards(&self, config: &BuildFields) -> RunCards {
        match PackCards::read(config) {
            Ok(Some(pair)) => RunCards::Named(pair.cards.to_vec()),
            Ok(None) => RunCards::one_card(config, false),
            Err(_) => RunCards::Unsaid,
        }
    }
    fn on_card(&self, config: &BuildFields, card: u32) -> Option<BuildFields> {
        matches!(PackCards::read(config), Ok(None)).then(|| PinnedCard::pin(config, card))
    }
    fn pinned_card(&self, config: &BuildFields, gpus: &[Value]) -> Option<i64> {
        if PackCards::read(config).ok()?.is_some() {
            return None;
        }
        PinnedCard::of(config, gpus)
    }
    fn card_env(&self, config: &BuildFields, _gpus: &[Value]) -> Vec<(String, String)> {
        let Ok(Some(pair)) = PackCards::read(config) else { return vec![] };
        let [a, b] = pair.cards;
        vec![("CUDA_VISIBLE_DEVICES".into(), format!("{a},{b}"))]
    }
    fn service_fields(&self) -> Vec<&'static str> {
        self.package.service_fields()
    }
    fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        self.package.fields_as_read(config)
    }
    /// What its line of fields says that no value can say, its launcher's own words held as not said (`LAUNCHER_DEFAULTS`).
    fn kept_on_fields(&self, config: &BuildFields) -> Vec<String> {
        self.package.kept_with(config, self.launcher_defaults())
    }
    fn launcher_defaults(&self) -> &'static [LauncherDefault] {
        &Self::LAUNCHER_DEFAULTS
    }
    fn talk_model(&self, config: &BuildFields) -> Result<Option<String>, AppError> {
        self.validate(config)?;
        // Basalt's Service.served_names (the same from 0.3.2 to 0.5.5) accepts the pack's basename even when
        // metadata or an operator alias changes the public /v1/models id.
        Ok(self.model_ref(config).rsplit('/').next().map(str::to_string))
    }
    fn model_file_values(&self, config: &BuildFields) -> Vec<(String, String)> {
        self.package.model_file_values(config)
    }
    fn artifact_label(&self, config: &BuildFields, words: &[&str]) -> String {
        self.package.artifact_label(config, words)
    }
    fn preflight_start(&self, config: &BuildFields, _model: &str) -> Result<(), AppError> {
        self.validate(config)
    }
    fn reserved_flags(&self) -> &'static [&'static str] {
        &["--host", "--port", "--model", "--gpu", "--gpu-mode", "--gpu-share"]
    }
    /// What the start promises to keep of the machine's memory (`BasaltPromise`): the pack's dense side, as its own
    /// `BASALTMF` table carries it (issue #203), and the budget of the conversation cache the operator gave the engine
    /// (#618) — it fills as the engine parks conversations, up to the budget, and its number is the operator's, so the
    /// promise does not move with the neighbours. The experts stay out of the promise: the share of them
    /// the engine keeps in RAM is sized from the machine's free memory at the start, and a promise drawn
    /// from it would depend on the neighbours' promises as they depend on it — the circle the owner named
    /// (the note of 2026-11-19 on issue #203). That share is weighed in the need instead, by the engine's
    /// own placement rule over the machine's spare (`BasaltMemory::resident_experts_mib`, step A2.1).
    /// A pack whose table nobody could read promises nothing — absence, not nought —, and so does a start refused for its cache.
    fn ram_reservation(&self, config: &BuildFields, _sizes: &FileSizes, _gpus: Option<&[Value]>, meta: &Value) -> Option<Value> {
        let roles = BuildRoles::of(self.row(), config);
        let promise = BasaltPromise::of(meta.get("sections"), &roles.words())?;
        let experts = "the experts the engine keeps in RAM beside it are weighed in the need by its placement rule";
        let (why, lower) = if promise.cache_mib > 0. {
            let cache_ram = roles.said_as(AliasRole::CacheRam);
            let cache = format!("and its conversation cache of {:.1} GiB ({cache_ram})", promise.cache_mib / 1024.);
            (
                format!("the pack's dense side stays in memory: {:.1} GiB, {cache} — {experts}", promise.dense_mib / 1024.),
                cache_ram,
            )
        } else {
            (
                format!("the pack's dense side stays in memory: {:.1} GiB — {experts}", promise.dense_mib / 1024.),
                "nothing — stop another cell".to_string(),
            )
        };
        Some(json!({"reserveMiB": promise.mib() as i64, "who": "Basalt", "why": why, "lower": lower}))
    }
    /// The experts the start weighed in RAM, for the engine to keep no more (#327): `ToldExperts` — a budget the engine takes, nothing
    /// told and the line's own word, or a refusal before the scout is asked (#342). Never a budget under the least the engine takes.
    fn need_env(&self, ram: &Value, named_high_mib: Option<f64>) -> Result<Vec<(String, String)>, AppError> {
        match ToldExperts::of(ram, named_high_mib) {
            ToldExperts::Budget(mib) => Ok(vec![(Self::BUDGET_ENV.to_string(), (mib.trunc() as i64).to_string())]),
            ToldExperts::Untold => Ok(Vec::new()),
            ToldExperts::Refused(words) => Err(AppError::new(words)),
        }
    }
}

/// What a start tells Basalt of the experts it keeps in RAM (#327), as one of three answers (#342). Basalt takes its budget in whole GiB,
/// from `ExpertBudget::LEAST_GIB` up: 0.5.5 answers `--resident-budget-gib 0` with "needs N > 0" in its log, after the scout has
/// started it — so a figure under the least is never told, and the answer that is not a budget says which of the other two it is.
#[derive(Debug, Clone, PartialEq)]
enum ToldExperts {
    /// The experts the need weighed — by the engine's own rule over the machine's spare (#327), or the operator's budget capped at
    /// the pack's experts (#328) —, held by the ceiling the operator wrote, in MiB: the least budget and more. The launcher takes it
    /// over the line's word and passes it whole GiB down.
    Budget(f64),
    /// Nothing told: the line's own word stands — the operator's budget, or `auto` and the engine's own rule over the free RAM at its
    /// start. So where the caravan did not weigh the experts (a need of no sum: two slots and more, a cache width its rule does not
    /// know, a machine that said nothing of its memory — the form says so before the start), and where they weigh under a GiB with
    /// nothing of the operator's cutting them: the pack's experts are fewer, or the machine's spare leaves less, and the engine's own
    /// rule is the rule they were weighed by.
    Untold,
    /// The ceiling the operator wrote leaves the experts less than the least budget, or nothing at all: no budget the engine takes
    /// fits under it, and the engine's own rule sizes them by the machine's free RAM, not by that ceiling. The words the start is
    /// refused in.
    Refused(String),
}

impl ToldExperts {
    /// The answer for a start's promise with its need (`ram`), under the soft ceiling the operator wrote for the cell (`named_high_mib`).
    /// The experts are the need's weights less the pack's dense side: the promise less the conversation cache it holds beside that side
    /// (`BasaltPromise`, #618). The ceiling holds them to what is left of it once the rest of the need and the room a weighed need keeps
    /// come off it — a rest only a need that says its sum can name.
    fn of(ram: &Value, named_high_mib: Option<f64>) -> Self {
        let promise = ram.get("reserveMiB").and_then(Value::as_f64);
        let need = ram.get("need");
        let weights = need.and_then(|need| need.get("weightsMiB")).and_then(Value::as_f64);
        // The cache as the wire's one reader reads it: a need of before the part was named holds none, and one nobody weighed leaves
        // the dense side — and the experts with it — unknown.
        let cache = need.and_then(|need| MemoryNeed::from_json(need).cache_mib);
        let (Some(promise), Some(weights), Some(cache)) = (promise, weights, cache) else {
            return Self::Untold;
        };
        let experts = (weights - (promise - cache)).max(0.);
        let total = need.and_then(|need| need.get("totalMiB")).and_then(Value::as_f64);
        if let (Some(high), Some(total)) = (named_high_mib, total) {
            let rest = total - experts;
            let left = high - rest - BasaltRunner::ROOM_MIB;
            if experts > 0. && left < experts {
                return if left >= ExpertBudget::LEAST_MIB {
                    Self::Budget(left)
                } else {
                    Self::Refused(Self::squeezed(high, rest, left))
                };
            }
        }
        if experts >= ExpertBudget::LEAST_MIB { Self::Budget(experts) } else { Self::Untold }
    }

    /// The words of a start whose ceiling (`high`) leaves its experts `left` MiB, under the least budget, once the `rest` of the need and
    /// the room come off it: what does not fit, and the least ceiling that leaves a budget the engine takes.
    fn squeezed(high: f64, rest: f64, left: f64) -> String {
        let enough = ((rest + BasaltRunner::ROOM_MIB + ExpertBudget::LEAST_MIB) / 1024.).ceil();
        format!(
            "the memory ceiling ({NAMED_HIGH_FIELD}) of {} GiB leaves Basalt's experts {:.1} GiB of RAM: the rest of the assembly needs \
             {:.1} GiB and {:.0} GiB of room under it, and Basalt keeps its experts in RAM by whole GiB, at least {} GiB. Raise the \
             ceiling to {enough:.0} GiB or more, or clear it — this start is refused (issue #342)",
            high / 1024.,
            left.max(0.) / 1024.,
            rest / 1024.,
            BasaltRunner::ROOM_MIB / 1024.,
            ExpertBudget::LEAST_GIB,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
    use rules::BasaltMemory;

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".to_string(), home: "/home/u".to_string() }).unwrap()
    }

    /// Issue #327: the start tells Basalt the experts it weighed in RAM — the need's weights less the dense side —, a ceiling the
    /// operator wrote holds them lower where it leaves less, and a need of no weights tells nothing.
    #[test]
    fn the_experts_the_start_weighed_are_the_engine_s_budget_and_an_operator_s_ceiling_may_lower_it() {
        let registry = registry();
        let runner = registry.get("basalt");
        let ram = json!({"reserveMiB": 2114, "need": {"weightsMiB": 34127, "kvMiB": 6144, "buffersMiB": 1331, "draftMiB": 786, "totalMiB": 42388}});
        let said = |named: Option<f64>| runner.need_env(&ram, named).unwrap();
        assert_eq!(said(None), vec![(BasaltRunner::BUDGET_ENV.to_string(), "32013".to_string())]);
        assert_eq!(said(Some(48.0 * 1024.)), said(None), "a ceiling above the need lets no more in than the spare holds");
        assert_eq!(said(Some(40.0 * 1024.))[0].1, "29561", "40 GiB less the rest of the need (10375) and the room (1024)");
        assert!(
            runner.need_env(&ram, Some(8.0 * 1024.)).is_err(),
            "defect-history (#342): a ceiling below the rest of the need was told as a budget of 0, and Basalt refused it in its log"
        );
        assert!(
            runner.need_env(&json!({"reserveMiB": 2114, "need": {}}), None).unwrap().is_empty(),
            "negative: weights not weighed"
        );
        assert!(
            registry.get("llama-server").need_env(&ram, None).unwrap().is_empty(),
            "negative: another engine sizes nothing by it"
        );
    }

    /// The live pack of issue #203 as `CellRamPlan::header` hands it, its words and its section table; `experts`: the bytes of its
    /// experts section, `None` for a pack that carries none.
    fn live_meta(experts: Option<u64>) -> Value {
        let mut meta = json!({
            "blockCount": 48, "contextLength": 262144, "headCountKv": 2, "keyLength": 256, "valueLength": 256, "fullAttentionInterval": 4,
            "sections": {"dense": 1_485_688_320u64, "hc8": 712_920_832u64, "meta": 8_240_648u64, "mtp/dense": 116_099_072u64},
        });
        if let Some(bytes) = experts {
            meta["sections"]["experts"] = json!(bytes);
        }
        meta
    }

    /// The promise and the need a start of `fields` carries for the live pack (`live_meta`) on a machine of `spare_mib` spare: the
    /// runner's own promise, and the need beside it.
    fn carried(meta: &Value, fields: Value, spare_mib: Option<f64>) -> Value {
        let config: BuildFields = serde_json::from_value(fields).unwrap();
        let registry = registry();
        let runner = registry.get("basalt");
        let config = BuildRoles::before(runner.row(), &config);
        let mut ram = runner.ram_reservation(&config, &FileSizes::new(), None, meta).unwrap();
        let roles = BuildRoles::of(runner.row(), &config).words();
        let promise = BasaltPromise::of(meta.get("sections"), &roles).unwrap();
        ram["need"] = MemoryNeed::of_basalt(promise, meta, &roles, spare_mib).to_json();
        ram
    }

    /// Issue #342, case 1: experts the caravan did not weigh — two slots and more, a cache width its rule does not know, a machine that
    /// said nothing of its memory — are told nothing: the need's weights are its dense side alone there, and their difference of nought
    /// was told as a budget of 0, which Basalt 0.5.5 refuses in its log ("needs N > 0"). The line's `auto` leaves the engine its own rule,
    /// a ceiling the operator wrote included — with no sum, nothing names the rest it would leave.
    #[test]
    fn experts_the_caravan_did_not_weigh_are_told_nothing() {
        let registry = registry();
        let runner = registry.get("basalt");
        let meta = live_meta(Some(50_292_326_400));
        let spare = Some(53_341.0);
        for (why, fields, spare) in [
            ("two slots", json!({"CTX_SIZE": "262144", "PARALLEL": "2"}), spare),
            ("a k8v4 cache", json!({"CTX_SIZE": "262144", "KV_CACHE_DTYPE": "k8v4"}), spare),
            ("a machine that said nothing", json!({"CTX_SIZE": "262144", "PARALLEL": "1"}), None),
        ] {
            let ram = carried(&meta, fields, spare);
            assert_eq!(ram["need"]["totalMiB"], Value::Null, "{why}: the need says no sum");
            for named in [None, Some(8.0 * 1024.), Some(40.0 * 1024.)] {
                assert_eq!(
                    runner.need_env(&ram, named).unwrap(),
                    vec![],
                    "{why}, ceiling {named:?}: nothing told — not a budget of 0"
                );
            }
        }
        // 53 341 − 2048 (the launcher's reserve) − 4096 (the file cache's floor) − 2104.6 (dense) − 6144 (tail) − 1331.2 (buffers).
        let weighed = carried(&meta, json!({"CTX_SIZE": "262144", "PARALLEL": "1"}), spare);
        assert_eq!(
            runner.need_env(&weighed, None).unwrap()[0].1,
            "37617",
            "negative: one slot of a width the rule knows is weighed and told"
        );
    }

    /// Issue #342, cases 2 and 3: the ceiling the operator wrote stands under the rest of the need, or leaves the experts less than a GiB —
    /// which whole GiB down was a budget of 0. The start is refused in words that name the ceiling, the rest, and the ceiling that is
    /// enough; a ceiling of exactly that much is told the least budget.
    #[test]
    fn a_ceiling_that_leaves_the_experts_under_a_gib_refuses_the_start_in_words() {
        let registry = registry();
        let runner = registry.get("basalt");
        let ram = carried(&live_meta(Some(50_292_326_400)), json!({"CTX_SIZE": "262144", "PARALLEL": "1"}), Some(53_341.0));
        let experts = ram["need"]["weightsMiB"].as_f64().unwrap() - ram["reserveMiB"].as_f64().unwrap();
        let rest = ram["need"]["totalMiB"].as_f64().unwrap() - experts;
        // The dense side 2104.6, the tail 6144, the buffers 1331.2 and the draft 110.7: 9690.5 MiB, to the wire's whole MiB.
        assert!((rest - 9690.5).abs() < 2., "the rest of the need: {rest}");
        let enough = ((rest + 1024. + ExpertBudget::LEAST_MIB) / 1024.).ceil();
        assert_eq!(enough, 12., "the rest, the room and the least budget: 11.5 GiB, and the next whole GiB");
        for (gib, why) in [
            (8.0, "under the rest of the need: no expert fits (case 2)"),
            (10.0, "over the rest, under the rest and the room: nought left all the same"),
            (11.0, "550 MiB left, whole GiB down a budget of 0 (case 3)"),
            (11.25, "805 MiB left: the operator's figure as written, a fraction of a GiB included"),
        ] {
            let refused = runner.need_env(&ram, Some(gib * 1024.)).unwrap_err();
            let words = [
                format!("of {gib} GiB"),
                format!("needs {:.1} GiB", rest / 1024.),
                "at least 1 GiB".into(),
                "12 GiB or more, or clear it".into(),
            ];
            for word in words {
                assert!(refused.message.contains(&word), "{why}: «{word}» in «{}»", refused.message);
            }
        }
        let least = runner.need_env(&ram, Some(enough * 1024.)).unwrap();
        let told: f64 = least[0].1.parse().unwrap();
        assert!(
            (ExpertBudget::LEAST_MIB..2048.).contains(&told),
            "negative: the ceiling the words name leaves the least budget: {told}"
        );
    }

    /// Issue #342, case 3 with nothing of the operator's cutting: experts weighed under a GiB — the machine's spare leaves less, or
    /// the pack carries fewer — are the engine's own rule's figure, and a pack of no experts has none to tell. Nothing is told, and
    /// nothing is refused: the engine sizes them by the rule they were weighed by.
    #[test]
    fn experts_weighed_under_a_gib_with_nothing_cutting_them_are_left_to_the_engine() {
        let registry = registry();
        let runner = registry.get("basalt");
        let fields = || json!({"CTX_SIZE": "32768", "PARALLEL": "1"});
        let meta = live_meta(Some(50_292_326_400));
        let dense = BasaltMemory::dense_mib(meta.get("sections")).unwrap();
        // The spare less the launcher's reserve, the file cache's floor, the dense side, the 768 MiB tail and the buffers: 500 MiB.
        let tight = 2048. + 4096. + dense + 768. + BasaltMemory::SERVE_BUFFERS_MIB + 500.;
        let ram = carried(&meta, fields(), Some(tight));
        let experts = ram["need"]["weightsMiB"].as_f64().unwrap() - ram["reserveMiB"].as_f64().unwrap();
        assert!((1.0..1024.).contains(&experts), "the case: a weighed share under a GiB, {experts} MiB");
        assert_eq!(runner.need_env(&ram, None).unwrap(), vec![], "a tight machine: the engine's own rule");
        assert_eq!(runner.need_env(&ram, Some(64. * 1024.)).unwrap(), vec![], "a ceiling that cuts nothing changes nothing");
        let few = carried(&live_meta(Some(700 * 1024 * 1024)), fields(), Some(53_341.));
        assert_eq!(
            runner.need_env(&few, None).unwrap(),
            vec![],
            "a pack of 700 MiB of experts: the engine keeps them all, as weighed"
        );
        let none = carried(&live_meta(None), fields(), Some(53_341.));
        assert_eq!(runner.need_env(&none, None).unwrap(), vec![], "a pack of no experts: none to tell");
        assert_eq!(
            runner.need_env(&none, Some(2.0 * 1024.)).unwrap(),
            vec![],
            "negative: a ceiling under such a pack's need is no budget of experts to refuse"
        );
    }

    /// Issue #328: the budget the operator named in the alias's field rides the line as the engine's own flag, `auto` where
    /// nothing is asked, and a word that is no budget is refused at the start — never started as «nothing asked».
    #[test]
    fn a_budget_the_operator_named_rides_the_line_and_a_word_that_is_no_budget_is_refused() {
        let registry = registry();
        let runner = registry.get("basalt");
        let mut config: BuildFields = serde_json::from_value(json!({"MODEL_FILE": "model/author/quant/a.basalt"})).unwrap();
        assert!(
            runner.command(&config).unwrap().contains(" --resident-budget-gib auto "),
            "nothing asked: the engine's own rule"
        );
        config.insert("BASALT_RESIDENT_GIB".into(), json!(""));
        assert!(runner.command(&config).unwrap().contains(" --resident-budget-gib auto "), "an empty field is no value");
        for good in ["1", "30", "4096"] {
            config.insert("BASALT_RESIDENT_GIB".into(), json!(good));
            let line = runner.command(&config).unwrap();
            assert!(line.contains(&format!(" --resident-budget-gib {good} ")), "{good} GiB rides the line: {line}");
        }
        for bad in ["0", "4097", "1.5", "lots"] {
            config.insert("BASALT_RESIDENT_GIB".into(), json!(bad));
            assert_eq!(
                runner.command(&config).unwrap_err().message,
                "BASALT_RESIDENT_GIB must be 1..4096 (GiB of experts in RAM)",
                "negative: {bad} is refused at the start, not started as «nothing asked»"
            );
        }
    }

    /// Issue #328: a named budget is weighed into the need (`ExpertBudget`), so what the start tells the engine (#327) is that
    /// budget — not the engine's own rule over the spare —, and a ceiling the operator wrote holds it lower as it holds the rule's.
    #[test]
    fn the_need_weighed_by_a_named_budget_is_what_the_start_tells_the_engine() {
        let registry = registry();
        let runner = registry.get("basalt");
        // The live pack of issue #203 as `CellRamPlan::header` hands it: its words and its section table.
        let meta = json!({
            "blockCount": 48, "contextLength": 262144, "headCountKv": 2, "keyLength": 256, "valueLength": 256, "fullAttentionInterval": 4,
            "sections": {"dense": 1_485_688_320u64, "hc8": 712_920_832u64, "meta": 8_240_648u64, "experts": 50_292_326_400u64},
        });
        let ram = |gib: &str| {
            let config: BuildFields =
                serde_json::from_value(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "BASALT_RESIDENT_GIB": gib})).unwrap();
            let config = BuildRoles::before(runner.row(), &config);
            // The machine said nothing of its memory: a named budget is weighed all the same.
            let roles = BuildRoles::of(runner.row(), &config).words();
            let promise = BasaltPromise::of(meta.get("sections"), &roles).unwrap();
            let need = MemoryNeed::of_basalt(promise, &meta, &roles, None);
            json!({"reserveMiB": promise.mib() as i64, "need": need.to_json()})
        };
        let told = |ram: &Value, named: Option<f64>| runner.need_env(ram, named).unwrap();
        assert_eq!(told(&ram("30"), None), vec![(BasaltRunner::BUDGET_ENV.to_string(), "30720".to_string())]);
        // The need's weights here sit on the promise's dense side, whole MiB, as the plan and the start weigh them (`BasaltPromise`):
        // the whole set is told whole MiB down. This test weighed them on the dense side's fraction before #618, and said 47963.
        assert_eq!(
            told(&ram("64"), None)[0].1,
            "47962",
            "over the pack's experts: the whole set (47 962.9 MiB, whole MiB down), no more"
        );
        let rest = ram("30")["need"]["totalMiB"].as_i64().unwrap() - 30_720;
        assert_eq!(
            told(&ram("30"), Some(36.0 * 1024.))[0].1,
            (36 * 1024 - rest - 1024).to_string(),
            "a ceiling the operator wrote holds it lower: 36 GiB less the rest of the need and the room"
        );
        assert_ne!(told(&ram("30"), None), told(&ram("31"), None), "negative: another budget is another figure");
    }

    /// Issue #328: the bounds of the budget the runner takes are the alias's own kind in the dictionary — one fact, held by
    /// this test in the two places it is said —, and Basalt's package carries the alias in the budget's field.
    #[test]
    fn the_budget_s_bounds_are_the_alias_s_kind() {
        let table = crate::domain::aliases::ready::ReadyAliasesTable::get().unwrap();
        let alias = table.by_key("experts-in-ram-gib").unwrap();
        assert_eq!(
            alias.template.agent_kind(),
            json!({"type": "integer", "min": ExpertBudget::LEAST_GIB, "max": ExpertBudget::MOST_GIB})
        );
        let registry = registry();
        let carrier = crate::domain::aliases::BuildRoles::field_of(
            registry.get("basalt").row(),
            rules::AliasRole::from_id("experts-in-ram-gib").unwrap(),
        );
        assert_eq!(carrier, Some("BASALT_RESIDENT_GIB"));
    }

    /// Issue #618: the alias `cache-ram` (`CACHE_RAM`, MiB) reaches Basalt's engine as `--conversation-cache-mib`, a group of the
    /// package's line after the pack. Nothing asked and 0 leave the line of before word for word, a budget rides it, and -1 —
    /// llama.cpp's «no limit», which Basalt does not take — is refused in words before the scout is asked, as any word that is no budget.
    #[test]
    fn the_conversation_cache_rides_the_line_above_nought_and_minus_one_is_refused() {
        let registry = registry();
        let runner = registry.get("basalt");
        let line = |cache: Option<Value>| {
            let mut config: BuildFields = serde_json::from_value(json!({"MODEL_FILE": "model/author/quant/a.basalt"})).unwrap();
            if let Some(cache) = cache {
                config.insert("CACHE_RAM".into(), cache);
            }
            runner.command(&config)
        };
        let before = line(None).unwrap();
        assert!(!before.contains("--conversation-cache-mib"), "nothing asked: no cache — {before}");
        for off in [json!(""), json!("0"), json!(0)] {
            assert_eq!(line(Some(off.clone())).unwrap(), before, "{off}: the line of before, word for word");
        }
        let said = line(Some(json!("6144"))).unwrap();
        assert!(said.contains(" --conversation-cache-mib 6144"), "the budget rides the line: {said}");
        assert_eq!(said.replacen(" --conversation-cache-mib 6144", "", 1), before, "and nothing else of the line moves");
        // `+6144` and `-0` too: the start line would carry them as typed, past `unless`, to a launcher that takes digits alone.
        for bad in [json!("-1"), json!(-1), json!("1048577"), json!("lots"), json!("+6144"), json!("-0")] {
            assert_eq!(
                line(Some(bad.clone())).unwrap_err().message,
                "CACHE_RAM must be 0..1048576 for Basalt (MiB of RAM for its conversation cache, 0 for none): -1, no limit, is llama.cpp's word",
                "negative: {bad} is refused before the scout"
            );
        }
        let mut refused: BuildFields =
            serde_json::from_value(json!({"MODEL_FILE": "model/author/quant/a.basalt", "CACHE_RAM": "-1"})).unwrap();
        assert!(
            runner.preflight_start(&BuildRoles::before(runner.row(), &refused), "a.basalt").is_err(),
            "the start's own check refuses it too"
        );
        refused.insert("CACHE_RAM".into(), json!("6144"));
        assert!(
            runner.preflight_start(&BuildRoles::before(runner.row(), &refused), "a.basalt").is_ok(),
            "negative: a budget starts"
        );
    }

    /// Issue #618: the engine fills its conversation cache as it parks conversations, up to the budget — RAM the promise keeps from the
    /// neighbours beside the dense side, whole. Nothing asked promises the dense side alone, as before; a word Basalt refuses promises
    /// nothing, as its start is refused.
    #[test]
    fn the_promise_holds_the_conversation_cache_beside_the_dense_side() {
        let registry = registry();
        let runner = registry.get("basalt");
        let meta = json!({"sections": {
            "dense": 1_485_688_320u64, "dense.index": 93_449u64, "hc8": 712_920_832u64, "meta": 8_240_648u64,
            "experts": 50_292_326_400u64, "experts.layout": 1_449u64,
        }});
        let promised = |cache: &str| {
            let config: BuildFields = serde_json::from_value(json!({"CACHE_RAM": cache})).unwrap();
            runner.ram_reservation(&BuildRoles::before(runner.row(), &config), &FileSizes::new(), None, &meta)
        };
        assert_eq!(promised("").unwrap()["reserveMiB"], 2104, "nothing asked: the dense side alone, as before");
        assert_eq!(promised("0").unwrap()["reserveMiB"], 2104, "a budget of nought: the same");
        let said = promised("6144").unwrap();
        assert_eq!(said["reserveMiB"], 2104 + 6144, "the dense side and the whole budget");
        assert!(
            said["why"].as_str().is_some_and(|why| why.contains("conversation cache")),
            "the promise says what it weighed: {said}"
        );
        assert!(promised("-1").is_none(), "negative: a word Basalt refuses promises nothing — its start is refused");
    }

    /// Issue #618: the cache rides the promise, not the experts. What the start tells the engine of its experts (#327) is the need's
    /// weights less the dense side alone: a named budget is told as it was, and the engine's own rule over the machine's spare leaves the
    /// cache its room — the experts it is told are the budget fewer.
    #[test]
    fn the_conversation_cache_is_no_expert_the_start_tells() {
        let registry = registry();
        let runner = registry.get("basalt");
        let meta = live_meta(Some(50_292_326_400));
        let told = |fields: Value| runner.need_env(&carried(&meta, fields, Some(53_341.0)), None).unwrap();
        let budget =
            |cache: &str| told(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "BASALT_RESIDENT_GIB": "30", "CACHE_RAM": cache}));
        assert_eq!(
            budget("6144"),
            vec![(BasaltRunner::BUDGET_ENV.to_string(), "30720".to_string())],
            "a named budget, as it was"
        );
        assert_eq!(budget(""), budget("6144"));
        let auto = |cache: &str| told(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "CACHE_RAM": cache}))[0].1.clone();
        assert_eq!(auto(""), "37617", "the engine's own rule over the spare, as before");
        assert_eq!(auto("6144"), (37617 - 6144).to_string(), "the cache's room comes off the spare before the experts");
    }

    /// Issue #618: the bounds of the cache the runner takes are the alias `cache-ram`'s own kind in the dictionary — its most, and the
    /// -1 of llama.cpp's «no limit» it refuses —, one fact held by this test in the places it is said, and Basalt's package carries the
    /// alias in the field every engine that carries it shares.
    #[test]
    fn the_cache_s_bounds_are_the_alias_s_kind() {
        let table = crate::domain::aliases::ready::ReadyAliasesTable::get().unwrap();
        let alias = table.by_key("cache-ram").unwrap();
        assert_eq!(alias.template.agent_kind(), json!({"type": "integer", "min": -1, "max": 1_048_576}));
        let registry = registry();
        for runner in ["basalt", "llama-server", "prism", "strata", "strata-ds"] {
            let carrier = crate::domain::aliases::BuildRoles::field_of(
                registry.get(runner).row(),
                rules::AliasRole::from_id("cache-ram").unwrap(),
            );
            assert_eq!(carrier, Some("CACHE_RAM"), "{runner}: one field for every engine");
        }
    }

    #[test]
    fn talk_names_the_real_pack_instead_of_omitting_or_guessing_the_model() {
        let registry = registry();
        let runner = registry.get("basalt");
        let config = serde_json::from_value(json!({"MODEL_FILE":"model/author/IQ1_S/Qwen pack.basalt"})).unwrap();
        assert_eq!(runner.talk_model(&config).unwrap().as_deref(), Some("Qwen pack.basalt"));
        assert!(runner.talk_model(&BuildFields::new()).is_err());
        let gguf = serde_json::from_value(json!({"MODEL_FILE":"model/author/Q8/a.gguf"})).unwrap();
        assert_eq!(runner.talk_model(&gguf).unwrap().as_deref(), Some("a.gguf"), "#720: any file is tried, and named as it is");
    }
    #[test]
    fn a_pack_has_typed_settings_and_never_claims_gguf() {
        let registry = registry();
        let runner = registry.get("basalt");
        let mut config: BuildFields = serde_json::from_value(
            json!({"MODEL_FILE":"model/author/quant/a.basalt","CTX_SIZE":"4096","PARALLEL":"2","KV_CACHE_DTYPE":"q4_0"}),
        )
        .unwrap();
        let line = runner.command(&config).unwrap();
        assert!(line.contains("--context 4096 --parallel 2 --kv q4_0"));
        config.insert("PARALLEL".into(), json!("9"));
        assert!(runner.command(&config).is_err());
        config.insert("PARALLEL".into(), json!("2"));
        config.insert("KV_CACHE_DTYPE".into(), json!("q8_0"));
        assert_eq!(
            runner.command(&config).unwrap_err().message,
            "KV_CACHE_DTYPE must be auto, fp16, int8, q4_0, k8v4 or fp8 for Basalt",
            "a type its row's carrier does not offer, named with the ones it does"
        );
        config.insert("KV_CACHE_DTYPE".into(), json!("fp8"));
        assert!(runner.command(&config).is_ok(), "negative: one it offers");
        config.insert("PARALLEL".into(), json!("2"));
        config.insert("MODEL_FILE".into(), json!("a.gguf"));
        assert!(
            runner.command(&config).is_ok(),
            "#720: a file is not refused by its ending; Basalt's start says what it cannot read"
        );
        config.insert("MODEL_FILE".into(), json!(""));
        assert!(runner.command(&config).is_err(), "negative: a build of no file has nothing to start");
        assert!(runner.row().gguf_archs.is_empty());
        let reservation = runner.vram_reservation(&BuildFields::new(), &[json!({"index":0,"memoryTotalMiB":32768})]).unwrap();
        assert_eq!(reservation["reserveMiB"], json!(256));
        assert_eq!(runner.vram_plan()["takesFree"], json!(true));
        assert!(runner.vram_reservation(&BuildFields::new(), &[]).is_none());
    }

    /// Issue #203: the promise is the dense side as the pack's table carries it; the experts, the mapped
    /// `gguf` and the draft side stay out of it — the engine sizes its expert cache itself, and a promise
    /// drawn from that appetite would promise the machine what the next start may not take.
    #[test]
    fn the_promise_is_the_packs_dense_side_read_from_its_table() {
        let registry = registry();
        let runner = registry.get("basalt");
        let table = json!({
            "dense": 1_485_688_320u64, "dense.index": 93_449u64, "hc8": 712_920_832u64, "meta": 8_240_648u64,
            "experts": 50_292_326_400u64, "experts.layout": 1_449u64, "gguf": 58_924_268_544u64, "mtp/dense": 116_099_072u64,
        });
        let sizes = FileSizes::new();
        let said = runner.ram_reservation(&BuildFields::new(), &sizes, None, &json!({"sections": table})).unwrap();
        // dense + dense.index + experts.layout + hc8 + meta = 2 206 951_698 bytes.
        assert_eq!(said["reserveMiB"], 2104, "the dense side, to the MiB, and not the experts' 47 962 with it");
        assert!(said["why"].as_str().is_some_and(|why| why.contains("dense side")), "the promise says what it weighed");
        let only = json!({"sections": {"experts": 100u64, "gguf": 999u64}});
        assert!(
            runner.ram_reservation(&BuildFields::new(), &sizes, None, &only).is_none(),
            "negative: a pack of nothing but the disk side promises nothing — the absence, not a nought"
        );
        assert!(
            runner.ram_reservation(&BuildFields::new(), &sizes, None, &json!({})).is_none(),
            "negative: a pack whose table was never read promises nothing"
        );
    }

    /// Issue #720: a build may try any file on Basalt — a GGUF, a Strata pack —, and what Basalt cannot read fails its start, in its log;
    /// the caravan no longer guesses by the ending of a name what an engine takes. A build that names no file is still refused before
    /// the scout is asked: there is nothing to start.
    #[test]
    fn a_file_of_any_ending_is_tried_and_a_build_of_none_is_refused() {
        let registry = registry();
        let runner = registry.get("basalt");
        for model in
            ["Qwen/author/Q4/qwen-Q4.gguf", "Hy4-Flash-Strata/strata-engine/Hy4-Flash-SQ-64.strata", "Qwen/author/IQ1/q.basalt"]
        {
            let config: BuildFields = serde_json::from_value(json!({"MODEL_FILE": model})).unwrap();
            assert!(runner.preflight_start(&config, model).is_ok(), "{model}: no refusal by the ending");
        }
        let none = runner.preflight_start(&BuildFields::new(), "").unwrap_err();
        assert!(none.message.contains("no model"), "negative: a build of no file is refused in words: {}", none.message);
    }
}
