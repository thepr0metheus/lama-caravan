//! The line of a build on values of a llama.cpp-family engine (#651 step 1, plan #627 section 2): its service part and its fields that are
//! no alias (`LlamaServicePart`), the commands of the aliases it gives a value, by groups and places (`AliasLine`), and its own words
//! last, which beat a command as they did. The four values the caravan computes stay the caravan's (`CaravanValues`): the model's window
//! for a window of `0`, the place's threads, the card as the process sees it, no map for a model read over the network.
//!
//! llama.cpp reads its flags in any order: `common_params_parse_ex` (`common/arg.cpp`, read at llama.cpp `b344b48b1` on 2026-12-13) walks
//! the words once and hands each flag to its option, whose handler writes its own field of the parameters; only a flag said twice is read
//! by its last word, and what two flags settle together is settled after the walk. So the line of values says what the line of fields
//! said though its flags stand in the order of the aliases' groups, not of the builder's code.
//!
//! The line of a build on values of an engine whose cell starts by a command line (vLLM, #651 step 2; Basalt, step 3; Strata and Strata
//! DeepSeek, step 4) is its runner's service part (`Runner::command_service`) around the commands of its aliases — a launcher's pack after
//! them, where it reads it — and its own words last, after the word its launcher takes them after (Strata's `--`), or once where a
//! package's line says them (`{extra}`, item 10 of the fixes of !1149), said as the shell text its start runs (`CommandLine`). The
//! start runs it (`ScoutStart::command_part`), the board says it (`savedCommand`), and the line block shows it.

use crate::app::App;
use crate::config::args::{ArgPaths, LlamaServicePart, ModelHeaders};
use crate::config::builder::{AppHeaders, CellCommand, FoundFiles};
use crate::config::shown::ShownLine;
use crate::config::text::ConfigText;
use crate::domain::aliases::{
    AliasLine, AliasRecord, AliasRoles, Aliases, BuildValues, CaravanValues, LaunchWords, LineSource, OwnPlace, OwnWords,
    ServiceText,
};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::Runner;
use crate::fleet::launch::{LaunchScript, PreviewWords};
use crate::models::locator::Locations;
use rules::{AppError, ShellWord};
use serde_json::Value;

/// The line of a build on values whose cell starts by a command line (#651 steps 2–4): its words by their sources, and its service part as
/// the shell text it begins with and the text after its commands — the venv, the port and the place of its model are the shell's to read
/// at the start, so that part is said as its runner writes it, never quoted again.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandLine {
    /// The service part as its runner writes it (`Runner::command_service`).
    service: ServiceText,
    /// The words: the service part as the shell splits it, the commands, the own words.
    words: LaunchWords,
}

impl CommandLine {
    /// The words, by their sources: what the check of lines compares and the line block colours.
    pub fn words(&self) -> &LaunchWords {
        &self.words
    }

    /// The shell text the start runs: the service part's head as written, the commands each word quoted as one word, the service part's
    /// tail as written, and the own words quoted last, behind the mark the engine takes them after (`LineSource::of_own_run`); where a
    /// package's line says them (`OwnPlace::Said`), the words it says there and what it says after them, as written.
    pub fn text(&self) -> String {
        let quoted = |own: bool| {
            self.words
                .units()
                .iter()
                .filter(move |unit| unit.source != LineSource::Service && unit.source.of_own_run() == own)
                .flat_map(|unit| unit.words.iter().map(|word| ShellWord::quote(word)))
        };
        let written = |text: &String| Some(text.clone()).filter(|text| !text.is_empty());
        let mut said: Vec<String> =
            std::iter::once(self.service.head.clone()).chain(quoted(false)).chain(written(&self.service.tail)).collect();
        match &self.service.own {
            OwnPlace::Last(_) => said.extend(quoted(true)),
            OwnPlace::Said { own, after } => said.extend(written(own).into_iter().chain(written(after))),
        }
        said.join(" ")
    }
}

/// The line block's answer for a build on values (`/api/llama-command-preview`, #651): its words, each with its source (`LineSource::word`),
/// its alias (`LineSource::alias`) and the field that made it, as the page lights the field a person points at.
#[derive(Debug, Clone, PartialEq)]
pub struct ValuesPreview {
    /// The original words and their display spelling, masked together by the route after ownership is known.
    pub line: ShownLine,
    /// The source of each word: `service`, `build`, `alias` or `own`.
    pub sources: Vec<&'static str>,
    /// The ID of the alias whose command said each word, none for any other word: the words of an alias whose value a plan changes
    /// (the review's point 3 on !1149).
    pub aliases: Vec<Option<String>>,
    /// The field that made each word, where one did.
    pub owners: Vec<Value>,
}

