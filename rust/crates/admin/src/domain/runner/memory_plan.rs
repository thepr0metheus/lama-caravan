//! The package's memory rule, shared by the start and the browser.

use super::{CardsField, LauncherSpec};
use crate::domain::aliases::BuildRoles;
use rules::{AliasRole, AppError, Coerce, PyRepr, RoleWords};
use serde_json::{Map, Value, json};
use toml::{Table, Value as Toml};

use super::memory_inputs::MemoryInputs;

/// How the caravan weighs what a version of the engine takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryRule {
    /// By the model's GGUF.
    Gguf,
    /// This many MiB, whatever the model.
    Fixed(i64),
    /// What is free on its cards, which the engine sizes itself to (#410): the least a start needs free on its card (`floor_mib`), and
    /// what the engine leaves free there itself (`reserve_mib`), each `None` where the package does not say it.
    Free {
        /// The least a start needs free on its card; none: the package names no least, and a start asks its card nothing.
        floor_mib: Option<i64>,
        /// What the engine leaves free on its card by itself, for the page's estimate; none: it leaves nothing of its own.
        reserve_mib: Option<i64>,
    },
    /// A share of each card it lands on, which the engine takes at its start whatever its model (#411).
    Share(CardShare),
    /// By no figure of the caravan's: the package says that its engine is to be measured, and a start reserves nothing by it.
    Measure,
}

impl MemoryRule {
    /// Its word in the package.
    pub fn word(self) -> &'static str {
        match self {
            Self::Gguf => "gguf",
            Self::Fixed(_) => "fixed",
            Self::Free { .. } => "free",
            Self::Share(_) => "share",
            Self::Measure => "measure",
        }
    }
}

/// What the build's value of the role `vram-reserve` leaves to others on its card (#410), in MiB: the one reading of it, for the start's
/// reservation and the line that tells the engine.
pub struct VramReserve;

impl VramReserve {
    /// The MiB the build leaves to others: none where it says none; a word that is no whole number of MiB is refused by the name the
    /// operator gives it, never read as none.
    pub fn mib(roles: &BuildRoles) -> Result<i64, AppError> {
        Self::read(&roles.words(), &roles.said_as(AliasRole::VramReserve))
    }

    fn read(words: &RoleWords, name: &str) -> Result<i64, AppError> {
        let Some(raw) = words.word(AliasRole::VramReserve) else {
            return Ok(0);
        };
        raw.parse()
            .ok()
            .filter(|_| raw.chars().all(|letter| letter.is_ascii_digit()))
            .ok_or_else(|| AppError::new(format!("{} must be a number of MiB, not {}", name, PyRepr::of(raw))))
    }
}

/// The share of each card an engine takes at its start, whatever its model (`rule = "share"`, #411): the package's own, for a start
/// whose value of the role `gpu-memory` says none. The one reading of a start's share, for what it reserves on its card and the page's estimate.
#[derive(Debug, Clone, Copy)]
pub struct CardShare {
    share: f64,
}

/// A share is a number the format held finite (`memory.share`): two are one share where their bits are one.
impl PartialEq for CardShare {
    fn eq(&self, other: &Self) -> bool {
        self.share.to_bits() == other.share.to_bits()
    }
}

impl Eq for CardShare {}

impl CardShare {
    /// The share a package says.
    pub fn new(share: f64) -> Self {
        Self { share }
    }

    /// The package's own share.
    pub fn share(self) -> f64 {
        self.share
    }

    /// What a start of a build saying `roles` reserves on a card of `total_mib` MiB: its share of the whole card, and that in words. The
    /// share is the number its value of the role `gpu-memory` says.
    fn on_card(self, roles: &RoleWords, total_mib: f64) -> (i64, String) {
        // absent-ok: the package's share is the engine's own, for a value empty or of no number, and for a build that says no share.
        let share = roles.number(AliasRole::GpuMemory).unwrap_or(self.share);
        ((share * total_mib).trunc() as i64, format!("{share:.2} × {:.1} GiB", total_mib / 1024.0))
    }

