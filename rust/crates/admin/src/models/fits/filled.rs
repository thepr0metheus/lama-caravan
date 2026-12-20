//! The marks a document starts with (issue #720), once, at its opening: a build that got ready before the marks were kept marks its
//! model on its engine ID (`auto`, at the earliest of the runs kept), and the engines' marks of #23 carry onto every engine ID of each
//! engine (`manual`; when and by whom, nobody kept). Done by its own name in the document's `migrations`, never by the absence of the
//! section: a reader may have made the section before (`Topology::named`), and a move that waited for its absence would never run.
//!
//! And at every opening, the marks of a number no engine ID has are let go (`ModelFits::forget_gone`): a release before #720 that took an
//! engine ID away left them, and the number may be given again.

use super::ModelFits;
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::domain::runner::RunnerRegistry;
use crate::fleet::server_cells::RunMeasure;
use crate::models::notes::ModelEngines;
use crate::store::base::{Document, Store};
use crate::store::marks::MigrationMarks;
use plumbing::Log;
use rules::AppError;
use serde_json::Value;
use std::collections::BTreeMap;

/// The document's move to the marks of the models.
pub struct ModelFitsMove;

impl ModelFitsMove {
    /// Its name in the document's `migrations`.
    pub const MARK: &'static str = "model-fits-filled-2026-12";

    /// Brings `store`'s document forward: the marks of the numbers gone let go, and the marks filled, once. Whether it changed the
    /// document. A document whose engine IDs do not read is left as it is, its marks unfilled until a start where they read.
    pub fn apply_on_store(store: &Store, runners: &RunnerRegistry) -> bool {
        let outcome = store.change(|doc| -> Result<(bool, Option<(usize, usize)>), AppError> {
            let gone = ModelFits::forget_gone(doc, runners)?;
            if MigrationMarks::has(doc, Self::MARK) {
                return Ok((gone, None));
            }
            let filled = Self::fill(doc, runners)?;
            MigrationMarks::put(doc, Self::MARK);
            Ok((gone, Some(filled)))
        });
        match outcome {
            Ok((gone, filled)) => {
                if let Some((ran, carried)) = filled {
                    Log::line(&format!(
                        "store: models are marked for the engine IDs their builds got ready on ({ran}), and the engines' marks of before carried ({carried})"
                    ));
                }
                gone || filled.is_some()
            }
            Err(error) => {
                Log::line(&format!(
                    "store: the marks of the models wait for a start where the engine IDs read: {}",
                    error.message
                ));
                false
            }
        }
    }

    /// The marks of the runs kept and of #23: how many of each it put.
    fn fill(doc: &mut Document, runners: &RunnerRegistry) -> Result<(usize, usize), AppError> {
        let rows = EngineIds::rows(doc, runners)?;
        let mut first: BTreeMap<(String, String), i64> = BTreeMap::new();
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(Value::as_object);
        for slot in slots.into_iter().flat_map(|slots| slots.values()) {
            let Some(ready) = RunMeasure::kept(slot) else {
                continue;
            };
            let Some(pair) = ModelFits::pair_of(doc, runners, slot) else {
                continue;
            };
            first.entry(pair).and_modify(|at| *at = (*at).min(ready.at)).or_insert(ready.at);
        }
        let ran = first.into_iter().filter(|((model, number), at)| ModelFits::ran(doc, model, number, *at)).count();
        Ok((ran, Self::carry_engines(doc, runners, &rows)))
    }

    /// The engines' marks of #23 (`topology.modelEngines`, read as `ModelEngines` reads them) onto every engine ID of each engine, where
    /// the model has no mark of that engine ID yet. How many it put.
    fn carry_engines(doc: &mut Document, runners: &RunnerRegistry, rows: &[EngineIdRow]) -> usize {
        let section = doc.get("topology").and_then(|topology| topology.get("modelEngines")).and_then(Value::as_object);
        // absent-ok: a document that never kept a mark of #23 carries none.
        let mut section = section.cloned().unwrap_or_default();
        let marks = ModelEngines::new(&mut section, runners).all();
        let mut pairs = Vec::new();
        for (model, engines) in &marks {
            for engine in engines.as_array().into_iter().flatten().filter_map(Value::as_str) {
                let numbers = rows.iter().filter(|row| row.engine.as_deref() == Some(engine)).map(|row| row.number.clone());
                pairs.extend(numbers.map(|number| (model.clone(), number)));
            }
        }
        pairs.into_iter().filter(|(model, number)| ModelFits::carried(doc, model, number)).count()
    }
}
