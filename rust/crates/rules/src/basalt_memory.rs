//! What a Basalt pack keeps of its machine's memory, read off the pack's own section table and the
//! placement rule (issue #203) — never off the engine's appetite.
//!
//! The rule, as the owner wrote it (the note of 2026-11-19 on issue #203): the machine's memory holds
//! the dense side of the pack, plus the experts the card did not admit, plus the KV tail of the window,
//! plus the serve buffers. The pack's `BASALTMF` table carries the byte counts (the reader hands them
//! over, `admin/src/models/basalt_header.rs`), so no weight is rebuilt from a quant or a file name —
//! the figures a table of quanta would freeze are in the pack, and stay true as the pack changes.
//!
//! The experts' resident share is weighed by the engine's own documented rule (issue #203 step A2.1),
//! not by a live reading: with `--resident-experts` and no `--resident-budget-gib` the engine keeps in
//! page-locked RAM the free RAM above its safety floor, capped at the experts the GPUs do not hold
//! (Basalt v0.3.2 `docs/configuration/index.md`, Automatic settings; `docs/running.md`, Memory floors).
//! The floor this rule can name: the launcher's `--ram-reserve-mib 2048` (`basalt_launch.py`) and the
//! file cache's least floor of 4 GiB while experts stay in the file (`docs/running.md`). The driver's
//! page tracking and the engine's prompt buffers are documented but numberless — they come off the
//! free RAM before the copy, so a rule that leaves them out errs over the arena, never under it.
//! The figures were weighed against Basalt v0.3.2. From 0.4.1 (#339) Flash-Next's copy also leaves 2 GiB beside the
//! reserve for what the engine takes after it reads the free RAM (0.5.5 `docs/running.md`, Memory floors); this rule does
//! not take them off, so under the 0.5.5 the package pins it errs over the arena by those 2 GiB — over, never under.
//! The free RAM itself is the machine's spare at the start (`ScopeBound::spare_mib`): a figure of the
//! machine the cell starts on, read at the plan and the start, never a constant of the pack —
//! `ram-experts=41.3GB` printed at one start was the engine's appetite from that machine's free memory,
//! and freezing it was the defect the owner named (the note of 2026-11-19). Where the machine said
//! nothing, or the copy does not fit and the engine falls back to a file mapping, the part is `None`
//! with the ceiling's room around it, never a nought (`patterns`: absence named).
//!
//! The mapped side stays the remainder it was: the engine reads the pack through file mappings
//! (`--resident-experts` is `--mmap-experts --resident-cpu-experts`, `bin/basalt --help`), and the
//! pages of the `gguf` section it touches are the kernel's file cache — counted in the cell's cgroup,
//! reclaimable first under pressure. No table weighs which pages a run will touch; the room above a
//! measured need (`ScopeCeiling::MEASURED_MIB`) is what covers them, and the live cases below check
//! that it does.

use crate::cell_config::{AskedWindow, CacheRam};
use crate::coerce::Coerce;
use crate::{AliasRole, RoleWords};
use serde_json::Value;

/// The sizes Basalt's own placement rule arrives at, out of the pack's section table and its `gguf_kv`.
pub struct BasaltMemory;

