//! The engine IDs a model is marked for (issue #720): the owner's word «this model runs on such an engine» and the caravan's own «it got
//! ready there». A mark is a model's folder and an engine ID's number (`E3`): one mark for every file of the folder, as the engines'
//! marks of #23 were. It says where it came from: `auto` — a build of the model on the engine ID got ready (`followed`); `manual` — a
//! person or an agent set it (`said`); `removed` — a person or an agent took it off. A mark taken off stays in the document, so that the
//! caravan never puts back what somebody took off: a read never shows it, and only a person's or an agent's word sets it again. A mark is
//! a hint the build window sorts by, never a refusal: a build takes any engine ID with an engine.
//!
//! Kept in `topology.modelEngineIds`, by the model's folder, then by the number: `{source, at, by}` — `at` the moment it was set or its
//! run got ready, `by` who set or took it off (`Author`). A number no engine ID has keeps no mark: the marks of an engine ID go with it
//! (`forget_gone`), so a number given again to a new engine ID starts with none.

mod filled;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

pub use filled::ModelFitsMove;

use crate::domain::author::Author;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::server_cells::{PeakKeep, RunEngine};
use crate::models::notes::ModelNotes;
use crate::store::admin::AdminStore;
use crate::store::base::{Document, Store};
use rules::{AppError, Coerce, RunReady};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Where a mark came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FitSource {
    /// A build of the model on the engine ID got ready: the caravan saw it work.
    Auto,
    /// A person or an agent set it.
    Manual,
    /// A person or an agent took it off: kept, so that the caravan does not put it back.
    Removed,
}

impl FitSource {
    /// The word the document keeps it by.
    fn word(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Manual => "manual",
            Self::Removed => "removed",
        }
    }

    /// The source a kept record says; none for a record that says none of them.
    fn of(record: Option<&Value>) -> Option<Self> {
        let said = record?.get("source")?.as_str()?;
        [Self::Auto, Self::Manual, Self::Removed].into_iter().find(|source| source.word() == said)
    }
}

/// The marks of the models, in the controller's document.
pub struct ModelFits;

impl ModelFits {
    /// The topology's section that keeps them.
    pub const KEY: &'static str = "modelEngineIds";

    /// The section as the document holds it; none before the first mark: a read makes no section (#85).
    fn kept(doc: &Document) -> Option<&Map<String, Value>> {
        doc.get("topology")?.get(Self::KEY)?.as_object()
    }

