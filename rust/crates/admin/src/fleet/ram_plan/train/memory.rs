//! Start from one whole model. Remove the union of independently placed ranges before splitting the balance.
use super::*;
use crate::domain::aliases::{AliasPart, AliasRecord, BuildValue, Destination};
use crate::domain::runner::LlamaLayers;
use crate::models::part_index::PartIndex;
use rules::{AliasRole, LlamaMemory};

mod slices;
use slices::Slices;

/// Weigh the remaining model with its runner and independently assigned RAM exactly once.
pub(super) struct Load {
    pub(super) header: Value,
    pub(super) balance: Option<u64>,
    pub(super) ram_slices: u64,
    pub(super) ram_files: u64,
    pub(super) incomplete: bool,
    pub(super) shared_draft: bool,
}

impl Load {
    /// Independent files add to the reservation even when a model slice cannot be measured.
    fn known(items: &[(Destination, Option<u64>)]) -> u64 {
        items.iter().filter(|(at, _)| *at == Destination::Ram).filter_map(|(_, size)| *size).fold(0_u64, u64::saturating_add)
    }

    fn ram(extras: &[(Destination, Option<u64>)], initial: Option<u64>) -> Option<u64> {
        extras
            .iter()
            .filter(|(at, _)| *at == Destination::Ram)
            .fold(initial, |sum, (_, amount)| sum.zip(*amount).and_then(|(a, b)| a.checked_add(b)))
    }
}

