//! What a cell's config says, read one way for the whole caravan: "yes", its environment, its cards, its V cache and the window it asks for.

use crate::app_error::AppError;
use crate::coerce::Coerce;
use crate::{AliasRole, LlamaRoleFields, RoleWords};
use serde_json::{Map, Value};

/// What counts as "yes": one answer for the whole caravan. The flag arrives from the query string, a cell config and a request body, and the vocabularies drifted: `?force=true` read as "no", with a 200 and a cached answer.
pub struct Flag;

impl Flag {
    /// `1`, `true`, `yes`, `on`: any case, with stray whitespace trimmed. Everything else, an empty string and a missing value too, is no. The list is deliberately closed: "anything non-empty" would turn `?force=0` into consent.
    pub fn yes(value: Option<&Value>) -> bool {
        let Some(value) = value else {
            return false;
        };
        let word = match value {
            Value::String(text) => text.clone(),
            Value::Bool(true) => "true".to_string(),
            Value::Bool(false) | Value::Null => return false,
            other => other.to_string(),
        };
        matches!(Coerce::strip(&word).to_lowercase().as_str(), "1" | "true" | "yes" | "on")
    }
}

/// A cell's config field, as `str(config.get(key) or "").strip()` reads it.
pub struct ConfigField;

impl ConfigField {
    /// The field's words, "" for none.
    pub fn word(config: &Map<String, Value>, key: &str) -> String {
        if Coerce::truthy(config.get(key)) { Coerce::stripped(config.get(key)) } else { String::new() }
    }
}

/// A cell's ENV field: newline- or comma-separated; a malformed name is skipped, and so is a `#` comment, since `#` cannot begin a name. One parser for the exports both launchers write and for whatever reads ENV.
pub struct EnvField;

impl EnvField {
    /// (KEY, VALUE) pairs.
    pub fn pairs(raw: Option<&Value>) -> Vec<(String, String)> {
        let text = if Coerce::truthy(raw) { Coerce::text(raw) } else { String::new() };
        text.split(['\n', ','])
            .filter_map(|part| {
                let (key, value) = Coerce::strip(part).split_once('=')?;
                let key = Coerce::strip(key);
                let is_name = key.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
                    && key.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_');
                is_name.then(|| (key.to_string(), Coerce::strip(value).to_string()))
            })
            .collect()
    }
}

/// The cards of one cell's config as its process is to see them. `llama-server` touches EVERY card its process can see when it starts, whatever `--device` names: on a full card it dies at once (2026-10-19). So a cell that picks cards sees only those; the process numbers them from 0 again, so the flags that name a card are written for the cards the process sees and not for the board. The field stays what the operator picked; only the start line is written this way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CudaCards {
    /// `None`: the process keeps every card it sees: the config picks none, or something that is no CUDA card, or a list `llama.cpp` would not read. Empty: it sees no card at all, a CPU cell. Else the board numbers of the cards it sees, in the order the field names them.
    boards: Option<Vec<u32>>,
}

impl CudaCards {
    /// The variable every engine starts with, whoever writes its line — its runner (`Runner::launch_env`) or its engine ID (`AdapterAssets`):
    /// its cards are numbered by PCI bus, as `nvidia-smi` and the board number them. CUDA's own default is fastest first, and on a machine with an
    /// RTX 3090 and an RTX 5090 `CUDA_VISIBLE_DEVICES=1` once named the other card than the board did (2026-10-17, #762).
    pub fn order() -> (String, String) {
        ("CUDA_DEVICE_ORDER".to_string(), "PCI_BUS_ID".to_string())
    }

    /// How a card is named in DEVICE: `CUDA(0|[1-9][0-9]*)`, ignoring case: no card has a number with a leading zero.
    fn named(part: &str) -> Option<u32> {
        let number = part.get(..4).filter(|head| head.eq_ignore_ascii_case("CUDA")).and_then(|_| part.get(4..))?;
        let digits = !number.is_empty()
            && number.chars().all(|letter| letter.is_ascii_digit())
            && (number == "0" || !number.starts_with('0'));
        digits.then(|| number.parse().ok()).flatten()
    }

