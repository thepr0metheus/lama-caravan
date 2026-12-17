//! A package's sections, read into the registry's row: field for field, each under its own name (docs/engine-packages.md). What a
//! package does not say is the default row's (`RunnerRow::BASE`, `TalkSpec::NONE`), the one place a default lives.

use super::forever::Forever;
use super::{PackageRefusal, Why};
use crate::domain::runner::{
    CardsBy, FieldsLine, FolderRule, LauncherSpec, LiveSpec, MemoryPlan, ModelGive, PageSpec, RunnerRow, StartGroup, StartSpec,
    TalkSpec,
};
use toml::{Table, Value as Toml};

/// Words, each with a list of words: the voices of each way of talking (`TalkSpec::voices`).
type WordLists = &'static [(&'static str, &'static [&'static str])];

/// Words, each with a text: the variables of a start (`StartSpec::env`).
type Texts = &'static [(&'static str, &'static str)];

/// One table of a package, or its absence, as the row reads it. The format's check has held every value to its kind already: a value of
/// another kind here is this reader and the format's table apart, and it is refused as such, never read as nothing.
struct Part<'a> {
    at: String,
    table: Option<&'a Table>,
}

impl<'a> Part<'a> {
    /// The table `name` of `doc`, or its absence.
    fn of(doc: &'a Table, name: &str) -> Result<Self, PackageRefusal> {
        Self { at: String::new(), table: Some(doc) }.inner(name)
    }

    /// A table of this one, or its absence.
    fn inner(&self, name: &str) -> Result<Part<'a>, PackageRefusal> {
        let at = self.place(name);
        match self.get(name) {
            None => Ok(Part { at, table: None }),
            Some(Toml::Table(table)) => Ok(Part { at, table: Some(table) }),
            Some(_) => Err(PackageRefusal::at(at, Why::Type, "the reader takes a table here")),
        }
    }

    fn said(&self) -> bool {
        self.table.is_some()
    }

    fn place(&self, name: &str) -> String {
        if self.at.is_empty() { name.to_string() } else { format!("{}.{name}", self.at) }
    }

    fn get(&self, name: &str) -> Option<&'a Toml> {
        self.table.and_then(|table| table.get(name))
    }

    fn wrong(&self, name: &str, kind: &str) -> PackageRefusal {
        PackageRefusal::at(self.place(name), Why::Type, format!("the reader takes {kind} here"))
    }

    fn text(&self, name: &str) -> Result<Option<&'static str>, PackageRefusal> {
        self.get(name).map(|value| value.as_str().map(Forever::text).ok_or_else(|| self.wrong(name, "text"))).transpose()
    }

    fn words(&self, name: &str) -> Result<Option<&'static [&'static str]>, PackageRefusal> {
        let Some(value) = self.get(name) else { return Ok(None) };
        Self::word_list(value).map(Some).ok_or_else(|| self.wrong(name, "words"))
    }

    fn word_list(value: &Toml) -> Option<&'static [&'static str]> {
        let words: Option<Vec<&str>> = value.as_array()?.iter().map(Toml::as_str).collect();
        Some(Forever::words(&words?))
    }

    fn flag(&self, name: &str) -> Result<Option<bool>, PackageRefusal> {
        self.get(name).map(|value| value.as_bool().ok_or_else(|| self.wrong(name, "a switch"))).transpose()
    }

    fn whole(&self, name: &str) -> Result<Option<i64>, PackageRefusal> {
        self.get(name).map(|value| value.as_integer().ok_or_else(|| self.wrong(name, "a whole number"))).transpose()
    }

    fn map(&self, name: &str) -> Result<Option<&'a Table>, PackageRefusal> {
        self.get(name).map(|value| value.as_table().ok_or_else(|| self.wrong(name, "a table"))).transpose()
    }

    /// A field the format makes a package say where this table stands.
    fn needed<T>(&self, name: &str, said: Option<T>) -> Result<T, PackageRefusal> {
        said.ok_or_else(|| PackageRefusal::at(self.place(name), Why::Required, ""))
    }

    /// `2.31.0` as three numbers.
    fn version(&self, name: &str) -> Result<Option<(u32, u32, u32)>, PackageRefusal> {
        let Some(text) = self.text(name)? else { return Ok(None) };
        let numbers: Option<Vec<u32>> = text.split('.').map(|part| part.parse().ok()).collect();
        match numbers.as_deref() {
            Some([major, minor, patch]) => Ok(Some((*major, *minor, *patch))),
            _ => Err(self.wrong(name, "three numbers")),
        }
    }

    /// A map of words to numbers, in the package's order.
    fn numbers(&self, name: &str) -> Result<Option<&'static [(&'static str, f64)]>, PackageRefusal> {
        let Some(map) = self.map(name)? else { return Ok(None) };
        let mut pairs = Vec::new();
        for (key, value) in map {
            let number = match value {
                Toml::Integer(whole) => *whole as f64,
                Toml::Float(number) => *number,
                _ => return Err(self.wrong(name, "numbers")),
            };
            pairs.push((Forever::text(key), number));
        }
        Ok(Some(Forever::list(pairs)))
    }

    /// A map of words to lists of words, in the package's order.
    fn word_lists(&self, name: &str) -> Result<Option<WordLists>, PackageRefusal> {
        let Some(map) = self.map(name)? else { return Ok(None) };
        let pairs: Option<Vec<_>> = map.iter().map(|(key, value)| Some((Forever::text(key), Self::word_list(value)?))).collect();
        pairs.map(|pairs| Some(Forever::list(pairs))).ok_or_else(|| self.wrong(name, "lists of words"))
    }

    /// A map of words to texts, in the package's order.
    fn texts(&self, name: &str) -> Result<Option<Texts>, PackageRefusal> {
        let Some(map) = self.map(name)? else { return Ok(None) };
        let pairs: Option<Vec<_>> =
            map.iter().map(|(key, value)| Some((Forever::text(key), Forever::text(value.as_str()?)))).collect();
        pairs.map(|pairs| Some(Forever::list(pairs))).ok_or_else(|| self.wrong(name, "texts"))
    }

    /// A list of tables, each as a part of its own (`start.args[1]`); none said is none.
    fn tables(&self, name: &str) -> Result<Vec<Part<'a>>, PackageRefusal> {
        let Some(value) = self.get(name) else { return Ok(Vec::new()) };
        let items = value.as_array().ok_or_else(|| self.wrong(name, "a list of tables"))?;
        items
            .iter()
            .enumerate()
            .map(|(number, item)| {
                let at = format!("{}[{}]", self.place(name), number + 1);
                let table = item.as_table().ok_or_else(|| PackageRefusal::at(&at, Why::Type, "the reader takes a table here"))?;
                Ok(Part { at, table: Some(table) })
            })
            .collect()
    }
}