impl BasaltMemory {
    // This is the physical arena capped by the engine, even before any alias exists. An editor's
    // mask must not change the safety calculation. The pack test compares this cap to the mask (#659).
    const EXPERTS: &'static str = "experts";
    /// The roles a Basalt reckoning reads: a role no alias holds is taken as an empty field, and the reckoning names it.
    pub const ROLES: [AliasRole; 5] =
        [AliasRole::Context, AliasRole::Parallel, AliasRole::KvCache, AliasRole::ExpertsInRamGib, AliasRole::CacheRam];
    /// The bytes of a MiB.
    const MIB: f64 = 1024. * 1024.;
    /// What Basalt v0.3.2 serves on beside its weights, in MiB — the ~1.3 GiB of the rule, named here
    /// once (the note of 2026-11-19 on issue #203). This is a constant of the engine's version, not of
    /// a pack: a new engine changes this figure, and the sentence that names it says which version it
    /// was weighed against.
    pub const SERVE_BUFFERS_MIB: f64 = 1.3 * 1024.;
    /// The RAM the cells' launcher leaves free for the rest of the system: `--ram-reserve-mib 2048`
    /// (`basalt_launch.py`, the start line of every Basalt cell). The engine's expert tiers take what
    /// stands above it (Basalt v0.3.2 `docs/configuration/index.md`, `ram-reserve-mib`).
    const RAM_RESERVE_MIB: f64 = 2048.;
    /// The least floor the resident tier leaves the OS file cache while some experts stay in the file:
    /// "one prompt chunk's file reads and two layers' share of those experts, at least 4 GiB" (Basalt
    /// v0.3.2 `docs/running.md`, Memory floors). The least is what this rule can name before the start;
    /// a larger floor only shrinks the arena, so naming the least errs over it, never under.
    const FILE_CACHE_FLOOR_MIB: f64 = 4096.;
    /// The dense side: the sections whose bytes stay in the machine's memory — the dense weights and
    /// their indices, the hyper-connection block, the metadata blob. Not `experts`: their resident
    /// share is the engine's placement rule (`resident_experts_mib`). Not `gguf`: the engine maps it,
    /// and the pages it touches are the remainder no table gives, not a promise. Not `vision/*`: the
    /// engine keeps its tower under its own rule, and nothing here names where. Not `mtp/*`: the draft
    /// side is its own part (`draft_mib`).
    const DENSE: [&'static str; 5] = ["dense", "dense.index", "experts.layout", "hc8", "meta"];
    /// The sections of the pack's vocabularies share this prefix; all of them stay in memory.
    const VOCABULARY: &'static str = "tokenizer/";
    /// The pack's draft side: the MTP sections. The engine drafts with them when the pack carries them
    /// (`docs/models/qwen38-flash-next.md`, Drafting: "On when the pack has the MTP drafter"; the
    /// launcher passes no `--spec`, so the default of 8 stands).
    const DRAFT: &'static str = "mtp/";

    /// The dense side of a pack, in MiB. `None`: no table to read — a pack whose table nobody read is
    /// promised nothing, which is not the same as being promised nought.
    pub fn dense_mib(sections: Option<&Value>) -> Option<f64> {
        let table = sections?.as_object()?;
        let mut bytes: u64 = 0;
        for (name, length) in table.iter() {
            if Self::DENSE.contains(&name.as_str()) || name.starts_with(Self::VOCABULARY) {
                bytes = bytes.checked_add(length.as_u64()?)?;
            }
        }
        (bytes > 0).then(|| bytes as f64 / Self::MIB)
    }

    /// The experts the engine keeps in the machine's RAM at this start, in MiB, by its own documented
    /// rule (issue #203 step A2.1): with `--resident-experts` and no budget, the free RAM above the
    /// safety floor, capped at the experts the GPUs do not hold (Basalt v0.3.2
    /// `docs/configuration/index.md`, Automatic settings). `spare_mib` is that free RAM as the machine
    /// the cell starts on can spare it (`ScopeBound::spare_mib`); the dense side, the window's tail and
    /// the serve buffers come off it first, as the engine allocates them before the copy
    /// (`docs/models/qwen38-flash-next.md`, RAM), and so does the conversation cache's budget (#618):
    /// the engine fills it after the copy, as it parks conversations, and the copy the caravan tells it
    /// (#327) leaves it that room — the whole `promise`. The cap is the pack's whole expert set: which share
    /// the cards hold is the engine's placement, unknown before the start, and the whole set is over
    /// that cap, never under. `None`: the machine said nothing, the window's tail is unweighed, or the
    /// copy does not fit — the engine falls back to a file mapping then (`docs/configuration/index.md`,
    /// `resident-experts`), which this rule does not weigh. `Some(0)`: a pack of no experts at all.
    pub fn resident_experts_mib(
        sections: Option<&Value>,
        promise: BasaltPromise,
        kv_tail_mib: Option<f64>,
        spare_mib: Option<f64>,
    ) -> Option<f64> {
        let table = sections?.as_object()?;
        let experts = match table.get(Self::EXPERTS) {
            None => return Some(0.), // a pack that carries no experts holds no expert arena: a known nought
            Some(said) => said.as_u64()? as f64 / Self::MIB,
        };
        let spare = spare_mib?;
        let kv = kv_tail_mib?;
        let room = spare - Self::RAM_RESERVE_MIB - Self::FILE_CACHE_FLOOR_MIB - promise.mib() - kv - Self::SERVE_BUFFERS_MIB;
        // The driver's page tracking and the prompt buffers come off the free RAM before the copy too
        // (docs/running.md, Memory floors); numberless, they are left out, and the figure errs over the arena.
        (room > 0.).then(|| experts.min(room))
    }

    /// The experts the engine keeps in RAM under a budget the operator named, in MiB (#328): `--resident-budget-gib N` holds
    /// "at most N GiB of experts in RAM, hottest first" (Basalt 0.5.5 `docs/configuration/index.md`), so the share is the
    /// budget, capped at the pack's whole expert set as the rule without a budget caps it. The machine's spare does not cut
    /// it: the engine "never shrinks what you asked for" and refuses a budget the RAM cannot hold (`docs/running.md`, Memory
    /// floors), and the caravan refuses such a start first, by the need it weighs here. `None`: no table to read.
    /// `Some(0)`: a pack of no experts at all.
    pub fn budgeted_experts_mib(sections: Option<&Value>, budget_mib: f64) -> Option<f64> {
        let table = sections?.as_object()?;
        match table.get(Self::EXPERTS) {
            None => Some(0.), // a pack that carries no experts holds no expert arena: a known nought
            Some(said) => Some((said.as_u64()? as f64 / Self::MIB).min(budget_mib)),
        }
    }

    /// The draft side of the pack, in MiB: the bytes of its `mtp/*` sections, counted whole on the RAM
    /// side as the KV cache is counted whole (`cell_memory`): where the engine keeps the drafter is its
    /// own, and a ceiling that counts it in memory it does not use is room left unused, never a
    /// shortage. `Some(0)`: the pack carries no MTP sections, so the engine loads no drafter
    /// (`docs/models/qwen38-flash-next.md`, Drafting). `None`: no table to read.
    pub fn draft_mib(sections: Option<&Value>) -> Option<f64> {
        let table = sections?.as_object()?;
        let mut bytes: u64 = 0;
        for (name, length) in table.iter() {
            if name.starts_with(Self::DRAFT) {
                bytes = bytes.checked_add(length.as_u64()?)?;
            }
        }
        Some(bytes as f64 / Self::MIB)
    }

    /// The KV tail of the window the cell asks for, in MiB: what the layers that keep the whole
    /// context hold of it in the machine's memory, the recurrent layers holding no such tail. `None`
    /// where this rule cannot speak: a header that names no layers, widths or interval; a window
    /// neither the cell nor the pack names; a cache width whose bytes an element takes this rule does
    /// not know; more than one slot, whose share of the elastic cache the engine splits its own way.
    pub fn kv_tail_mib(meta: &Value, roles: &RoleWords) -> Option<f64> {
        let layers = Coerce::float_or_zero(meta.get("blockCount"));
        let heads = Coerce::float_or_zero(meta.get("headCountKv"));
        let keys = Coerce::float_or_zero(meta.get("keyLength"));
        let values = Coerce::float_or_zero(meta.get("valueLength"));
        if layers <= 0. || heads <= 0. || keys <= 0. || values <= 0. {
            return None;
        }
        // Every `full_attention_interval`-th layer attends to the whole context, as `LlamaMemory::recurrent`
        // reads the same pack word; an interval the pack never names leaves no way to count which layers.
        let interval = Coerce::float_or_zero(meta.get("fullAttentionInterval"));
        if interval <= 0. {
            return None;
        }
        let full = (layers / interval).floor();
        if full <= 0. {
            return None;
        }
        // One slot the rule weighs; from the second the cache goes elastic, and how the engine splits
        // it across the slots is its own. Parallel slots left unsaid are the launcher's one.
        let slots = roles.number(AliasRole::Parallel).unwrap_or(1.); // absent-ok: an empty or unread value is the launcher's default of one slot
        if slots > 1. {
            return None;
        }
        // absent-ok: a pack that names no trained window leaves the field's ask alone, which is what `AskedWindow` takes an empty one for.
        let trained = Coerce::int_or_zero(meta.get("contextLength")).filter(|tokens| *tokens > 0);
        // absent-ok: a window nobody asks for is the empty field, the pack's own window.
        let ctx = AskedWindow::of(roles.word(AliasRole::Context).unwrap_or(""), trained)? as f64;
        if ctx <= 0. {
            return None;
        }
        // absent-ok: a width nobody names is the engine's `auto`, which `element_bytes` reads in the empty word.
        let (key_bytes, value_bytes) = Self::element_bytes(roles.word(AliasRole::KvCache).unwrap_or(""))?;
        Some(full * heads * (keys * key_bytes + values * value_bytes) * ctx / Self::MIB)
    }

    /// The bytes one cache element takes for a width the cell asked Basalt for. `auto` leaves the
    /// width to the engine — and the ceiling is sized by the widest width the runner offers, so the
    /// cell is never promised less room than the engine may take. `k8v4` and any word this table has
    /// never met: `None` — the engine knows its width, this rule doesn't know its bytes, and the part
    /// goes absent rather than guessed.
    fn element_bytes(word: &str) -> Option<(f64, f64)> {
        match word.trim().to_lowercase().as_str() {
            "" | "auto" | "fp16" => Some((2., 2.)),
            "int8" | "fp8" => Some((1., 1.)),
            // `q4_0` is the same block quantization the `llama.cpp` caches are weighed by (32 values
            // in 18 bytes), and `LlamaMemory::bytes_per_element` reads the same word the same way.
            "q4_0" => Some((0.5625, 0.5625)),
            _ => None,
        }
    }
}

/// What the operator asked of the experts Basalt keeps in RAM (#328): the alias that holds the role `experts-in-ram-gib`, which
/// Basalt's package carries in one field. Three answers, not two: nothing asked is the
/// engine's own rule, which the caravan weighs (#327); a budget is the operator's figure, which the need and the scope's
/// ceiling are sized by, so the ceiling does not press the engine below it; a word that is no budget is refused at the start
/// (`BasaltRunner::validate`) and weighs as nothing known — never read as "nothing asked".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpertBudget {
    /// No value: the engine sizes its resident experts by the free RAM at its start.
    Auto,
    /// At most this many GiB of experts in RAM: the engine's `--resident-budget-gib`.
    Gib(u32),
    /// The value is a word that is no whole number of GiB within the bounds.
    Unread,
}