    /// The whole memory of the card `device` among the machine's `gpus`; none where the machine reports no such card, or no size of it.
    fn total_mib(gpus: &[Value], device: i64) -> Option<f64> {
        let card = gpus.iter().find(|gpu| Coerce::str_of(gpu.get("index")) == device.to_string())?;
        card.get("memoryTotalMiB")
            .filter(|said| Coerce::truthy(Some(*said)))
            .and_then(Coerce::float)
            .filter(|total| *total != 0.0)
    }
}

/// The weights a start keeps in the machine's memory under `ram = "offload"` (#411): the GiB the role `cpu-offload` says, on each
/// card the start takes; they stay there and come to the card for every pass. The one reading of that role for a start's promise.
pub struct RamOffload;

impl RamOffload {
    /// What a start of the build keeps over `cards` cards, `{reserveMiB, who, lower, why}`; none where it says no number of GiB above
    /// nought.
    fn promise(inputs: &MemoryInputs, who: &str) -> Option<Value> {
        let cards = inputs.cards().count();
        let gib = inputs.words.number(AliasRole::CpuOffload).filter(|gib| *gib > 0.0)?;
        Some(json!({
            "reserveMiB": (gib * 1024.0 * f64::from(cards)).trunc() as i64,
            "who": who,
            "lower": inputs.offload,
            "why": format!("{gib} GiB of weights on each of {cards} card(s) stay in memory and come to the card for every pass"),
        }))
    }
}

/// What stays in the machine's memory beside its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ram {
    Nothing,
    Resident,
    FreeLess(i64),
    /// What the field of `cpu-offload` says of each card (`RamOffload`).
    Offload,
}

impl Ram {
    fn word(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Resident => "resident",
            Self::FreeLess(_) => "free-less",
            Self::Offload => "offload",
        }
    }
}

/// A validated package's memory facts. The row retains the words for the lifetime of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryPlan<'a> {
    rule: Option<MemoryRule>,
    who: Option<&'a str>,
    why: Option<&'a str>,
    ram: Option<Ram>,
    // Older packages can still say what the launcher asks of a card, including zero.
    launcher_mib: Option<i64>,
}

impl<'a> MemoryPlan<'a> {
    /// No rule or figures are known.
    pub const UNSAID: Self = Self { rule: None, who: None, why: None, ram: None, launcher_mib: None };

    /// Read a package held to the format. Old launcher fields keep their meaning for existing packages.
    pub(super) fn of(doc: &'a Table) -> Self {
        let memory = doc.get("memory").and_then(Toml::as_table);
        let launcher = doc.get("launcher").and_then(Toml::as_table);
        let launcher_ram = launcher.and_then(|part| part.get("ram")).and_then(Toml::as_table);
        let text = |part: Option<&'a Table>, name: &str| part.and_then(|part| part.get(name)).and_then(Toml::as_str);
        let whole = |part: Option<&Table>, name: &str| part.and_then(|part| part.get(name)).and_then(Toml::as_integer);
        let number = |name: &str| {
            let said = memory.and_then(|part| part.get(name));
            said.and_then(Toml::as_float).or_else(|| said.and_then(Toml::as_integer).map(|whole| whole as f64))
        };
        let llama = doc.get("cell").and_then(Toml::as_table).and_then(|cell| cell.get("llama_config")).and_then(Toml::as_bool);
        let rule = match text(memory, "rule") {
            Some("fixed") => whole(memory, "fixed_mib").map(MemoryRule::Fixed),
            Some("free") => {
                Some(MemoryRule::Free { floor_mib: whole(memory, "floor_mib"), reserve_mib: whole(memory, "reserve_mib") })
            }
            Some("share") => number("share").map(|share| MemoryRule::Share(CardShare::new(share))),
            Some("measure") => Some(MemoryRule::Measure),
            Some("gguf") => Some(MemoryRule::Gguf),
            _ if llama == Some(true) => Some(MemoryRule::Gguf),
            _ => None,
        };
        let ram = match text(memory, "ram").or_else(|| text(launcher_ram, "keeps").filter(|_| llama != Some(true))) {
            Some("nothing") => Some(Ram::Nothing),
            Some("resident") => Some(Ram::Resident),
            Some("free-less") => {
                whole(memory, "ram_reserve_mib").or_else(|| whole(launcher_ram, "reserve_mib")).map(Ram::FreeLess)
            }
            Some("offload") => Some(Ram::Offload),
            _ => None,
        };
        Self {
            rule,
            who: text(memory, "who").or_else(|| text(launcher, "vram_who")),
            why: text(memory, "why").or_else(|| text(launcher, "vram_why")),
            ram,
            launcher_mib: whole(launcher, "vram_mib"),
        }
    }

