//! Version trials use only the package and the ready command templates. No slot or owner ID exists for a trial.

use super::EngineTrialRuns;
use crate::domain::aliases::{AliasCommandRule, AliasRecord, AliasesLang, BuildValue, BuildValues, ReadyAliasesTable};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::runner::{PackageFacts, RunnerRegistry};
use crate::fleet::build_line::LineAliases;
use crate::models::model_tables::ModelTables;
use rules::{AliasRole, AppError};
use serde_json::json;
use std::collections::BTreeMap;

/// An in-memory command set, keyed by the engine name instead of an owner's engine ID.
pub(crate) struct TrialCommands {
    pub engine: String,
    pub aliases: LineAliases,
    pub values: BuildValues,
}

impl TrialCommands {
    /// The roles the trial requires, by the capabilities of the engine. A fork runs llama.cpp's server (#322).
    pub fn of(registry: &RunnerRegistry, engine: &str, job: &str) -> Result<Option<Self>, AppError> {
        let runner = registry.get(engine);
        if !runner.starts_from_commands() {
            return Ok(None);
        }
        let source =
            if runner.row().llama_config && registry.catalog_facts(engine).is_none() { RunnerRegistry::DEFAULT } else { engine };
        let mut roles = Vec::new();
        if runner.trial_roles().contains(&AliasRole::Context) {
            roles.push((AliasRole::Context, Some(BuildValue::Word(EngineTrialRuns::WINDOW.to_string()))));
        }
        if runner.trial_roles().contains(&AliasRole::Parallel) {
            roles.push((AliasRole::Parallel, Some(BuildValue::Word(EngineTrialRuns::PARALLEL.to_string()))));
        }
        if runner.trial_roles().contains(&AliasRole::Jinja) && job == "llm" {
            roles.push((AliasRole::Jinja, Some(BuildValue::Switch(true))));
        }
        // The common builder selects the non-mapped mode only when reading over the network.
        if runner.trial_roles().contains(&AliasRole::LoadMode) {
            roles.push((AliasRole::LoadMode, None));
        }
        Self::using(registry, source, roles, &ReadyAliasesTable::get()?).map(Some)
    }

    fn using(
        registry: &RunnerRegistry,
        engine: &str,
        roles: Vec<(AliasRole, Option<BuildValue>)>,
        table: &ReadyAliasesTable,
    ) -> Result<Self, AppError> {
        let mut records = Vec::new();
        let mut values = BuildValues::default();
        for (role, value) in roles {
            let missing = || AppError::new(format!("No trial command for {} on {engine}", role.id()));
            let row = table.aliases().iter().find(|alias| alias.role == Some(role)).ok_or_else(missing)?;
            let raw = row.engine_commands.get(engine).ok_or_else(missing)?;
            let command = AliasCommandRule::parse(raw, &row.template, registry, engine, Some(engine))?;
            if let Some(value) = value {
                values.put(role.id(), value);
            }
            records.push(AliasRecord {
                id: role.id().into(),
                name: row.name(AliasesLang::En).into(),
                comment: row.comment(AliasesLang::En).into(),
                group: row.group.clone(),
                place: row.place,
                role: row.role,
                template: row.template.clone(),
                commands: BTreeMap::from([(engine.to_string(), command)]),
                part: None,
                notes: crate::domain::aliases::ValueNotes::none(),
                was: None,
            });
        }
        values.check(&records, engine)?;
        Ok(Self { engine: engine.to_string(), aliases: LineAliases::of(records), values })
    }
}

impl EngineTrialRuns<'_> {
    pub(super) const WINDOW: i64 = 4096;
    const PARALLEL: i64 = 1;
    /// A fork can default to the processor even with a card selected (#326).
    const EVERY_LAYER: &'static str = "999";

    pub(super) fn config(
        registry: &RunnerRegistry,
        engine: &str,
        field: &str,
        model: &str,
        facts: &PackageFacts,
    ) -> Result<BuildFields, AppError> {
        let mut config = BuildFields::new();
        config.put(Field::RUNNER, json!(engine));
        let runner = registry.get(engine);
        if runner.row().llama_config {
            config.put(Field::N_GPU_LAYERS, json!(Self::EVERY_LAYER));
        } else if registry.catalog_facts(engine).is_none() && !runner.starts_from_commands() {
            let Some((context, parallel)) = &facts.trial else {
                return Err(AppError::new("Update the engine package to declare [trial] before trying this version.")
                    .said("trialPackageUpdate", [("engine", engine)]));
            };
            config.put_named(context.clone(), json!(Self::WINDOW.to_string()));
            config.put_named(parallel.clone(), json!(Self::PARALLEL.to_string()));
        }
        let said = ModelTables::new(registry).at(model).map_or_else(|| model.to_string(), |folder| folder.word().to_string());
        config.put_named(field.to_string(), json!(said));
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_trial_command_names_the_required_role() {
        let folder = crate::tests::TestFolder::new("trial-command-missing");
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        let ready = ReadyAliasesTable::get().expect("catalog templates");
        let asked = vec![(AliasRole::Jinja, Some(BuildValue::Switch(true)))];
        let Err(error) = TrialCommands::using(&app.runners, "basalt", asked, &ready) else {
            panic!("no Jinja template on Basalt")
        };
        assert!(error.message.contains("jinja") && error.message.contains("basalt"));
        let chat = TrialCommands::of(&app.runners, "basalt", "llm").expect("Basalt trial").expect("commands");
        assert!(chat.values.get("jinja").is_none());
        let embedding = TrialCommands::of(&app.runners, "llama-server", "embed").expect("embedding trial").expect("commands");
        assert!(embedding.values.get("jinja").is_none());
    }
}
