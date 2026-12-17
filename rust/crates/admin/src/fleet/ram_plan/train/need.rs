//! Explicit placements take precedence over the old whole-file estimate.
//! The runner still weighs layers, free space, cache and buffers on the remaining model.
use super::memory::Load;
use super::*;
use rules::{AliasRole, MemoryNeed, ScopeCeiling};

impl Train<'_> {
    fn balance_promise(&self, load: &Load, balance: u64) -> Option<Value> {
        let mut sizes = self.found.sizes();
        sizes.insert(Field::MODEL_FILE.name().into(), i64::try_from(balance).ok()?);
        let config = CellRamPlan::weighed_config(self.app, &self.fields, &self.found, self.host.as_ref());
        CellRamPlan::promise_with_header(self.app, &config, &sizes, Some(&self.gpus), &load.header)
    }

    fn placed_promise(&self, load: &Load, fallback: Option<Value>) -> Option<Value> {
        let slices = load.ram_slices as f64 / CellRamPlan::MIB;
        let files = load.ram_files as f64 / CellRamPlan::MIB;
        let (promise, weights) = if let Some(balance) = load.balance {
            let rest = self.balance_promise(load, balance);
            let amount = CellRamPlan::promised_mib(rest.as_ref()) + slices;
            (rest, amount)
        } else {
            // With no reliable remainder the old promise may include those slices. Never charge them twice.
            let amount = CellRamPlan::promised_mib(fallback.as_ref()).max(slices);
            (fallback, amount)
        };
        if files == 0. && weights == CellRamPlan::promised_mib(promise.as_ref()) {
            return promise;
        }
        Some(
            json!({"reserveMiB":(weights+files).ceil() as u64,"who":self.engine,"why":"model balance and placed weights","lower":Field::MODEL_FILE.name()}),
        )
    }

    /// The same reservation, draft, host cache and known minimum on both sides of a save.
    fn estimate(&self, load: &Load, fallback: Option<Value>) -> (Option<Value>, MemoryNeed) {
        let promise = self.placed_promise(load, fallback);
        let effective = CellRamPlan::cache_override(self.app, &self.fields);
        let settings = effective.as_ref().unwrap_or(&self.fields);
        let weights = CellRamPlan::promised_mib(promise.as_ref());
        let mut need = CellRamPlan::need(self.app, settings, &self.found, weights, None);
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        if !self.model_cards().is_empty() && roles.word(AliasRole::KvOffload) != Some("false") {
            need.kv_mib = Some(0.);
        }
        if load.shared_draft {
            need.draft_mib = Some(0.);
        }
        if load.incomplete {
            // The wire format folds unknown weight components into weightsMiB and leaves totalMiB absent.
            need.experts_mib = None;
        }
        need.placed = !need.measured();
        (promise, need)
    }

    /// Resolve only the measured rows at start. Drop targets are exclusive to the preview.
    pub(crate) fn launch_ram(&self, fallback: Option<Value>) -> Result<Value, AppError> {
        let config = CellRamPlan::weighed_config(self.app, &self.fields, &self.found, self.host.as_ref());
        let runner = self.app.runners.for_config(&config);
        let places = super::super::part_places::PartPlaces::new(None, &Value::Null, runner, &config, &self.header);
        let mut rows = CellRamPlan::weight_parts(runner.row(), &self.found, &self.header, &places, None);
        let load = self.parts(&mut rows, None)?;
        let (promise, need) = self.estimate(&load, fallback);
        Ok(CellRamPlan::payload(promise, &need))
    }

    pub(super) fn weigh(&self, plan: &mut Value, load: &Load, host_id: &str, cell: &PlannedCell) {
        if !self.app.runners.for_config(&self.fields).row().llama_config {
            return;
        }
        let bound = CellRamPlan::bound(self.app, host_id, self.host.as_ref(), &self.fields, cell);
        let (promise, need) = self.estimate(load, plan.get("ram").filter(|v| v.is_object()).cloned());
        let named = ScopeCeiling::named_high_mib(self.fields.as_map());
        let fit = CellRamPlan::advice_fit(&bound, &need, load.incomplete);
        Coerce::put(plan, "ram", json!(promise));
        Coerce::put(plan, "need", need.to_json());
        Coerce::put(plan, "ceiling", CellRamPlan::ceiling(&need, self.host.as_ref(), named));
        Coerce::put(plan, "needVsBound", fit);
    }
}
