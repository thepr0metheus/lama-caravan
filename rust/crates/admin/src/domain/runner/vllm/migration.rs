//! Field line frozen for #651 migration (2026-12-14, 0bc5ae062).
use super::*;
use crate::domain::build_fields::Field;

impl VllmRunner {
    pub(super) fn before_command(&self, config: &BuildFields) -> Result<String, AppError> {
        Self::check_shapes(config)?;
        let read = Self::read_as_line(config);
        let mut parts = vec![Self::service_words(config)];
        for (field, flag) in Self::FLAGS {
            let said = read.word_named(field);
            if !said.is_empty() {
                parts.extend([flag.to_string(), said]);
            }
        }
        // A model that ships its own Python code is refused by vLLM without this flag. Off unless the operator said so: it runs the model authors' code on the machine.
        if Flag::yes(read.get_named(Self::TRUST)) {
            parts.push("--trust-remote-code".to_string());
        }
        let extra = crate::config::shell::ShellSplit::split(&config.word(Field::EXTRA_ARGS)).map_err(AppError::new)?;
        parts.extend(extra.iter().map(|word| ShellWord::quote(word)));
        Ok(parts.join(" "))
    }
}