    /// The cards of this config.
    pub fn of(config: &Map<String, Value>) -> Self {
        let layers = config.get("N_GPU_LAYERS").map_or_else(String::new, |value| Coerce::stripped(Some(value)));
        // `str(0)` is "0" in Python, and `Coerce::stripped` reads a falsy 0 as nothing.
        if layers == "0" || config.get("N_GPU_LAYERS").and_then(Value::as_i64) == Some(0) {
            return Self { boards: Some(Vec::new()) };
        }
        let field = ConfigField::word(config, "DEVICE");
        Self { boards: Self::named_boards(&field) }
    }

    /// An explicit CUDA device list, with no implicit fallback. The caller decides what a missing or invalid list means.
    pub fn named_boards(field: &str) -> Option<Vec<u32>> {
        let named: Option<Vec<u32>> = field.split(',').map(Self::named).collect();
        named.filter(|boards| {
            let mut sorted = boards.clone();
            sorted.sort_unstable();
            sorted.dedup();
            sorted.len() == boards.len()
        })
    }

    /// The value of `CUDA_VISIBLE_DEVICES` for the process; `None`: the variable is left alone.
    pub fn visible(&self) -> Option<String> {
        self.boards.as_ref().map(|boards| boards.iter().map(u32::to_string).collect::<Vec<_>>().join(","))
    }

    /// A CPU cell: the config names no card at all (`-ngl 0`), whatever the machine has.
    pub fn is_cpu(&self) -> bool {
        self.boards.as_ref().is_some_and(Vec::is_empty)
    }

    /// The cards of the machine's report `gpus` this process sees, by board number: the picked ones, or every card of the machine when the
    /// config picks none. Nothing when the machine reports no card: what a start of it keeps in the machine's memory is then its model whole.
    pub fn seen<'cards>(&self, gpus: &'cards [Value]) -> Vec<&'cards Value> {
        gpus.iter()
            .filter(|gpu| match &self.boards {
                None => true,
                Some(boards) => boards.iter().any(|board| Coerce::int_or_zero(gpu.get("index")) == Some(*board as i64)),
            })
            .collect()
    }

    fn renumbers(&self) -> Option<&[u32]> {
        self.boards.as_deref().filter(|boards| !boards.is_empty())
    }

    /// `--device` for the process: the picked cards by the numbers it gives them; else the field as it stands.
    pub fn device(&self, field: &str) -> String {
        self.renumbers().map_or_else(
            || field.to_string(),
            |boards| (0..boards.len()).map(|seen| format!("CUDA{seen}")).collect::<Vec<_>>().join(","),
        )
    }

    /// `--main-gpu` for the process: the number it gives the card the field names. A number that names none of the picked cards stays as it stands, for `llama.cpp` to refuse by its own words.
    pub fn main_gpu(&self, field: &str) -> String {
        let text = Coerce::strip(field);
        let seen = self.renumbers().and_then(|boards| {
            let number = text.parse::<u32>().ok().filter(|_| text.chars().all(|letter| letter.is_ascii_digit()))?;
            boards.iter().position(|board| *board == number)
        });
        seen.map_or_else(|| text.to_string(), |seen| seen.to_string())
    }

    /// The value of the flag of this config field as the process is to be told it: the main card is the role `primary-gpu`, in its
    /// llama.cpp field on a build on fields (`LlamaRoleFields`); a build on values renumbers it by its role (`CaravanValues`).
    pub fn flag_value(&self, key: &str, value: &str) -> String {
        match key {
            "DEVICE" => self.device(value),
            LlamaRoleFields::MAIN_GPU => self.main_gpu(value),
            _ => value.to_string(),
        }
    }
}