impl Train<'_> {
    pub(super) fn gpu(&self, card: u32) -> Option<&Value> {
        self.gpus.iter().find(|g| Coerce::str_of(g.get("index")).parse() == Ok(card))
    }

    pub(super) fn bytes(&self, field: Field) -> Option<u64> {
        let file = self.found.get(field.name())?;
        self.file_bytes(&file.rel)
    }

    /// The checked library name is the only lookup key. Never stat a remote library path.
    pub(super) fn file_bytes(&self, rel: &str) -> Option<u64> {
        let root = self.app.models_dir();
        let locations = ModelList::locations(self.app, false);
        let size = |name: &str| {
            PartIndex::safe(&root, name).ok()?;
            let at = locations.locate(name, root.to_str()?)?;
            if at.in_library() {
                return u64::try_from(at.size).ok().filter(|n| *n > 0);
            }
            let meta = root.join(name).symlink_metadata().ok()?;
            meta.is_file().then_some(meta.len())
        };
        match crate::models::locator::SplitParts::sisters(rel) {
            Some(names) => names.iter().try_fold(0_u64, |sum, name| sum.checked_add(size(name)?)),
            None => size(rel),
        }
    }

    pub(super) fn totals(&self, result: &mut Value, plan: &Value, rows: &[Value]) {
        // Keep every change visible, but charge a shared file only once at each destination.
        let mut seen = if self.changes.iter().any(|change| change.get("kind").and_then(Value::as_str) == Some("model")) {
            self.model_files()
        } else {
            std::collections::BTreeSet::new()
        };
        let mut companion = |kind, field| {
            if seen.insert((self.companion(kind)?, self.fields.word(field))) { self.bytes(field) } else { Some(0) }
        };
        let sum = self.changes.iter().try_fold(0_u64, |sum, change| {
            let bytes = match change.get("kind").and_then(Value::as_str) {
                Some("model") => self.bytes(Field::MODEL_FILE),
                Some("projector") => companion("projector", Field::MMPROJ_FILE),
                Some("draft") => companion("draft", Field::SPEC_DRAFT_MODEL_FILE),
                _ => rows.iter().find(|row| row.get("aliasId") == change.get("aliasId"))?.get("bytes")?.as_u64(),
            };
            sum.checked_add(bytes?)
        });
        Coerce::put(result, "changedBytes", json!(sum));
        let number = |key: &str| plan.get("needVsBound")?.get(key)?.as_f64();
        let short =
            number("boundMiB").and_then(|bound| Some(((number("needMiB")? + number("roomMiB")? - bound) / 1024.).max(0.)));
        Coerce::put(result, "ramShortGiB", json!(short));
    }

    fn ratio(&self, cards: &[u32]) -> Result<Option<f64>, AppError> {
        let [first, second] = cards else { return Ok(Some(1.)) };
        if self.is_pack() && self.ratios()?.is_none() || self.automatic() {
            return Ok(None);
        }
        let room = |n| self.gpu(n)?.get("memoryFreeMiB").and_then(Coerce::float);
        let share = self.ratios()?.or_else(|| Some([room(*first)?, room(*second)?]));
        Ok(share.filter(|[a, b]| *a >= 0. && *b >= 0. && a + b > 0.).map(|[a, b]| a / (a + b)))
    }

    fn divided(total: Option<u64>, share: Option<f64>, first: bool) -> Option<u64> {
        let total = total?;
        if total == 0 {
            return Some(0);
        }
        let left = ((total as f64 * share?) as u64).min(total);
        Some(if first { left } else { total - left })
    }

    fn lane_memory(&self, n: u32, weights: Option<u64>, cache: Option<u64>, extras: &[(Destination, Option<u64>)]) -> Value {
        let more = extras
            .iter()
            .filter(|(at, _)| *at == Destination::Card(n))
            .try_fold(0_u64, |sum, (_, amount)| sum.checked_add((*amount)?));
        let used = weights.zip(cache).and_then(|(w, c)| w.checked_add(c)).zip(more).and_then(|(a, b)| a.checked_add(b));
        let free = self.gpu(n).and_then(|g| g.get("memoryFreeMiB")).and_then(Coerce::float);
        json!({"card":n,"weightsBytes":weights,"cacheBytes":cache,"partsBytes":more,"totalBytes":used,"freeMiB":free})
    }

    fn ram_budget(&self, alias: &AliasRecord, bytes: Option<u64>) -> Option<u64> {
        if alias.role != Some(AliasRole::ExpertsInRamGib) {
            return bytes;
        }
        let words = self.aliases.roles.words_of(&self.values, &self.id);
        let gib = words.word(AliasRole::ExpertsInRamGib)?.parse::<u64>().ok()?;
        Some(bytes?.min(gib.saturating_mul(1 << 30)))
    }

    /// Two names for the same file at one destination describe a single charge.
    fn model_files(&self) -> std::collections::BTreeSet<(Destination, String)> {
        let name = self.fields.word(Field::MODEL_FILE);
        let cards = self.model_cards();
        if cards.is_empty() {
            return std::collections::BTreeSet::from([(Destination::Ram, name)]);
        }
        cards.into_iter().map(|n| (Destination::Card(n), name.clone())).collect()
    }

    /// Claim only the selected prefix in dictionary order. Its bytes stay in
    /// the balance for LlamaLayers to divide, unlike independent parts.
    fn claim<'a>(
        &self,
        slices: &mut Slices<'a>,
        index: Option<&PartIndex>,
        part: &'a AliasPart,
        layers: &LlamaLayers,
    ) -> Option<u64> {
        let limit = layers.prefix();
        if limit.is_some() {
            self.layers().ok()?;
        }
        slices.insert(index, part, limit)
    }

    /// Keep every expert outside the dense fraction, including the ones that stay on GPU.
    /// Only ranges not already attributed to another part can add to either side.
    fn experts<'a>(
        &self,
        header: &mut Value,
        slices: &mut Slices<'a>,
        index: Option<&PartIndex>,
        experts: Option<(&'a AliasPart, Option<u64>)>,
        claimed: Option<u64>,
        layers: &LlamaLayers,
    ) -> bool {
        let role = AliasRole::ExpertLayersInRam;
        let Some((part, Some(_))) = experts else {
            let fallback = experts.is_none() && rules::PartSizes::read(header, role).and_then(Value::as_u64).is_some();
            return fallback || !layers.needs_experts() || self.header.get("expertCount").and_then(Value::as_u64) == Some(0);
        };
        if layers.prefix().is_some() {
            Coerce::put(header, "expertPrefixBytes", json!(claimed));
        }
        // What is left after all placements stays with the model's layers.
        let remainder = slices.insert(index, part, None);
        let bytes = claimed.zip(remainder).and_then(|(a, b)| a.checked_add(b));
        rules::PartSizes::set(header, role, bytes);
        bytes.is_some()
    }

    fn companion_files(&self, rows: &[Value], aliases: &[&AliasRecord], files: &mut Vec<(Destination, Option<u64>)>) -> bool {
        let mut seen = self.model_files();
        let shared = self.companion("draft").is_some_and(|at| !seen.insert((at, self.fields.word(Field::SPEC_DRAFT_MODEL_FILE))));
        if let Some(at) = self.companion("projector")
            && seen.insert((at, self.fields.word(Field::MMPROJ_FILE)))
        {
            files.push((at, self.bytes(Field::MMPROJ_FILE)));
        }
        for alias in aliases.iter().filter(|a| a.part.is_none()) {
            if let Some(BuildValue::Placed(file)) = self.values.get(&alias.id)
                && let Some(rel) = &file.word
                && seen.insert((file.at, rel.clone()))
            {
                let row = rows.iter().find(|r| r.get("aliasId").and_then(Value::as_str) == Some(&alias.id));
                files.push((file.at, row.and_then(|r| r.get("bytes")).and_then(Value::as_u64)));
            }
        }
        shared
    }

    pub(super) fn memory(
        &self,
        result: Option<&mut Value>,
        rows: &[Value],
        index: Option<&PartIndex>,
        aliases: &[&AliasRecord],
    ) -> Result<Load, AppError> {
        let mut header = self.header.clone();
        Coerce::take(&mut header, "wholeBytes");
        let layers = LlamaLayers::of(&self.fields, &self.aliases.roles.words_of(&self.values, &self.id), &header);
        let mut experts = None;
        let mut claimed = Some(0);
        let mut slices = Slices::default();
        let (mut extras, mut files) = (Vec::new(), Vec::new());
        let shared_draft = self.companion_files(rows, aliases, &mut files);
        let model = self.bytes(Field::MODEL_FILE);
        let mut balance = model;
        for alias in aliases {
            let row = rows.iter().find(|r| r.get("aliasId").and_then(Value::as_str) == Some(&alias.id));
            let Some(part) = alias.part.as_ref() else { continue };
            let size = row.and_then(|r| r.get("bytes")).and_then(Value::as_u64);
            if alias.role == Some(AliasRole::ExpertLayersInRam) {
                experts = Some((part, size));
                if layers.needs_experts() || matches!(self.values.get(&alias.id), Some(BuildValue::Placed(_))) {
                    claimed = size.and_then(|_| self.claim(&mut slices, index, part, &layers));
                }
                continue;
            }
            let Some(now) = row.and_then(|r| r.get("now")).and_then(|v| Destination::read(v).ok()) else { continue };
            if alias.role == Some(AliasRole::LazyMode) {
                rules::PartSizes::take(&mut header, AliasRole::LazyMode);
            }
            // A zero match is unknown even if a previous mask matched in the same index.
            let bytes = slices.placed(index, &alias.id, part, size, now);
            balance = balance.zip(bytes).and_then(|(whole, part)| whole.checked_sub(part));
            extras.push((now, self.ram_budget(alias, bytes)));
        }
        if !self.model_cards().is_empty() && !self.experts(&mut header, &mut slices, index, experts, claimed, &layers) {
            balance = None;
        }
        let (ram_slices, ram_files) = (Load::known(&extras), Load::known(&files));
        extras.extend(files);
        // The need has a separate draft term. Only the displayed physical sum includes it here.
        if let Some(at) = self.companion("draft").filter(|_| !shared_draft) {
            extras.push((at, self.bytes(Field::SPEC_DRAFT_MODEL_FILE)));
        }
        let incomplete = balance.is_none() || Load::ram(&extras, Some(0)).is_none();
        let load = Load { header, balance, ram_slices, ram_files, incomplete, shared_draft };
        if let Some(out) = result.filter(|_| !self.is_pack()) {
            if !self.model_cards().is_empty() {
                let host = balance.map(|bytes| layers.host_bytes(&load.header, bytes));
                balance = balance.zip(host).and_then(|(all, ram)| all.checked_sub(ram));
                extras.push((Destination::Ram, host));
            }
            self.distribute(out, model, balance, &extras)?;
            slices.show_disk(out);
            self.show_weights(out, rows, &load.header, &layers);
        }
        Ok(load)
    }

    fn show_weights(&self, out: &mut Value, rows: &[Value], header: &Value, layers: &LlamaLayers) {
        // Only one card with no expert prefix has an unambiguous location.
        // The header now contains the net span after all independent masks.
        if let [card] = self.model_cards().as_slice()
            && !layers.needs_experts()
            && let Some(id) = self.aliases.roles.holder(AliasRole::ExpertLayersInRam).map(|a| &a.id)
            && let Some(bytes) = rules::PartSizes::read(header, AliasRole::ExpertLayersInRam).and_then(Value::as_u64)
            && out
                .get("memory")
                .and_then(|m| m.get("weightsBytes"))
                .and_then(Value::as_u64)
                .is_some_and(|total| bytes > 0 && bytes <= total)
            && rows.iter().any(|row| {
                row.get("aliasId").and_then(Value::as_str) == Some(id)
                    && row.get("bytes").and_then(Value::as_u64).is_some()
                    && row.get("now").and_then(|v| Destination::read(v).ok()) == Some(Destination::Card(*card))
            })
            && let Some(memory) = out.get_mut("memory")
        {
            Coerce::put(memory, "inWeights", json!({"aliasId":id,"card":card,"bytes":bytes}));
        }
    }

    fn distribute(
        &self,
        result: &mut Value,
        model: Option<u64>,
        balance: Option<u64>,
        extras: &[(Destination, Option<u64>)],
    ) -> Result<(), AppError> {
        let cards = self.model_cards();
        let share = self.ratio(&cards)?;
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        let cache = LlamaMemory::kv_cache_mib(&self.header, &roles).map(|n| (n * CellRamPlan::MIB) as u64);
        let row = roles.word(AliasRole::GpuSplitMode) == Some("row");
        let cpu_cache = roles.word(AliasRole::KvOffload) == Some("false");
        let lanes: Vec<_> = self
            .machine
            .iter()
            .map(|&n| {
                let first = cards.first() == Some(&n);
                let weights = if cards.contains(&n) { Self::divided(balance, share, first) } else { Some(0) };
                let kv = if !cards.contains(&n) || cpu_cache || (row && !first) {
                    Some(0)
                } else if row {
                    cache
                } else {
                    Self::divided(cache, share, first)
                };
                self.lane_memory(n, weights, kv, extras)
            })
            .collect();
        let initial = if cards.is_empty() { balance } else { Some(0) };
        let ram = Load::ram(extras, initial);
        let ram_cache = if cpu_cache || cards.is_empty() { cache } else { Some(0) };
        Coerce::put(
            result,
            "memory",
            json!({"modelBytes":model,"weightsBytes":balance,"share":share,"cards":lanes,
            "ramCacheBytes":ram_cache,"ramWeightsBytes":ram,"cacheBytes":cache}),
        );
        Ok(())
    }
}