    /// The marks of `model`, to write one into: made where there are none, and where what is kept is no map of marks.
    fn marks_of<'doc>(doc: &'doc mut Document, model: &str) -> &'doc mut Document {
        let section = Store::section(AdminStore::topology(doc), Self::KEY, &[]);
        Store::section(section, model, &[])
    }

    /// Every number an engine ID has now.
    fn numbers(doc: &Document, runners: &RunnerRegistry) -> Result<BTreeSet<String>, AppError> {
        Ok(EngineIds::rows(doc, runners)?.into_iter().map(|row| row.number).collect())
    }

    /// The marks of one model as a read shows them: `{number: {source, at}}` of each mark set or seen working, of a number in `numbers`.
    fn shown_of(marks: &Map<String, Value>, numbers: &BTreeSet<String>) -> Map<String, Value> {
        let kept = marks.iter().filter(|(number, _)| numbers.contains(*number));
        kept.filter_map(|(number, record)| {
            let source = FitSource::of(Some(record)).filter(|source| *source != FitSource::Removed)?;
            let at = record.get("at").cloned().unwrap_or(Value::Null);
            Some((number.clone(), json!({"source": source.word(), "at": at})))
        })
        .collect()
    }

    /// What a read answers (`GET /api/model-fits`, `GET /api/agent/model-fits`): `{ok, fits}`, `fits` by model, each model's marks as
    /// `shown_of` says them. A model whose marks were all taken off is not named.
    pub fn answer(doc: &Document, runners: &RunnerRegistry) -> Result<Value, AppError> {
        let numbers = Self::numbers(doc, runners)?;
        let models = Self::kept(doc).into_iter().flatten();
        let fits: Map<String, Value> = models
            .filter_map(|(model, marks)| Some((model.clone(), Self::shown_of(marks.as_object()?, &numbers))))
            .filter(|(_, shown)| !shown.is_empty())
            .map(|(model, shown)| (model, Value::Object(shown)))
            .collect();
        Ok(json!({"ok": true, "fits": fits}))
    }

    /// The number of the engine ID `said` names, held to the engine IDs there are: one with an engine, which a build can run by.
    fn engine_id(doc: &Document, runners: &RunnerRegistry, said: Option<&Value>) -> Result<String, AppError> {
        let number = said.and_then(Value::as_str).map(Coerce::strip).filter(|number| !number.is_empty());
        let number = number.ok_or_else(|| AppError::new("engineId must be the number of an engine ID, such as E3"))?;
        let row =
            EngineIds::find(doc, runners, number)?.ok_or_else(|| AppError::with_status(format!("no engine id {number}"), 404))?;
        if row.engine.is_none() {
            return Err(AppError::with_status(format!("engine id {number} has no engine: reassign it on /engines"), 409));
        }
        Ok(row.number)
    }

    /// A person's or an agent's word on one mark (`POST /api/model-fits`): `{model, engineId, fit}`, `fit` true to set it, false to take
    /// it off. Set over a mark seen working, the mark stays `auto`: a word does not make a run unseen. Taken off, it stays as `removed`.
    /// `model` is held to the names of the models list's folders, `engineId` to an engine ID with an engine, `fit` to true or false, in
    /// that order. Answers `{ok, model, engineId, fit, fits}`, `fits` the model's marks as a read shows them now.
    pub fn said(doc: &mut Document, runners: &RunnerRegistry, body: &Value, by: &Author<'_>, at: i64) -> Result<Value, AppError> {
        let model = ModelNotes::named(&Coerce::stripped(body.get("model")))?;
        let number = Self::engine_id(doc, runners, body.get("engineId"))?;
        let fit = body.get("fit").and_then(Value::as_bool).ok_or_else(|| AppError::new("fit must be true or false"))?;
        let numbers = Self::numbers(doc, runners)?;
        let marks = Self::marks_of(doc, &model);
        let seen = FitSource::of(marks.get(&number)) == Some(FitSource::Auto);
        if !(fit && seen) {
            let source = if fit { FitSource::Manual } else { FitSource::Removed };
            marks.insert(number.clone(), json!({"source": source.word(), "at": at, "by": by.json()}));
        }
        let shown = Self::shown_of(marks, &numbers);
        Ok(json!({"ok": true, "model": model, "engineId": number, "fit": fit, "fits": shown}))
    }

    /// The model folder and the engine ID number a build `slot` runs by; none where either is none: a model that is no folder of the
    /// library — a path of a machine's own, a word of the engine's —, an engine ID gone or with no engine.
    pub(crate) fn pair_of(doc: &Document, runners: &RunnerRegistry, slot: &Value) -> Option<(String, String)> {
        let model = ModelNotes::model_of(&SlotModel::named(runners, slot), "");
        let (_, _, row) = EngineIds::slot_target(doc, runners, slot).ok()?;
        (!model.is_empty()).then_some((model, row?.number))
    }

    /// A run of `model` on engine ID `number` got ready `at`: the mark is `auto` from now, where there was none or only somebody's word.
    /// A mark seen working already keeps its moment, and one taken off stays off. Whether it changed the document.
    pub(crate) fn ran(doc: &mut Document, model: &str, number: &str, at: i64) -> bool {
        let marks = Self::marks_of(doc, model);
        if matches!(FitSource::of(marks.get(number)), Some(FitSource::Auto | FitSource::Removed)) {
            return false;
        }
        marks.insert(number.to_string(), json!({"source": FitSource::Auto.word(), "at": at}));
        true
    }

    /// The marks the runs that got ready first in a machine's report put (`RunMeasure::fresh`, by cell): each run's model on the engine
    /// ID it began on (`RunEngine`, `pair_of`, `ran`), whatever its build was put on since; none once that engine ID is gone. A report that says a run again says no new one, so a mark taken off while its build runs
    /// stays off. The count of the marks it put.
    pub fn followed(doc: &mut Document, runners: &RunnerRegistry, runs: &[(String, RunReady)]) -> usize {
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots"));
        let pairs: Vec<(String, String, i64)> = runs
            .iter()
            .filter_map(|(cell, ready)| {
                let slot = slots?.get(cell)?;
                let run = RunEngine::slot_of_run(doc, runners, slot);
                let (model, number) = Self::pair_of(doc, runners, &run)?;
                (PeakKeep::engine_of(&run) == RunEngine::number_of(slot)).then_some((model, number, ready.at))
            })
            .collect();
        pairs.into_iter().filter(|(model, number, at)| Self::ran(doc, model, number, *at)).count()
    }

    /// A mark of the engines' marks of #23 on engine ID `number`: set, with no moment and no author — nobody kept them —, where `model`
    /// has no mark of `number` yet. Whether it changed the document.
    pub(crate) fn carried(doc: &mut Document, model: &str, number: &str) -> bool {
        let marks = Self::marks_of(doc, model);
        if FitSource::of(marks.get(number)).is_some() {
            return false;
        }
        marks.insert(number.to_string(), json!({"source": FitSource::Manual.word(), "at": null, "by": null}));
        true
    }

    /// Takes every mark of a number no engine ID has now out of the document, the ones taken off too: a number given again to a new
    /// engine ID starts with no mark of the one before (#708), where a read's filter would hand them on to it. Whether it took any.
    pub fn forget_gone(doc: &mut Document, runners: &RunnerRegistry) -> Result<bool, AppError> {
        let numbers = Self::numbers(doc, runners)?;
        Ok(Self::keep_numbers(doc, |number| numbers.contains(number)))
    }

    /// Takes every mark of `number` out of the document, the ones taken off too: the number is given to a new engine ID
    /// (`EngineIdsState::issue`), which starts with no mark of the one before. Such marks lie there with no removal that took them when a
    /// caravan of 2.2.7 — it gives a number again (#708) and keeps no marks — removed the row, or a settings file was loaded whole.
    pub(crate) fn forget_number(doc: &mut Document, number: &str) {
        Self::keep_numbers(doc, |kept| kept != number);
    }

    /// Takes out of the document every mark of a number `keep` refuses, and the model it leaves with none. Whether it took any.
    fn keep_numbers(doc: &mut Document, keep: impl Fn(&str) -> bool) -> bool {
        let section = doc.get_mut("topology").and_then(|topology| topology.get_mut(Self::KEY)).and_then(Value::as_object_mut);
        let Some(section) = section else {
            return false;
        };
        let before: usize = section.values().filter_map(Value::as_object).map(Map::len).sum();
        for marks in section.values_mut().filter_map(Value::as_object_mut) {
            marks.retain(|number, _| keep(number));
        }
        let after: usize = section.values().filter_map(Value::as_object).map(Map::len).sum();
        section.retain(|_, marks| marks.as_object().is_none_or(|marks| !marks.is_empty()));
        after != before
    }
}