/// `llama.cpp` keeps the V half of its KV cache in a quantized type only with flash attention on. With it off the server exits at once: the card said "Model loading failed", which is not the cause (2026-10-14). Flash attention left unstated is not refused: `llama.cpp` decides for itself, and it is no choice the operator made. The draft model's context is held to the same rule (issue #202): the engine's check stands in the context constructor (`llama-context.cpp`, "quantized V cache … requires Flash Attention"), and the draft context is built with the draft's cache types beside the very same flash-attn switch (`common_base_params_to_speculative` copies the start's params and overrides the cache types alone). The K half of either cache needs no flash attention: the engine checks the V type only.
pub struct KvCache;

impl KvCache {
    /// The cache types that hold plain numbers, so need no flash attention. "" is the type left unsaid: `llama.cpp`'s own default.
    const PLAIN: [&'static str; 4] = ["", "f32", "f16", "bf16"];

    /// The caches whose V half the rule reads, in the order it refuses: the model's own cache, then the draft's. One order for both copies of the rule.
    const V_ROLES: [AliasRole; 2] = [AliasRole::KvCache, AliasRole::DraftKvCache];

    /// The first cache this build pairs with flash attention OFF, and its quantized V type; `None` when every pair starts.
    fn refused_pair(roles: &RoleWords) -> Option<(AliasRole, String)> {
        // Flash attention left unsaid is no refusal: llama.cpp decides for itself.
        roles.word(AliasRole::FlashAttention)?;
        if roles.on(AliasRole::FlashAttention) {
            return None;
        }
        for role in Self::V_ROLES {
            // absent-ok: a V type nobody names is llama.cpp's own default, which needs no flash attention.
            let kind = roles.pair(role).1.unwrap_or("").to_lowercase();
            if !Self::PLAIN.contains(&kind.as_str()) {
                return Some((role, kind));
            }
        }
        None
    }

    /// The cache this build pairs with flash attention OFF; `None` when every pair starts.
    pub fn refused_role(roles: &RoleWords) -> Option<AliasRole> {
        Self::refused_pair(roles).map(|(role, _)| role)
    }

    /// The quantized V cache type this build pairs with flash attention OFF, or "" when the pair is fine.
    pub fn refused_type(roles: &RoleWords) -> String {
        Self::refused_pair(roles).map_or_else(String::new, |(_, kind)| kind)
    }

    /// Refuses, naming the cause and the two ways out, a pair `llama.cpp` does not start with. The refusal names the cache it read: the model's own V cache or the draft's, for the way out is that cache's to take.
    pub fn check(roles: &RoleWords) -> Result<(), AppError> {
        let Some((role, kind)) = Self::refused_pair(roles) else {
            return Ok(());
        };
        let flash = AliasRole::FlashAttention.said();
        if role == AliasRole::KvCache {
            return Err(AppError::new(format!(
                "The V cache type {kind} needs flash attention, which is off: llama.cpp stops with 'quantized V cache requires flash_attn to be enabled'. Turn flash attention on ({flash}), or set the KV cache type ({}) to f16.",
                role.said()
            )));
        }
        Err(AppError::new(format!(
            "The draft model's V cache type {kind} needs flash attention, which is off: llama.cpp stops with 'quantized V cache requires flash_attn to be enabled' when it creates the draft context. Turn flash attention on ({flash}), or set the draft's KV cache type ({}) to f16.",
            role.said()
        )))
    }
}

/// What a build asks of the conversation cache its engine keeps in RAM: the alias that holds the role `cache-ram`, one value for every
/// engine that carries it (issue #618, plan #617: llama.cpp and PrismML as `--cache-ram`, Basalt as `--conversation-cache-mib`).
/// Four answers, as the role's template has them, and the value is read once here for all of them: each engine says what its own
/// default is where nothing is asked, and whether it takes «no limit» — the rule that weighs its memory, not this reader, knows that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheRam {
    /// No value: the engine's own default.
    Unasked,
    /// A budget of this many MiB; 0 asks for no cache.
    Mib(u32),
    /// -1: no limit, `llama.cpp`'s word (`--cache-ram -1`).
    Unlimited,
    /// The value is a word that is none of these.
    Unread,
}