impl ExpertBudget {
    /// The least budget: the engine refuses `--resident-budget-gib` of nought ("needs N > 0", `bin/basalt` 0.5.5).
    pub const LEAST_GIB: u32 = 1;
    /// The least budget in MiB: a start tells the engine no fewer (#342), as the launcher passes the figure whole GiB down.
    pub const LEAST_MIB: f64 = Self::LEAST_GIB as f64 * Self::MIB_PER_GIB;
    /// The largest budget the role takes; its template in `contract/alias_roles.json` names the same bounds, and a test of the
    /// runner holds the two equal.
    pub const MOST_GIB: u32 = 4096;
    /// The MiB of a GiB.
    const MIB_PER_GIB: f64 = 1024.;

    /// The budget a build asks for. A nought is a number said, and no budget (`RoleWords` keeps a budget's nought) — not
    /// nothing asked.
    pub fn of(roles: &RoleWords) -> Self {
        let Some(said) = roles.word(AliasRole::ExpertsInRamGib) else {
            return Self::Auto;
        };
        match said.parse::<u32>() {
            Ok(gib) if (Self::LEAST_GIB..=Self::MOST_GIB).contains(&gib) => Self::Gib(gib),
            _ => Self::Unread,
        }
    }

    /// The budget in MiB; `None` where nothing is asked or the word is no budget.
    pub fn mib(self) -> Option<f64> {
        match self {
            Self::Gib(gib) => Some(f64::from(gib) * Self::MIB_PER_GIB),
            Self::Auto | Self::Unread => None,
        }
    }

    /// The experts this start keeps in RAM, in MiB: the engine's own rule over the machine's spare where nothing is asked
    /// (`BasaltMemory::resident_experts_mib`), the budget capped at the pack's experts where one is
    /// (`BasaltMemory::budgeted_experts_mib`), and nothing known where the word is no budget.
    pub fn experts_mib(
        self,
        sections: Option<&Value>,
        promise: BasaltPromise,
        kv_tail_mib: Option<f64>,
        spare_mib: Option<f64>,
    ) -> Option<f64> {
        match self {
            Self::Auto => BasaltMemory::resident_experts_mib(sections, promise, kv_tail_mib, spare_mib),
            Self::Gib(_) => BasaltMemory::budgeted_experts_mib(sections, self.mib()?),
            Self::Unread => None,
        }
    }
}

