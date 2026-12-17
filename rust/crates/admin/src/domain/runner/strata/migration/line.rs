//! The line of a Strata start on its fields (`command_with`, transitional: #651 step 5 takes the fields away), and what the line of a
//! start on values keeps of it (`on_values`, #651 step 4): the family of a `.strata` build and the draft layer of a Flash-Next pack, the
//! name the server answers by, the checks a start of each meets before it runs, and the word its own words follow. Strata DeepSeek's
//! line ends as this one does (`finish_line`).
use super::qwen4::{Loop, Qwen4Build, Qwen4Builds};
use super::{AppError, BuildFields, PyRepr, RunnerRow, ShellWord, StrataRunner, VramReserve};
use crate::domain::aliases::BuildRoles;
use crate::domain::build_fields::Field;
use rules::{AliasRole, CacheRam};

impl StrataRunner {
    /// The word the launcher takes the own words after: what follows it is handed to Strata's server as it is.
    pub(in crate::domain::runner) const OWN_MARK: &'static str = "--";

    /// The `run_strata.sh` line of a build on its fields: a Flash-Next pack's, with the window the model was trained for, which an
    /// empty context field asks for; or a Qwen4-35B-A3B build's (#546), with its own. The line of a build on values is its service part
    /// (`service`) around the commands of its aliases (#651 step 4).
    /// The line of before for migration and the frozen contract.
    pub fn command_with(&self, config: &BuildFields, trained: Option<i64>) -> Result<String, AppError> {
        let config = &BuildRoles::before(&self.row, config);
        let mut parts = vec![Self::launcher(&Self::path(&Self::model(config)?))];
        match self.build(config)? {
            Some(build) => parts.extend(self.build_words(config, build)?),
            None => parts.extend(self.pack_words(config, trained)?),
        }
        Self::finish_line(parts, &self.row, config)
    }

    /// The model the build names, which no start of Strata goes without.
    pub(super) fn model(config: &BuildFields) -> Result<String, AppError> {
        let model = config.word(Field::MODEL_FILE);
        if model.is_empty() {
            return Err(AppError::new("MODEL_FILE is required for a Strata cell"));
        }
        Ok(model)
    }

    /// What a start of a Qwen4-35B-A3B build refuses before it runs, on its fields and on its values alike: a draft layer and a VRAM
    /// reserve, which the caravan hands its program none of yet.
    pub(super) fn build_refusals(&self, config: &BuildFields, build: &Qwen4Build) -> Result<(), AppError> {
        if !config.word(Field::SPEC_DRAFT_MODEL_FILE).is_empty() {
            return Err(AppError::new(format!(
                "{} takes no draft layer in the caravan yet: clear SPEC_DRAFT_MODEL_FILE",
                build.label
            )));
        }
        let roles = BuildRoles::of(&self.row, config);
        if VramReserve::mib(&roles)? != 0 {
            let field = roles.said_as(AliasRole::VramReserve);
            return Err(AppError::new(format!("{} takes no VRAM reserve in the caravan yet: clear {field}", build.label)));
        }
        Ok(())
    }

    /// Build arguments (`--family`, window, KV type, and optional Loop), after the build's refusals (`build_refusals`).
    fn build_words(&self, config: &BuildFields, build: &Qwen4Build) -> Result<Vec<String>, AppError> {
        self.build_refusals(config, build)?;
        let roles = BuildRoles::of(&self.row, config);
        let window = self.build_window(config, build)?;
        let mut words = vec![
            "--family".to_string(),
            Qwen4Builds::FAMILY.to_string(),
            "--context".to_string(),
            window.to_string(),
            "--kv".to_string(),
            self.choice(&roles, AliasRole::KvCache)?,
        ];
        if Loop::asked(&roles).is_some() {
            words.extend(Loop::WORDS.map(str::to_string));
        }
        Ok(words)
    }

    /// What a start of a Flash-Next pack refuses before it runs, on its fields and on its values alike (#530): Loop, which its engine has
    /// none of.
    pub(super) fn pack_refusals(&self, config: &BuildFields) -> Result<(), AppError> {
        match Loop::asked(&BuildRoles::of(&self.row, config)) {
            Some(field) => Err(Loop::refused_at(&Self::base_name(config), &field)),
            None => Ok(()),
        }
    }

