//! The preview keeps the launch words intact until their owners and sources are known. Only its answer hides keys (#650, #670), and every other
//! line the controller shows is hidden by the same rule (#772).

mod key_mask;
pub mod secrets;
pub mod sent_back;
pub mod viewer;

use crate::config::shell::ShellSplit;
use key_mask::{KeyMask, KeyState};
use rules::{AppError, Coerce, EnvField, WeightFormats};
use secrets::SecretSigns;
use serde_json::{Value, json};
use viewer::ViewerSight;

/// The preview's words, including the exports (and custom script lines) that stand before its command.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownLine {
    /// The original words for the field ownership comparison.
    pub tokens: Vec<String>,
    spelling: Spelling,
}

/// llama.cpp displays its words literally. Other engines display a shell command after the exports. A custom script uses whole
/// lines before its exec, also one token each. Keep that boundary from the builder: splitting an export would lose its quotes.
#[derive(Debug, Clone, PartialEq)]
enum Spelling {
    Joined,
    Shell { before: usize, text: String, multiple_keys: bool },
    Custom { before: usize, text: String },
}

impl ShownLine {
    /// What stands in the place of a secret.
    pub const MASK: &'static str = "••••";
    /// Where an alias's command takes its value.
    const VALUE: &'static str = "{v}";
    /// So many letters of a line a machine names in the place of a model, and cuts the rest: `StartCommand`, crates/scout/src/starts/command.rs.
    const CUT: usize = 80;
    /// What stands before the program in a line, and is not it.
    const BEFORE: [&'static str; 5] = ["exec", "env", "nohup", "export", "&&"];
    /// What a shell reads, and no path of a model holds; the mask stands where a key was.
    const OF_A_LINE: &'static str = "\"'`$;|&<>*?\\•";

    /// A line nobody built here — the start line of a build, an engine ID's own — with its secrets hidden. A line no shell would read, and one whose
    /// key cannot be told from its next word, is hidden whole.
    pub fn text(line: &str) -> String {
        KeyMask::line(line, 0).unwrap_or_else(|| Self::MASK.to_string())
    }

    /// The name of the program a line starts, with dots for the rest of it: what runs is told, and not how. Dots alone where the name is not told for sure.
    pub fn program(line: &str) -> String {
        match ShellSplit::split(line).ok().and_then(|words| Self::started(&words)) {
            Some(name) if name == line => name,
            Some(name) => format!("{name} {}", Self::MASK),
            None => Self::MASK.to_string(),
        }
    }

    /// The program among the `words` of a line, by the last part of its path. None where it is not told for sure: an option stands before it, an empty
    /// key does (`API_KEY= …`, whose next word may be that key), or its name is no program's.
    fn started(words: &[String]) -> Option<String> {
        let mut words = words.iter();
        loop {
            let word = words.next()?;
            if Self::BEFORE.contains(&word.as_str()) {
                continue;
            }
            if word == "cd" {
                words.next()?;
                continue;
            }
            if let Some((name, value)) = EnvField::pairs(Some(&Value::from(word.split(['\n', ',']).next()?))).pop() {
                if value.is_empty() && SecretSigns::names(&name) {
                    return None;
                }
                continue;
            }
            let name = word.rsplit('/').next()?;
            let plain = name.bytes().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, b'.' | b'_' | b'-' | b'+'));
            let told = plain && !name.is_empty() && !name.starts_with('-') && SecretSigns::covered(name, "").is_none();
            return told.then(|| name.to_string());
        }
    }

    /// One word or text of somebody's with the secrets inside it hidden; none where it has none.
    pub fn word(text: &str) -> Option<String> {
        KeyMask::default().within(text)
    }

    /// The model of a run as its machine names it: a path as it is, or, of a command that only starts, the first letters of its line with the secrets
    /// among them hidden. A value the last word of a cut line only begins is hidden to its end, whatever its name.
    pub fn model(said: String) -> String {
        if !Self::may_be_line(&said) {
            return said;
        }
        let told = match Self::begun_value(&said) {
            Some(at) => format!("{}{}", &said[..at], Self::MASK),
            None => said,
        };
        Self::word(&told).unwrap_or(told)
    }

    /// Whether what a machine names as the model of a run may be a line or a piece of one: all but what is a path or a name for sure. No name is cut out
    /// of it as out of a path, for a piece of a line stands without the word that says what it is, and whoever may not see a key is not told it.
    pub fn may_be_line(said: &str) -> bool {
        let shell = |letter: char| letter.is_whitespace() || Self::OF_A_LINE.contains(letter);
        let assigned = |name: &str| !EnvField::pairs(Some(&json!(format!("{name}=")))).is_empty();
        // A file of weights is one by its name, however long that is and whatever it begins with.
        let file = WeightFormats::own().holds(said);
        said.contains(shell)
            || said.contains("://")
            || said.split_once('=').is_some_and(|(name, _)| assigned(name))
            || (!file && (said.chars().count() == Self::CUT || SecretSigns::is_key(said)))
    }

    /// Where a value begins that the last word of a line cut by its machine may hold a part of: after its `NAME=`, or after the name in an address.
    fn begun_value(said: &str) -> Option<usize> {
        if said.chars().count() != Self::CUT {
            return None;
        }
        // absent-ok: a line of one word is that word.
        let word = said.rsplit(char::is_whitespace).next().unwrap_or(said);
        let value = word.split_once('=').map(|(_, value)| value).or_else(|| SecretSigns::begun_password(word))?;
        (!value.is_empty()).then(|| said.len() - value.len())
    }

    /// The words an alias's command gives an engine, with the secrets among them hidden. The place of the alias's value, `{v}`, is none.
    pub fn words(words: &[String]) -> Vec<String> {
        let bare: Vec<String> = words.iter().map(|word| word.replace(Self::VALUE, "")).collect();
        let mut keys = KeyMask::anybodys(0);
        let mut said = bare.clone();
        keys.literal(&mut said);
        let lost = matches!(keys.state, KeyState::Ambiguous);
        let seen =
            words.iter().zip(bare).zip(said).map(|((word, bare), said)| match bare.is_empty() || (said == bare && !lost) {
                true => word.clone(),
                false if said == bare => Self::MASK.to_string(),
                false => said,
            });
        seen.collect()
    }

    /// What an alias gives its engines, one command or all of them, with the secrets among the words hidden. The values to choose from are hidden too,
    /// where the values of the alias are not `open` or a word beside them names a secret.
    pub fn commands(said: &Value, open: bool) -> Value {
        match said {
            Value::Object(fields) => {
                let open = open && !SecretSigns::among(said);
                let seen = |name: &String, said: &Value| match name.as_str() {
                    "choices" if !open => Self::dots(said),
                    _ => Self::commands(said, open),
                };
                Value::Object(fields.iter().map(|(name, said)| (name.clone(), seen(name, said))).collect())
            }
            Value::Array(words) => {
                let words: Vec<String> = words.iter().map(|word| Coerce::text(Some(word))).collect();
                json!(Self::words(&words))
            }
            plain => plain.clone(),
        }
    }

    /// `said` with dots in the place of each of its words: its fields, its rows and its numbers stay.
    pub fn dots(said: &Value) -> Value {
        ViewerSight::leaves(said, |word| if word.as_str().is_none_or(str::is_empty) { word.clone() } else { json!(Self::MASK) })
    }

    /// A literal line, joined with single spaces.
    pub fn joined(tokens: Vec<String>) -> Self {
        Self { tokens, spelling: Spelling::Joined }
    }

    /// A command after the first `before` environment tokens.
    pub fn shell(tokens: Vec<String>, before: usize, text: String, multiple_keys: bool) -> Self {
        Self { tokens, spelling: Spelling::Shell { before, text, multiple_keys } }
    }

    /// A custom command following `before` whole script lines.
    pub fn custom(tokens: Vec<String>, before: usize, text: String) -> Self {
        Self { tokens, spelling: Spelling::Custom { before, text } }
    }

    /// No raw command, even in the error, if the two representations disagree.
    pub fn masked(mut self) -> Result<(Vec<String>, String), AppError> {
        let mismatch = || AppError::new("Cannot safely show the launch command: its text and arguments disagree");
        let mut keys = KeyMask::default();
        let ambiguous = || AppError::new("Cannot safely show the launch command: ambiguous API key arguments");
        let custom = matches!(self.spelling, Spelling::Custom { .. });
        let multiple = custom || matches!(self.spelling, Spelling::Shell { multiple_keys: true, .. });
        let command = match self.spelling {
            Spelling::Joined => {
                keys.literal(&mut self.tokens);
                self.tokens.join(" ")
            }
            Spelling::Shell { before, text, .. } | Spelling::Custom { before, text } => {
                let (prefix, args) = self.tokens.split_at_mut_checked(before).ok_or_else(mismatch)?;
                keys.literal(prefix);
                if !matches!(keys.state, KeyState::Ordinary) {
                    return Err(ambiguous());
                }
                keys.multiple = multiple;
                let line = keys.shell(args, &text).ok_or_else(mismatch)?;
                if custom {
                    format!("{}\nexec {line}", prefix.join("\n"))
                } else {
                    prefix.iter().map(String::as_str).chain(std::iter::once(line.as_str())).collect::<Vec<_>>().join(" ")
                }
            }
        };
        if matches!(keys.state, KeyState::Ambiguous) {
            return Err(ambiguous());
        }
        Ok((self.tokens, command))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
