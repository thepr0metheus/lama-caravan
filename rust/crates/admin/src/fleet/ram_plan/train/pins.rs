//! The move of a model whose engine is told its card by a pin and not by a list (#753): the card its ENV pins, the field its package names its
//! cards in, or no card at all. The same moves the mouse makes on the machine's page (`machine-plan.js` `PinnedMove`, `ShareMove`), and the
//! same reasons where there is none.

use super::*;
use crate::domain::aliases::BuildRoles;
use crate::domain::runner::{CardsBy, PinnedCard};

impl Train<'_> {
    /// Why its model does not lie in the machine's memory whole.
    pub(super) fn needs_a_card(&self) -> AppError {
        AppError::with_status(format!("{} requires a GPU", self.engine), 409).said("trainGpu", [("engine", self.engine.as_str())])
    }

    /// The settings of a start on `card` alone; on no card where none is named.
    pub(super) fn pinned_at(&self, card: Option<u32>) -> Result<BuildFields, AppError> {
        let row = self.app.runners.for_config(&self.fields).row();
        let refused =
            |words: String, key: &'static str| AppError::with_status(words, 409).said(key, [("engine", self.engine.as_str())]);
        if row.engine_cell {
            return Err(refused(format!("where a model of {} lies its server decides", self.engine), "machineMoveFixed"));
        }
        let Some(card) = card else {
            if row.cpu_only {
                return Ok(self.fields.clone());
            }
            if row.gpu_only || row.cards_by.is_some() {
                return Err(self.needs_a_card());
            }
            return Ok(PinnedCard::off_cards(&self.fields));
        };
        if row.cpu_only {
            return Err(refused(format!("{} computes on the processor alone", self.engine), "machineMoveCpuOnly"));
        }
        match row.cards_by {
            Some(CardsBy::Named(cards)) => {
                let mut fields = self.fields.clone();
                fields.put_named(cards.field().to_string(), json!(format!("CUDA{card}")));
                Ok(fields)
            }
            // A model spread over several cards takes them in order: its settings say how many.
            Some(CardsBy::Parallel) if row.parallel_cards(&self.fields).count() > 1 => {
                let field = BuildRoles::of(row, &self.fields).said_as(rules::AliasRole::TensorParallel);
                let words = format!("{} spreads this model over the cards {field} counts", self.engine);
                let params = [("engine", self.engine.clone()), ("field", field)];
                Err(AppError::with_status(words, 409).said("machineMoveParallel", params))
            }
            _ => Ok(PinnedCard::onto_card(&self.fields, card)),
        }
    }
}
