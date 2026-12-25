//! The one reader of a package's start line (`[start]`, docs/engine-packages.md «Строка запуска», #397, #398): the line a cell of the
//! package starts with, built from the package's parts for the cell's settings. The head always stands. A group of words stands only
//! where each of its holes has a value, its `unless` does not name its field's value and its `when` switch is on; a variable of the start
//! stands where each of its holes has a value. The caravan fills its own holes by its own rules; a field's hole takes the field's value in
//! the settings, else the word the hole says, else — for a field of a closed set — the set's first value. A value its field cannot take
//! (one outside its closed set, one its meaning's kind refuses) is refused in words, before the scout is asked. Its texts, cut into their
//! letters and holes once, are line_texts.rs's.
//!
//! A head that takes the commands of aliases (`{commands}`, #651 step 3) is the line of a build on values: the rest of it is the line's
//! service part (on_values.rs), the commands are the build's. Beside it the package says the line of a build still on its fields
//! (`[start.fields_line]`), the line of before word for word, which every reading of the fields reads (`on_fields`); the move of a build
//! onto its values reads its fields as that line does (on_fields.rs).

use super::line_texts::{GroupTexts, LineTexts};
use super::package::{CaravanHole, FieldWords, Hole, Piece};
use super::{BuildFields, RunnerRow};
use crate::config::shell::ShellSplit;
use crate::domain::aliases::BuildRoles;
use crate::domain::build_fields::Field;
use crate::domain::param_entries::ParamEntries;
use rules::{AliasRole, AppError, AskedWindow, CellDoor, EngineHome, Flag, PyRepr, ShellWord};
use serde_json::Value;

mod extra;
mod model_path;
#[path = "start_line/migration/on_fields.rs"]
mod on_fields;
mod on_values;

/// Where a text stands: what the values of its holes are written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stand {
    /// A word of the shell: the head, a group's word.
    Shell,
    /// The inside of the double quotes a variable is exported in (`LaunchScript::export_lines`).
    Value,
}

/// A hole's value as its text says it, with the field's own value beside, for a field's hole (a group's `unless` reads it).
struct Said {
    text: String,
    field: Option<String>,
}

/// A text filled for a cell: its words and its fields' values; or the first hole with no value, which takes the text out of the line.
enum Filled {
    Stands(String, Vec<String>),
    Missing(Hole<'static>),
}

/// The kind of value a config field takes as its meaning's carrier.
#[derive(Debug, Clone)]
struct FieldKind {
    field: &'static str,
    meaning: &'static str,
    kind: Value,
}

/// A package's start line, ready to be filled for a cell's settings: its texts, its row — which field is the model's, which name its
/// files, which take a closed set — and the kind of each meaning its fields carry.
#[derive(Debug, Clone)]
pub(super) struct StartLine {
    row: RunnerRow,
    texts: LineTexts,
    /// The line of a build still on its fields, where the head takes the commands of aliases (#651 step 3); none: the head is every
    /// build's line.
    fields_line: Option<LineTexts>,
    kinds: Vec<FieldKind>,
}

impl StartLine {
    /// The line `row` says; the words of why where it says none or does not read.
    pub(super) fn of(row: RunnerRow) -> Result<Self, String> {
        let spec = row.start.ok_or_else(|| format!("the package of {} says no start line", row.id))?;
        let texts = LineTexts::read(&spec)?;
        let fields_line = LineTexts::read_on_fields(&spec)?;
        let kinds = if fields_line.is_some() { Self::comparison_kinds(&row)? } else { Vec::new() };
        Ok(Self { row, texts, fields_line, kinds })
    }

    /// Its row.
    pub(super) fn row(&self) -> &RunnerRow {
        &self.row
    }

    pub(super) fn display_name(&self) -> Option<&'static str> {
        self.row.start.and_then(|start| start.display_name)
    }

    /// Its texts: the line of every build, or of a build on values where the head takes the commands of aliases.
    pub(super) fn texts(&self) -> &LineTexts {
        &self.texts
    }

    /// The variables of the start for `config`, in the package's order: each with its holes filled, one with a hole of no value left out.
    pub(super) fn env(&self, config: &BuildFields) -> Result<Vec<(String, String)>, AppError> {
        let mut said = Vec::new();
        for (name, value) in &self.texts.env {
            if let Filled::Stands(text, _) = self.text(value, Stand::Value, config)? {
                said.push(((*name).to_string(), text));
            }
        }
        Ok(said)
    }

