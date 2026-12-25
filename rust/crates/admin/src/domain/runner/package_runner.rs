//! The runner of a package that says its start line (`[start]`), in the catalog or added by link (#398, #399). `StartLine` builds the
//! command and environment; the package's row supplies its memory plan. A runner with engine-specific checks can delegate its
//! start line here. `PackageRunners::of` assigns runners to packages without a dedicated tab or class.

use super::llama::LlamaForkRunner;
use super::package::{CaravanHole, PackageRefusal, Why};
use super::start_line::StartLine;
use super::{BuildFields, ModelGive, PackageShelf, Runner, RunnerDefaults, RunnerRow};
use crate::domain::aliases::{LauncherDefault, OwnRun, ServiceText};
use crate::models::model_tables::ModelTables;
use rules::AppError;
use rules::whole_folder::WholeRule;
use serde_json::{Value, json};
use std::path::Path;

mod speech_tabs;
pub(super) use speech_tabs::SpeechTabs;

/// One package's runner: its start line, its row with it.
pub struct PackageRunner {
    line: StartLine,
    built_in_form: bool,
}

impl PackageRunner {
    /// The runner of `row`; the words of why where its row says no start line, or its line does not read.
    pub(super) fn new(row: RunnerRow) -> Result<Self, String> {
        Ok(Self { line: StartLine::of(row)?, built_in_form: false })
    }

    /// A package assigned to a particular tab must have a start line, and its refusal names the package.
    pub(super) fn in_tab(shelf: &mut PackageShelf, id: &str) -> Result<Self, PackageRefusal> {
        Self::tab(shelf.take(id)?)
    }

    fn tab(row: RunnerRow) -> Result<Self, PackageRefusal> {
        let runner =
            Self::new(row).map_err(|why| PackageRefusal::at("start", Why::Start, why).of(&PackageShelf::file(row.id)))?;
        Ok(Self { built_in_form: true, ..runner })
    }

    /// What its line of a build on fields says that no value of its fields can say, a flag said at its launcher's own word (`defaults`)
    /// held as not said (`StartLine::unsaid`): for a runner that starts by this line and names its launcher's words itself (Basalt's).
    pub(super) fn kept_with(&self, config: &BuildFields, defaults: &[LauncherDefault]) -> Vec<String> {
        self.line.unsaid(config, defaults)
    }
}

impl Runner for PackageRunner {
    fn row(&self) -> &RunnerRow {
        self.line.row()
    }

    fn as_json(&self) -> Value {
        let mut row = super::row_json::RowJson::of(self.row(), self.vram_plan(), self.keeps_ram(), self.ram_plan());
        // The launcher key already keeps a migrated launcher on its built-in form (#399). Other migrated tabs need an explicit marker.
        if self.built_in_form
            && row.get("launcher").is_none()
            && let Some(Value::Object(start)) = row.get_mut("start")
        {
            start.insert("builtInForm".to_string(), json!(true));
        }
        row
    }

