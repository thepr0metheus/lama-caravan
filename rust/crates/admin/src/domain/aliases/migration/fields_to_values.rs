//! The one translation of a build's fields into alias values (#650 step 1, plan #627 section 3 «Значения в сборках не теряются»). Each
//! field is read the way the line builder reads it today — a word without its edge spaces, an on/off word by the closed list of `Flag::yes`
//! — and nothing is guessed: fields that one value cannot say, a word the alias does not take, a field no alias reads, each is a refusal
//! in words, and a build with one stays on its fields. B7–B10 run it for the builds of their engine; the check of lines, for every build.

use super::values::{BuildValue, BuildValues};
use super::{AliasCommand, AliasRecord, AliasTemplate};
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::RunnerRow;
use rules::{AliasRole, Flag, LlamaRoleFields};
use serde_json::{Map, Value, json};

/// The fields of a build an alias reads its value from, until B11: the fields its engine's package carries its meaning in
/// (`legacy field mapping`). The meaning of an alias is its role, or the ID it was moved from (`AliasMeaning`, #651 step 7), or its ID.
pub(super) struct CarriedFields;

impl CarriedFields {
    /// llama.cpp's switch of every expert in the machine's memory.
    pub(super) const EXPERT_SWITCH: &'static str = LlamaRoleFields::EXPERT_SWITCH;
    /// llama.cpp's number of expert layers in the machine's memory.
    pub(super) const EXPERT_LAYERS: &'static str = LlamaRoleFields::EXPERT_LAYERS;

    /// The meaning alias `alias` stands for. «Все эксперты в RAM» stands in the carrier of the expert layers, as before #648.
    pub(super) fn meaning(alias: &AliasRecord) -> &str {
        match alias.role {
            Some(AliasRole::AllExpertsInRam) => AliasRole::ExpertLayersInRam.id(),
            _ => alias.meaning(),
        }
    }

    /// The fields of `fields` an alias of `role` reads: the expert pair splits llama.cpp's one carrier (`N_CPU_MOE` and `CPU_MOE`)
    /// between «Слоёв экспертов в RAM» and «Все эксперты в RAM»; every other alias reads them all. None: it reads none of them.
    pub(super) fn split<'field>(role: Option<AliasRole>, fields: &[&'field str]) -> Option<Vec<&'field str>> {
        let switch = fields.contains(&Self::EXPERT_SWITCH);
        match role {
            Some(AliasRole::AllExpertsInRam) if switch => Some(vec![Self::EXPERT_SWITCH]),
            Some(AliasRole::AllExpertsInRam) => None,
            Some(AliasRole::ExpertLayersInRam) if switch => Some(vec![Self::EXPERT_LAYERS]),
            _ => Some(fields.to_vec()),
        }
    }

    /// The fields the engine of `row` keeps `role` in (`legacy field mapping` of its package), «Все эксперты в RAM» in its share of the
    /// carrier of the expert layers; none where its package keeps the role in no field.
    pub(super) fn of_role(role: AliasRole, row: &RunnerRow) -> Option<Vec<&'static str>> {
        let meaning = if role == AliasRole::AllExpertsInRam { AliasRole::ExpertLayersInRam } else { role };
        let carrier = super::LegacyFields::pairs(row).find(|carrier| carrier.id == meaning.id())?;
        Self::split(Some(role), &carrier.fields)
    }

    /// The fields alias `alias` reads on the engine of `row`; none where the engine carries its meaning in no field.
    fn of(alias: &AliasRecord, row: &RunnerRow) -> Option<Vec<&'static str>> {
        let meaning = Self::meaning(alias);
        let carrier = super::LegacyFields::pairs(row).find(|carrier| carrier.id == meaning)?;
        Self::split(alias.role, &carrier.fields)
    }
}

/// What the fields of one build say as values, and what they cannot say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    /// The values the fields said.
    pub values: BuildValues,
    /// Why the fields cannot be read as values, one sentence each; empty when every field can.
    pub refused: Vec<String>,
}

impl Translation {
    /// Whether every field said its value: a build is moved to its values only then.
    pub fn accepted(&self) -> bool {
        self.refused.is_empty()
    }
}

/// The translation of the fields of builds on one engine ID.
pub struct FieldsToValues<'aliases> {
    aliases: &'aliases [AliasRecord],
    engine_id: &'aliases str,
    row: &'aliases RunnerRow,
}

impl<'aliases> FieldsToValues<'aliases> {
    /// The translation for builds on engine ID `engine_id`, whose engine's row is `row`.
    pub fn new(aliases: &'aliases [AliasRecord], engine_id: &'aliases str, row: &'aliases RunnerRow) -> Self {
        Self { aliases, engine_id, row }
    }

    /// Historical field coverage for migration round-trip tests.
    pub fn fields_by_alias(&self) -> Map<String, Value> {
        self.aliases
            .iter()
            .filter(|alias| alias.commands.contains_key(self.engine_id))
            .filter_map(|alias| Some((alias.id.clone(), json!(CarriedFields::of(alias, self.row)?))))
            .collect()
    }