impl CacheRam {
    /// Strata and llama.cpp both allow up to 8192 MiB by default. Unlimited has no finite budget.
    pub fn budget_mib(self) -> Option<f64> {
        match self {
            Self::Unasked => Some(8192.),
            Self::Mib(mib) => Some(f64::from(mib)),
            Self::Unlimited | Self::Unread => None,
        }
    }

    /// The largest budget the role takes; its template in `contract/alias_roles.json` names the same bound, its least the `-1` of
    /// `Unlimited`, and a test of the Basalt runner holds the three equal.
    pub const MOST_MIB: u32 = 1_048_576;

    /// What the build asks. A nought is a budget said — no cache —, not nothing asked (`RoleWords` keeps a number's word). A budget is
    /// digits alone, as the launchers read it (`run_basalt.sh`): the start line carries the word as typed, and a sign Rust's own parse
    /// would take (`+6144`, `-0`) reached the launcher's refusal only on the scout.
    pub fn of(roles: &RoleWords) -> Self {
        let Some(said) = roles.word(AliasRole::CacheRam) else {
            return Self::Unasked;
        };
        match said {
            "-1" => Self::Unlimited,
            digits if digits.bytes().all(|byte| byte.is_ascii_digit()) => {
                digits.parse::<u32>().ok().filter(|mib| *mib <= Self::MOST_MIB).map_or(Self::Unread, Self::Mib)
            }
            _ => Self::Unread,
        }
    }
}

/// The window a cell is started with: the number its field says, and for a field left empty the window its model was trained for: the owner, 2026-10-26. "0" counts as empty: it is `llama.cpp`'s own spelling of "from the model". A field that is not a number gives no window here: the start passes it on as typed and the runner refuses it by the field's name.
pub struct AskedWindow;

impl AskedWindow {
    /// Whether the field asks for the trained window: left empty, or "0".
    pub fn empty(field: &str) -> bool {
        matches!(Coerce::strip(field), "" | "0")
    }