    /// The package's line, its holes filled for `config`.
    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        self.line.command(config)
    }

    /// The variables of its line (`[start.env]`).
    fn start_env(&self, config: &BuildFields) -> Result<Vec<(String, String)>, AppError> {
        self.line.env(config)
    }

    /// Whether its line says where the operator's words go (`{extra}`): no other answer is true of it.
    fn takes_extra_args(&self) -> bool {
        self.line.texts().reads(CaravanHole::Extra)
    }

    /// Whether its builds start from the commands of their aliases: its package's word, the head of its line that takes them
    /// (`{commands}`, #651 step 3), never its id.
    fn starts_from_commands(&self) -> bool {
        self.line.takes_commands()
    }

    /// The service part of its line of values: its head around `{commands}` (`StartLine::service`).
    fn command_service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        self.line.service(config)
    }

    /// Where its line of fields lays the operator's words: where its `{extra}` stands, as the line says it (`StartLine::command_laid`).
    fn own_on_fields(&self, config: &BuildFields, _command: &str) -> Result<Option<OwnRun>, AppError> {
        self.line.command_laid(config).map(|(_, laid)| laid)
    }

    /// The fields its line names: the holes of fields of its head, its groups and its variables (`LineTexts::fields`).
    fn service_fields(&self) -> Vec<&'static str> {
        self.line.texts().fields()
    }

    /// The fields as its line of a build on fields reads them (`StartLine::fields_as_read`).
    fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        self.line.fields_as_read(config)
    }

    /// What its line of a build on fields says that no value of its fields can say (`StartLine::unsaid`).
    fn kept_on_fields(&self, config: &BuildFields) -> Vec<String> {
        self.kept_with(config, self.launcher_defaults())
    }

    fn reads_home(&self) -> bool {
        self.line.texts().reads(CaravanHole::Home)
    }

    /// The files of its line (`StartLine::files`).
    fn model_file_values(&self, config: &BuildFields) -> Vec<(String, String)> {
        self.line.files(config)
    }

    fn model_ref(&self, config: &BuildFields) -> String {
        let Some(field) = self.row().model_field else { return String::new() };
        let value = config.word_named(field);
        if value.is_empty() { self.row().model_choices.first().unwrap_or(&"").to_string() } else { value }
    }

    fn artifact_label(&self, config: &BuildFields, _quant_words: &[&str]) -> String {
        let model = self.model_ref(config);
        if !self.row().model_choices.is_empty() {
            return model.to_lowercase();
        }
        // A model of its package's table is said by the runner and the word its field takes for it, `moonshine es` (#437): the word the
        // table names, the default's for an empty field.
        if let Some(word) = ModelTables::word(self.row(), config) {
            return format!("{} {word}", self.row().id);
        }
        if self.row().give == Some(ModelGive::File) && self.row().talk.modes.contains(&"transcription") {
            let file = Path::new(&model).file_name().and_then(|name| name.to_str()).unwrap_or("");
            let label = file.strip_suffix(".gguf").unwrap_or(file);
            return if label.is_empty() { self.row().id.to_string() } else { label.to_string() };
        }
        let Some(name) = self.line.display_name() else { return String::new() };
        model.split('/').find(|part| !part.is_empty()).unwrap_or(name).to_string()
    }

    /// The table its package declares (`models.table`, #437) where the table's rows list the files of each set: an import fetches
    /// those. A folder whole by a format's rule lists none of its own, and comes by /hf.
    fn weights_table(&self) -> Option<&'static str> {
        self.row().table.filter(|table| table.models.whole.rule == WholeRule::Files).map(|table| table.text)
    }

    fn prepare(&self, merged: &mut BuildFields, defaults: &RunnerDefaults) -> Result<String, AppError> {
        if self.row().needs_models_dir {
            defaults.fill_models_dir(merged);
        }
        if let Some((field, value)) = self.line.model_choice(merged)? {
            merged.put_named(field.to_string(), value.into());
        }
        self.command(merged)
    }

    /// The window its line passes (`StartLine::window`): a field its line does not name is no window of its, whatever the cell's config
    /// carries (issue #139: read as one, an empty field was the trained window, a window nobody asked for).
    fn asked_window(&self, config: &BuildFields, trained: Option<i64>) -> Option<i64> {
        self.line.window(config, trained)
    }

    fn preflight_start(&self, config: &BuildFields, model: &str) -> Result<(), AppError> {
        self.line.model_choice(config)?;
        if self.line.needs_model() && model.is_empty() && self.model_ref(config).is_empty() {
            let name = self.line.display_name().unwrap_or(self.row().id); // absent-ok: unnamed starts use their package id in refusals
            return Err(AppError::new(format!("{name} cell has no model — configure it first")));
        }
        Ok(())
    }
}

/// Which runner a package no class of the program takes gets.
pub(super) struct PackageRunners;