    /// Keep the words with the rest of a row. A linked package checked without making a row can borrow them for the check.
    pub(super) fn keep(self, text: impl Fn(&str) -> &'static str) -> MemoryPlan<'static> {
        MemoryPlan {
            rule: self.rule,
            who: self.who.map(&text),
            why: self.why.map(text),
            ram: self.ram,
            launcher_mib: self.launcher_mib,
        }
    }

    /// The package's rule, including the GGUF rule implied by llama.cpp's settings.
    pub fn rule(self) -> Option<MemoryRule> {
        self.rule
    }

    fn fixed_mib(self) -> Option<i64> {
        match self.rule {
            Some(MemoryRule::Fixed(mib)) => Some(mib),
            _ => None,
        }
    }

    fn reservation_mib(self) -> Option<i64> {
        if self.rule == Some(MemoryRule::Gguf) {
            return None;
        }
        self.fixed_mib().or(self.launcher_mib)
    }

    /// What a start reserves on `device`, the one card it lands on among the machine's `gpus`: a fixed figure; the least an engine that
    /// takes what is free needs there plus what the field of its `vram-reserve` leaves to others — none for such a field that holds no
    /// number, which the start refuses by its line, and none where the package names no least; or the share of the whole card a start
    /// takes, by its value of the role `gpu-memory` — none where the machine reports no size of that card. `lower` names the role a page
    /// lowers it by: the field the operator fills, where the engine hears the role.
    pub(super) fn vram_reservation(self, inputs: &MemoryInputs, device: i64, gpus: &[Value]) -> Option<Value> {
        let (mib, more, lower) = match self.rule {
            Some(MemoryRule::Free { floor_mib, .. }) => {
                let extra = VramReserve::read(&inputs.words, &inputs.reserve).ok()?;
                let more = if extra == 0 { String::new() } else { format!(", plus {extra} MiB left to others") };
                (floor_mib? + extra, more, inputs.reserve.clone())
            }
            Some(MemoryRule::Share(share)) => {
                let (mib, figures) = share.on_card(&inputs.words, CardShare::total_mib(gpus, device)?);
                let gap = if self.why.is_some() { " " } else { "" };
                (mib, format!("{gap}{figures}"), inputs.share.clone())
            }
            _ => (self.reservation_mib()?, String::new(), String::new()),
        };
        let why = format!("{}{more}", self.why.unwrap_or(""));
        Some(json!({"device": device, "reserveMiB": mib, "who": self.who.unwrap_or(""), "why": why, "lower": lower}))
    }

    /// How a start takes VRAM, for the page's estimate: a fixed figure; the share of each card it takes, the package's own (#411); or
    /// what is free — on the cards its field names (`cards`), with the least it needs free, what the engine leaves free itself and the
    /// field of its `vram-reserve`, each where said.
    pub(super) fn vram_plan(self, reserve_field: Option<&str>, cards: Option<CardsField>) -> Value {
        if let Some(MemoryRule::Share(share)) = self.rule {
            return json!({"share": share.share()});
        }
        let Some(MemoryRule::Free { floor_mib, reserve_mib }) = self.rule else {
            return self.reservation_mib().map_or(Value::Null, |mib| json!({"fixedMiB": mib}));
        };
        let mut plan = Map::new();
        plan.insert("takesFree".to_string(), json!(true));
        if let Some(cards) = cards {
            plan.insert("everyCard".to_string(), json!(true));
            plan.insert("deviceField".to_string(), json!(cards.field()));
        }
        for (key, said) in [("floorMiB", floor_mib.map(Value::from)), ("reserveMiB", reserve_mib.map(Value::from))] {
            if let Some(said) = said {
                plan.insert(key.to_string(), said);
            }
        }
        if let Some(field) = reserve_field {
            plan.insert("reserveField".to_string(), json!(field));
        }
        Value::Object(plan)
    }

    pub(super) fn keeps_ram(self) -> bool {
        matches!(self.ram, Some(Ram::Resident | Ram::FreeLess(_) | Ram::Offload))
    }

    /// What a start leaves free on its card where its engine takes all that is free there, in MiB: what the engine leaves by itself and what
    /// the build leaves to others (#753). None under another rule, which says what is taken and not what is left.
    pub(super) fn leaves_on_card(self, inputs: &MemoryInputs) -> Option<f64> {
        let Some(MemoryRule::Free { reserve_mib, .. }) = self.rule else { return None };
        // absent-ok: a word of no number leaves nothing by it, and the start refuses it by its own line.
        let more = VramReserve::read(&inputs.words, &inputs.reserve).unwrap_or(0);
        // absent-ok: an engine whose package names no reserve leaves nothing of its own.
        Some((reserve_mib.unwrap_or(0) + more) as f64)
    }

    /// Whether a start takes a share of its card whatever its model (#411): what its last run held says nothing of another card.
    pub(super) fn takes_share(self) -> bool {
        matches!(self.rule, Some(MemoryRule::Share(_)))
    }

    /// What a start keeps in the machine's memory by its package's rule: under `ram = "offload"`, the GiB the field of `cpu-offload`
    /// (`field`) says on each of its `cards` cards; none under another rule, or for a row that carries no such field.
    pub(super) fn ram_reservation(self, inputs: &MemoryInputs) -> Option<Value> {
        if self.ram != Some(Ram::Offload) {
            return None;
        }
        RamOffload::promise(inputs, self.who.unwrap_or(""))
    }

    pub(super) fn ram_plan(self) -> Value {
        match self.ram {
            Some(Ram::FreeLess(mib)) => json!({"takesFree": true, "reserveMiB": mib, "floorMiB": mib}),
            _ => Value::Null,
        }
    }

    /// The memory part of the internal row snapshot.
    pub(super) fn fields(self) -> Value {
        if self == Self::UNSAID {
            return Value::Null;
        }
        let ram_reserve_mib = match self.ram {
            Some(Ram::FreeLess(mib)) => Some(mib),
            _ => None,
        };
        let (floor_mib, reserve_mib) = match self.rule {
            Some(MemoryRule::Free { floor_mib, reserve_mib }) => (floor_mib, reserve_mib),
            _ => (None, None),
        };
        let share = match self.rule {
            Some(MemoryRule::Share(share)) => Some(share.share()),
            _ => None,
        };
        json!({"rule": self.rule.map(MemoryRule::word), "fixed_mib": self.fixed_mib(), "floor_mib": floor_mib,
            "reserve_mib": reserve_mib, "share": share, "who": self.who, "why": self.why, "ram": self.ram.map(Ram::word),
            "ram_reserve_mib": ram_reserve_mib})
    }

    /// The old launcher fields of the internal snapshot. The browser has its own representation.
    pub(super) fn launcher_fields(self, spec: LauncherSpec) -> Value {
        let LauncherSpec { launcher, args, folder_rule, display_name } = spec;
        let ram = match self.ram {
            Some(ram @ Ram::FreeLess(mib)) => json!({"keeps": ram.word(), "reserve_mib": mib}),
            ram => json!({"keeps": ram.unwrap_or(Ram::Nothing).word()}),
        };
        // absent-ok: the old row encoded unknown launcher VRAM as 0; the memory plan keeps its absence.
        let vram_mib = self.launcher_mib.or(self.fixed_mib()).unwrap_or(0);
        json!({"launcher": launcher, "args": args, "folder_rule": folder_rule,
            "vram_mib": vram_mib, "vram_who": self.who.unwrap_or(""),
            "vram_why": self.why.unwrap_or(""), "display_name": display_name, "ram": ram})
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::super::{BuildFields, LINKED_SERVE, RunCards, RunnerDefaults, RunnerRegistry};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    fn free_package() -> RunnerRegistry {
        registry_with(
            serve_saying(concat!(
                "[memory]\nrule = \"free\"\nfloor_mib = 2048\nreserve_mib = 512\nwho = \"Sierra\"\nwhy = \"its least card\"\n",
                "vram_reserve_field = \"STRATA_VRAM_RESERVE_MIB\"\n",
            ))
            .replace("[\"CTX_SIZE\"]", "[\"CTX_SIZE\", \"STRATA_VRAM_RESERVE_MIB\"]")
            .replace("--model {model}", "--model {model} --reserve {STRATA_VRAM_RESERVE_MIB}"),
        )
    }

    fn sharing_package() -> RunnerRegistry {
        registry_with(
            serve_saying(concat!(
                "[devices]\ncards_by = \"tensor-parallel\"\ntensor_parallel_field = \"TENSOR_PARALLEL\"\n",
                "[memory]\nrule = \"share\"\nshare = 0.5\nwho = \"Sierra\"\nwhy = \"fraction\"\nram = \"offload\"\n",
                "share_field = \"GPU_MEMORY_UTILIZATION\"\noffload_field = \"CPU_OFFLOAD_GB\"\n",
            ))
            .replace("[\"CTX_SIZE\"]", "[\"CTX_SIZE\", \"GPU_MEMORY_UTILIZATION\", \"CPU_OFFLOAD_GB\", \"TENSOR_PARALLEL\"]")
            .replace(
                "--model {model}",
                "--model {model} --share {GPU_MEMORY_UTILIZATION} --offload {CPU_OFFLOAD_GB} --cards {TENSOR_PARALLEL}",
            ),
        )
    }

    #[test]
    fn own_package_numbers_are_measured_independently_of_their_labels() {
        let free = free_package();
        let sharing = sharing_package();
        let runner = sharing.get("sierra-serve");
        let cards = [json!({"index":0,"memoryTotalMiB":8192}), json!({"index":1,"memoryTotalMiB":16384})];
        let one = config(json!({"STRATA_VRAM_RESERVE_MIB":"1024","GPU_MEMORY_UTILIZATION":"0.25"}));
        let two = config(json!({"TENSOR_PARALLEL":"2","CPU_OFFLOAD_GB":"3"}));
        assert_eq!(free.get("sierra-serve").as_json()["roleFields"]["vram-reserve"], json!(["STRATA_VRAM_RESERVE_MIB"]));
        let registry = runner.as_json();
        for (role, field) in
            [("gpu-memory", "GPU_MEMORY_UTILIZATION"), ("cpu-offload", "CPU_OFFLOAD_GB"), ("tensor-parallel", "TENSOR_PARALLEL")]
        {
            assert_eq!(registry["roleFields"][role], json!([field]));
        }
        let figures = (
            free.get("sierra-serve").vram_reservation(&one, &cards).map(|v| v["reserveMiB"].clone()),
            runner.vram_reservation(&one, &cards).map(|v| v["reserveMiB"].clone()),
            runner.cards(&two),
            runner.vram_reservation(&two, &cards),
            runner.ram_reservation(&two, &BTreeMap::new(), None, &Value::Null).map(|v| v["reserveMiB"].clone()),
        );
        assert_eq!(figures, (Some(json!(3072)), Some(json!(2048)), RunCards::Named(vec![0, 1]), None, Some(json!(6144))));
    }

    fn registry_with(package: String) -> RunnerRegistry {
        let registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() }).unwrap();
        let read = registry.linked(vec![("sierra-serve".to_string(), package)]);
        assert!(read.get("sierra-serve").unwrap().reading.is_ok(), "{:?}", read.get("sierra-serve"));
        registry
    }