impl Train<'_> {
    /// A peer share schedules work. It cannot divide the dense weights, the KV cache or file padding.
    /// The engine chooses its expert tiers and the cut of a split at launch.
    pub(super) fn pack_memory(&self, result: &mut Value, need: Option<&rules::MemoryNeed>) -> Result<(), AppError> {
        let cards = self.model_cards();
        let sections = self.header.get("sections");
        let dense = sections.and_then(|s| s.get("dense")).and_then(Value::as_u64);
        let bytes = |mib: f64| (mib * CellRamPlan::MIB).round() as u64;
        let cache = need.and_then(|n| n.kv_mib).map(bytes);
        let resident = need.and_then(|n| n.experts_mib).map(bytes);
        let base = need.map(|n| bytes(n.weights_mib));
        let ram = base.zip(resident).and_then(|(a, b)| a.checked_add(b));
        let main_only = cards.len() == 1 || self.pack_peer();
        let lanes: Vec<_> = self
            .machine
            .iter()
            .map(|&n| {
                let active = cards.contains(&n);
                let primary = cards.first() == Some(&n);
                let portion = |amount: Option<u64>| {
                    if !active {
                        Some(0)
                    } else if !main_only {
                        None
                    } else if primary {
                        amount
                    } else {
                        Some(0)
                    }
                };
                let (weights, kv) = (portion(dense), portion(cache));
                let mut lane = self.lane_memory(n, weights, kv, &[]);
                let lower = weights.into_iter().chain(kv).fold(0_u64, u64::saturating_add);
                Coerce::put(&mut lane, "lowerBytes", json!(lower));
                if active {
                    // Neither free room nor a user RAM cap predicts the GPU cache of expert rows.
                    Coerce::put(&mut lane, "totalBytes", Value::Null);
                    Coerce::put(&mut lane, "partsBytes", Value::Null);
                }
                lane
            })
            .collect();
        Coerce::put(
            result,
            "memory",
            json!({"modelBytes":self.bytes(Field::MODEL_FILE),"weightsBytes":dense,
            "share":self.ratio(&cards)?,"cards":lanes,"ramCacheBytes":cache,"cacheBytes":cache,
            "ramWeightsBytes":ram,"ramLowerBytes":ram.or(base),"residentExpertsBytes":resident,"ramDenseBytes":base}),
        );
        Ok(())
    }
}