    /// The values the fields `config` say for the aliases with a command on the engine ID, and every refusal.
    pub fn translate(&self, config: &BuildFields) -> Translation {
        let mut values = BuildValues::default();
        let mut refused = Vec::new();
        let mut read: Vec<&str> = Vec::new();
        for alias in self.aliases.iter().filter(|alias| alias.commands.contains_key(self.engine_id)) {
            let Some(fields) = CarriedFields::of(alias, self.row) else {
                continue;
            };
            read.extend(fields.iter().copied());
            match self.value_of(alias, &fields, config) {
                Ok(Some(value)) => values.put(&alias.id, value),
                Ok(None) => {}
                Err(reason) => refused.push(reason),
            }
        }
        refused.extend(self.unread(config, &read));
        Translation { values, refused }
    }

    /// A linked package has no historical catalog row. Only a unique pair of complete token templates
    /// can propose a value. The move still compares both full lines, including the operator's words.
    pub(crate) fn linked_translation(&self, config: &BuildFields, runner: &dyn crate::domain::runner::Runner) -> Translation {
        let mut result = self.translate(config);
        let Some(line) = self.row.start.and_then(|start| start.fields_line) else { return result };
        let Some(service) = super::ServiceFields::of(runner) else { return result };
        let mut matches = Vec::new();
        for group in line.args {
            if group.when.is_some() || !group.unless.is_empty() {
                continue;
            }
            for alias in self.aliases {
                let Some(command) = alias.commands.get(self.engine_id) else { continue };
                if let Some(field) = Self::matched_field(group.words, command)
                    && !service.contains(&field)
                {
                    matches.push((alias, field));
                }
            }
        }
        for &(alias, field) in &matches {
            if matches.iter().filter(|(other, name)| *name == field || other.id == alias.id).count() != 1 {
                result.refused.push(format!("{field}: ambiguous command on {}", self.engine_id));
                continue;
            }
            match self.value_of(alias, &[field], config) {
                Ok(Some(value)) => result.values.put(&alias.id, value),
                Ok(None) => {}
                Err(reason) => result.refused.push(reason),
            }
        }
        result
    }

    fn matched_field(words: &[&'static str], command: &AliasCommand) -> Option<&'static str> {
        let (AliasCommand::Words { words: tokens }
        | AliasCommand::Placed { words: tokens, .. }
        | AliasCommand::List { words: tokens, .. }) = command
        else {
            return None;
        };
        if tokens.len() != words.len() {
            return None;
        }
        let mut field = None;
        for (word, token) in words.iter().zip(tokens) {
            if token == "{v}" && field.is_none() {
                let name = word.strip_prefix('{')?.strip_suffix('}')?;
                if !crate::config::fields::ConfigFields::ALL.contains(&name) {
                    return None;
                }
                field = Some(name);
            } else if word.contains(['{', '}']) || *word != token {
                return None;
            }
        }
        field
    }

    /// The value fields `fields` say for `alias`: none when every one is empty, a refusal when they do not say one word together or
    /// say a word the alias does not take.
    fn value_of(&self, alias: &AliasRecord, fields: &[&str], config: &BuildFields) -> Result<Option<BuildValue>, String> {
        let words: Vec<String> = fields.iter().map(|field| config.word_named(field)).collect();
        let Some(word) = words.iter().find(|word| !word.is_empty()) else {
            return Ok(None);
        };
        if words.iter().any(|other| other != word) {
            let said: Vec<String> = fields.iter().zip(&words).map(|(field, word)| format!("{field} = {word:?}")).collect();
            return Err(format!("{} ({}): {} differ, and one value cannot say them all", alias.name, alias.id, said.join(", ")));
        }
        let value = match alias.template {
            AliasTemplate::Boolean => BuildValue::Switch(Flag::yes(Some(&Value::String(word.clone())))),
            AliasTemplate::Number { .. } | AliasTemplate::File { .. } | AliasTemplate::List | AliasTemplate::Text => {
                BuildValue::Word(word.clone())
            }
        };
        let choices = alias.commands.get(self.engine_id).and_then(AliasCommand::choices);
        alias
            .template
            .check_value(&value.json(), choices)
            .map_err(|error| format!("{} ({}): {} = {word:?}: {error}", alias.name, alias.id, fields.join(", ")))?;
        Ok(Some(value))
    }

    /// The fields a carrier of this engine holds a word in that no alias with a command on the engine ID reads: their words would
    /// leave the line, so each is a refusal.
    fn unread(&self, config: &BuildFields, read: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for carrier in super::LegacyFields::pairs(self.row) {
            for field in carrier.fields.iter().filter(|field| !read.contains(field)) {
                let word = config.word_named(field);
                if !word.is_empty() && !out.iter().any(|said: &String| said.starts_with(&format!("{field} "))) {
                    out.push(format!("{field} = {word:?}: no alias with a command on {} reads it", self.engine_id));
                }
            }
        }
        out
    }
}

impl super::BuildRoles<'_> {
    pub(super) const BEFORE: &'static str = "beforeMigration";

    /// Role projection solely for the old line, for comparison and the controller file.
    pub fn before(row: &RunnerRow, fields: &BuildFields) -> BuildFields {
        let mut config = fields.clone();
        if super::BuildRoles::of(row, fields).on_values() {
            return config;
        }
        let words = rules::RoleWords::of_fields(fields.as_map(), |role| Self::fields_of(row, role));
        let mut view = words.json();
        if let Some(projected) = view.as_object_mut() {
            projected.insert(Self::BEFORE.into(), serde_json::json!(true));
        }
        config.put_named(rules::RoleWords::KEY.to_string(), view);
        config
    }
}