/// The aliases a line reads: every record in its order of groups and places, and the holders of the roles among them.
#[derive(Debug, Clone, Default)]
pub struct LineAliases {
    /// The records, in their order of groups and places (`Aliases::rows`).
    pub records: Vec<AliasRecord>,
    /// The holders of the roles.
    pub roles: AliasRoles,
}

impl LineAliases {
    /// The aliases of `records`.
    pub fn of(records: Vec<AliasRecord>) -> Self {
        let roles = AliasRoles::held_by(records.iter().cloned());
        Self { records, roles }
    }
}

/// The line of builds on values of `app`.
pub struct BuildLine<'app> {
    app: &'app App,
}

impl<'app> BuildLine<'app> {
    /// The lines of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The aliases of the caravan as its lines read them.
    pub fn aliases(&self) -> Result<LineAliases, AppError> {
        let records = self.app.admin.read(|doc| Aliases::rows(doc, &self.app.runners))?.0;
        Ok(LineAliases::of(records))
    }

    /// What `runner` itself says in the line of build `config` with `values` on engine ID `engine_id`: the words of its service part, the files and the port by
    /// their marks, and the variables its engine's line sets. Nothing is read off a disk, and the document may be held by whoever asks.
    pub(crate) fn service_words(
        runner: &dyn Runner,
        config: &BuildFields,
        values: &BuildValues,
        engine_id: &str,
        roles: &AliasRoles,
    ) -> Result<Vec<String>, AppError> {
        let mut merged = ConfigText::merged(config);
        roles.lay(&mut merged, values, engine_id);
        let part = if runner.row().llama_config {
            LlamaServicePart::new(&merged, &roles.words_of(values, engine_id), &runner.own_switches()).part(&CellCommand::marks())
        } else {
            runner.command_service(&merged)?.part()?
        };
        let said = match part.own {
            OwnPlace::Last(_) => Vec::new(),
            OwnPlace::Said { own, after } => own.into_iter().chain(after).collect(),
        };
        let words = part.head.into_iter().chain(part.tail).chain(said).flat_map(|unit| unit.words);
        Ok(words.chain(LaunchScript::env_words(&runner.start_env(&merged)?)).collect())
    }

    /// The line on this controller's machine of build `config` with `values` on engine ID `engine_id`: its files where this machine finds
    /// them, its local files too. The binary is not in it: the line of a command (`command_line`) names its program in its service part.
    pub fn local(
        &self,
        config: &BuildFields,
        values: &BuildValues,
        engine_id: &str,
        aliases: &LineAliases,
        locations: Option<&Locations>,
    ) -> Result<LaunchWords, AppError> {
        if !self.app.runners.for_config(config).row().llama_config {
            return Ok(self.command_line(config, values, engine_id, aliases)?.words);
        }
        let merged = ConfigText::merged(config);
        let found = CellCommand::of(self.app).model_paths(&merged, locations);
        let (model, mmproj, spec) = (found.path("MODEL_FILE"), found.path("MMPROJ_FILE"), found.path("SPEC_DRAFT_MODEL_FILE"));
        let paths = ArgPaths {
            model: &model,
            mmproj: &mmproj,
            spec: &spec,
            local_paths: true,
            over_network: found.over_network(),
            header_path: "",
            port: "",
        };
        self.words(&merged, values, engine_id, aliases, &paths)
    }

    /// The line on a scout's machine: the marks of its files and of its port, which it fills; `header_path` where the controller reads
    /// the model's header, `over_network` whether that machine reads the model over the network.
    pub fn remote(
        &self,
        config: &BuildFields,
        values: &BuildValues,
        engine_id: &str,
        aliases: &LineAliases,
        over_network: bool,
        header_path: &str,
    ) -> Result<LaunchWords, AppError> {
        let paths = ArgPaths { over_network, header_path, ..CellCommand::marks() };
        self.words(config, values, engine_id, aliases, &paths)
    }

