//! Layer partition for both the reservation and the model's memory lanes.
use super::{BuildFields, llama::LlamaRam};
use crate::domain::build_fields::Field;
use rules::AliasRole;
use serde_json::Value;

/// Host layers and the routed expert prefix overlap. The command's own flags come last.
/// A single partition feeds the legacy reservation and the placement lanes.
pub(crate) struct LlamaLayers {
    blocks: Option<u32>,
    host: u32,
    all: bool,
    count: u32,
}

impl LlamaLayers {
    pub(crate) fn of(config: &BuildFields, roles: &rules::RoleWords, meta: &Value) -> Self {
        let blocks = meta.get("blockCount").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).filter(|&n| n > 0);
        let mut gpu = config.word(Field::N_GPU_LAYERS).parse::<u32>().ok();
        let mut all = roles.on(AliasRole::AllExpertsInRam);
        let mut count = roles.word(AliasRole::ExpertLayersInRam).and_then(|s| s.parse::<u32>().ok());
        let extra = crate::config::shell::ShellSplit::words(&config.word(Field::EXTRA_ARGS));
        for (i, word) in extra.iter().enumerate() {
            let (key, joined) = word.split_once('=').map_or((word.as_str(), None), |(k, v)| (k, Some(v)));
            let number = || joined.or_else(|| extra.get(i + 1).map(String::as_str))?.parse::<u32>().ok();
            match key {
                "--cpu-moe" | "-cmoe" => all = true,
                "--n-cpu-moe" | "-ncmoe" => count = number(),
                "--gpu-layers" | "--n-gpu-layers" | "-ngl" => gpu = number(),
                _ => {}
            }
        }
        // absent-ok: auto or no block count promises no dense layers ahead of the engine's placement.
        let host = blocks.zip(gpu).map_or(0, |(n, g)| n.saturating_sub(g));
        // absent-ok: without a count only experts of the host layers are requested.
        Self { blocks, host, all, count: count.unwrap_or(0).max(host) }
    }

    fn covers_all(&self) -> bool {
        self.all || self.blocks.is_some_and(|n| self.count >= n)
    }

    pub(crate) fn prefix(&self) -> Option<u32> {
        (self.count > 0 && !self.covers_all()).then_some(self.count)
    }

    pub(crate) fn needs_experts(&self) -> bool {
        self.all || self.count > 0
    }

    pub(super) fn planned(&self, meta: &Value, weights: f64, parts: &mut Vec<String>) -> f64 {
        let experts = rules::PartSizes::read(meta, AliasRole::ExpertLayersInRam)
            .and_then(Value::as_f64)
            .map(|bytes| (bytes / LlamaRam::MIB).min(weights));
        let mut planned = 0.;
        if let Some(blocks) = self.blocks.filter(|_| self.host != 0) {
            // absent-ok: where no expert table exists the whole file follows the model's layer estimate.
            planned += (weights - experts.unwrap_or(0.)) * f64::from(self.host) / f64::from(blocks);
            parts.push(format!("{} of {blocks} layers", self.host));
        }
        if !self.needs_experts() || meta.get("expertCount").and_then(Value::as_u64) == Some(0) {
            return planned;
        }
        let selected = match (self.prefix(), meta.get("expertPrefixBytes")) {
            (None, _) => experts,
            (Some(_), Some(size)) => size.as_f64().map(|bytes| bytes / LlamaRam::MIB),
            // Old headers without an index can only estimate a prefix.
            (Some(n), None) => experts.zip(self.blocks).map(|(mib, blocks)| mib * f64::from(n) / f64::from(blocks)),
        };
        if let Some(mib) = selected.filter(|&v| v > 0.) {
            planned += mib;
            parts.push("its experts".to_string());
        } else if self.covers_all() && experts.is_none() {
            // Both spellings of all experts need the same ceiling when the mask has no measurement.
            planned = weights;
            parts.push("its experts".to_string());
        }
        planned.min(weights)
    }

    pub(crate) fn host_bytes(&self, meta: &Value, bytes: u64) -> u64 {
        (self.planned(meta, bytes as f64 / LlamaRam::MIB, &mut Vec::new()) * LlamaRam::MIB) as u64
    }
}