/// What a Basalt start promises its machine's ledger (`reserveMiB`, the figure the scout refuses neighbours by), part by part. The
/// pack's dense side, whole MiB, stays in memory whatever the cell serves (#203). The conversation cache's budget (#618) the engine
/// fills as it parks conversations — `--conversation-cache-mib`, off unless asked (Basalt 0.5.5 `docs/configuration/index.md`,
/// Conversation cache) —, up to the budget, so the ledger keeps all of it from the neighbours. The experts are not in it: their share
/// is the need's (#327). One rule for the runner's promise and the need's parts, so the two cannot part over where the cache went.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BasaltPromise {
    /// The pack's dense side (`BasaltMemory::dense_mib`), whole MiB down, as the ledger has always held it.
    pub dense_mib: f64,
    /// The conversation cache's budget, in MiB; 0 where the start gives the engine none.
    pub cache_mib: f64,
}

impl BasaltPromise {
    /// The promise of a start of a build saying `roles` on the pack whose table is `sections`. `None`: no table to read, or a table
    /// of no dense side — a pack nobody could read promises nothing —, or a cache word Basalt does not take (`cache_mib`): its start
    /// is refused, and promises nothing either.
    pub fn of(sections: Option<&Value>, roles: &RoleWords) -> Option<Self> {
        Some(Self { dense_mib: BasaltMemory::dense_mib(sections)?.trunc(), cache_mib: Self::cache_mib(roles)? })
    }

    /// The conversation cache a start of a build saying `roles` gives Basalt, in MiB: the operator's budget, and 0 where nothing is asked — the
    /// engine's own default is off. `None`: a word Basalt does not take — `-1`, `llama.cpp`'s «no limit» of the same alias, and any
    /// word that is no budget —, which the runner refuses the start for (`BasaltRunner::validate`), before the scout is asked.
    pub fn cache_mib(roles: &RoleWords) -> Option<f64> {
        match CacheRam::of(roles) {
            CacheRam::Unasked => Some(0.),
            CacheRam::Mib(mib) => Some(f64::from(mib)),
            CacheRam::Unlimited | CacheRam::Unread => None,
        }
    }

    /// The figure the ledger holds: the dense side and the whole budget.
    pub fn mib(self) -> f64 {
        self.dense_mib + self.cache_mib
    }
}

#[cfg(test)]
mod tests {
    use super::{BasaltMemory, BasaltPromise, ExpertBudget};
    use crate::{AliasRole, MemoryNeed, RoleWords};
    use serde_json::{Value, json};

    /// A Basalt build on fields, as the rules read its roles: the fields of Basalt's package (`engines/basalt/engine.toml`).
    fn config(raw: Value) -> RoleWords {
        let fields = raw.as_object().cloned().unwrap_or_default();
        RoleWords::of_fields(&fields, |role| match role {
            AliasRole::Context => vec!["CTX_SIZE"],
            AliasRole::Parallel => vec!["PARALLEL"],
            AliasRole::KvCache => vec!["KV_CACHE_DTYPE"],
            AliasRole::ExpertsInRamGib => vec!["BASALT_RESIDENT_GIB"],
            AliasRole::CacheRam => vec!["CACHE_RAM"],
            _ => Vec::new(),
        })
    }

    /// The live pack's promise with no conversation cache asked: its dense side, 2113 MiB whole (`the_dense_side_is_the_table_and_not_the_experts`).
    const DENSE_ONLY: BasaltPromise = BasaltPromise { dense_mib: 2113., cache_mib: 0. };

    /// The section table of the live pack of issue #203 (`Qwen3.8-FN-UD-IQ3_XXS-q8ple.basalt`, its
    /// table read off the pack on 2026-11-20). A case, not a source: another pack of another quant
    /// brings another table, and this rule reads it as it stands. The real table carries five
    /// `tokenizer/*` sections of ~9.5 MB together; one line of their sum stands here.
    fn live_pack() -> Value {
        json!({
            "dense": 1_485_688_320u64, "dense.index": 93_449u64, "experts": 50_292_326_400u64,
            "experts.layout": 1_449u64, "gguf": 58_924_268_544u64, "mtp/dense": 116_099_072u64,
            "mtp/experts": 707_788_800u64, "mtp/draft_vocab": 425_196u64, "vision/mmproj": 907_543_008u64,
            "vision/text_vocab": 10_946_560u64, "hc8": 712_920_832u64, "meta": 8_240_648u64,
            "tokenizer/merged": 9_500_000u64,
        })
    }

    /// The same pack's `gguf_kv` in the words `ModelHeader::runtime_meta` gives it.
    fn live_header() -> Value {
        json!({
            "architecture": "qwen4exp", "blockCount": 48, "contextLength": 262144, "embeddingLength": 2560,
            "headCountKv": 2, "keyLength": 256, "valueLength": 256, "fullAttentionInterval": 4, "expertCount": 512,
        })
    }

    /// A part read to the whole MiB, which is how the start carries it.
    fn mib(said: Option<f64>) -> Option<i64> {
        said.map(|figure| figure.trunc() as i64)
    }

    #[test]
    fn the_dense_side_is_the_table_and_not_the_experts() {
        let said = BasaltMemory::dense_mib(Some(&live_pack())).unwrap();
        // dense + dense.index + experts.layout + hc8 + meta + tokenizer: 2 216 444 698 bytes.
        assert_eq!(mib(Some(said)), Some(2113), "the dense side of the live pack, to the MiB");
        assert!(
            said + 2114. < live_pack()["experts"].as_u64().unwrap() as f64 / 1024. / 1024.,
            "defect-history (#203): counting `experts` resident was the old lie — its 47 961 MiB alone stood over the \
             whole machine the cell of the issue ran on"
        );
        for expert in ["experts", "gguf", "mtp/experts", "vision/mmproj"] {
            let mut one = serde_json::Map::new();
            one.insert(expert.to_string(), live_pack()[expert].clone());
            assert_eq!(
                BasaltMemory::dense_mib(Some(&Value::Object(one))),
                None,
                "the disk side, the mapped side, the draft and the tower are nobody's resident weights: a pack of \
                 nothing but `{expert}` weighs nought and so promises nothing"
            );
        }
        assert_eq!(BasaltMemory::dense_mib(None), None, "no table is absence, not nought");
        assert_eq!(BasaltMemory::dense_mib(Some(&json!({}))), None, "an empty table says the same");
    }