    /// The line a scout starts build `body` by (`ScoutStart::server_part`), its files where `found` finds them: the line of its values
    /// where the start carries them (`CellOps::scout_start_body`) and its engine moved; the transitional line of fields for a build on
    /// its fields, or of an engine not moved (`CellCommand::remote_args`). A build on values whose engine has no ID is refused: its line
    /// reads the commands of one.
    pub fn scout_line(
        &self,
        body: &Value,
        config: &BuildFields,
        found: &FoundFiles,
        over_network: bool,
    ) -> Result<Vec<String>, AppError> {
        let header = found.get(Field::MODEL_FILE.name()).map_or_else(String::new, |at| at.path.clone());
        let runner = self.app.runners.for_config(config);
        let values = BuildValues::for_start(body)?;
        let target = self.app.admin.read(|doc| EngineIds::slot_target(doc, &self.app.runners, body))?;
        let engine_id = target.2.map(|row| row.number).ok_or_else(|| {
            AppError::new(format!("{} has no engine ID: a build on values starts from the commands of one", runner.row().id))
        })?;
        let aliases = self.aliases()?;
        Ok(self.remote(config, &values, &engine_id, &aliases, over_network, &header)?.argv())
    }

    /// The line of build `config` with `values` on engine ID `engine_id` for a runner whose cell starts by a command line (#651 steps 2–4):
    /// its service part (`Runner::command_service`) around the commands of the aliases it gives a value by their groups and places, and its
    /// own words last. The caravan computes only what a window of `0`, or none, says, as the runner says it (`Runner::zero_window`): no
    /// model's header is read here, and every other value is the build's word. The rules of the service part weigh the build by the role
    /// words of `values` (#651 step 5) and name a role in a refusal, as they weigh a build on values everywhere (`BuildRoles`).
    pub fn command_line(
        &self,
        config: &BuildFields,
        values: &BuildValues,
        engine_id: &str,
        aliases: &LineAliases,
    ) -> Result<CommandLine, AppError> {
        let mut merged = ConfigText::merged(config);
        // The merge keeps the fields alone: without the words of its values a rule would weigh the fields the move left, which no form
        // of a build on values shows — a Loop its values ask started on a pack, a reserve or a window refused at the machine.
        aliases.roles.lay(&mut merged, values, engine_id);
        let runner = self.app.runners.for_config(&merged);
        let text = runner.command_service(&merged)?;
        let service = text.part()?;
        let caravan = CaravanValues::of(&merged, runner.zero_window(&merged, None), false);
        let own = OwnWords::of(&merged, runner.takes_extra_args(), false);
        let words = AliasLine::new(&aliases.records, engine_id, values, &caravan).words(&service, &own)?;
        Ok(CommandLine { service: text, words })
    }

    /// The line a command cell of build `body` runs, its fields `config` (#651 step 2): the line of its values where it keeps them and its
    /// engine moved (`command_line`), the engine’s own line otherwise (`Runner::command`). Its start runs it
    /// (`ScoutStart::command_part`) and the board says it (`savedCommand`): one line for both. A build on values whose engine has no ID
    /// is refused: its line reads the commands of one.
    pub fn command(&self, body: &Value, config: &BuildFields) -> Result<String, AppError> {
        let runner = self.app.runners.for_config(config);
        if !runner.starts_from_commands() {
            return runner.own_command(config);
        }
        let values = BuildValues::for_start(body)?;
        let target = self.app.admin.read(|doc| EngineIds::slot_target(doc, &self.app.runners, body))?;
        let engine_id = target.2.map(|row| row.number).ok_or_else(|| {
            AppError::new(format!("{} has no engine ID: a build on values starts from the commands of one", runner.row().id))
        })?;
        Ok(self.command_line(config, &values, &engine_id, &self.aliases()?)?.text())
    }

    fn words(
        &self,
        config: &BuildFields,
        values: &BuildValues,
        engine_id: &str,
        aliases: &LineAliases,
        paths: &ArgPaths<'_>,
    ) -> Result<LaunchWords, AppError> {
        let runner = self.app.runners.for_config(config);
        let roles = aliases.roles.words_of(values, engine_id);
        let own = runner.own_switches();
        let service = LlamaServicePart::new(config, &roles, &own).part(paths);
        let header_at = if paths.header_path.is_empty() { paths.model } else { paths.header_path };
        let window = AppHeaders::of(self.app).model_header(config, header_at).get("contextLength").and_then(Value::as_i64);
        let caravan = CaravanValues::of(config, runner.zero_window(config, window), paths.over_network);
        let own_words = OwnWords::of(config, runner.takes_extra_args(), true);
        AliasLine::new(&aliases.records, engine_id, values, &caravan).words(&service, &own_words)
    }

