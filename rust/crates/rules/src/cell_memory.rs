//! What a running cell will hold of its machine's memory, part by part (issue #189).
//!
//! A runner promises weights. The scope also needs the whole KV cache, buffers and draft: in #189, a 26.9 GiB promise and
//! a fixed 2 GiB margin could not hold a 42.4 GiB assembly. A missing part stays absent, and `ScopeCeiling` keeps its fallback.
//! The cache is counted whole even if a card takes a share. A llama.cpp start's parts are `LlamaMemory`'s (`llama_memory.rs`): it
//! and its copy in `static/js/cell-plan.js` share one table in `contract/llama_memory.json`, including the expert weights that
//! contribute to llama.cpp's promise.

#[cfg(test)]
mod tests;

use crate::{BasaltMemory, BasaltPromise, ExpertBudget, LlamaMemory, RoleWords};
use serde_json::{Value, json};

/// The parts of a start's need of the machine's memory. A part is `None` where nothing here can weigh it, and `Some(0)` where
/// it is known to weigh nothing: a cell with no draft has a draft of nought; a cell whose draft is an unknown file has none.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoryNeed {
    /// The weights that stay in the machine's memory, in MiB: the runner's own promise (`LlamaRam::promise`, issue #166), or the
    /// part of it that is weights — Basalt's promise holds its conversation cache beside its dense side (`BasaltPromise`, #618).
    pub weights_mib: f64,
    /// The KV cache of the context the cell asks for, in MiB.
    pub kv_mib: Option<f64>,
    /// The compute buffers of the batches the cell asks for, in MiB.
    pub buffers_mib: Option<f64>,
    /// The draft model of a cell that speculates, in MiB; `Some(0)` where the start loads no draft at all.
    pub draft_mib: Option<f64>,
    /// Extra MoE weights in MiB (#203). Basalt promises the dense side and weighs its experts separately. For llama.cpp the
    /// promise includes the experts, so this is `Some(0)`. `None` means unweighed. On the wire they are part of `weightsMiB`.
    pub experts_mib: Option<f64>,
    /// The conversation cache the start gives its engine, in MiB (#618): RAM the engine fills as it keeps conversations beside the
    /// one it serves, up to the budget of the alias `cache-ram`. One part for every engine. `Some(0)`: the start gives none. `None`: nobody weighed it. On the wire `cacheMiB`.
    pub cache_mib: Option<f64>,
    /// An incomplete placement (#659) distinguishes known host costs from costs already charged to GPUs.
    pub placed: bool,
}

/// A draft model a start loads, as far as the need weighs it: what its file weighs and where its layers are asked to lie.
#[derive(Debug, Clone, Default)]
pub struct DraftPart {
    /// What the draft's file weighs, in MiB; `None` where the library has no row for it — not known, and not nought.
    pub size_mib: Option<f64>,
    /// Its header's block count; nought where the file says nothing.
    pub layers: f64,
    /// The bytes of its expert tensors, summed by its header; nought where the file says nothing.
    pub expert_bytes: f64,
    /// How many experts it has; nought where the file says nothing, and `--n-cpu-moe` on such a draft is the engine's to refuse.
    pub expert_count: f64,
    /// `--gpu-layers-draft` as the start has it; empty is the builder's own default, every layer on the cards.
    pub gpu_layers: String,
    /// Whether `--spec-draft-cpu-moe` keeps its experts in memory.
    pub cpu_moe: bool,
}

impl MemoryNeed {
    /// The need of a start nothing is known of beyond what its runner promises: the rule as it was before this module.
    pub fn promised(weights_mib: f64) -> Self {
        Self { weights_mib, ..Self::default() }
    }

    /// Strata sizes its own cache up to 8192 MiB. Its window and draft still have no measured size.
    pub fn of_strata(weights_mib: f64, roles: &RoleWords) -> Self {
        Self { cache_mib: crate::CacheRam::of(roles).budget_mib(), ..Self::promised(weights_mib) }
    }

    /// The need of a llama.cpp start: what its runner promises of the weights, and what the model's own header says of the
    /// cache and the buffers under the words the build says for the roles. `draft` is the draft the start loads, `None` where it
    /// loads none.
    pub fn of_llama(weights_mib: f64, header: &Value, roles: &RoleWords, draft: &Option<DraftPart>) -> Self {
        Self {
            placed: false,
            weights_mib,
            kv_mib: LlamaMemory::kv_cache_mib(header, roles),
            buffers_mib: LlamaMemory::buffers_mib(header, roles),
            draft_mib: LlamaMemory::draft_mib(draft),
            experts_mib: Some(0.), // the promise weighs the whole model the machine keeps, its experts included
            cache_mib: crate::CacheRam::of(roles).budget_mib(),
        }
    }

    /// The need of a Basalt start: the dense side its runner promises and the experts beside it, KV tail, buffers and MTP draft
    /// (#203), and the conversation cache the promise holds beside the dense side (#618). Experts follow the budget or spare RAM
    /// (#328), the cache's room off that spare. Unknown parts stay absent and prevent a total.
    pub fn of_basalt(promise: BasaltPromise, meta: &Value, roles: &RoleWords, spare_mib: Option<f64>) -> Self {
        let sections = meta.get("sections");
        let kv_mib = BasaltMemory::kv_tail_mib(meta, roles);
        Self {
            placed: false,
            weights_mib: promise.dense_mib,
            kv_mib,
            buffers_mib: Some(BasaltMemory::SERVE_BUFFERS_MIB),
            draft_mib: BasaltMemory::draft_mib(sections),
            experts_mib: ExpertBudget::of(roles).experts_mib(sections, promise, kv_mib, spare_mib),
            cache_mib: Some(promise.cache_mib),
        }
    }