    /// The package added by link with `said` before its start line.
    fn serve_saying(said: &str) -> String {
        LINKED_SERVE.replace("[start]\n", &format!("{said}\n[start]\n"))
    }

    fn config(value: Value) -> BuildFields {
        serde_json::from_value(value).unwrap()
    }

    /// Issue #410: an engine that takes what is free on its card (`rule = "free"`) is reserved on the card its ENV pins by the least its
    /// package names, plus what the field of its `vram-reserve` leaves to others, and the page is told the same; nothing of it is a class
    /// of the program's: the package is one added by link.
    #[test]
    fn a_package_that_takes_what_is_free_is_reserved_by_its_row() {
        let registry = free_package();
        let runner = registry.get("sierra-serve");
        let cards = [json!({"index": 0}), json!({"index": 1})];
        assert_eq!(
            runner.vram_reservation(&config(json!({"ENV": "CUDA_VISIBLE_DEVICES=1"})), &cards),
            Some(
                json!({"device": 1, "reserveMiB": 2048, "who": "Sierra", "why": "its least card", "lower": "STRATA_VRAM_RESERVE_MIB"})
            )
        );
        assert_eq!(
            runner.vram_reservation(&config(json!({"STRATA_VRAM_RESERVE_MIB": "1024"})), &cards).unwrap()["reserveMiB"],
            3072,
            "the field leaves its MiB to others on top of the least"
        );
        assert_eq!(
            runner.vram_reservation(&config(json!({"STRATA_VRAM_RESERVE_MIB": "1G"})), &cards),
            None,
            "negative: no number"
        );
        assert_eq!(runner.vram_reservation(&config(json!({})), &[]), None, "negative: no card");
        assert_eq!(
            runner.as_json()["vramPlan"],
            json!({"takesFree": true, "floorMiB": 2048, "reserveMiB": 512, "reserveField": "STRATA_VRAM_RESERVE_MIB"})
        );
        assert_eq!(runner.cards(&config(json!({"ENV": "CUDA_VISIBLE_DEVICES=1"}))), RunCards::Named(vec![1]));
    }

