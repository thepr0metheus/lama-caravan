//! What only the program holds a package to, past the format's shape: a format of one weight file the library cannot walk for, a closed
//! set of values for no model field, the rule /params holds an owner's argument carrier to, a config field carried by two meanings, voices
//! of a way of talking the engine does not have, a pattern that does not compile, the memory a launcher keeps and the rule a start is
//! weighed by — with the share of a card a parameter's field takes and the fields of the meanings a rule reads —, how a package picks
//! its cards, an install step that asks for root, and the start line (start_rules.rs). The guard holds the shape only: these rules live
//! here once, and the program's tests read every package of the catalog through them.

use super::start_rules::StartRules;
use super::start_text::{Hole, StartText};
use super::{PackageRefusal, Why};
use regex::Regex;
use rules::{AliasRole, PinForms, WeightFormats};
use toml::{Table, Value as Toml};

/// One package's table, with the meanings of /params at hand.
pub(super) struct PackageChecks<'a> {
    pub(super) doc: &'a Table,
}

impl PackageChecks<'_> {
    /// Each rule in turn; the first one broken refuses the package.
    pub(super) fn run(&self) -> Result<(), PackageRefusal> {
        self.formats()?;
        self.model_choices()?;
        self.model_table()?;
        self.field_help()?;
        self.talk()?;
        self.ram()?;
        self.memory()?;
        self.cards()?;
        self.install()?;
        self.start()
    }

    fn table(&self, path: &[&str]) -> Option<&Table> {
        path.iter().try_fold(self.doc, |table, name| table.get(*name).and_then(Toml::as_table))
    }

    fn words(table: &Table, name: &str) -> Vec<String> {
        table.get(name).and_then(Toml::as_array).into_iter().flatten().filter_map(Toml::as_str).map(str::to_string).collect()
    }

    /// The formats of one weight file the engine reads (`models.formats`, #435): the library walks for each word with a dot before it and
    /// reads a file's name in any case, so a word is an ending in small letters and digits, without its dot — or `*`, any file. A word of
    /// another form names no file a walk finds: the engine's models would lie in the library unseen, and nothing would say why.
    fn formats(&self) -> Result<(), PackageRefusal> {
        let Some(models) = self.table(&["models"]) else { return Ok(()) };
        let ending = |word: &str| word.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit());
        let words = Self::words(models, "formats");
        let wrong = words.iter().enumerate().find(|(_, word)| word.as_str() != WeightFormats::ANY && !ending(word));
        match wrong {
            Some((at, word)) => Err(PackageRefusal::at(
                format!("models.formats[{}]", at + 1),
                Why::Form,
                format!("{word}: an ending in small letters and digits, without its dot"),
            )),
            None => Ok(()),
        }
    }

    /// A closed set of values (`models.choices`) is said of the model's field: a package that names no field says it of nothing.
    fn model_choices(&self) -> Result<(), PackageRefusal> {
        let Some(models) = self.table(&["models"]) else { return Ok(()) };
        if models.contains_key("choices") && !models.contains_key("model_field") {
            return Err(PackageRefusal::at(
                "models.model_field",
                Why::Required,
                "models.choices are the values of the model's field, and the package names none",
            ));
        }
        Ok(())
    }

    /// A model table has a carrier field, and the package hands the same file to its cell.
    fn model_table(&self) -> Result<(), PackageRefusal> {
        let Some(models) = self.table(&["models"]) else { return Ok(()) };
        let Some(table) = models.get("table").and_then(Toml::as_str) else { return Ok(()) };
        if !models.contains_key("model_field") {
            return Err(PackageRefusal::at("models.model_field", Why::Required, "models.table supplies values for this field"));
        }
        if !self.table(&["assets"]).is_some_and(|assets| Self::words(assets, "files").iter().any(|file| file == table)) {
            return Err(PackageRefusal::at("models.table", Why::Asset, format!("{table} must be listed in assets.files")));
        }
        Ok(())
    }

    /// A package can explain only a field it uses. Legacy launchers can name a field by a hole in their arguments.
    fn field_help(&self) -> Result<(), PackageRefusal> {
        let Some(help) = self.table(&["words", "fields"]) else { return Ok(()) };
        let mut fields = StartRules::declared_fields(self.doc);
        if let Some(launcher) = self.table(&["launcher"]) {
            let args = launcher.get("args").and_then(Toml::as_array).into_iter().flatten();
            for arg in args.filter_map(Toml::as_str) {
                // absent-ok: legacy arguments that have no readable field hole make no declaration.
                fields.extend(StartText::value(arg).into_iter().flatten().filter_map(|hole| match hole {
                    Hole::Field(field, _) => Some(field),
                    Hole::Caravan(_) => None,
                }));
            }
        }
        if let Some(field) = help.keys().find(|field| !fields.contains(&field.as_str())) {
            return Err(PackageRefusal::at(
                format!("words.fields.{field}"),
                Why::FieldOwner,
                "say help for a field named in models.model_field, models.model_files, start.fields, start.switches, launcher.args or page.field",
            ));
        }
        Ok(())
    }

    /// Voices of a mode the engine does not talk in would be offered for a talk that never comes; noise that is no pattern would be read
    /// as no noise at all (`TalkMode::words` skips a pattern that does not compile).
    fn talk(&self) -> Result<(), PackageRefusal> {
        let Some(talk) = self.table(&["talk"]) else { return Ok(()) };
        let modes = Self::words(talk, "modes");
        if let Some(stray) =
            talk.get("voices").and_then(Toml::as_table).and_then(|voices| voices.keys().find(|mode| !modes.contains(*mode)))
        {
            return Err(PackageRefusal::at(
                format!("talk.voices.{stray}"),
                Why::Voices,
                format!("the engine talks in {}", modes.join(", ")),
            ));
        }
        if let Some(noise) = talk.get("text_noise").and_then(Toml::as_str) {
            Regex::new(noise).map_err(|error| PackageRefusal::at("talk.text_noise", Why::Pattern, error.to_string()))?;
        }
        Ok(())
    }

    /// Check RAM rules.
    fn ram(&self) -> Result<(), PackageRefusal> {
        let Some(ram) = self.table(&["launcher", "ram"]) else { return Ok(()) };
        let takes_free = ram.get("keeps").and_then(Toml::as_str) == Some("free-less");
        match (takes_free, ram.contains_key("reserve_mib")) {
            (true, false) => Err(PackageRefusal::at(
                "launcher.ram.reserve_mib",
                Why::Ram,
                "a server that takes the free memory says what it leaves the system",
            )),
            (false, true) => Err(PackageRefusal::at(
                "launcher.ram.reserve_mib",
                Why::Ram,
                "only a server that takes the free memory leaves a reserve",
            )),
            _ => Ok(()),
        }
    }

    /// A fixed rule says its figure, and only a rule that takes what is free its floor and its reserve (#410), only one that takes a
    /// share of the card its share (#411). GGUF and measured rules supply their own RAM accounting; RAM that keeps what the field of
    /// `cpu-offload` says needs a field of that meaning to read (#411).
    fn memory(&self) -> Result<(), PackageRefusal> {
        let Some(memory) = self.table(&["memory"]) else { return Ok(()) };
        let rule = memory.get("rule").and_then(Toml::as_str);
        let llama = self.table(&["cell"]).and_then(|cell| cell.get("llama_config")).and_then(Toml::as_bool) == Some(true);
        if llama && rule.is_some_and(|rule| rule != "gguf") {
            return Err(PackageRefusal::at("memory.rule", Why::Excludes, "cell.llama_config supplies the gguf rule"));
        }
        let fixed = rule == Some("fixed");
        match (fixed, memory.contains_key("fixed_mib")) {
            (true, false) => return Err(PackageRefusal::at("memory.fixed_mib", Why::Memory, "a fixed rule says its figure")),
            (false, true) => return Err(PackageRefusal::at("memory.fixed_mib", Why::Memory, "only a fixed rule has a figure")),
            _ => {}
        }
        if let Some(figure) = ["floor_mib", "reserve_mib"].into_iter().find(|figure| memory.contains_key(*figure))
            && rule != Some("free")
        {
            return Err(PackageRefusal::at(
                format!("memory.{figure}"),
                Why::Memory,
                "only a rule that takes what is free on the card has it",
            ));
        }
        self.share(memory, rule == Some("share"))?;
        let ram = memory.get("ram").and_then(Toml::as_str);
        if ram.is_some() && (llama || matches!(rule, Some("gguf" | "measure"))) {
            return Err(PackageRefusal::at("memory.ram", Why::Excludes, "the memory rule supplies its own RAM accounting"));
        }
        match (ram == Some("free-less"), memory.contains_key("ram_reserve_mib")) {
            (true, false) => {
                Err(PackageRefusal::at("memory.ram_reserve_mib", Why::Ram, "free-less says what it leaves the system"))
            }
            (false, true) => Err(PackageRefusal::at("memory.ram_reserve_mib", Why::Ram, "only free-less leaves a reserve")),
            _ => Ok(()),
        }
    }

    /// A rule that takes a share of each card says its share, and only such a rule has one (#411). The share stands for the field of
    /// `gpu-memory` where a start says none, so it is one that field takes: the bounds of that role (`contract/alias_roles.json`).
    fn share(&self, memory: &Table, sharing: bool) -> Result<(), PackageRefusal> {
        let place = "memory.share";
        let share = match (memory.get("share"), sharing) {
            (None, false) => return Ok(()),
            (None, true) => {
                return Err(PackageRefusal::at(place, Why::Memory, "a rule that takes a share of the card says its share"));
            }
            (Some(_), false) => {
                return Err(PackageRefusal::at(place, Why::Memory, "only a rule that takes a share of the card has one"));
            }
            (Some(share), true) => share,
        };
        let role = AliasRole::GpuMemory;
        let meaning = role.id();
        let rules::AliasRoleTemplate::Number { min, max, .. } = rules::AliasRoleTable::get().spec(role).template else {
            return Err(PackageRefusal::at(place, Why::Table, "gpu-memory requires a numeric role"));
        };
        let number = share.as_float().or_else(|| share.as_integer().map(|whole| whole as f64));
        let number = number.ok_or_else(|| PackageRefusal::at(place, Why::Type, "a number"))?;
        if (min..=max).contains(&number) {
            return Ok(());
        }
        Err(PackageRefusal::at(place, Why::Range, format!("{number} is no share the field of {meaning} takes: {min} to {max}")))
    }

    /// Placement fields cannot double as user settings.
    fn cards(&self) -> Result<(), PackageRefusal> {
        let Some(devices) = self.table(&["devices"]) else { return Ok(()) };
        let cards_by = devices.get("cards_by").and_then(Toml::as_str);
        let by_parallel = cards_by.and_then(AliasRole::from_id) == Some(AliasRole::TensorParallel);
        match (cards_by, devices.get("cards_field").and_then(Toml::as_str)) {
            (None, None) => Ok(()),
            (Some(_), None) if by_parallel => Ok(()),
            (Some(_), Some(_)) if by_parallel => Err(PackageRefusal::at(
                "devices.cards_field",
                Why::Excludes,
                "cards counted by tensor-parallel are named in no field",
            )),
            (Some(_), Some(_)) => Ok(()),
            (said, _) => {
                let missing = if said.is_some() { "cards_field" } else { "cards_by" };
                Err(PackageRefusal::at(
                    format!("devices.{missing}"),
                    Why::Required,
                    "the cards of a start are named by both: how, and in which field",
                ))
            }
        }
    }

    /// The scout installs an engine as its own user, without root (#222); what needs root is the system part, which the owner of the
    /// machine installs: `[needs]`.
    fn install(&self) -> Result<(), PackageRefusal> {
        let steps = self.doc.get("install").and_then(Toml::as_array).into_iter().flatten();
        for (at, step) in steps.enumerate() {
            let place = format!("install[{}].run", at + 1);
            let run = step.get("run").and_then(Toml::as_str).ok_or_else(|| PackageRefusal::at(&place, Why::Required, ""))?;
            if PinForms::asks_root(run) {
                return Err(PackageRefusal::at(place, Why::Install, "root: the system part is the owner's, in [needs]"));
            }
        }
        Ok(())
    }

    /// The start line, held to its rules (start_rules.rs): a package that says none has none to hold.
    fn start(&self) -> Result<(), PackageRefusal> {
        StartRules::of(self.doc).map_or(Ok(()), |rules| rules.run())
    }
}