/// A package read into the registry's row.
pub(super) struct RowReading;

impl RowReading {
    /// The row `doc` describes, held to the format already.
    pub(super) fn of(doc: &Table, memory: MemoryPlan<'_>) -> Result<RunnerRow, PackageRefusal> {
        let mut row = RunnerRow::BASE;
        Self::identity(&mut row, &Part::of(doc, "engine")?, &Part::of(doc, "words")?)?;
        Self::models(&mut row, &Part::of(doc, "models")?)?;
        Self::serving(&mut row, &Part::of(doc, "server")?, &Part::of(doc, "devices")?)?;
        Self::cell(&mut row, &Part::of(doc, "cell")?)?;
        row.talk = Self::talk(&Part::of(doc, "talk")?)?;
        let live = Part::of(doc, "live")?;
        if live.said() {
            row.live = LiveSpec {
                path: live.needed("path", live.text("path")?)?,
                protocol: live.needed("protocol", live.text("protocol")?)?,
            };
        }
        let page = Part::of(doc, "page")?;
        if page.said() {
            row.page = PageSpec { field: page.needed("field", page.text("field")?)? };
        }
        row.memory = memory.keep(Forever::text);
        row.launcher = Self::launcher(&Part::of(doc, "launcher")?)?;
        row.start = Self::start(&Part::of(doc, "start")?)?;
        let fields = Part::of(doc, "memory")?;
        row.memory_fields = crate::domain::runner::memory_inputs::MemoryFields {
            reserve: fields.text("vram_reserve_field")?,
            share: fields.text("share_field")?,
            offload: fields.text("offload_field")?,
            parallel: Part::of(doc, "devices")?.text("tensor_parallel_field")?,
        };
        Ok(row)
    }

