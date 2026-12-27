//! The model of an engine that takes a share of its card whatever the model weighs (vLLM, #147, #753): whether the model goes into that share, and how
//! much of its weights has to stay in the machine's memory where it does not.

use super::*;
use crate::common::artifacts::ModelArtifacts;
use crate::domain::aliases::BuildRoles;
use crate::domain::runner::MemoryRule;
use crate::models::checkpoints::ModelCheckpoints;
use rules::{AliasRole, ShareRoom};
use std::path::Path;

impl Train<'_> {
    const GIB: f64 = CellRamPlan::MIB * 1024.;

    /// Where the checkpoint of such an engine lies. None of an engine with another rule, and none of a model the library has not.
    fn checkpoint(&self) -> Option<&Path> {
        let row = self.app.runners.for_config(&self.fields).row();
        let folder =
            matches!(row.memory.rule(), Some(MemoryRule::Share(_))).then(|| self.found.get(row.model_field?)).flatten()?;
        Some(Path::new(&folder.path))
    }

    /// What the files of that checkpoint weigh.
    pub(super) fn checkpoint_bytes(&self) -> Option<i64> {
        let (bytes, _) = ModelArtifacts::folder_weight(self.checkpoint()?);
        Some(bytes).filter(|bytes| *bytes > 0)
    }

    /// The model in the share of the card its settings name. None where the engine, the model or the card says no figure.
    pub(super) fn share_room(&self) -> Option<ShareRoom> {
        let runner = self.app.runners.for_config(&self.fields);
        let weights = self.checkpoint_bytes()? as f64 / Self::GIB;
        let budget = runner.vram_reservation(&self.fields, &self.gpus)?.get("reserveMiB").and_then(Coerce::float)? / 1024.;
        let said = ModelCheckpoints::of(self.app).checkpoint(self.checkpoint()?);
        let words = BuildRoles::of(runner.row(), &self.fields).words();
        let cards = f64::from(runner.row().parallel_cards(&self.fields).count());
        let window = runner.asked_window(&self.fields, Some(said.window).filter(|tokens| *tokens > 0));
        let cache_type = words.word(AliasRole::KvCache).unwrap_or_default(); // absent-ok: the model's own numbers.
        // absent-ok: a model that does not say what a token weighs is held to the share by its weights alone.
        let cache = window
            .zip(said.kv_per_token)
            .map_or(0., |(window, token)| ShareRoom::cache_gib(window as f64, token as f64, cache_type, cards));
        // absent-ok: a build that leaves no weights in the machine's memory says none.
        let offload = words.number(AliasRole::CpuOffload).unwrap_or(0.).max(0.);
        Some(ShareRoom { budget, weights: weights / cards, offload, cache })
    }

    /// Leaves in the machine's memory as much of the weights as the share of its new card does not hold: that is how the model runs there at all.
    /// What the operator left there stays, however large the card, and an engine with no word for it leaves none.
    pub(super) fn leave_in_ram(&mut self) -> Result<(), AppError> {
        let Some(room) = self.share_room() else { return Ok(()) };
        let least = room.least_offload();
        let (role, row) = (AliasRole::CpuOffload, self.app.runners.for_config(&self.fields).row());
        let roles = BuildRoles::of(row, &self.fields);
        if least <= room.offload || !roles.carried(role) {
            return Ok(());
        }
        if roles.on_values() {
            return self.set_role(role, Some(least.to_string()));
        }
        let field = roles.said_as(role);
        self.fields.put_named(field, json!(least.to_string()));
        Ok(())
    }
}