    /// The line block's answer for build `config` with `values` on engine ID `engine_id`: with the start's every export where `full`,
    /// with its runner's own otherwise. The field of each word is found as the line of fields finds it (`CellCommand::token_owners`): the
    /// words a field's emptying takes away are that field's; each probe keeps the original values and engine ID.
    pub fn preview(
        &self,
        config: &BuildFields,
        values: &BuildValues,
        engine_id: &str,
        aliases: &LineAliases,
        full: bool,
        locations: &Locations,
    ) -> Result<ValuesPreview, AppError> {
        let script = LaunchScript::of(self.app);
        let line = self.local(config, values, engine_id, aliases, Some(locations))?;
        let PreviewWords { tokens, sources, aliases: of_aliases } = script.values_preview(config, &line, full)?;
        let runner = self.app.runners.for_config(config);
        let row = runner.row();
        let shown = if row.llama_config {
            ShownLine::joined(tokens)
        } else {
            // The exports, then the line as the shell text its start runs: `"$PORT"` as the shell reads it, a word of spaces one word.
            let exports = tokens.len().saturating_sub(line.argv().len());
            let text = self.command_line(config, values, engine_id, aliases)?.text();
            ShownLine::shell(tokens, exports, text, self.app.runners.preview_key_list(runner))
        };
        let owners = CellCommand::token_owners(config, |probe| {
            if self.app.runners.for_config(probe).row().id != row.id {
                return Ok(Vec::new());
            }
            let line = self.local(probe, values, engine_id, aliases, Some(locations))?;
            Ok(script.values_preview(probe, &line, full)?.tokens)
        });
        let owners = Self::own_owners(owners, &sources);
        Ok(ValuesPreview { line: shown, sources, aliases: of_aliases, owners })
    }

    /// The field of each word, the own words' where the line laid them (`LineSource::Own`): theirs is `EXTRA_ARGS`, and no other word's
    /// is. Emptying the field takes away the words of the operator's, and where the line says the same words elsewhere as well, the
    /// words it finds gone may be the others (the reader's D on !1149); it takes away the mark in front of them too, which is the
    /// engine's (`LineSource::Mark`, the review's finding 5 on !1149). Owners that are not one for each word are left as they are.
    fn own_owners(owners: Vec<Value>, sources: &[&str]) -> Vec<Value> {
        if owners.len() != sources.len() {
            return owners;
        }
        let own = LineSource::Own.word();
        let theirs = |owner: &Value| owner.as_str() == Some(OwnWords::FIELD);
        owners
            .into_iter()
            .zip(sources)
            .map(|(owner, source)| match (*source == own, theirs(&owner)) {
                (true, _) => Value::from(OwnWords::FIELD),
                (false, _) if *source == "alias" => Value::Null,
                (false, true) => Value::Null,
                (false, false) => owner,
            })
            .collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aliases::LineUnit;

    /// The text the start runs says the own words last, behind the tail of the service part, with the mark the engine takes them after
    /// in front of them: the mark is the engine's word to the line block (the review's finding 5 on !1149) and stands with the words it marks.
    #[test]
    fn the_text_says_the_mark_with_the_own_words_after_the_tail() {
        let words = |list: &[&str]| list.iter().map(|word| (*word).to_string()).collect::<Vec<_>>();
        let service =
            ServiceText { head: "run.sh \"$PORT\"".to_string(), tail: "model.pack".to_string(), own: OwnPlace::Last(Some("--")) };
        let units = vec![
            LineUnit::of(LineSource::Service, words(&["run.sh", "$PORT"])),
            LineUnit::of(LineSource::Command("temperature".to_string()), words(&["--temp", "0.7"])),
            LineUnit::of(LineSource::Service, words(&["model.pack"])),
            LineUnit::of(LineSource::Mark, words(&["--"])),
            LineUnit::of(LineSource::Own, words(&["--seed", "two words"])),
        ];
        let line = CommandLine { service, words: LaunchWords::of(units) };
        assert_eq!(line.text(), "run.sh \"$PORT\" --temp 0.7 model.pack -- --seed 'two words'");
    }
}