    /// Issue #410: an engine whose cards are the ones a field of its placement names (`devices.cards_by`, `devices.cards_field`) lands
    /// on them, on every card where the field names none; no group moves it and no one card is pinned or reserved for it; a word that names no cards is refused
    /// where the settings are placed, and its cards are unsaid.
    #[test]
    fn a_package_that_picks_its_cards_by_a_field_lands_on_them() {
        let registry = registry_with(serve_saying(
            "[memory]\nrule = \"free\"\n\n[devices]\ncards_by = \"visible-gpus\"\ncards_field = \"STRATA_DEVICES\"\n",
        ));
        let runner = registry.get("sierra-serve");
        let cards = [json!({"index": 0}), json!({"index": 1})];
        assert_eq!(runner.cards(&config(json!({}))), RunCards::Every);
        assert_eq!(runner.cards(&config(json!({"STRATA_DEVICES": "CUDA1"}))), RunCards::Named(vec![1]));
        assert_eq!(runner.cards(&config(json!({"STRATA_DEVICES": "one"}))), RunCards::Unsaid, "negative: no cards named");
        assert!(runner.check_placement(&config(json!({"STRATA_DEVICES": "one"}))).is_err());
        assert!(runner.check_placement(&config(json!({"STRATA_DEVICES": "CUDA0,CUDA1"}))).is_ok());
        let pinned = config(json!({"ENV": "CUDA_VISIBLE_DEVICES=1"}));
        assert_eq!((runner.on_card(&pinned, 0), runner.pinned_card(&pinned, &cards)), (None, None), "a set of cards, not one");
        assert_eq!(runner.vram_reservation(&pinned, &cards), None);
        assert_eq!(runner.as_json()["vramPlan"], json!({"takesFree": true, "everyCard": true, "deviceField": "STRATA_DEVICES"}));
    }