impl PackageRunners {
    /// The runner of `row`: a fork of llama.cpp where its cells are llama.cpp's (`cell.llama_config`, #322), else the reader of its start
    /// line where it says one for a cell of a command line (#398); none for a package that says neither — nothing would start its cells.
    /// Refused at `start` where the line does not read: the program's defect, for the format held the line to the same grammar.
    pub(super) fn of(row: RunnerRow) -> Result<Option<Box<dyn Runner>>, PackageRefusal> {
        if row.llama_config {
            return Ok(Some(Box::new(LlamaForkRunner::new(row))));
        }
        if row.start.is_none() || !row.command_path {
            return Ok(None);
        }
        let runner = PackageRunner::new(row).map_err(|why| PackageRefusal::at("start", Why::Start, why))?;
        Ok(Some(Box::new(runner)))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::aliases::ServiceFields;
    use crate::domain::engine_catalog::EngineCatalog;
    use crate::domain::runner::{OwnTextRefusal, RunnerDefaults, RunnerRegistry};
    use serde_json::json;

    fn defaults() -> RunnerDefaults {
        RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() }
    }

    /// The catalog compiled in, with `more` beside it: (id, text) each.
    fn registry_with(more: &[(&str, &str)]) -> Result<RunnerRegistry, OwnTextRefusal> {
        let mut texts: Vec<(&str, &str)> = PackageShelf::BUILT_IN.to_vec();
        texts.extend(more);
        RunnerRegistry::with(&defaults(), PackageShelf::of(&texts).unwrap())
    }

    const LINE: &str = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"MODEL_FILE\"\n\n\
                        [start]\nfields = [\"CTX_SIZE\"]\ncommand = \"bash $HOME/run_sample.sh {port} {model}\"\n\n\
                        [[start.args]]\nwords = [\"--context\", \"{CTX_SIZE}\"]\n\n[[start.args]]\nwords = [\"--\", \"{extra}\"]\n";

    #[test]
    fn a_catalog_package_masks_one_key_and_keeps_the_next_word() {
        let registry = registry_with(&[("sample", LINE)]).unwrap();
        let runner = registry.get("sample");
        let config: BuildFields = serde_json::from_value(json!({"RUNNER":"sample","MODEL_FILE":"m/q.gguf",
            "CTX_SIZE":"4096","EXTRA_ARGS":"--api-key fake public"}))
        .unwrap();
        let command = runner.command(&config).unwrap();
        assert!(command.ends_with("--api-key fake public"), "{command}");
        let words = crate::config::shell::ShellSplit::split(&command).unwrap();
        let (said, text) =
            crate::config::shown::ShownLine::shell(words, 0, command, registry.preview_key_list(runner)).masked().unwrap();
        assert!(text.ends_with("--api-key •••• public"), "{text}");
        assert_eq!(said, crate::config::shell::ShellSplit::split(&text).unwrap());
    }

    /// #651 step 5 (P5): a package whose builds start from the commands of their aliases names the fields of its line among the fields
    /// such a build keeps beside its values (`ServiceFields`): a hole of a field in its head is read at every start. The format lets such
    /// a line name its model's field and files, which its row says too, and the field of its page (`page.field`), which only its line
    /// says. Its model's field is its row's, and the caravan's own come with every runner's.
    #[test]
    fn a_package_line_of_values_names_its_fields_among_the_service_fields() {
        let line = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"MODEL_FILE\"\n\n[page]\nfield = \"PAGE_URL\"\n\n\
                    [start]\ncommand = \"bash $HOME/run_sample.sh {port} --page {PAGE_URL} {commands} {model}\"\n";
        let registry = registry_with(&[("sample", line)]).unwrap();
        let runner = registry.get("sample");
        assert!(runner.starts_from_commands(), "its head takes the commands of aliases");
        assert_eq!(runner.service_fields(), vec!["PAGE_URL"]);
        let fields = ServiceFields::of(runner).unwrap();
        assert!(["PAGE_URL", "MODEL_FILE", "ENV", "RUNNER"].iter().all(|field| fields.contains(field)), "{fields:?}");
        assert!(!fields.contains(&"EXTRA_ARGS"), "negative: its line says no place for the operator's words: {fields:?}");
    }