    /// The need a start or a record carries. Where it carries nothing the promise stands in for the whole of it: that is the rule
    /// of every start and every record written before the parts began to be weighed (issue #189), and a scout that takes over a
    /// cell another controller started sizes its scope as that controller did.
    pub fn carried(said: Option<&Value>, weights_mib: f64) -> Self {
        // absent-ok: no need in the payload, or one that does not read, is the promise alone.
        let mut need = said.filter(|said| said.is_object()).map_or_else(Self::default, Self::from_json);
        if need.weights_mib == 0.0 {
            need.weights_mib = weights_mib;
        }
        need
    }

    /// Keep parts that change restart sizing: a full measurement or a cost beyond the promise
    /// (a positive budget or the known costs beside an unlimited cache). Older partial plans
    /// without a cache still size by the promise alone (#212).
    pub fn keeps_parts(&self) -> bool {
        self.measured() || self.lower_bound_mib() > self.weights_mib
    }

    /// Without a weight reservation a cache budget still has to fit, but says nothing about the
    /// rest of the process. The scout holds that process to available RAM (#316).
    pub fn needs_free_limit(&self) -> bool {
        self.weights_mib == 0. && !self.measured()
    }

    /// A known cache budget is one term. An unknown part leaves the total open but cannot erase a known cost.
    pub fn lower_bound_mib(&self) -> f64 {
        match self.cache_mib {
            // Older plans can include GPU costs in the host terms. Keep their original promise (#189, #212).
            // A known resident expert budget travels inside weightsMiB. Include it before serialization too.
            Some(cache) if !self.placed => self.weights_mib + self.experts_mib.unwrap_or(0.) + cache,
            _ => self.weights_mib + self.parts().into_iter().flatten().sum::<f64>(),
        }
    }

    /// Whether every part is known: only then is the sum what the cell will hold, and only then does the room above it shrink.
    pub fn measured(&self) -> bool {
        self.parts().iter().all(Option::is_some)
    }

    /// The parts beside the weights, each `None` where nobody weighed it: the one list `measured` and `total_mib` read.
    fn parts(&self) -> [Option<f64>; 5] {
        [self.experts_mib, self.kv_mib, self.buffers_mib, self.draft_mib, self.cache_mib]
    }

    /// Whether nothing at all is known of the start: the ceiling stays the machine's plain share.
    pub fn is_empty(&self) -> bool {
        self.needs_free_limit() && self.lower_bound_mib() <= 0.
    }

    /// The sum of the parts, `None` where a part is not known: a half-summed need is no figure to raise a ceiling by.
    pub fn total_mib(&self) -> Option<f64> {
        if !self.measured() {
            return None;
        }
        let mut total = self.weights_mib;
        for part in self.parts().into_iter().flatten() {
            total += part;
        }
        Some(total)
    }

    /// The need as a start carries it and a form shows it: MiB, a part that is not known null, and the sum null with it.
    /// The experts ride inside `weightsMiB` — they are MoE weights, the form's one word for weights names them (issue #203 A2.1).
    pub fn to_json(&self) -> Value {
        let mib = |said: f64| Value::from(said.trunc() as i64);
        let part = |said: Option<f64>| said.map_or(Value::Null, mib);
        // absent-ok: experts nobody weighed add nothing to the weights the wire names; their absence is the need's unmeasuredness, said by `totalMiB: null`.
        let weights = self.weights_mib + self.experts_mib.unwrap_or(0.0);
        let mut parts = json!({
            "weightsMiB": mib(weights),
            "kvMiB": part(self.kv_mib),
            "buffersMiB": part(self.buffers_mib),
            "draftMiB": part(self.draft_mib),
            "cacheMiB": part(self.cache_mib),
            "totalMiB": part(self.total_mib()),
        });
        if self.placed {
            crate::Coerce::put(&mut parts, "placed", json!(true));
        }
        parts
    }

    /// The need a start carried. What the payload does not say stays unknown: a scout that takes over a cell whose start came
    /// from a controller too old to send a need sizes its scope as that controller did, by the promise alone.
    pub fn from_json(said: &Value) -> Self {
        let part = |name: &str| said.get(name).and_then(Value::as_i64).map(|mib| mib.max(0) as f64);
        Self {
            placed: said.get("placed") == Some(&Value::Bool(true)),
            weights_mib: part("weightsMiB").unwrap_or(0.),
            kv_mib: part("kvMiB"),
            buffers_mib: part("buffersMiB"),
            draft_mib: part("draftMiB"),
            // Experts fold into weights on the wire. An explicit absent total with all other parts present
            // means the experts were unknown. Older senders omitted the total even on a complete need.
            experts_mib: if said.get("totalMiB") == Some(&Value::Null) { None } else { Some(0.) },
            cache_mib: match said.get("cacheMiB") {
                // A need written before the part was named (#618) gave its engine no cache it weighed: the sum it said was whole without one.
                None => Some(0.),
                Some(_) => part("cacheMiB"),
            },
        }
    }
}