    #[test]
    fn the_kv_tail_is_the_full_attention_layers_over_the_window_asked() {
        let asked = config(json!({"CTX_SIZE": "262144", "PARALLEL": "1"}));
        // 12 of the 48 layers attend whole, 2 heads of 256+256, f16: 24 576 bytes a token over 262 144 tokens.
        assert_eq!(mib(BasaltMemory::kv_tail_mib(&live_header(), &asked)), Some(6144));
        let small = config(json!({"CTX_SIZE": "32768"}));
        assert_eq!(
            mib(BasaltMemory::kv_tail_mib(&live_header(), &small)),
            Some(768),
            "the tail grows with the ask, not with the pack"
        );
        let empty = config(json!({}));
        assert_eq!(
            mib(BasaltMemory::kv_tail_mib(&live_header(), &empty)),
            Some(6144),
            "a window left to the pack is the window it was trained for"
        );
        let wide = config(json!({"CTX_SIZE": "262144", "KV_CACHE_DTYPE": "int8"}));
        assert_eq!(mib(BasaltMemory::kv_tail_mib(&live_header(), &wide)), Some(3072), "an int8 cache halves the tail");
    }

    #[test]
    fn a_tail_this_rule_cannot_speak_stays_absent_and_never_becomes_nought() {
        let asked = json!({"CTX_SIZE": "262144"});
        let mut quiet = live_header();
        quiet["fullAttentionInterval"] = json!(0);
        assert_eq!(
            BasaltMemory::kv_tail_mib(&quiet, &config(asked.clone())),
            None,
            "a pack that names no interval leaves no way to count which layers keep a tail"
        );
        assert_eq!(
            BasaltMemory::kv_tail_mib(&live_header(), &config(json!({"CTX_SIZE": "262144", "PARALLEL": "4"}))),
            None,
            "four slots split the elastic cache the engine's own way: not this rule's to draw"
        );
        assert_eq!(
            mib(BasaltMemory::kv_tail_mib(&live_header(), &config(json!({"CTX_SIZE": "262144", "KV_CACHE_DTYPE": "k8v4"})))),
            None,
            "`k8v4` is a width whose bytes an element takes this table never met"
        );
        let mut mute = live_header();
        mute["contextLength"] = json!(0);
        assert_eq!(
            BasaltMemory::kv_tail_mib(&mute, &config(json!({}))),
            None,
            "neither the cell nor the pack names a window: the tail is unknown, and a nought would be the window of no cache at all"
        );
    }

    /// The same pack's `gguf_kv` in the words `ModelHeader::runtime_meta` gives it, with the section
    /// table beside it as `CellRamPlan::header` hands it over.
    fn live_meta() -> Value {
        let mut meta = live_header();
        meta["sections"] = live_pack();
        meta
    }

    /// The machine of issue #203 at the restart of 2026-11-20 (the note 3786): 61 916 MiB whole,
    /// 54 746 resident, of them the cell's own previous scope 46 171 — the spare the engine sizes its
    /// resident copy from is 61 916 − (54 746 − 46 171) = 53 341 MiB. A case, not a source.
    const LIVE_SPARE: f64 = 53_341.0;
    /// What the live cell held under load before that restart (note 3786): 45,09 GiB. The ceiling the
    /// rule draws has to stand over this, or the cell is squeezed again (issue #203 step A2.1).
    const LIVE_HOLD_MIB: f64 = 46_172.0;
    /// What the fresh cell held right after the restart (note 3788): 41,47 GiB, its window not yet full.
    const LIVE_FRESH_MIB: f64 = 42_465.0;
    /// The arena the live engine reported (`/metrics` `arena_mib`, note 3788): 37 623 MiB. A case to
    /// check the rule against — the engine's own free-RAM reading and its numberless driver tracking
    /// differ from the report's figures by a little; the rule lands beside it, not on it.
    const LIVE_ARENA_MIB: f64 = 37_623.0;

    #[test]
    fn the_resident_experts_are_the_engines_rule_over_the_machines_spare() {
        let sections = live_pack();
        let said = BasaltMemory::resident_experts_mib(Some(&sections), DENSE_ONLY, Some(6144.), Some(LIVE_SPARE)).unwrap();
        // 53 341 − 2048 (the launcher's reserve) − 4096 (the file cache's least floor) − 2113 − 6144 − 1331.2.
        assert_eq!(
            mib(Some(said)),
            Some(37_608),
            "the free RAM above the named floors, after the parts the engine allocates first"
        );
        assert!(
            (said - LIVE_ARENA_MIB).abs() < 64.,
            "the live arena of the issue is a case of this rule, not its source: {said} against {LIVE_ARENA_MIB}"
        );
        assert_ne!(mib(Some(said)), Some(25_277), "the VRAM cache (`expert_cache_mib`) is not the RAM copy the rule weighs");
        // A roomier machine: the copy grows with the spare until the pack's whole expert set caps it —
        // a figure of the machine and the pack, never a constant frozen from one start.
        let roomy = BasaltMemory::resident_experts_mib(Some(&sections), DENSE_ONLY, Some(6144.), Some(120_832.)).unwrap();
        assert_eq!(mib(Some(roomy)), Some(47_962), "capped at the pack's experts: 50 292 326 400 bytes, the whole set");
        assert_ne!(
            mib(Some(roomy)),
            mib(Some(said)),
            "negative: another machine is another figure — a frozen 37 623 would fail here"
        );
        // A smaller window leaves more RAM for the copy: the tail comes off the spare before it.
        let small = BasaltMemory::resident_experts_mib(Some(&sections), DENSE_ONLY, Some(768.), Some(LIVE_SPARE)).unwrap();
        assert_eq!(mib(Some(small)), Some(42_984), "the window's tail shrinks, the copy grows by what it left");
        assert_ne!(
            mib(Some(small)),
            mib(Some(said)),
            "negative: another window is another figure — a frozen 25 277 would fail here too"
        );
    }