    /// Issue #411: an engine that takes a share of each card it lands on (`rule = "share"`), keeps in memory the GiB the field of its
    /// `cpu-offload` says of each card (`ram = "offload"`) and lands on the cards the field of its tensor parallel counts
    /// (`devices.cards_by = "tensor-parallel"`) is reserved, promised and placed by its row, and the page is told its share; nothing of
    /// it is a class of the program's: the package is one added by link.
    #[test]
    fn a_package_that_takes_a_share_of_its_cards_is_reserved_and_placed_by_its_row() {
        let registry = sharing_package();
        let runner = registry.get("sierra-serve");
        let cards = [json!({"index": 0, "memoryTotalMiB": 8192}), json!({"index": 1, "memoryTotalMiB": 16384})];
        let pinned = config(json!({"ENV": "CUDA_VISIBLE_DEVICES=1"}));
        assert_eq!(
            runner.vram_reservation(&pinned, &cards),
            Some(
                json!({"device": 1, "reserveMiB": 8192, "who": "Sierra", "why": "fraction 0.50 × 16.0 GiB", "lower": "GPU_MEMORY_UTILIZATION"})
            ),
            "the package's share of the card the ENV pins"
        );
        let own = config(json!({"GPU_MEMORY_UTILIZATION": "0.25"}));
        assert_eq!(runner.vram_reservation(&own, &cards).unwrap()["reserveMiB"], 2048, "a start's own share, of card 0");
        let two = config(json!({"TENSOR_PARALLEL": "2", "CPU_OFFLOAD_GB": "3"}));
        assert_eq!(runner.cards(&two), RunCards::Named(vec![0, 1]));
        assert_eq!(runner.vram_reservation(&two, &cards), None, "negative: a start over two cards pins none of them");
        let sizes = BTreeMap::new();
        assert_eq!(
            runner.ram_reservation(&two, &sizes, None, &Value::Null),
            Some(json!({"reserveMiB": 6144, "who": "Sierra", "lower": "CPU_OFFLOAD_GB",
                "why": "3 GiB of weights on each of 2 card(s) stay in memory and come to the card for every pass"})),
        );
        assert_eq!(runner.ram_reservation(&pinned, &sizes, None, &Value::Null), None, "negative: no weights said, none kept");
        assert!(runner.keeps_ram());
        assert_eq!(runner.on_card(&pinned, 0), None, "no group moves a start whose cards its tensor parallel counts");
        assert_eq!(runner.as_json()["vramPlan"], json!({"share": 0.5}));
    }

