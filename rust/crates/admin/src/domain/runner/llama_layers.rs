//! Layer partition for both the reservation and the model's memory lanes.
use super::{BuildFields, llama::LlamaRam};
use crate::domain::build_fields::Field;
use rules::AliasRole;
use serde_json::Value;

/// llama.cpp appends all three kinds of placement in command order. The first match wins.
enum ExpertRule {
    All,
    First(u32),
    Tensor(regex::Regex, bool),
    Unknown,
}

/// Host layers and the routed expert prefix overlap. The command's own flags come last.
/// A single partition feeds the legacy reservation and the placement lanes.
pub(crate) struct LlamaLayers {
    blocks: Option<u32>,
    host: u32,
    typed: bool,
    rules: Vec<ExpertRule>,
}

impl LlamaLayers {
    pub(crate) fn of(config: &BuildFields, roles: &rules::RoleWords, meta: &Value) -> Self {
        let blocks = meta.get("blockCount").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).filter(|&n| n > 0);
        let mut gpu = config.word(Field::N_GPU_LAYERS).parse::<u32>().ok();
        let mut rules = Vec::new();
        if roles.on(AliasRole::AllExpertsInRam) {
            rules.push(ExpertRule::All);
        }
        if let Some(n) = roles.word(AliasRole::ExpertLayersInRam).and_then(|s| s.parse::<u32>().ok()) {
            rules.push(ExpertRule::First(n));
        }
        let aliases = rules.len();
        let extra = crate::config::shell::ShellSplit::words(&config.word(Field::EXTRA_ARGS));
        for (i, word) in extra.iter().enumerate() {
            let (key, joined) = word.split_once('=').map_or((word.as_str(), None), |(k, v)| (k, Some(v)));
            let value = joined.or_else(|| extra.get(i + 1).map(String::as_str));
            let number = || value?.parse::<u32>().ok();
            match key {
                "--cpu-moe" | "-cmoe" => rules.push(ExpertRule::All),
                "--n-cpu-moe" | "-ncmoe" => rules.push(number().map_or(ExpertRule::Unknown, ExpertRule::First)),
                "-ot" | "--override-tensor" => {
                    if let Some(value) = value {
                        rules.extend(value.split(',').map(|pair| Self::tensor_rule(pair).unwrap_or(ExpertRule::Unknown)));
                    } else {
                        rules.push(ExpertRule::Unknown);
                    }
                }
                "--gpu-layers" | "--n-gpu-layers" | "-ngl" => gpu = number(),
                _ => {}
            }
        }
        // absent-ok: auto or no block count promises no dense layers ahead of the engine's placement.
        let host = blocks.zip(gpu).map_or(0, |(n, g)| n.saturating_sub(g));
        Self { blocks, host, typed: rules.len() > aliases, rules }
    }

    fn tensor_rule(pair: &str) -> Option<ExpertRule> {
        let (pattern, buffer) = pair.split_once('=')?;
        let cpu = match buffer {
            "CPU" => true,
            name if rules::CudaCards::named_boards(name).is_some() => false,
            _ => return None,
        };
        let pattern = regex::RegexBuilder::new(pattern).size_limit(256 * 1024).build().ok()?;
        Some(ExpertRule::Tensor(pattern, cpu))
    }

    pub(crate) fn typed(&self) -> bool {
        self.typed
    }

    pub(crate) fn selects(&self) -> bool {
        self.prefix().is_some() || self.rules.iter().any(|rule| matches!(rule, ExpertRule::Tensor(..) | ExpertRule::Unknown))
    }

    pub(crate) fn in_ram(&self, name: &str) -> Option<bool> {
        let block = || name.strip_prefix("blk.")?.split_once('.')?.0.parse::<u32>().ok();
        for rule in &self.rules {
            match rule {
                ExpertRule::All => return Some(true),
                ExpertRule::First(n) if *n > 0 && block()? < *n => return Some(true),
                ExpertRule::Tensor(pattern, cpu) if pattern.is_match(name) => return Some(*cpu),
                ExpertRule::Unknown => return None,
                _ => {}
            }
        }
        Some(self.host > 0 && block()? < self.host)
    }

    /// With no tensor index we can still weigh a contiguous prefix, including the ordinary host layers.
    fn count(&self) -> u32 {
        self.rules.iter().fold(self.host, |count, rule| match rule {
            ExpertRule::First(n) => count.max(*n),
            _ => count,
        })
    }

    fn covers_all(&self) -> bool {
        self.rules.iter().any(|rule| matches!(rule, ExpertRule::All)) || self.blocks.is_some_and(|n| self.count() >= n)
    }

    pub(crate) fn prefix(&self) -> Option<u32> {
        let count = self.count();
        (count > 0 && !self.covers_all()).then_some(count)
    }

    pub(crate) fn needs_experts(&self) -> bool {
        self.covers_all() || self.selects()
    }

    /// If placement failed, budget the ordinary CPU layers first, then any other readable assignments.
    /// Use this selection only for the reservation, never to describe where the weights lie.
    pub(crate) fn for_reserve(mut self) -> Self {
        self.rules.retain(|rule| !matches!(rule, ExpertRule::Unknown));
        let count = self.count();
        if count > 0 {
            self.rules.insert(0, ExpertRule::First(count));
        }
        self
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
        let selected = if self.selects()
            && let Some(size) = meta.get("expertPrefixBytes")
        {
            match size.as_f64() {
                Some(bytes) => Some(bytes / LlamaRam::MIB),
                None if self.covers_all() => experts,
                None => meta.get("expertReserveBytes").and_then(Value::as_f64).map(|bytes| bytes / LlamaRam::MIB),
            }
        } else if let Some(n) = self.prefix() {
            // Old headers without an index can only estimate a prefix.
            experts.zip(self.blocks).map(|(mib, blocks)| mib * f64::from(n) / f64::from(blocks))
        } else {
            experts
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
