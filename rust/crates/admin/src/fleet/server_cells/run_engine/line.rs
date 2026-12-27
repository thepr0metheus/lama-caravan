//! What of a saved build the line of its start says (#787). A save may change a field and leave that line as it was: a switch said «выкл» whose command
//! has no word for it, the metrics said as the start says them by itself. The start would run the same line, so no restart is owed.
//!
//! The settings a run began on keep a print of their own (`RunEngine::SETTINGS`), and the print of the line stands in the record of the run: a restart is
//! asked for where both are other than they were. So a release that says the same settings in other words asks for none.

use super::*;
use crate::domain::aliases::{AliasRoles, Aliases, OwnWords, ServiceFields};
use crate::domain::build_fields::{CompanionCards, Field};
use crate::fleet::build_line::BuildLine;
use rules::EnvField;

/// What a run began by, as it is kept in the slot of its build.
pub(super) struct RunPrints {
    /// The print of the settings.
    pub(super) settings: String,
    /// The print of the line they start, null where nobody can say it. None where nobody looked: a release of before kept none.
    pub(super) line: Option<Value>,
    /// The print of what the run weighs by (`RunEngine::WEIGHS`), and none by the same rule.
    pub(super) weighs: Option<String>,
}

impl RunPrints {
    /// Those of a start of build `slot` now.
    pub(super) fn of(doc: &Document, fields: &AssemblyFields, slot: &Value) -> Self {
        Self {
            settings: RunEngine::restart_print(fields, slot),
            line: Some(json!(RunLine::print(doc, fields, slot))),
            weighs: Some(RunMeasure::print_now(fields, slot)),
        }
    }

    /// Those of a start sent from here that no report had named, as `sent` keeps them.
    pub(super) fn sent(sent: &Value) -> Option<Self> {
        let word = |key: &str| sent.get(key).and_then(Value::as_str).map(str::to_string);
        Some(Self { settings: word("print")?, line: sent.get(RunLine::FIELD).cloned(), weighs: word(RunEngine::WEIGHS) })
    }

    /// Keeps them in `slot`, in the place of those of the run before. Its line and what it weighs by go into the record of the run, which is written first. A
    /// release put back writes that anew at each run it hears of, and leaves no print of the run before: beside the record, one would outlive its run.
    pub(super) fn keep(self, slot: &mut Value) {
        Coerce::put(slot, RunEngine::SETTINGS, json!(self.settings));
        for (key, print) in [(RunLine::FIELD, self.line), (RunEngine::WEIGHS, self.weighs.map(Value::String))] {
            if let Some((run, print)) = slot.get_mut(RunEngine::FIELD).zip(print) {
                Coerce::put(run, key, print);
            }
        }
    }

    /// Nobody knows what the run of `slot` began by. The record of the run says its line no more than its settings: it was written anew.
    pub(super) fn forget(slot: &mut Value) {
        Coerce::take(slot, RunEngine::SETTINGS);
    }
}

/// The line of one start.
pub(super) struct RunLine;

impl RunLine {
    /// Its print in the record of the run (`RunEngine::FIELD`), and in the one of a start on its way.
    pub(super) const FIELD: &'static str = "line";

    /// What is kept of the line the last run of build `slot` began by: none where nobody looked.
    pub(super) fn kept(slot: &Value) -> Option<&Value> {
        slot.get(RunEngine::FIELD)?.get(Self::FIELD)
    }

    /// The print of the line build `slot` starts by, as `doc` has it: the words of its engine's own part, the values that write a word, and the fields its start
    /// reads beside them — its files, its cards, its own words, its environment, its ceiling. None for a build that starts from its fields, and where nothing
    /// says the line: an engine ID that is gone, settings the engine refuses.
    pub(super) fn print(doc: &Document, fields: &AssemblyFields, slot: &Value) -> Option<String> {
        let values = BuildValues::stored(slot).ok()??;
        let runners = fields.runners();
        let (engine, _, row) = EngineIds::slot_target(doc, runners, slot).ok()?;
        let (row, runner) = (row?, runners.get(&engine));
        ServiceFields::on(Some(&row), runner)?;
        let records = Aliases::rows(doc, runners).ok()?.0;
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        // A line of the engine ID's own has no part of the engine's, and takes the values where it says so.
        let (words, takes_values) = match &row.launch {
            Some(launch) => (Vec::new(), launch.uses_commands()),
            None => {
                let roles = AliasRoles::held_by(records.iter().cloned());
                (BuildLine::service_words(runner, &config, &values, &row.number, &roles).ok()?, true)
            }
        };
        let written = if takes_values { values.written(&records, &row.number) } else { BTreeSet::new() };
        let beside = ServiceFields::beside(&row, runner);
        let mut said = fields.restart_inputs(slot);
        said.retain(|key, _| match key.strip_prefix(AssemblyFields::VALUE_MARK) {
            Some(alias) => written.contains(alias),
            None => beside.contains(&key.as_str()) || key == CompanionCards::KEY.name(),
        });
        // Free text, read as its start reads it: a space or an empty line more is the same.
        let own = OwnWords::of(&config, true, runner.row().llama_config && row.launch.is_none());
        let env = EnvField::pairs(config.get(Field::ENV));
        for (key, read) in [(OwnWords::FIELD, json!(own)), (Field::ENV.name(), json!(env))] {
            if said.remove(key).is_some() && read.as_array().is_some_and(|words| !words.is_empty()) {
                said.insert(key.to_string(), read.to_string());
            }
        }
        Some(net::Sha256::of(json!([row.number, words, said]).to_string().as_bytes()))
    }
}