    /// Issue #411, the owner's rule of issue #317: a start that takes a share of its card is moved by no on-demand group, for what its
    /// last run held says nothing of another card — while the same package without that rule, pinned by its ENV, is moved. A package
    /// that carries no field of `gpu-memory` takes its own share at every start.
    #[test]
    fn a_share_of_the_card_is_moved_by_no_group_and_its_own_without_a_field() {
        let cards = [json!({"index": 0, "memoryTotalMiB": 8192}), json!({"index": 1, "memoryTotalMiB": 16384})];
        let pinned = config(json!({"ENV": "CUDA_VISIBLE_DEVICES=1", "GPU_MEMORY_UTILIZATION": "0.25"}));
        let sharing = registry_with(serve_saying("[memory]\nrule = \"share\"\nshare = 0.9\n"));
        let runner = sharing.get("sierra-serve");
        assert_eq!(runner.cards(&pinned), RunCards::Named(vec![1]), "on the card its ENV pins");
        assert_eq!(
            runner.vram_reservation(&pinned, &cards),
            Some(json!({"device": 1, "reserveMiB": 14745, "who": "", "why": "0.90 × 16.0 GiB", "lower": ""})),
            "the package's share: no field of the package says another"
        );
        assert_eq!(runner.on_card(&pinned, 0), None);
        let plain = registry_with(LINKED_SERVE.to_string());
        assert!(plain.get("sierra-serve").on_card(&pinned, 0).is_some(), "negative: without the rule, a pin moves it");
    }
}