    #[test]
    fn an_expert_share_this_rule_cannot_speak_stays_absent_and_never_becomes_nought() {
        let sections = live_pack();
        assert_eq!(
            BasaltMemory::resident_experts_mib(Some(&sections), DENSE_ONLY, Some(6144.), None),
            None,
            "a machine that said nothing of its memory leaves the copy unweighed — the engine sizes it from the free RAM at the start"
        );
        assert_eq!(
            BasaltMemory::resident_experts_mib(Some(&sections), DENSE_ONLY, None, Some(LIVE_SPARE)),
            None,
            "a tail nobody weighed cannot come off the spare: the copy's room is unknown with it"
        );
        assert_eq!(
            BasaltMemory::resident_experts_mib(Some(&sections), DENSE_ONLY, Some(6144.), Some(8192.)),
            None,
            "the copy does not fit: the engine falls back to a file mapping, which this rule does not weigh — absence, not a nought"
        );
        assert_eq!(
            BasaltMemory::resident_experts_mib(None, DENSE_ONLY, Some(6144.), Some(LIVE_SPARE)),
            None,
            "no table is absence"
        );
        let dense_only = json!({"dense": 1_485_688_320u64});
        assert_eq!(
            BasaltMemory::resident_experts_mib(Some(&dense_only), DENSE_ONLY, Some(6144.), Some(LIVE_SPARE)),
            Some(0.),
            "a pack that carries no experts holds no expert arena: a known nought, not an absence"
        );
    }

    /// Issue #328: the field of the alias «Эксперты в RAM, ГиБ» reads as one of three answers — nothing asked, a budget, a
    /// word that is no budget — and the third is never taken for the first.
    #[test]
    fn the_budget_field_says_nothing_a_budget_or_a_word_that_is_no_budget() {
        let of = |said: Value| ExpertBudget::of(&config(json!({"BASALT_RESIDENT_GIB": said})));
        assert_eq!(ExpertBudget::of(&config(json!({}))), ExpertBudget::Auto, "no field: the engine's own rule");
        assert_eq!(of(json!("")), ExpertBudget::Auto, "an empty field is no value");
        assert_eq!(of(json!("36")), ExpertBudget::Gib(36));
        assert_eq!(of(json!(" 36 ")), ExpertBudget::Gib(36), "spaces are no part of a value");
        assert_eq!(of(json!(36)), ExpertBudget::Gib(36), "a JSON number is the number it says");
        assert_eq!(of(json!("1")), ExpertBudget::Gib(ExpertBudget::LEAST_GIB));
        assert_eq!(of(json!("4096")), ExpertBudget::Gib(ExpertBudget::MOST_GIB));
        for word in [json!("0"), json!(0), json!("4097"), json!("1.5"), json!("-2"), json!("lots")] {
            assert_eq!(of(word.clone()), ExpertBudget::Unread, "negative: {word} is no budget, and not «nothing asked» either");
        }
        assert_eq!(ExpertBudget::Gib(36).mib(), Some(36_864.), "a GiB is 1024 MiB");
        assert_eq!(ExpertBudget::Auto.mib(), None);
        assert_eq!(ExpertBudget::Unread.mib(), None);
    }