    /// The words of a group that stands for `config`; none for one that does not.
    fn group(&self, group: &GroupTexts, config: &BuildFields) -> Result<Vec<String>, AppError> {
        if group.when.is_some_and(|switch| !Flag::yes(config.get_named(switch))) {
            return Ok(Vec::new());
        }
        let (mut words, mut values) = (Vec::new(), Vec::new());
        for word in &group.words {
            match self.text(word, Stand::Shell, config)? {
                Filled::Stands(text, fields) => {
                    words.push(text);
                    values.extend(fields);
                }
                Filled::Missing(_) => return Ok(Vec::new()),
            }
        }
        // The format holds `unless` to a group with one field's hole: its value is the one compared.
        if values.iter().any(|value| group.unless.contains(&value.as_str())) {
            return Ok(Vec::new());
        }
        Ok(words)
    }

    fn text(&self, pieces: &[Piece<'static>], stand: Stand, config: &BuildFields) -> Result<Filled, AppError> {
        let (mut text, mut fields) = (String::new(), Vec::new());
        for piece in pieces {
            match piece {
                Piece::Letters(letters) => text.push_str(letters),
                Piece::Hole(hole) => match self.hole(*hole, stand, config)? {
                    Some(said) => {
                        text.push_str(&said.text);
                        fields.extend(said.field);
                    }
                    None => return Ok(Filled::Missing(*hole)),
                },
            }
        }
        Ok(Filled::Stands(text, fields))
    }

    /// The value of `hole` for `config`, as a text standing at `stand` says it; none where it has none.
    fn hole(&self, hole: Hole<'static>, stand: Stand, config: &BuildFields) -> Result<Option<Said>, AppError> {
        let plain = |text: String| Ok(Some(Said { text, field: None }));
        let variable = |name: &str| if stand == Stand::Shell { format!("\"${name}\"") } else { format!("${name}") };
        match hole {
            Hole::Caravan(CaravanHole::Port) => plain(variable("PORT")),
            Hole::Caravan(CaravanHole::Host) => plain(CellDoor::LISTEN.to_string()),
            Hole::Caravan(CaravanHole::Home) => plain(variable(EngineHome::ENV)),
            Hole::Caravan(CaravanHole::Model) => self.model(stand, config),
            Hole::Caravan(CaravanHole::Name) => {
                let said = config.word(Field::MODEL_NAME);
                let name = if said.is_empty() { config.word(Field::ALIAS) } else { said };
                if name.is_empty() { Ok(None) } else { plain(ShellWord::quote(&name)) }
            }
            // The commands are a build on values' (`service` cuts the head around them): a line of fields that reaches them has no
            // value for them, and its start is refused in words (`required`).
            Hole::Caravan(CaravanHole::Commands) => Ok(None),
            Hole::Caravan(CaravanHole::Extra) => {
                let words = ShellSplit::split(&config.word(Field::EXTRA_ARGS)).map_err(AppError::new)?;
                let quoted: Vec<String> = words.iter().map(|word| ShellWord::quote(word)).collect();
                if quoted.is_empty() { Ok(None) } else { plain(quoted.join(" ")) }
            }
            Hole::Field(field, words) => {
                let Some(value) = self.field_value(field, words, config)? else { return Ok(None) };
                let text =
                    if self.is_path(field) { Self::path(field, &value, stand)? } else { Self::word(field, &value, stand)? };
                Ok(Some(Said { text, field: Some(value) }))
            }
        }
    }

    /// The value of the field `field` for the line: the cell's, held to the field's closed set and its meaning's kind; else the word the
    /// hole says for a field the settings lack or leave empty; else the first value of its closed set; else none.
    fn field_value(&self, field: &str, words: Option<FieldWords>, config: &BuildFields) -> Result<Option<String>, AppError> {
        if self.row.model_field == Some(field)
            && let Some(pick) = self.table_pick(config)?
        {
            return Ok(Some(pick.word().to_string()));
        }
        let value = config.word_named(field);
        let choices = self.choices(field);
        if !value.is_empty() {
            if choices.is_empty() {
                self.holds_kind(field, &value)?;
                return Ok(Some(value));
            }
            let chosen = choices.iter().find(|choice| choice.to_lowercase() == value.to_lowercase());
            return chosen.map(|choice| Some((*choice).to_string())).ok_or_else(|| {
                AppError::new(format!("{field} must be one of {}, not {}", choices.join(", "), PyRepr::of(&value)))
            });
        }
        if let Some(words) = words {
            return Ok(Some(if config.has_named(field) { words.empty } else { words.absent }.to_string()));
        }
        Ok(choices.first().map(|first| (*first).to_string()))
    }

    /// The closed set of values `field` takes: the model's (`models.choices`) for its field, else its meaning's (`choices`); none for a
    /// field of no such set.
    fn choices(&self, field: &str) -> &'static [&'static str] {
        if self.row.model_field == Some(field) && !self.row.model_choices.is_empty() {
            return self.row.model_choices;
        }
        self.row.choices_of(field)
    }

