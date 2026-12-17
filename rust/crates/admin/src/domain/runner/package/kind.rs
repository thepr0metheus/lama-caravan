//! How a field of a package is written: its kind, as the format's table names it, and the form a text of that kind must have.
//! The guard (scripts/check_engine_packages.py) holds the same forms; the cases of contract/engine_package.json hold the two alike.
//! The pins' forms and a release are the scout's too, which installs what a package says (#222): they live in `rules::engine_install`.

use crate::domain::engine_catalog::EngineCatalog;
use rules::{EngineFolder, PinForms, Release};

/// The kind of a field, as `type` in the format's table names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// One line of words, for a person.
    Text,
    /// One word: no space, no control.
    Word,
    /// A list of words.
    Words,
    /// A path of the server's, from `/`.
    Path,
    /// `true` or `false`.
    Boolean,
    /// A whole number.
    Integer,
    /// A number, whole or not.
    Number,
    /// Three numbers, `2.31.0`.
    Version,
    /// One to three numbers, `12.4`.
    Release,
    /// An engine's id: the RUNNER value, the folder's name.
    Id,
    /// A day, written as TOML writes one: `2026-11-21`.
    Date,
    /// 64 small hex digits.
    Sha256,
    /// A git commit: 40 small hex digits. A tag can move; a commit cannot.
    Commit,
    /// An address fetched over TLS.
    HttpsUrl,
    /// A repository's address, over TLS or ssh.
    GitUrl,
    /// A Python package of one exact version: `name==1.2.3`.
    Pin,
    /// A list of them.
    Pins,
    /// A licence as an SPDX expression: `MIT OR Apache-2.0`.
    Spdx,
    /// An environment variable's name.
    Env,
    /// A job of the vocabulary of what a model does (`ModelJobs::JOBS`, contract/model_jobs.json): what the engine does (#224).
    Job,
    /// A list of them.
    Jobs,
    /// A config field of a cell (`ConfigFields::ALL`).
    ConfigField,
    /// The name of a file a scout lays in its `$HOME` (`[assets]`): one name, no folder, nothing hidden.
    File,
    /// A list of them.
    Files,
    /// A list of them.
    ConfigFields,
    /// A table of named fields.
    Table,
    /// A table whose keys are words of a kind, each with a value of a kind.
    Map,
    /// A list of tables of named fields: `[[install]]`.
    Tables,
}

impl Kind {
    /// Each kind by the name the table writes it with.
    const NAMES: [(&'static str, Self); 28] = [
        ("text", Self::Text),
        ("word", Self::Word),
        ("words", Self::Words),
        ("path", Self::Path),
        ("boolean", Self::Boolean),
        ("integer", Self::Integer),
        ("number", Self::Number),
        ("version", Self::Version),
        ("release", Self::Release),
        ("id", Self::Id),
        ("date", Self::Date),
        ("sha256", Self::Sha256),
        ("commit", Self::Commit),
        ("https-url", Self::HttpsUrl),
        ("git-url", Self::GitUrl),
        ("pin", Self::Pin),
        ("pins", Self::Pins),
        ("spdx", Self::Spdx),
        ("env", Self::Env),
        ("job", Self::Job),
        ("jobs", Self::Jobs),
        ("config-field", Self::ConfigField),
        ("config-fields", Self::ConfigFields),
        ("file", Self::File),
        ("files", Self::Files),
        ("table", Self::Table),
        ("map", Self::Map),
        ("tables", Self::Tables),
    ];

    /// The kind the table names so, or none.
    pub(super) fn of(name: &str) -> Option<Self> {
        Self::NAMES.iter().find(|(said, _)| *said == name).map(|(_, kind)| *kind)
    }

    /// The kind of each item of a list kind; `None` for a kind that is no list.
    pub(super) fn item(self) -> Option<Self> {
        match self {
            Self::Words => Some(Self::Word),
            Self::Pins => Some(Self::Pin),
            Self::ConfigFields => Some(Self::ConfigField),
            Self::Files => Some(Self::File),
            Self::Jobs => Some(Self::Job),
            _ => None,
        }
    }

    /// Whether a value of this kind is written as text.
    pub(super) fn is_text(self) -> bool {
        !matches!(self, Self::Boolean | Self::Integer | Self::Number | Self::Date | Self::Table | Self::Map | Self::Tables)
            && self.item().is_none()
    }

    /// Whether `text`, already known to be neither empty nor a value of another kind, has the form of this kind. The words of the
    /// program's lists (`ConfigField`, `Job`) are asked of those lists apart: here they need only be words.
    pub(super) fn holds(self, text: &str) -> bool {
        match self {
            Self::Text => !text.chars().any(char::is_control),
            Self::Path => text.starts_with('/') && Self::is_word(text),
            Self::Version => Self::numbers(text, 3..=3),
            Self::Release => Release::read(text).is_some(),
            Self::Id => EngineCatalog::id(text).is_ok(),
            Self::Sha256 => PinForms::sha256(text),
            Self::Commit => PinForms::commit(text),
            Self::HttpsUrl => Self::address(text, &["https://"]),
            Self::GitUrl => Self::address(text, &["https://", "ssh://"]),
            Self::Pin => PinForms::pin(text),
            Self::Spdx => Self::spdx(text),
            Self::Env => Self::env(text),
            // The form of a word that names one folder (`EngineFolder`) is a file's too: no `/`, no `..`, nothing hidden.
            Self::File => EngineFolder::holds(text),
            _ => Self::is_word(text),
        }
    }

    fn is_word(text: &str) -> bool {
        !text.chars().any(|letter| letter.is_whitespace() || letter.is_control())
    }

    /// Dot-separated whole numbers, as many as `count` allows, each fitting a `u32`.
    fn numbers(text: &str, count: std::ops::RangeInclusive<usize>) -> bool {
        let parts: Vec<&str> = text.split('.').collect();
        count.contains(&parts.len())
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) && part.parse::<u32>().is_ok())
    }

    fn address(text: &str, schemes: &[&str]) -> bool {
        Self::is_word(text) && schemes.iter().any(|scheme| text.strip_prefix(scheme).is_some_and(|rest| !rest.is_empty()))
    }

    /// Licence ids joined by `AND`, `OR` or `WITH`, a bracket around any part: ids at the even places, joins at the odd ones, and as many
    /// brackets closed as opened. #233 reads the licence; this holds only its form.
    fn spdx(text: &str) -> bool {
        let words: Vec<&str> = text.split(' ').collect();
        let opened = text.matches('(').count();
        opened == text.matches(')').count()
            && words.len() % 2 == 1
            && words.iter().enumerate().all(|(at, word)| {
                if at % 2 == 1 {
                    return matches!(*word, "AND" | "OR" | "WITH");
                }
                let id = word.trim_start_matches('(').trim_end_matches(')');
                !id.is_empty() && id.chars().all(|letter| letter.is_ascii_alphanumeric() || ".+-".contains(letter))
            })
    }

    fn env(text: &str) -> bool {
        text.chars().next().is_some_and(|first| first.is_ascii_uppercase() || first == '_')
            && text.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
    }
}