    /// Issue #328: a budget the operator named is the experts the need weighs — capped at the pack's whole set, never cut by
    /// the machine's spare (the engine refuses a budget the RAM cannot hold, and the caravan refuses that start first).
    #[test]
    fn a_named_budget_is_the_experts_the_need_weighs_capped_at_the_packs_set() {
        let sections = live_pack();
        assert_eq!(
            mib(BasaltMemory::budgeted_experts_mib(Some(&sections), 30_720.)),
            Some(30_720),
            "under the whole set: the budget"
        );
        assert_eq!(
            mib(BasaltMemory::budgeted_experts_mib(Some(&sections), 64. * 1024.)),
            Some(47_962),
            "over the whole set: the set — the engine holds no more experts than the pack has"
        );
        assert_eq!(BasaltMemory::budgeted_experts_mib(None, 30_720.), None, "no table is absence");
        let dense_only = json!({"dense": 1_485_688_320u64});
        assert_eq!(
            BasaltMemory::budgeted_experts_mib(Some(&dense_only), 30_720.),
            Some(0.),
            "a pack of no experts: a known nought"
        );

        let asked = |gib: &str| config(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "BASALT_RESIDENT_GIB": gib}));
        let need = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &asked("30"), Some(LIVE_SPARE));
        assert_eq!(mib(need.experts_mib), Some(30_720), "the operator's 30 GiB, not the 37 608 MiB the spare would give");
        assert_eq!(mib(need.total_mib()), Some(41_094), "dense + the budget + tail + buffers + draft");
        assert_eq!(need.to_json()["weightsMiB"], json!(32_833), "the budget rides inside the weights, as the rule's experts do");
        let auto = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &asked(""), Some(LIVE_SPARE));
        assert_ne!(need.experts_mib, auto.experts_mib, "negative: a named budget is not the engine's own rule");
        let quiet = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &asked("30"), None);
        assert_eq!(quiet.experts_mib, need.experts_mib, "the operator's figure stands where the machine said nothing");
        assert!(quiet.measured(), "and the need says its sum: no part of it waits on the machine's word");
        let wide =
            MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &config(json!({"PARALLEL": "4", "BASALT_RESIDENT_GIB": "30"})), None);
        assert_eq!(mib(wide.experts_mib), Some(30_720), "four slots leave the tail unweighed, and the budget weighed");
        assert!(!wide.measured(), "an unweighed tail still leaves the need without a sum");
        let odd = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &asked("0"), Some(LIVE_SPARE));
        assert_eq!(odd.experts_mib, None, "negative: a word that is no budget weighs nothing known — not the engine's own rule");
    }

    /// Issue #328: the need weighed by a budget the machine cannot spare stands above its bound — the start is refused by
    /// the caravan before the engine refuses it, and the budget is never cut to fit.
    #[test]
    fn a_budget_the_machine_cannot_spare_stands_above_its_bound() {
        use crate::{NeedFit, ScopeBound};
        let bound = ScopeBound {
            total_mib: Some(61_916.),
            residents_mib: Some(54_746.),
            promised_mib: 0.,
            own_scope_mib: Some(46_171.),
            coming_mib: None,
        };
        let asked = |gib: &str| config(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "BASALT_RESIDENT_GIB": gib}));
        let fits = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &asked("30"), bound.spare_mib());
        assert!(matches!(bound.weigh(&fits), NeedFit::Fits { .. }), "30 GiB of experts stand under the bound");
        let over = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &asked("46"), bound.spare_mib());
        assert_eq!(mib(over.experts_mib), Some(47_104), "the budget is weighed as it is said, not cut to the spare");
        assert!(matches!(bound.weigh(&over), NeedFit::Above { .. }), "46 GiB of experts stand above it");
    }

    /// Issue #618: Basalt's promise is the pack's dense side, whole MiB, and the conversation cache's budget beside it. Nothing asked
    /// is no cache — the engine's own default is off —; -1, llama.cpp's «no limit», and a word that is no budget promise nothing:
    /// the runner refuses such a start.
    #[test]
    fn the_promise_is_the_dense_side_and_the_conversation_cache_s_budget() {
        let sections = live_pack();
        let promise = |cache: Value| BasaltPromise::of(Some(&sections), &config(json!({"CACHE_RAM": cache})));
        assert_eq!(
            BasaltPromise::of(Some(&sections), &config(json!({}))),
            Some(BasaltPromise { dense_mib: 2113., cache_mib: 0. }),
            "nothing asked: the dense side alone, whole MiB, as the ledger has always held it"
        );
        assert_eq!(promise(json!("0")).map(BasaltPromise::mib), Some(2113.), "a budget of nought: no cache");
        let said = promise(json!("6144")).unwrap();
        assert_eq!(
            (said.dense_mib, said.cache_mib, said.mib()),
            (2113., 6144., 2113. + 6144.),
            "the dense side and the whole budget"
        );
        for word in [json!("-1"), json!(-1), json!("lots"), json!("1048577")] {
            assert_eq!(promise(word.clone()), None, "negative: {word} is no budget Basalt takes, and promises nothing");
        }
        assert_eq!(
            BasaltPromise::of(None, &config(json!({"CACHE_RAM": "6144"}))),
            None,
            "no table is absence, whatever the cache"
        );
    }

    /// Issue #618: the conversation cache's budget comes off the machine's spare before the experts the engine keeps by its own rule:
    /// the caravan tells the engine that figure (#327), and the cache fills beside it as the engine parks conversations. A copy the
    /// pack's experts cap stays capped, and a cache that leaves the copy no room leaves it to the file mapping, unweighed.
    #[test]
    fn the_conversation_cache_s_room_comes_off_the_spare_before_the_experts() {
        let sections = live_pack();
        let promise = |cache: f64| BasaltPromise { dense_mib: 2113., cache_mib: cache };
        let copy = |cache: f64, spare: f64| {
            BasaltMemory::resident_experts_mib(Some(&sections), promise(cache), Some(6144.), Some(spare))
        };
        assert_eq!(mib(copy(0., LIVE_SPARE)), Some(37_608), "no cache: the copy of before");
        assert_eq!(mib(copy(6144., LIVE_SPARE)), Some(37_608 - 6144), "the budget's room is no expert's");
        assert_eq!(mib(copy(6144., 120_832.)), Some(47_962), "a roomy machine still holds the pack's whole set, and no more");
        assert_eq!(copy(40_000., LIVE_SPARE), None, "a cache that leaves the copy no room: the file mapping, absence");
    }

    /// Issue #618: a start's conversation cache is a part of its need of its own — no weight, no expert —, summed with the rest. A need
    /// weighed by a named budget grows by it whole; by the engine's own rule over the spare the experts make it room, and the sum stays.
    #[test]
    fn the_conversation_cache_is_a_part_of_the_basalt_need() {
        let need = |fields: Value| {
            let config = config(fields);
            let promise = BasaltPromise::of(Some(&live_pack()), &config).unwrap();
            MemoryNeed::of_basalt(promise, &live_meta(), &config, Some(LIVE_SPARE))
        };
        let budget =
            |cache: &str| need(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "BASALT_RESIDENT_GIB": "30", "CACHE_RAM": cache}));
        let (before, after) = (budget(""), budget("6144"));
        assert_eq!(before.cache_mib, Some(0.), "no cache asked: a known nought, not an absence");
        assert_eq!(after.cache_mib, Some(6144.));
        assert_eq!(mib(before.total_mib()), Some(41_094), "the need of before");
        assert_eq!(mib(after.total_mib()), Some(41_094 + 6144), "the operator's 30 GiB of experts, and the cache beside them");
        assert_eq!(after.experts_mib, before.experts_mib, "the cache is no expert");
        assert_eq!(after.to_json()["weightsMiB"], json!(32_833), "and no weight");
        assert_eq!(after.to_json()["cacheMiB"], json!(6144), "said apart on the wire");
        let auto = |cache: &str| need(json!({"CTX_SIZE": "262144", "PARALLEL": "1", "CACHE_RAM": cache}));
        assert_eq!(mib(auto("6144").experts_mib), Some(37_608 - 6144), "the engine's own rule leaves the cache its room");
        assert_eq!(mib(auto("6144").total_mib()), mib(auto("").total_mib()), "the same spare, shared: the sum stays 47 983");
    }

    #[test]
    fn the_draft_is_the_packs_mtp_side_counted_whole() {
        // mtp/dense + mtp/experts + mtp/draft_vocab = 824 313 068 bytes.
        assert_eq!(
            mib(BasaltMemory::draft_mib(Some(&live_pack()))),
            Some(786),
            "the drafter the pack carries, its bytes as the table states them"
        );
        let plain = json!({"dense": 1_485_688_320u64, "experts": 50_292_326_400u64});
        assert_eq!(
            BasaltMemory::draft_mib(Some(&plain)),
            Some(0.),
            "a pack of no MTP sections loads no drafter: a known nought, as a llama start of no draft"
        );
        assert_eq!(BasaltMemory::draft_mib(None), None, "no table is absence, not a nought");
    }

    #[test]
    fn the_basalt_need_is_weighed_whole_over_the_live_machine() {
        let need = MemoryNeed::of_basalt(
            DENSE_ONLY,
            &live_meta(),
            &config(json!({"CTX_SIZE": "262144", "PARALLEL": "1"})),
            Some(LIVE_SPARE),
        );
        assert_eq!(mib(need.experts_mib), Some(37_608), "the resident experts by the engine's rule");
        assert_eq!(mib(need.kv_mib), Some(6144));
        assert_eq!(mib(need.buffers_mib), Some(1331), "the named serve buffers, ~1.3 GiB, of Basalt v0.3.2");
        assert_eq!(mib(need.draft_mib), Some(786), "the MTP side the pack carries");
        assert!(need.measured(), "every part is weighed: the need says a sum");
        assert_eq!(mib(need.total_mib()), Some(47_983), "dense + experts + tail + buffers + draft");
        assert_eq!(need.to_json()["weightsMiB"], json!(39_721), "the experts ride inside the weights: they are MoE weights");
        // The live cell is a case, not a source: under load it held 45,09 GiB, fresh it stood at 41,47
        // (the notes 3786 and 3788). The weighed need covers both — the ceiling is sized over this sum.
        assert!(need.total_mib().is_some_and(|total| total > LIVE_HOLD_MIB), "the appetite under load is covered");
        assert!(need.total_mib().is_some_and(|total| total > LIVE_FRESH_MIB), "and the fresh cell's standing charge");
    }

    #[test]
    fn a_machine_that_said_nothing_leaves_the_need_unmeasured_and_the_experts_absent() {
        let need = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &config(json!({"CTX_SIZE": "262144", "PARALLEL": "1"})), None);
        assert_eq!(need.experts_mib, None, "the experts' share is absent, and named so by the need's unmeasuredness");
        assert!(!need.measured());
        assert_eq!(need.total_mib(), None, "a need with the experts unweighed says no sum — never a sum without them");
        assert_eq!(
            need.to_json()["weightsMiB"],
            json!(2113),
            "the wire's weights are the dense side alone while the experts are absent"
        );
        assert_eq!(need.to_json()["totalMiB"], Value::Null);
        assert_eq!(mib(need.kv_mib), Some(6144), "the parts that were weighed stay said");
        assert_eq!(mib(need.draft_mib), Some(786));
    }

    #[test]
    fn the_ceiling_over_the_weighed_need_covers_the_live_cell() {
        use crate::{ScopeBound, ScopeCeiling};
        // The machine of the note 3786: the bound is 61 916 − (54 746 − 46 171) − 0 − 2048 = 51 293 MiB.
        let bound = ScopeBound {
            total_mib: Some(61_916.),
            residents_mib: Some(54_746.),
            promised_mib: 0.,
            own_scope_mib: Some(46_171.),
            coming_mib: None,
        };
        let need = MemoryNeed::of_basalt(
            DENSE_ONLY,
            &live_meta(),
            &config(json!({"CTX_SIZE": "262144", "PARALLEL": "1"})),
            bound.spare_mib(),
        );
        let said = ScopeCeiling::of_bound(&need, &bound, None).unwrap();
        assert!(said.raised && said.measured, "the weighed need lifts the ceiling over the machine's plain share");
        assert!((said.high_mib - 49_007.).abs() < 1., "the soft ceiling: the sum and its GiB — {:.0}", said.high_mib);
        assert!(
            (said.top_mib - 50_031.).abs() < 1.,
            "the hard ceiling: the sum and two rooms, under the bound — {:.0}",
            said.top_mib
        );
        assert!(
            said.high_mib > LIVE_HOLD_MIB,
            "the appetite under load (45,09 GiB) stands under the soft ceiling: the cell is not squeezed"
        );
        assert!(said.high_mib > LIVE_FRESH_MIB, "and the fresh cell's charge with it");
        assert!(!said.no_room);
        assert!(matches!(bound.weigh(&need), crate::NeedFit::Fits { .. }), "the need and its room stand under the bound");
        // Defect-history (the note 3788): with the experts unweighed the need said no sum, the ceiling
        // stayed the plain 70 % share — 43 341 MiB — and the cell's 46 172 MiB of load stood over it.
        let unweighed = MemoryNeed::of_basalt(DENSE_ONLY, &live_meta(), &config(json!({"CTX_SIZE": "262144"})), None);
        let old = ScopeCeiling::of_bound(&unweighed, &bound, None).unwrap();
        assert!(!old.raised && old.high_mib < LIVE_HOLD_MIB, "the plain share the old rule kept was under the live appetite");
    }
}