    /// A Flash-Next pack's draft layer, where the build names one: `--mtp` and its place.
    pub(super) fn draft_words(config: &BuildFields) -> Vec<String> {
        let draft = config.word(Field::SPEC_DRAFT_MODEL_FILE);
        if draft.is_empty() { Vec::new() } else { vec!["--mtp".to_string(), Self::path(&draft)] }
    }

    /// A Flash-Next pack's words in the line: its draft layer, the window, the K/V type, the draft's vocabulary and the reserve, after
    /// the pack's refusals (`pack_refusals`).
    fn pack_words(&self, config: &BuildFields, trained: Option<i64>) -> Result<Vec<String>, AppError> {
        self.pack_refusals(config)?;
        let roles = BuildRoles::of(&self.row, config);
        let mut parts = Self::draft_words(config);
        if let Some(window) = roles.window(trained)? {
            parts.extend(["--context".to_string(), window.to_string()]);
        }
        parts.extend([
            "--kv".to_string(),
            self.choice(&roles, AliasRole::KvCache)?,
            "--draft-vocab".to_string(),
            self.choice(&roles, AliasRole::DraftLanguage)?,
        ]);
        let reserve = VramReserve::mib(&roles)?;
        if reserve != 0 {
            parts.extend(["--vram-reserve-mib".to_string(), reserve.to_string()]);
        }
        Ok(parts)
    }

    /// The word of a role of a closed set, the one its row's carrier offers the form: empty is the first value, anything outside the
    /// set refused. A row that carries no set of the role refuses the start by its package: no value is made up for it.
    pub(super) fn choice(&self, roles: &BuildRoles, role: AliasRole) -> Result<String, AppError> {
        let field = roles.said_as(role);
        let allowed = roles.choices(role);
        let Some(first) = allowed.first() else {
            return Err(AppError::new(format!(
                "{field}: the package {} names no values of it (engines/{}/engine.toml, legacy field mapping)",
                self.row.id, self.row.id
            )));
        };
        // absent-ok: a role the build gives no word takes the first value of its set, as an empty field does.
        let raw = roles.word(role).unwrap_or_default().to_lowercase();
        if raw.is_empty() {
            return Ok((*first).to_string());
        }
        if !allowed.contains(&raw.as_str()) {
            return Err(AppError::new(format!("{field} must be one of {}, not {}", allowed.join(", "), PyRepr::of(&raw))));
        }
        Ok(raw)
    }

    /// The name the server answers by at the entry: the build's model name, else its alias; none where it says neither.
    pub(in crate::domain::runner) fn name_words(config: &BuildFields) -> Vec<String> {
        let said = config.word(Field::MODEL_NAME);
        let name = if said.is_empty() { config.word(Field::ALIAS) } else { said };
        if name.is_empty() { Vec::new() } else { vec!["--name".to_string(), ShellWord::quote(&name)] }
    }

    /// The conversation cache the build asks of the engine of `row`, MiB: none where it asks none (the engine's own), 0 for no cache.
    /// No limit (-1) and a word that is no number are refused: Strata takes neither.
    pub(in crate::domain::runner) fn conversation_cache(row: &RunnerRow, config: &BuildFields) -> Result<Option<u32>, AppError> {
        let roles = BuildRoles::of(row, config);
        match CacheRam::of(&roles.words()) {
            CacheRam::Unasked => Ok(None),
            CacheRam::Mib(mib) => Ok(Some(mib)),
            CacheRam::Unlimited | CacheRam::Unread => Err(AppError::new(format!(
                "{} must be 0..{} MiB for Strata (0 disables the conversation cache, -1 is unsupported)",
                roles.said_as(AliasRole::CacheRam),
                CacheRam::MOST_MIB
            ))),
        }
    }

    /// The end of a line on fields: the name, the conversation cache (zero disables it, none leaves the engine in charge), and the own
    /// words after `--`. `row` is the row of the engine the line starts.
    pub(in crate::domain::runner) fn finish_line(
        mut parts: Vec<String>,
        row: &RunnerRow,
        config: &BuildFields,
    ) -> Result<String, AppError> {
        parts.extend(Self::name_words(config));
        if let Some(mib) = Self::conversation_cache(row, config)? {
            parts.extend(["--conversation-cache-mib".into(), mib.to_string()]);
        }
        let extra = crate::config::shell::ShellSplit::split(&config.word(Field::EXTRA_ARGS)).map_err(AppError::new)?;
        if !extra.is_empty() {
            parts.push(Self::OWN_MARK.into());
        }
        parts.extend(extra.iter().map(|word| ShellWord::quote(word)));
        Ok(parts.join(" "))
    }
}