    /// The window; `None` when neither is known.
    pub fn of(field: &str, trained: Option<i64>) -> Option<i64> {
        if Self::empty(field) {
            return trained.filter(|window| *window > 0);
        }
        Coerce::strip(field).parse::<i64>().ok().filter(|window| *window > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config(raw: Value) -> Map<String, Value> {
        raw.as_object().unwrap().clone()
    }

    /// A llama.cpp build on fields, as the rules read its roles.
    fn roles(raw: Value) -> RoleWords {
        crate::LlamaRoleFields::words(&config(raw))
    }

    #[test]
    fn yes_is_a_closed_list() {
        for good in [json!("1"), json!(" TRUE "), json!("Yes"), json!("on"), json!(1), json!(true)] {
            assert!(Flag::yes(Some(&good)), "{good}");
        }
        for bad in [json!("0"), json!("no"), json!(""), json!(0), json!(false), Value::Null, json!("y")] {
            assert!(!Flag::yes(Some(&bad)), "{bad}");
        }
        assert!(!Flag::yes(None));
    }

    #[test]
    fn env_pairs_skip_what_is_no_name() {
        let pairs = EnvField::pairs(Some(&json!("A=1, B = two\n#C=3\n1D=4\nE\nF=a=b")));
        assert_eq!(
            pairs,
            [("A".to_string(), "1".to_string()), ("B".to_string(), "two".to_string()), ("F".to_string(), "a=b".to_string())]
        );
        assert!(EnvField::pairs(None).is_empty());
    }

    #[test]
    fn a_cell_sees_the_cards_it_picked_numbered_from_zero() {
        let cards = CudaCards::of(&config(json!({"DEVICE": "CUDA1,cuda3"})));
        assert_eq!(cards.visible().as_deref(), Some("1,3"));
        assert_eq!(cards.device("CUDA1,cuda3"), "CUDA0,CUDA1");
        assert_eq!(cards.main_gpu("3"), "1");
        assert_eq!(cards.main_gpu("7"), "7");
        assert_eq!(cards.flag_value("OTHER", "x"), "x");
    }

    #[test]
    fn a_cpu_cell_sees_none_and_a_list_llama_would_not_read_changes_nothing() {
        let cpu = CudaCards::of(&config(json!({"N_GPU_LAYERS": "0", "DEVICE": "CUDA1"})));
        assert_eq!(cpu.visible().as_deref(), Some(""));
        assert_eq!(cpu.device("CUDA1"), "CUDA1");
        assert_eq!(CudaCards::of(&config(json!({"N_GPU_LAYERS": 0}))).visible().as_deref(), Some(""));
        for field in ["", "none", "Vulkan0", "CUDA1,CUDA1", "CUDA01", "CUDA1, CUDA2"] {
            assert_eq!(CudaCards::of(&config(json!({"DEVICE": field}))).visible(), None, "{field}");
        }
    }

    #[test]
    fn a_quantized_v_cache_needs_flash_attention_said_on_or_unsaid() {
        assert_eq!(KvCache::refused_type(&roles(json!({"ENABLE_FLASH_ATTN": "0", "CACHE_TYPE_V": "q8_0"}))), "q8_0");
        assert_eq!(KvCache::refused_type(&roles(json!({"ENABLE_FLASH_ATTN": "1", "CACHE_TYPE_V": "q8_0"}))), "");
        assert_eq!(KvCache::refused_type(&roles(json!({"CACHE_TYPE_V": "q8_0"}))), "");
        assert_eq!(KvCache::refused_type(&roles(json!({"ENABLE_FLASH_ATTN": "off", "CACHE_TYPE_V": "F16"}))), "");
        assert!(KvCache::check(&roles(json!({"ENABLE_FLASH_ATTN": "no", "CACHE_TYPE_V": "q4_0"}))).is_err());
    }

    /// Issue #202: the draft's V cache is held to the same rule — the engine's check stands in the context
    /// constructor, and the draft context takes the draft's types beside the same flash-attn switch. The draft's
    /// K cache needs no flash attention: the engine checks the V type only. The model's own V is read first.
    #[test]
    fn the_drafts_v_cache_needs_flash_attention_too_and_its_k_does_not() {
        let draft = |flash: &str, kind: &str| roles(json!({"ENABLE_FLASH_ATTN": flash, "SPEC_DRAFT_CACHE_TYPE_V": kind}));
        assert_eq!(KvCache::refused_type(&draft("0", "q8_0")), "q8_0");
        assert_eq!(KvCache::refused_role(&draft("0", "q8_0")), Some(AliasRole::DraftKvCache));
        assert_eq!(KvCache::refused_type(&draft("1", "q8_0")), "");
        assert_eq!(KvCache::refused_type(&draft("", "q8_0")), "", "unstated is no choice the operator made");
        assert_eq!(KvCache::refused_type(&draft("0", "f16")), "");
        assert_eq!(KvCache::refused_type(&draft("0", "")), "");
        assert_eq!(KvCache::refused_type(&draft("0", " Q4_1 ")), "q4_1", "read in any case and with stray spaces");
        assert_eq!(
            KvCache::refused_type(&roles(
                json!({"ENABLE_FLASH_ATTN": "0", "SPEC_DRAFT_CACHE_TYPE_K": "q8_0", "SPEC_DRAFT_CACHE_TYPE_V": "f16"})
            )),
            "",
            "the K half needs no flash attention: the engine checks the V type only"
        );
        // Both V halves quantized: the model's own is refused first, one order for both copies of the rule.
        let both = roles(json!({"ENABLE_FLASH_ATTN": "0", "CACHE_TYPE_V": "q4_0", "SPEC_DRAFT_CACHE_TYPE_V": "q8_0"}));
        assert_eq!(KvCache::refused_role(&both), Some(AliasRole::KvCache));
        assert_eq!(KvCache::refused_type(&both), "q4_0");
        let main_plain = roles(json!({"ENABLE_FLASH_ATTN": "0", "CACHE_TYPE_V": "f16", "SPEC_DRAFT_CACHE_TYPE_V": "q8_0"}));
        assert_eq!(KvCache::refused_role(&main_plain), Some(AliasRole::DraftKvCache));
        assert_eq!(KvCache::refused_role(&roles(json!({}))), None);
        // The refusal names the cache it read, for the way out is that cache's to take.
        let refusal = KvCache::check(&draft("0", "q8_0")).unwrap_err();
        assert!(refusal.message.contains("draft model's V cache type q8_0"), "{}", refusal.message);
        assert!(refusal.message.contains("(alias role draft-kv-cache) to f16"), "{}", refusal.message);
        let own = KvCache::check(&roles(json!({"ENABLE_FLASH_ATTN": "0", "CACHE_TYPE_V": "q8_0"}))).unwrap_err();
        assert!(own.message.contains("set the KV cache type (alias role kv-cache) to f16"), "{}", own.message);
        assert!(KvCache::check(&draft("1", "q8_0")).is_ok());
    }

    /// Issue #618: the field of the alias `cache-ram` reads as one of four answers — nothing asked, a budget of MiB (0: none), -1 (no
    /// limit, llama.cpp's word), and a word that is none of these —, and the last is never taken for the first.
    #[test]
    fn the_cache_field_says_nothing_a_budget_no_limit_or_a_word_that_is_none() {
        let of = |said: Value| CacheRam::of(&roles(json!({"CACHE_RAM": said})));
        assert_eq!(CacheRam::of(&roles(json!({}))), CacheRam::Unasked, "no field: each engine's own default");
        assert_eq!(of(json!("")), CacheRam::Unasked, "an empty field is no value");
        assert_eq!(of(json!("6144")), CacheRam::Mib(6144));
        assert_eq!(of(json!(" 6144 ")), CacheRam::Mib(6144), "spaces are no part of a value");
        assert_eq!(of(json!(6144)), CacheRam::Mib(6144), "a JSON number is the number it says");
        assert_eq!(of(json!("0")), CacheRam::Mib(0), "nought is a budget said: no cache");
        assert_eq!(of(json!(0)), CacheRam::Mib(0), "a JSON nought too — not the empty value a falsy number reads as");
        assert_eq!(of(json!("1048576")), CacheRam::Mib(CacheRam::MOST_MIB));
        assert_eq!(of(json!("-1")), CacheRam::Unlimited);
        assert_eq!(of(json!(-1)), CacheRam::Unlimited);
        assert_eq!(of(json!("0006144")), CacheRam::Mib(6144), "nought ahead of the digits, as the launcher reads them too");
        // A sign the launcher's check of digits refuses is refused here, before the scout: Rust's own parse would take `+6144` and `-0`.
        for word in [json!("1048577"), json!("-2"), json!("1.5"), json!("lots"), json!("+6144"), json!("-0"), json!("-01")] {
            assert_eq!(of(word.clone()), CacheRam::Unread, "negative: {word} is no budget, and not «nothing asked» either");
        }
    }

    #[test]
    fn an_empty_window_asks_for_the_trained_one() {
        assert_eq!(AskedWindow::of("", Some(262_144)), Some(262_144));
        assert_eq!(AskedWindow::of("0", Some(100)), Some(100));
        assert_eq!(AskedWindow::of("4096", Some(100)), Some(4096));
        assert_eq!(AskedWindow::of("abc", Some(100)), None);
        assert_eq!(AskedWindow::of("", None), None);
        assert!(AskedWindow::empty(" 0 "));
        assert!(!AskedWindow::empty("abc"));
    }
}