    /// The canonical model choice to save with its field, when the package declares a closed set.
    pub(super) fn model_choice(&self, config: &BuildFields) -> Result<Option<(&'static str, String)>, AppError> {
        let Some(field) = self.row.model_field.filter(|_| !self.row.model_choices.is_empty()) else { return Ok(None) };
        Ok(self.field_value(field, None, config)?.map(|value| (field, value)))
    }

    /// A value the kind of the field's meaning takes (`ParamEntries::valid`), or the refusal that names the field, its meaning and
    /// the kind. A field that carries no meaning takes any word.
    fn holds_kind(&self, field: &str, value: &str) -> Result<(), AppError> {
        let Some(carried) = self.kinds.iter().find(|said| said.field == field) else { return Ok(()) };
        let kind = &carried.kind;
        let typed = match ParamEntries::at(kind, "type").as_str() {
            Some("integer") => value.parse::<i64>().ok().map(Value::from),
            Some("number") => value.parse::<f64>().ok().map(Value::from),
            Some("boolean") => match value.to_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => Some(Value::Bool(true)),
                "0" | "false" | "no" | "off" => Some(Value::Bool(false)),
                _ => None,
            },
            _ => Some(Value::from(value)),
        };
        if typed.is_some_and(|typed| ParamEntries::valid(kind, &typed)) {
            return Ok(());
        }
        let bounds = match (kind.get("min"), kind.get("max")) {
            (Some(min), Some(max)) => format!(" from {min} to {max}"),
            _ => String::new(),
        };
        let kind_word = ParamEntries::at(kind, "type").as_str().unwrap_or("text"); // absent-ok: the table names a type for every meaning
        Err(AppError::new(format!("{field} carries {} ({kind_word}{bounds}): not {}", carried.meaning, PyRepr::of(value))))
    }

    /// A field's value as a text at `stand` says it: a word of the shell quoted; in a variable's double quotes as it is, where `$` and a
    /// backquote would be the shell's, and are refused.
    fn word(field: &str, value: &str, stand: Stand) -> Result<String, AppError> {
        match stand {
            Stand::Shell => Ok(ShellWord::quote(value)),
            Stand::Value if value.contains(['$', '`']) => Err(AppError::new(format!(
                "{field} stands in a variable of the start, in double quotes, where $ and ` are the shell's: not {}",
                PyRepr::of(value)
            ))),
            Stand::Value => Ok(value.to_string()),
        }
    }

    /// The refusal of a start whose head has a hole with no value.
    fn required(&self, hole: Hole) -> AppError {
        let id = self.row.id;
        AppError::new(match hole {
            Hole::Caravan(CaravanHole::Model) => match self.row.model_field {
                Some(field) => self.display_name().map_or_else(
                    || format!("{field} is required for a {id} cell: its start line names the model ({{model}})"),
                    |name| format!("{field} is required for a {name} cell: the model's folder of the library"),
                ),
                None => {
                    format!("the package of {id} names no model field (models.model_field), and its start line names the model")
                }
            },
            Hole::Field(field, _) => format!("{field} is required for a {id} cell: the head of its start line names it"),
            Hole::Caravan(CaravanHole::Commands) => format!(
                "a build of {id} starts from the commands of its aliases ({{commands}}), and its package says no line of a build on its \
                 fields: this one keeps no values"
            ),
            Hole::Caravan(other) => format!("the head of the start line of {id} has {{{}}}, with no value", other.word()),
        })
    }

    /// Whether a start of the line needs a model the cell picked: its head names it, and the head always stands. A model of a closed
    /// set (`models.choices`) is never missing: an empty field is the set's first.
    pub(super) fn needs_model(&self) -> bool {
        let field = self.row.model_field;
        let picked = self.row.model_choices.is_empty() && self.row.table.is_none();
        LineTexts::holes(&self.on_fields().head).any(|hole| match hole {
            Hole::Caravan(CaravanHole::Model) => picked,
            Hole::Field(name, None) => picked && Some(name) == field,
            Hole::Field(..) | Hole::Caravan(_) => false,
        })
    }

    /// The files a scout brings for a start of `config`: each field of the package's model files with the value the line gives it — the
    /// cell's, else the word the line's hole says for it —, and the model's field by the rule of its folder where the line names the
    /// model (`{model}`). A value no folder can be told from is left out: the start itself refuses it, in words.
    pub(super) fn files(&self, config: &BuildFields) -> Vec<(String, String)> {
        let mut files = Vec::new();
        for field in self.row.model_files {
            if self.row.model_field == Some(*field) && self.tabled() {
                continue;
            }
            let mut value = config.word_named(field);
            if value.is_empty() {
                let words = self.on_fields().words_of(field);
                value = words.map_or_else(String::new, |words| {
                    if config.has_named(field) { words.empty } else { words.absent }.to_string()
                });
            } else if self.row.model_field == Some(*field) && self.on_fields().reads(CaravanHole::Model) {
                value = self.folder(field, &value).unwrap_or_default(); // absent-ok: a value no folder is told from is left out, refused at the start
            }
            if !value.is_empty() {
                files.push(((*field).to_string(), value));
            }
        }
        files
    }

    /// The window a start of `config` asks its server for, while the server has not said its own: the value the line passes in its field
    /// of the window (`BuildRoles::field_of` the role `context`) — the cell's, else the word its hole says —, the trained window for `0`.
    /// None where the line passes no window: it names neither a numeric `--context` in its head nor a window field that stands in the line.
    pub(super) fn window(&self, config: &BuildFields, trained: Option<i64>) -> Option<i64> {
        let roles = BuildRoles::of(&self.row, config);
        if roles.on_values() {
            // A build on values passes the window its alias says, by the commands, not by a hole of the line (#651 step 3).
            return roles.window(trained).ok().flatten();
        }
        let Some(field) = BuildRoles::field_of(&self.row, AliasRole::Context) else {
            return self.literal_window(trained);
        };
        let names = |pieces: &[Piece<'static>]| {
            LineTexts::holes(pieces).any(|hole| matches!(hole, Hole::Field(name, _) if name == field))
        };
        // Whether a group stands is the line's one rule (`group`): it says words where it stands.
        let stands = |group: &GroupTexts| self.group(group, config).is_ok_and(|words| !words.is_empty());
        let texts = self.on_fields();
        let passed =
            names(&texts.head) || texts.groups.iter().any(|group| group.words.iter().any(|word| names(word)) && stands(group));
        if !passed {
            return self.literal_window(trained);
        }
        let value = self.field_value(field, texts.words_of(field), config).ok().flatten()?;
        AskedWindow::of(&value, trained)
    }

    /// A literal in the head is independent of settings, including any saved window field (#139, #399).
    fn literal_window(&self, trained: Option<i64>) -> Option<i64> {
        let start = self.row.start?;
        let words = ShellSplit::split(start.fields_line.map_or(start.command, |line| line.command)).ok()?;
        let flag = words.iter().position(|word| word == "--context")?;
        let value = words.get(flag + 1)?;
        value.parse::<i64>().ok()?;
        AskedWindow::of(value, trained)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::runner::MODELS_ROOT;
    use crate::domain::runner::PackageShelf;
    use crate::fleet::launch::LaunchScript;
    use serde_json::json;
    use std::process::Command;

    /// A package of every part a line has: the caravan's holes, fields of a meaning, of a closed set, of a file, a switch, the
    /// operator's words and the model's name, and variables of the start.
    const SAMPLE: &str = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"MODEL_FILE\"\n\
                          model_files = [\"MODEL_FILE\", \"SPEC_DRAFT_MODEL_FILE\"]\n\n\
                          [start]\nfields = [\"CTX_SIZE\",\"KV_CACHE_DTYPE\",\"PARALLEL\"]\nswitches = [\"ENABLE_JINJA\"]\ncommand = \"bash $HOME/run_sample.sh {port} --host {host} {model}\"\n\n\
                          [[start.args]]\nwords = [\"--context\", \"{CTX_SIZE=32768|0}\"]\n\n\
                          [[start.args]]\nwords = [\"--kv\", \"{KV_CACHE_DTYPE}\"]\nunless = [\"auto\"]\n\n\
                          [[start.args]]\nwords = [\"--parallel\", \"{PARALLEL}\"]\n\n\
                          [[start.args]]\nwords = [\"--draft\", \"{SPEC_DRAFT_MODEL_FILE}\"]\n\n\
                          [[start.args]]\nwords = [\"--jinja\"]\nwhen = \"ENABLE_JINJA\"\n\n\
                          [[start.args]]\nwords = [\"--name\", \"{name}\"]\n\n[[start.args]]\nwords = [\"--\", \"{extra}\"]\n\n\
                          [start.env]\nSAMPLE_LIB = \"{home}/lib\"\nSAMPLE_MODEL = \"{model}\"\nSAMPLE_PORT = \"{port}\"\n\
                          SAMPLE_DRAFT = \"{SPEC_DRAFT_MODEL_FILE}\"\n";

    /// A package whose model is started by its folder, two steps above the file picked, and whose line has no window.
    const ENTRY: &str = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"MODEL_FILE\"\nmodel_files = [\"MODEL_FILE\"]\n\n\
                         [start]\ncommand = \"bash $HOME/run_entry.sh {port} {model}\"\nfolder_rule = \"entry\"\n";

    #[test]
    fn a_literal_context_in_the_head_ignores_a_saved_context_field() {
        let fixed = ENTRY.replace("{port} {model}", "{port} --context 32768 {model}");
        let row = PackageShelf::of(&[("sample", &fixed)]).unwrap().take("sample").unwrap();
        let line = StartLine::of(row).unwrap();
        let config: BuildFields = serde_json::from_value(json!({"MODEL_FILE": "q/a/Q4/q.gguf", "CTX_SIZE": "4096"})).unwrap();
        assert!(line.command(&config).unwrap().contains("--context 32768"));
        assert_eq!(line.window(&config, Some(1_048_576)), Some(32768), "the board uses the literal window passed to the engine");
    }

    /// A package whose head prints each word the shell hands it, `<word>`: what the shell makes of the holes' values.
    const ECHO: &str = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"MODEL_FILE\"\n\n\
                        [start]\ncommand = \"printf '<%s>' {port} {host} {model}\"\n\n\
                        [[start.args]]\nwords = [\"{name}\"]\n\n[[start.args]]\nwords = [\"{extra}\"]\n";

    const ROOT: &str = "\"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}\"/";

    fn line_of(text: &str) -> StartLine {
        StartLine::of(PackageShelf::of(&[("sample", text)]).unwrap().take("sample").unwrap()).unwrap()
    }

    fn config(pairs: &[(&str, &str)]) -> BuildFields {
        pairs.iter().map(|(field, value)| ((*field).to_string(), json!(value))).collect()
    }

    /// What `sh` prints of `script`, with this environment and no other.
    fn said_by_shell(script: &str, env: &[(&str, &str)]) -> String {
        let mut shell = Command::new("/bin/sh");
        shell.env_clear().env("HOME", "/home/u").arg("-c").arg(script);
        for (name, value) in env {
            shell.env(name, value);
        }
        String::from_utf8(shell.output().unwrap().stdout).unwrap()
    }

    /// Issue #398: the head always stands, with the caravan's port, address and model in it; a group stands only where each of its
    /// holes has a value — a field the cell leaves out, a name or words it does not say take theirs out —, a closed set's first value
    /// where the cell says none, and not at a value its `unless` names, nor while its switch is off.
    #[test]
    fn a_line_stands_of_its_head_and_the_groups_whose_holes_have_values() {
        let line = line_of(SAMPLE);
        let head = format!("bash $HOME/run_sample.sh \"$PORT\" --host 127.0.0.1 {ROOT}Qwen/a/Q4/q.gguf");
        assert_eq!(
            line.command(&config(&[("MODEL_FILE", "Qwen/a/Q4/q.gguf")])).unwrap(),
            format!("{head} --context 32768"),
            "the window's word for a field the cell lacks; auto, the set's first, is the engine's own: no --kv"
        );
        let every = config(&[
            ("MODEL_FILE", "Qwen/a/Q4/q.gguf"),
            ("CTX_SIZE", ""),
            ("KV_CACHE_DTYPE", "Q8_0"),
            ("PARALLEL", "2"),
            ("SPEC_DRAFT_MODEL_FILE", "Qwen/a/Q4/mtp.gguf"),
            ("ENABLE_JINJA", "1"),
            ("ALIAS", "my model"),
            ("EXTRA_ARGS", "--flash 'a b'"),
        ]);
        assert_eq!(
            line.command(&every).unwrap(),
            format!(
                "{head} --context 0 --kv Q8_0 --parallel 2 --draft {ROOT}Qwen/a/Q4/mtp.gguf --jinja --name 'my model' -- --flash 'a b'"
            ),
            "every group: the empty field's word, the spelling passed in a text field, the file under the root, the switch, the name, the words"
        );
        let mut named = every.clone();
        named.insert("MODEL_NAME".to_string(), json!("coder"));
        assert!(line.command(&named).unwrap().contains(" --name coder -- "), "the model's name before its alias");
        let mut off = every;
        off.insert("ENABLE_JINJA".to_string(), json!("0"));
        assert!(!line.command(&off).unwrap().contains("--jinja"), "negative: a switch that is off takes its group out");
    }

    /// A value its field does not take is refused in words, before any scout is asked: one outside its closed set, one its meaning's
    /// kind refuses (`parallel` 1..999999), a window that is no number.
    #[test]
    fn a_field_takes_only_what_its_set_and_its_meaning_s_kind_take() {
        let row = PackageShelf::built_in().unwrap().take("basalt").unwrap();
        let line = StartLine::of(row).unwrap();
        let refused =
            |field: &str, value: &str| line.command(&config(&[("MODEL_FILE", "m/q.gguf"), (field, value)])).unwrap_err().message;
        assert_eq!(
            refused("KV_CACHE_DTYPE", "fp32"),
            "KV_CACHE_DTYPE must be one of auto, fp16, int8, q4_0, k8v4, fp8, not 'fp32'"
        );
        assert_eq!(refused("PARALLEL", "0"), "PARALLEL carries parallel (integer from 1 to 999999): not '0'");
        assert!(refused("PARALLEL", "two").starts_with("PARALLEL carries parallel"), "negative: no number at all");
        assert!(refused("CTX_SIZE", "4k").starts_with("CTX_SIZE carries context"), "negative: a window of no number");
        assert!(line.command(&config(&[("MODEL_FILE", "m/q.gguf"), ("PARALLEL", "4")])).is_ok(), "a value of its kind");
    }

    /// `{model}` is a place of the library under the root the scout exports, a path from `/` as it is — quoted as one word —, a place
    /// the start wrote under the root already as such, without a last `/`; by the rule of its folder, the folder two steps above the
    /// file picked. No model where the head names one is refused in words.
    #[test]
    fn the_model_is_a_place_of_the_library_or_a_path_from_the_root() {
        let line = line_of(SAMPLE);
        let head = "bash $HOME/run_sample.sh \"$PORT\" --host 127.0.0.1 ";
        let model = |value: &str| {
            let said = line.command(&config(&[("MODEL_FILE", value)])).unwrap();
            said.trim_start_matches(head).trim_end_matches(" --context 32768").to_string()
        };
        assert_eq!(model("/srv/my models/q.gguf"), "'/srv/my models/q.gguf'", "a path from the root: one word");
        assert_eq!(model("/srv/models/p/"), "/srv/models/p", "no last /");
        assert_eq!(model(&format!("{MODELS_ROOT}a b/x")), format!("{ROOT}'a b/x'"), "a place the start wrote under the root");
        assert_eq!(model("a'b/c/d"), format!("{ROOT}'a'\"'\"'b/c/d'"), "a quote in it is quoted");
        let refused = line.command(&config(&[])).unwrap_err();
        assert_eq!(refused.message, "MODEL_FILE is required for a sample cell: its start line names the model ({model})");
        let entry = line_of(ENTRY);
        assert_eq!(
            entry.command(&config(&[("MODEL_FILE", "M/openbmb/Q4_K_M/m-Q4_K_M.gguf")])).unwrap(),
            format!("bash $HOME/run_entry.sh \"$PORT\" {ROOT}M/openbmb"),
            "the folder two steps above the file picked"
        );
        let shallow = entry.command(&config(&[("MODEL_FILE", "m/model.gguf")])).unwrap_err().message;
        assert!(shallow.contains("laid out as <model>/<author>/<variant>/<file>"), "negative: no folder above it: {shallow}");
    }

    /// The words the shell hands the engine are the cell's own, whatever they hold: a port and a library the scout exports, a place
    /// with a quote and a space in it, a name with a quote, the operator's words split as the operator quoted them.
    #[test]
    fn the_shell_hands_the_engine_the_words_the_cell_said() {
        let line = line_of(ECHO);
        let cell = config(&[("MODEL_FILE", "a'b c/d"), ("ALIAS", "it's"), ("EXTRA_ARGS", "--x 'y z'")]);
        let said = said_by_shell(&line.command(&cell).unwrap(), &[("PORT", "7"), ("LLAMA_MODELS_DIR", "/srv/lib x")]);
        assert_eq!(said, "<7><127.0.0.1></srv/lib x/a'b c/d><it's><--x><y z>");
        let bare = said_by_shell(&line.command(&config(&[("MODEL_FILE", "/m")])).unwrap(), &[("PORT", "7")]);
        assert_eq!(bare, "<7><127.0.0.1></m>", "negative: no name and no words of the operator, no words at all for them");
    }

    /// The variables of the start are filled for the double quotes they are exported in: the caravan's port, the folder of the
    /// version and the library as the scout exports them, a file of the cell's under the root. A variable whose hole has no value
    /// is not exported; a value of the cell's that the shell would read in double quotes is refused.
    #[test]
    fn the_variables_of_the_start_are_filled_for_their_double_quotes() {
        let line = line_of(SAMPLE);
        let env = line.env(&config(&[("MODEL_FILE", "Qwen/a b/q.gguf")])).unwrap();
        let root = "${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}";
        let expected = [
            ("SAMPLE_LIB", "$CARAVAN_ENGINE_HOME/lib".to_string()),
            ("SAMPLE_MODEL", format!("{root}/Qwen/a b/q.gguf")),
            ("SAMPLE_PORT", "$PORT".to_string()),
        ];
        let expected: Vec<(String, String)> = expected.into_iter().map(|(name, value)| (name.to_string(), value)).collect();
        assert_eq!(env, expected, "the draft's variable is not exported: the cell names no draft");
        let script = format!(
            "{}; printf '%s|' \"$SAMPLE_LIB\" \"$SAMPLE_MODEL\" \"$SAMPLE_PORT\"",
            LaunchScript::export_lines(&env).join("; ")
        );
        let shell = said_by_shell(&script, &[("CARAVAN_ENGINE_HOME", "/v"), ("PORT", "7"), ("LLAMA_MODELS_DIR", "/lib")]);
        assert_eq!(shell, "/v/lib|/lib/Qwen/a b/q.gguf|7|");
        let dollar = line.env(&config(&[("MODEL_FILE", "m"), ("SPEC_DRAFT_MODEL_FILE", "/d/$(id)")])).unwrap_err().message;
        assert!(dollar.starts_with("SPEC_DRAFT_MODEL_FILE stands in a variable of the start"), "{dollar}");
        assert_eq!(line_of(ENTRY).env(&config(&[])).unwrap(), Vec::new(), "negative: a line of no variables exports none");
    }

    /// What the registry's row says of a line (`RowJson`): the fields it names in its order, each once — its holes' and its groups'
    /// switches —, whether it takes the operator's words, and the caravan's holes it reads.
    #[test]
    fn the_row_says_the_fields_of_the_line_and_whether_it_takes_the_operator_s_words() {
        let line = line_of(SAMPLE);
        assert_eq!(
            line.texts().json(),
            json!({"fields": ["CTX_SIZE", "KV_CACHE_DTYPE", "PARALLEL", "SPEC_DRAFT_MODEL_FILE", "ENABLE_JINJA"], "extra": true})
        );
        assert!(line.texts().reads(CaravanHole::Home) && line.needs_model());
        let entry = line_of(ENTRY);
        assert_eq!(entry.texts().json(), json!({"fields": [], "extra": false}), "negative: no field, no words of the operator");
        assert!(!entry.texts().reads(CaravanHole::Home), "negative: a line of no {{home}}");
        let unpicked = line_of(&ECHO.replace("{model}\"\n", "\"\n\n[[start.args]]\nwords = [\"{model}\"]\n"));
        assert!(!unpicked.needs_model(), "negative: a model in a group is the line's to leave out");
    }

    /// The files a scout brings are the line's: the model's field by the rule of its folder, a file the cell names, and a file the
    /// line names by its hole's word where the cell names none. The window is the one the line passes: its field's value, the word
    /// of its hole, the trained window for 0 — and none for a line that passes none.
    #[test]
    fn the_files_a_scout_brings_and_the_window_asked_are_the_line_s() {
        let line = line_of(SAMPLE);
        let pairs = |list: &[(&str, &str)]| {
            list.iter().map(|(field, value)| ((*field).to_string(), (*value).to_string())).collect::<Vec<_>>()
        };
        assert_eq!(line.files(&config(&[("MODEL_FILE", "q/a/Q4/q.gguf")])), pairs(&[("MODEL_FILE", "q/a/Q4/q.gguf")]));
        let both = config(&[("MODEL_FILE", "q/a/Q4/q.gguf"), ("SPEC_DRAFT_MODEL_FILE", "q/a/Q4/mtp.gguf")]);
        assert_eq!(line.files(&both), pairs(&[("MODEL_FILE", "q/a/Q4/q.gguf"), ("SPEC_DRAFT_MODEL_FILE", "q/a/Q4/mtp.gguf")]));
        let entry = line_of(ENTRY);
        assert_eq!(
            entry.files(&config(&[("MODEL_FILE", "M/a/Q4/m.gguf")])),
            pairs(&[("MODEL_FILE", "M/a")]),
            "the folder it starts"
        );
        assert_eq!(
            entry.files(&config(&[("MODEL_FILE", "m.gguf")])),
            Vec::new(),
            "negative: no folder told: the start refuses it"
        );
        let drafted = line_of(&SAMPLE.replace("{SPEC_DRAFT_MODEL_FILE}\"]", "{SPEC_DRAFT_MODEL_FILE=d/mtp.gguf}\"]"));
        assert_eq!(drafted.files(&config(&[])), pairs(&[("SPEC_DRAFT_MODEL_FILE", "d/mtp.gguf")]), "the hole's word, a file too");
        let window = |pairs: &[(&str, &str)]| line.window(&config(pairs), Some(262_144));
        assert_eq!(window(&[]), Some(32768), "the hole's word for a field the cell lacks");
        assert_eq!(window(&[("CTX_SIZE", "")]), Some(262_144), "the word for an empty one, 0: the trained window");
        assert_eq!(window(&[("CTX_SIZE", "8192")]), Some(8192));
        assert_eq!(entry.window(&config(&[("CTX_SIZE", "8192")]), Some(9)), None, "negative: a field the line does not pass");
        let named =
            line_of(&SAMPLE.replace("[\"--context\", \"{CTX_SIZE=32768|0}\"]", "[\"--context\", \"{CTX_SIZE}\", \"{name}\"]"));
        assert_eq!(named.window(&config(&[("CTX_SIZE", "8192"), ("ALIAS", "a")]), Some(9)), Some(8192), "its group stands");
        assert_eq!(
            named.window(&config(&[("CTX_SIZE", "8192")]), Some(9)),
            None,
            "negative: its group leaves the line with no name"
        );
    }

    /// A model of a closed set (`models.choices`, the engines of the voice clone): its field's hole is a word of the set, never a path,
    /// in the spelling passed in a text field whatever case the cell wrote; an empty field is the set's first; and a start never lacks one.
    #[test]
    fn a_model_of_a_closed_set_is_a_word_of_the_set_and_never_missing() {
        let line = line_of(
            "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"TTS_ENGINE\"\nchoices = [\"xtts\", \"cosyvoice\", \"f5\"]\n\n\
             [start]\ncommand = \"bash $HOME/run_tts.sh {port} {TTS_ENGINE}\"\n",
        );
        let said = |pairs: &[(&str, &str)]| line.command(&config(pairs)).unwrap();
        assert_eq!(said(&[]), "bash $HOME/run_tts.sh \"$PORT\" xtts", "no engine named: the set's first");
        assert_eq!(said(&[("TTS_ENGINE", "  ")]), "bash $HOME/run_tts.sh \"$PORT\" xtts", "an empty engine is no engine");
        assert_eq!(said(&[("TTS_ENGINE", "CosyVoice")]), "bash $HOME/run_tts.sh \"$PORT\" cosyvoice", "in any case");
        assert_eq!(said(&[("TTS_ENGINE", " f5 ")]), "bash $HOME/run_tts.sh \"$PORT\" f5", "spaces around it");
        assert!(!line.needs_model(), "a start never lacks it");
        let refused = line.command(&config(&[("TTS_ENGINE", "bark")])).unwrap_err().message;
        assert_eq!(refused, "TTS_ENGINE must be one of xtts, cosyvoice, f5, not 'bark'", "negative: an engine of no set");
    }
}
