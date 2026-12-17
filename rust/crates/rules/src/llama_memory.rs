//! What `llama.cpp` itself arrives at for the cache, the buffers and the draft of a start (issue #189), out of the model's own header
//! and the build's words for the roles (`RoleWords`, #650 step 2): the parts of a llama.cpp start's `MemoryNeed` (`cell_memory.rs`),
//! kept apart from the need because they change when the engine's arithmetic does. The same accounting as `static/js/cell-plan.js`,
//! case by case in `contract/llama_memory.json`; the pins stand beside the need's, in `cell_memory/tests.rs`.

use crate::{AliasRole, AskedWindow, Coerce, DraftPart, RoleWords};
use serde_json::Value;

/// The sizes `llama.cpp` itself arrives at for the cache and the buffers of a start, out of the model's own header and the
/// build's words for the roles. The same accounting as `static/js/cell-plan.js`, case by case in `contract/llama_memory.json`.
pub struct LlamaMemory;

impl LlamaMemory {
    /// The roles the reckoning reads: a role no alias holds is taken as an empty field, and the reckoning names it.
    pub const ROLES: [AliasRole; 9] = [
        AliasRole::Context,
        AliasRole::Parallel,
        AliasRole::KvCache,
        AliasRole::Batch,
        AliasRole::Ubatch,
        AliasRole::SwaFull,
        AliasRole::UnifiedCache,
        AliasRole::AllExpertsInRam,
        AliasRole::ExpertLayersInRam,
    ];
    /// The bytes of a MiB.
    const MIB: f64 = 1024. * 1024.;
    /// The slots of a `llama-server` whose PARALLEL field is empty: it takes four, with one cache for all of them.
    const AUTO_SLOTS: f64 = 4.;
    /// `llama.cpp` rounds the cells of each cache up to this many.
    const PAD: f64 = 256.;
    /// The architectures whose recurrent layers `llama.cpp` marks by an interval, and the interval it marks them by where the
    /// file names none.
    const RECURRENT: [&'static str; 3] = ["qwen3next", "qwen35", "qwen35moe"];
    const RECURRENT_INTERVAL: f64 = 4.;
    /// What `--gpu-layers-draft` says when the field is empty: every layer, the builder's own default.
    const EVERY: f64 = 999.;

    /// The KV cache of the context the build asks for, in MiB; `None` where the header or the asked window says nothing.
    pub fn kv_cache_mib(header: &Value, roles: &RoleWords) -> Option<f64> {
        let layout = Self::layout(header)?;
        // absent-ok: a header that names no window has none to fall back on, which is `0` to the asked window.
        let trained = Coerce::int_or_zero(header.get("contextLength")).filter(|tokens| *tokens > 0);
        // absent-ok: a window nobody asks for is the empty field, the model's own window.
        let ctx = AskedWindow::of(roles.word(AliasRole::Context).unwrap_or(""), trained)? as f64;
        if ctx == 0. {
            return None;
        }
        let batch = Self::number(roles, AliasRole::Batch);
        let ubatch = {
            let said = Self::number(roles, AliasRole::Ubatch);
            let said = if said == 0. { 512. } else { said };
            if batch == 0. { said } else { said.min(batch) }
        };
        let cells =
            Self::cells(ctx, layout.window, Self::slots(roles), Self::unified(roles), ubatch, roles.on(AliasRole::SwaFull));
        let (keys, values) = roles.pair(AliasRole::KvCache);
        // absent-ok: a cache type nobody names is llama.cpp's own f16, which `bytes_per_element` reads in the empty word.
        let (keys, values) = (Self::bytes_per_element(keys.unwrap_or("")), Self::bytes_per_element(values.unwrap_or("")));
        let bytes =
            cells.0 * (layout.full.0 * keys + layout.full.1 * values) + cells.1 * (layout.swa.0 * keys + layout.swa.1 * values);
        Some(bytes / Self::MIB)
    }

    /// The compute buffers of the batches the build asks for, in MiB: the graph of a physical batch over every layer, and the
    /// scheduler's of a logical one. `None` where the header or the build says nothing.
    pub fn buffers_mib(header: &Value, roles: &RoleWords) -> Option<f64> {
        let layers = Coerce::float_or_zero(header.get("blockCount"));
        let embedding = Coerce::float_or_zero(header.get("embeddingLength"));
        let batch = Self::number(roles, AliasRole::Batch);
        let said = Self::number(roles, AliasRole::Ubatch);
        let ubatch = if said == 0. { batch } else { said };
        if layers == 0. || embedding == 0. || (batch == 0. && ubatch == 0.) {
            return None;
        }
        let compute = Self::bytes_per_element("f16");
        let physical = (if ubatch == 0. { batch } else { ubatch }).min(if batch == 0. { ubatch } else { batch }).max(0.);
        let graph = physical * layers * embedding * compute * 2.5;
        let scheduler = batch.max(0.) * embedding * compute * 4.;
        Some((graph + scheduler) / Self::MIB)
    }

    /// The whole expert tensor sum for `--cpu-moe`. For a prefix of blocks, use the mean across blocks and count the overlap
    /// with the CPU prefix only once. The paired estimate is `LlamaMemory.expertMiB` in the browser.
    pub fn expert_mib(header: &Value, roles: &RoleWords, host_layers: f64) -> Option<f64> {
        if header.get("expertCount").and_then(Coerce::float) == Some(0.) {
            return Some(0.);
        }
        let all = roles.on(AliasRole::AllExpertsInRam);
        let asked = roles.word(AliasRole::ExpertLayersInRam).and_then(|word| word.parse::<u32>().ok()).map_or(0., f64::from);
        let in_ram = asked.max(host_layers);
        if !all && in_ram == 0. {
            return Some(0.);
        }
        let experts =
            crate::PartSizes::read(header, AliasRole::ExpertLayersInRam).and_then(Coerce::float).filter(|bytes| *bytes > 0.)?
                / Self::MIB;
        if all {
            return Some(experts);
        }
        let layers = header.get("blockCount").and_then(Coerce::float).filter(|layers| *layers > 0.)?;
        Some(experts * in_ram.min(layers) / layers)
    }

    /// What the draft of a start asks of the machine's memory, in MiB: `Some(0)` where the start loads no draft — nothing asked, a
    /// known nought — and `None` where the draft it loads has no known weight or no known place in memory, which is what the form
    /// says of such a draft too, instead of counting it on the cards in silence.
    pub fn draft_mib(draft: &Option<DraftPart>) -> Option<f64> {
        let Some(part) = draft else {
            return Some(0.);
        };
        let size = part.size_mib?;
        if size == 0. {
            return Some(0.);
        }
        // A start always says a number (`--gpu-layers-draft` of an empty field is the builder's EVERY_LAYER); an empty word here
        // means the same thing, so the two copies cannot part over a word that was never written.
        let word = part.gpu_layers.trim().to_lowercase();
        let word = if word.is_empty() { "999".to_string() } else { word };
        let asked = if word.chars().all(|ch| ch.is_ascii_digit()) { word.parse::<f64>().ok() } else { None };
        if asked == Some(0.) {
            return Some(size);
        }
        let every = word == "all"
            || word == "max"
            || asked.is_some_and(|layers| layers >= if part.layers > 0. { part.layers } else { Self::EVERY });
        if !every {
            // A --gpu-layers-draft between: which layers the engine keeps on a card is its own, and a sidecar's header may count
            // the layers of the whole model. The form counts such a draft on the cards and says so; a ceiling does not draw 0.
            return None;
        }
        if !part.cpu_moe || part.expert_count <= 0. {
            return Some(0.);
        }
        let experts = part.expert_bytes / Self::MIB;
        (experts > 0. && experts < size).then_some(experts)
    }

    /// The two caches of the model: elements per token for the layers that keep the whole context and for those that attend
    /// through a sliding window, with the window. `None` where the header is too silent to build them.
    fn layout(header: &Value) -> Option<Layout> {
        let layers = Coerce::float_or_zero(header.get("blockCount"));
        if layers <= 0. {
            return None;
        }
        let head_count = Coerce::float_or_zero(header.get("headCount"));
        let per_layer = Self::layer_flags(header, "headCountKvLayers", layers);
        let heads = |index: usize| {
            per_layer.as_ref().map_or_else(
                // The header answers a missing kv-head count with its head count (`ModelHeader::runtime_meta`), and a header read
                // from elsewhere falls back the same way — the count is never the bigger of the two.
                || {
                    let kv = Coerce::float_or_zero(header.get("headCountKv"));
                    if kv != 0. { kv } else { head_count }
                },
                |flags| flags.get(index).copied().unwrap_or(0.),
            )
        };
        let embedding = Coerce::float_or_zero(header.get("embeddingLength"));
        // A width the file names is used as it names it, even where it is narrower than the fallback; only a silent field falls back.
        let width = |name: &str, otherwise: f64| {
            let said = Coerce::float_or_zero(header.get(name));
            if said != 0. { said } else { otherwise }
        };
        let key_full = width("keyLength", if head_count > 0. { embedding / head_count } else { 0. });
        let value_full = width("valueLength", key_full);
        let key_swa = width("keyLengthSwa", key_full);
        let value_swa = width("valueLengthSwa", value_full);
        let window = Coerce::float_or_zero(header.get("slidingWindow"));
        let windowed = (window > 0.).then(|| Self::layer_flags(header, "slidingWindowLayers", layers)).flatten();
        let shared = Coerce::float_or_zero(header.get("sharedKvLayers")).clamp(0., layers);
        let recurrent = Self::recurrent(header, layers);
        let mut out = Layout { full: (0., 0.), swa: (0., 0.), window: 0. };
        for index in 0..(layers - shared) as usize {
            if recurrent.get(index).copied().unwrap_or(false) {
                continue;
            }
            let windowed = windowed.as_ref().is_some_and(|flags| flags.get(index).copied().unwrap_or(0.) != 0.);
            let kind = if windowed { &mut out.swa } else { &mut out.full };
            let heads = heads(index);
            kind.0 += heads * if windowed { key_swa } else { key_full };
            kind.1 += heads * if windowed { value_swa } else { value_full };
        }
        if out.swa.0 != 0. || out.swa.1 != 0. {
            out.window = window;
        }
        // The value width defaults to the key width, so keys are the only thing that can be missing.
        (out.full.0 + out.swa.0 != 0.).then_some(out)
    }

    /// The cells of the two caches for a context of `ctx` tokens: the whole-context cache has its own, and the windowed one a
    /// window for every slot and the physical batch on top — or the whole context, where that is less, or where `--swa-full` asks.
    fn cells(ctx: f64, window: f64, slots: f64, unified: bool, ubatch: f64, swa_full: bool) -> (f64, f64) {
        let slots = slots.max(1.);
        let each = if unified { Self::pad(ctx) } else { Self::pad((ctx / slots).ceil()) };
        let full = if unified { each } else { each * slots };
        if window == 0. {
            return (full, 0.);
        }
        if swa_full {
            return (full, full);
        }
        let edge = (window * if unified { slots } else { 1. } + ubatch).min(each);
        let swa = Self::pad(edge);
        (full, if unified { swa } else { swa * slots })
    }

    /// The slots a start serves at once: parallel slots left unsaid take the four `llama.cpp` takes for itself.
    fn slots(roles: &RoleWords) -> f64 {
        let asked = Self::number(roles, AliasRole::Parallel);
        if asked >= 1. { asked } else { Self::AUTO_SLOTS }
    }

    /// Whether the slots share one cache: `llama.cpp` unifies them while the parallel slots are left to it, and follows the unified
    /// cache's switch after that.
    fn unified(roles: &RoleWords) -> bool {
        let asked = Self::number(roles, AliasRole::Parallel);
        if asked >= 1. { roles.on(AliasRole::UnifiedCache) } else { true }
    }

    /// Which layers of a model keep no cache of their own: the flags of `attention.recurrent_layers`, else the interval of the
    /// architectures that use one, else none of them.
    fn recurrent(header: &Value, layers: f64) -> Vec<bool> {
        if let Some(flags) = Self::layer_flags(header, "recurrentLayers", layers) {
            return flags.iter().map(|one| *one != 0.).collect();
        }
        let architecture = Coerce::str_of(header.get("architecture")).to_lowercase();
        let interval = Coerce::float_or_zero(header.get("fullAttentionInterval"))
            .max(if Self::RECURRENT.contains(&architecture.as_str()) { Self::RECURRENT_INTERVAL } else { 0. });
        if interval <= 1. {
            return vec![false; layers as usize];
        }
        (0..layers as usize).map(|index| (index as f64 + 1.) % interval != 0.).collect()
    }

    /// A header's per-layer flags: its own list where it holds one for every layer, nothing where it does not.
    fn layer_flags(header: &Value, name: &str, layers: f64) -> Option<Vec<f64>> {
        let items = header.get(name)?.as_array()?;
        if items.len() != layers as usize {
            return None;
        }
        Some(items.iter().map(|one| Coerce::float_or_zero(Some(one))).collect())
    }

    /// Bytes an element of a cache type takes; the field left empty is `llama.cpp`'s own f16.
    fn bytes_per_element(cache_type: &str) -> f64 {
        let word = Coerce::strip(cache_type).to_lowercase();
        let word = if word.is_empty() { "f16".to_string() } else { word };
        for (part, bytes) in [("q8_0", 34. / 32.), ("q6_k", 0.8125), ("q5", 0.7), ("q4", 0.5625), ("iq4", 0.5625), ("f32", 4.)] {
            if word.contains(part) {
                return bytes;
            }
        }
        2.
    }

    /// A count of cells, rounded up the way `llama.cpp` rounds them.
    fn pad(cells: f64) -> f64 {
        (cells / Self::PAD).ceil() * Self::PAD
    }

    /// A number the build asks for in `role`; nought where it says nothing or says something that is not a number.
    fn number(roles: &RoleWords, role: AliasRole) -> f64 {
        // absent-ok: llama.cpp takes a number nobody gives as its own default, which the reckoning reads in a nought.
        roles.number(role).unwrap_or(0.)
    }
}

/// The widths of a model's two caches, in elements per token summed over the layers of each kind, with the window of the
/// windowed one.
#[derive(Debug, Clone, Copy)]
struct Layout {
    full: (f64, f64),
    swa: (f64, f64),
    window: f64,
}