    /// Issue #398: a package of the catalog that says its start line and that no class of the program takes is a runner of that line,
    /// its tab after the program's own: the registry no longer refuses it. Its row says its line to the form, and its start takes the
    /// operator's words because its line says where they go. Nothing of the program's own rows changes.
    #[test]
    fn a_package_of_the_catalog_no_class_takes_is_the_runner_of_its_start_line() {
        let registry = registry_with(&[("sample", LINE)]).unwrap();
        let runner = registry.get("sample");
        assert_eq!(runner.row().id, "sample", "found by its id, not the stand-in");
        assert!(registry.own("sample"), "a runner of the program's list: its catalog's");
        let ids: Vec<&str> = registry.all().map(|runner| runner.row().id).collect();
        assert_eq!(ids.last(), Some(&"sample"), "its tab after the program's own: {ids:?}");
        let config = json!({"RUNNER": "sample", "MODEL_FILE": "q/a/Q4/q.gguf", "CTX_SIZE": "4096", "EXTRA_ARGS": "-v"});
        let config: BuildFields = serde_json::from_value(config).unwrap();
        assert_eq!(
            runner.command(&config).unwrap(),
            "bash $HOME/run_sample.sh \"$PORT\" \"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}\"/q/a/Q4/q.gguf --context 4096 -- -v"
        );
        assert!(EngineCatalog::raw_args(&registry, "sample"), "its line takes the operator's words: {{extra}}");
        assert_eq!(runner.as_json()["start"], json!({"fields": ["CTX_SIZE"], "extra": true}));
        assert!(!runner.reads_home(), "negative: a line that names no folder of its version");
        let refused = runner.preflight_start(&BuildFields::new(), "").unwrap_err();
        assert_eq!(refused.message, "sample cell has no model — configure it first");
        let plain = LINE.replace("\n\n[[start.args]]\nwords = [\"--\", \"{extra}\"]", "");
        let plain = registry_with(&[("sample", plain.as_str())]).unwrap();
        assert!(!EngineCatalog::raw_args(&plain, "sample"), "negative: a line that says no {{extra}} takes none");
        let before = RunnerRegistry::new(&defaults()).unwrap();
        assert_eq!(
            before.registry_json().as_array().unwrap().len() + 1,
            registry.registry_json().as_array().unwrap().len(),
            "one row more, and the program's rows as they were"
        );
    }

    /// The one rule of what a package no class takes gets: a package whose cells are llama.cpp's is a fork of llama.cpp, one with a
    /// start line for a cell of a command line its line's reader, and one that says neither is refused by its file (`untaken`) — nothing
    /// would start its cells. A start line of a cell that runs no command line is no line the caravan runs.
    #[test]
    fn a_package_no_class_takes_gets_the_runner_of_its_kind_or_is_refused() {
        let fork = "format = 1\n\n[engine]\nid = \"sample\"\n\n[cell]\nllama_config = true\n";
        let registry = registry_with(&[("sample", fork)]).unwrap();
        assert_eq!(
            registry.get("sample").server_binary(""),
            Some("$CARAVAN_ENGINE_HOME/build/bin/llama-server".to_string()),
            "a fork's tree"
        );
        assert_eq!(registry.get("sample").row().min_scout, Some(LlamaForkRunner::RUNS_FORKS), "held to the scout that runs it");
        for (text, why) in [
            ("format = 1\n\n[engine]\nid = \"sample\"\n", "a package that says neither"),
            (
                "format = 1\n\n[engine]\nid = \"sample\"\n\n[cell]\ncommand_path = false\n\n[start]\ncommand = \"serve --port {port}\"\n",
                "a line of a cell that runs no command line",
            ),
        ] {
            let Err(OwnTextRefusal::Package(refusal)) = registry_with(&[("sample", text)]) else { panic!("{why}: not refused") };
            assert_eq!((refusal.file.as_str(), refusal.why), ("engines/sample/engine.toml", Why::Untaken), "{why}: {refusal}");
            assert!(refusal.to_string().contains("nothing would start its cells"), "{why}: {refusal}");
        }
    }
}