    fn identity(row: &mut RunnerRow, engine: &Part, words: &Part) -> Result<(), PackageRefusal> {
        row.id = engine.needed("id", engine.text("id")?)?;
        row.icon = engine.text("icon")?.unwrap_or(row.icon);
        row.label_key = words.text("label_key")?.unwrap_or(row.label_key);
        row.benefits_key = words.text("benefits_key")?.unwrap_or(row.benefits_key);
        row.minus_key = words.text("minus_key")?.unwrap_or(row.minus_key);
        row.needs_key = words.text("needs_key")?.unwrap_or(row.needs_key);
        row.note_key = words.text("note_key")?.unwrap_or(row.note_key);
        Ok(())
    }

    fn models(row: &mut RunnerRow, models: &Part) -> Result<(), PackageRefusal> {
        row.artifacts = models.words("artifacts")?.unwrap_or(row.artifacts);
        row.formats = models.words("formats")?.unwrap_or(row.formats);
        row.model_field = models.text("model_field")?.or(row.model_field);
        row.model_table = models.text("table")?.or(row.model_table);
        row.model_choices = models.words("choices")?.unwrap_or(row.model_choices);
        row.shared_picker = models.text("shared_picker")?.unwrap_or(row.shared_picker);
        row.model_files = models.words("model_files")?.unwrap_or(row.model_files);
        row.own_companions = models.words("own_companions")?.unwrap_or(row.own_companions);
        row.gguf_archs = models.words("gguf_archs")?.unwrap_or(row.gguf_archs);
        row.st_archs = models.words("st_archs")?.unwrap_or(row.st_archs);
        row.format_requirements = models.numbers("format_requirements")?.unwrap_or(row.format_requirements);
        row.give = Self::give(models)?.or(row.give);
        row.checkpoint_folders = models.words("checkpoint_folders")?.unwrap_or(row.checkpoint_folders);
        Ok(())
    }

    /// How the engine takes its model (`models.give`, #228): the word the format took, read into its way; none where the package does not
    /// say it. A word the format takes and the program reads into no way is the two apart, and refused as such.
    fn give(models: &Part) -> Result<Option<ModelGive>, PackageRefusal> {
        let Some(word) = models.text("give")? else { return Ok(None) };
        ModelGive::of(word)
            .map(Some)
            .ok_or_else(|| PackageRefusal::at(models.place("give"), Why::Choice, format!("the reader takes no {word}")))
    }

    fn serving(row: &mut RunnerRow, server: &Part, devices: &Part) -> Result<(), PackageRefusal> {
        row.health = server.text("health")?.unwrap_or(row.health);
        row.default_health_path = server.text("default_health_path")?.unwrap_or(row.default_health_path);
        row.api = server.text("api")?.unwrap_or(row.api);
        row.token_context = server.flag("token_context")?.unwrap_or(row.token_context);
        row.gpu_only = devices.flag("gpu_only")?.unwrap_or(row.gpu_only);
        row.cpu_only = devices.flag("cpu_only")?.unwrap_or(row.cpu_only);
        row.one_card = devices.flag("one_card")?.unwrap_or(row.one_card);
        row.auto_device = devices.flag("auto_device")?.unwrap_or(row.auto_device);
        row.cards_by = Self::cards_by(devices)?.or(row.cards_by);
        Ok(())
    }

    /// How the engine's cards are picked (`devices.cards_by`): named in `devices.cards_field` (#410), or counted by the field of its
    /// tensor parallel (#411); none where the package says neither. The checks held the word to its field: a word this reader does not
    /// read, a field alone, or a word with a field it does not take, is the two apart, and refused as such.
    fn cards_by(devices: &Part) -> Result<Option<CardsBy>, PackageRefusal> {
        let (by, field) = (devices.text("cards_by")?, devices.text("cards_field")?);
        let Some(word) = by else {
            return match field {
                None => Ok(None),
                Some(_) => Err(PackageRefusal::at(devices.place("cards_by"), Why::Required, "cards_field is said with cards_by")),
            };
        };
        CardsBy::of(word, field).map(Some).ok_or_else(|| {
            PackageRefusal::at(
                devices.place("cards_by"),
                Why::Choice,
                format!("the reader takes no {word} with cards_field {field:?}"),
            )
        })
    }

    fn cell(row: &mut RunnerRow, cell: &Part) -> Result<(), PackageRefusal> {
        row.command_path = cell.flag("command_path")?.unwrap_or(row.command_path);
        row.llama_config = cell.flag("llama_config")?.unwrap_or(row.llama_config);
        row.free_form_command = cell.flag("free_form_command")?.unwrap_or(row.free_form_command);
        row.needs_models_dir = cell.flag("needs_models_dir")?.unwrap_or(row.needs_models_dir);
        row.editor_tab = cell.flag("editor_tab")?.unwrap_or(row.editor_tab);
        row.engine_cell = cell.flag("engine_cell")?.unwrap_or(row.engine_cell);
        row.work_folder = cell.flag("work_folder")?.unwrap_or(row.work_folder);
        row.min_scout = cell.version("min_scout")?.or(row.min_scout);
        Ok(())
    }

    /// Every field of `TalkSpec` named, none taken by `..`: a field added to it is a field this reader must read, or it does not compile.
    fn talk(talk: &Part) -> Result<TalkSpec, PackageRefusal> {
        let none = TalkSpec::NONE;
        if !talk.said() {
            return Ok(none);
        }
        Ok(TalkSpec {
            modes: talk.needed("modes", talk.words("modes")?)?,
            system: talk.text("system")?.unwrap_or(none.system),
            voices: talk.word_lists("voices")?.unwrap_or(none.voices),
            voice_field: talk.text("voice_field")?.unwrap_or(none.voice_field),
            turns: talk.whole("turns")?.unwrap_or(none.turns),
            answer_cue: talk.text("answer_cue")?.unwrap_or(none.answer_cue),
            text_noise: talk.text("text_noise")?.unwrap_or(none.text_noise),
            voices_path: talk.text("voices_path")?.unwrap_or(none.voices_path),
            clone: talk.flag("clone")?.unwrap_or(none.clone),
        })
    }

    /// A launcher's line, when the package has one. A launcher with no arguments is given the port alone.
    fn launcher(launcher: &Part) -> Result<Option<LauncherSpec>, PackageRefusal> {
        if !launcher.said() {
            return Ok(None);
        }
        Ok(Some(LauncherSpec {
            launcher: launcher.needed("launcher", launcher.text("launcher")?)?,
            args: launcher.words("args")?.unwrap_or(&[]),
            folder_rule: launcher.needed("folder_rule", launcher.text("folder_rule")?)?,
            display_name: launcher.needed("display_name", launcher.text("display_name")?)?,
        }))
    }

    /// The start line, when the package says one (`[start]`, #397): its head, its groups in its order, its variables and what `{model}`
    /// is for a picked file — the file itself (`picked`), where the package says no rule. Every field of `StartSpec` and `StartGroup` is
    /// named, none taken by `..`. The line's one reader (#398) builds the line from it.
    fn start(start: &Part) -> Result<Option<StartSpec>, PackageRefusal> {
        if !start.said() {
            return Ok(None);
        }
        let folder_rule = match start.text("folder_rule")? {
            None => FolderRule::Picked,
            Some(word) => FolderRule::of(word).ok_or_else(|| {
                PackageRefusal::at(start.place("folder_rule"), Why::Choice, format!("the reader takes no {word}"))
            })?,
        };
        // The line of a build still on its fields (#651 step 3), where the head takes the commands of aliases: a head and its groups.
        let on_fields = start.inner("fields_line")?;
        let fields_line = if on_fields.said() {
            Some(FieldsLine {
                command: on_fields.needed("command", on_fields.text("command")?)?,
                args: Self::groups(&on_fields)?,
            })
        } else {
            None
        };
        Ok(Some(StartSpec {
            fields: start.words("fields")?.unwrap_or(&[]),
            command: start.needed("command", start.text("command")?)?,
            display_name: start.text("display_name")?,
            args: Self::groups(start)?,
            env: start.texts("env")?.unwrap_or(&[]),
            folder_rule,
            fields_line,
        }))
    }

    /// The groups of words of a line (`[[start.args]]`, `[[start.fields_line.args]]`), in its order.
    fn groups(line: &Part) -> Result<&'static [StartGroup], PackageRefusal> {
        let groups = line
            .tables("args")?
            .iter()
            .map(|group| {
                Ok(StartGroup {
                    words: group.needed("words", group.words("words")?)?,
                    unless: group.words("unless")?.unwrap_or(&[]),
                    when: group.text("when")?,
                })
            })
            .collect::<Result<Vec<_>, PackageRefusal>>()?;
        Ok(Forever::list(groups))
    }
}
