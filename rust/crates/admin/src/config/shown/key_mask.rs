//! What of a command line is hidden, word by word: the one rule for the words a build is started with and for a line somebody wrote.

use super::ShownLine;
use super::secrets::SecretSigns;
use crate::config::shell::ShellSplit;
use rules::ShellWord;

/// The one rule for both representations. Abbreviations are protected whether or not an engine accepts them.
#[derive(Default)]
pub(super) struct KeyMask {
    pub(super) state: KeyState,
    script: Script,
    /// Whether an API-key flag takes a list of keys.
    pub(super) multiple: bool,
    /// How many words the line it reads stands inside: `bash -c "…"` holds a line in a word.
    depth: usize,
}

/// What the words before say of the next one.
#[derive(Default)]
pub(super) enum KeyState {
    #[default]
    Ordinary,
    First,
    More,
    Ambiguous,
    /// After an option whose name says a secret and that is no API key's: `--hf-token`. Its value is the next word, where that is no option.
    Named,
    /// After a header's name in a line of its own words (`Authorization: Bearer …`): the rest is its value.
    Rest,
}

/// Where the words before leave a shell that takes a whole line in one word: `bash -euo pipefail -c "…"`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Script {
    #[default]
    None,
    /// After the shell's name and its options.
    Shell,
    /// After an option of it that takes a word: `-o pipefail`.
    Option,
    /// After `-c`: the next word is the line.
    Line,
}

/// What stands in the place of a word that holds a secret.
enum Cover {
    /// Its first letters, so many, and the mask: a key by itself, the value of an assignment.
    After(usize),
    /// The word with the mask inside.
    Within(String),
}

impl KeyMask {
    const FLAGS: [&'static str; 3] = ["--api-key", "--api-ke", "--api-k"];
    const ENV: &'static str = "--env=";
    const SHELLS: [&'static str; 6] = ["sh", "bash", "zsh", "dash", "ksh", "ash"];
    const MASK: &'static str = ShownLine::MASK;
    /// So many lines inside one another are read; a word deeper than that is hidden whole.
    const DEEPEST: usize = 6;

    /// The mask of words whose engine nobody knows, inside `depth` lines: a flag of theirs may take one key or a list, so each is read as taking a list.
    pub(super) fn anybodys(depth: usize) -> Self {
        Self { multiple: true, depth, ..Self::default() }
    }

    /// vLLM 0.30.0: argparse_utils.py:320–340 normalizes option names, not values. Only compare the agreed spellings.
    fn flag(name: &str) -> bool {
        name.starts_with("--") && Self::FLAGS.contains(&name.replace('_', "-").as_str())
    }

    /// argparse 3.14 tests only a numeric prefix after "-" or "-.". Cover Unicode decimal digits conservatively
    /// with is_numeric and keep negative floats such as -inf protected too.
    fn option(word: &str) -> bool {
        let Some(rest) = word.strip_prefix('-') else { return false };
        let number = rest.strip_prefix('.').unwrap_or(rest);
        !rest.is_empty() && !rest.contains(' ') && !number.starts_with(char::is_numeric) && word.parse::<f64>().is_err()
    }

    /// Whether `word` is a header's name and its colon: `Authorization:`.
    fn header(word: &str) -> bool {
        let name =
            word.strip_suffix(':').filter(|name| name.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'-'));
        name.is_some_and(SecretSigns::names)
    }

    /// Whether `name` ends with the name of an address's parameter: `https://host/?token`. The value of one goes to the next `&`, not to the word's end.
    fn parameter(name: &str) -> bool {
        name.rsplit_once(['?', '&']).is_some_and(|(_, own)| !own.is_empty() && own.chars().all(SecretSigns::name_letter))
    }

    /// Whether `word` is the line a shell is given, by the words before it.
    fn script(&mut self, word: &str) -> bool {
        let letters = word.strip_prefix('-').filter(|rest| !rest.starts_with('-'));
        let was = self.script;
        self.script = match (was, letters) {
            (Script::Shell, Some(letters)) if letters.contains('c') => Script::Line,
            (Script::Shell, Some(letters)) if letters.ends_with(['o', 'O']) => Script::Option,
            (Script::Shell, _) if word.starts_with('-') => Script::Shell,
            (Script::Option, _) => Script::Shell,
            _ if word.rsplit('/').next().is_some_and(|name| Self::SHELLS.contains(&name)) => Script::Shell,
            _ => Script::None,
        };
        was == Script::Line
    }

    /// What of `word` is hidden, by the words before it and by its own.
    fn cover(&mut self, word: &str) -> Option<Cover> {
        // A line of several words is read by them, whatever it begins with: `A=1 run --api-key …` is no assignment.
        let line = self.script(word) && word.contains(char::is_whitespace);
        let name = word.split_once('=').map_or(word, |(name, _)| name);
        let flag = Self::flag(name);
        // In an open list even "--unknown=a b" can be a key. Only the entire decoded word can end the list.
        let option = self.multiple && Self::option(word);
        match self.state {
            KeyState::Ambiguous => return None,
            KeyState::First if option || (!self.multiple && flag) => {
                self.state = KeyState::Ambiguous;
                return None;
            }
            KeyState::First => {
                // An explicit --flag=value instead supplies just one argument.
                self.state = if self.multiple { KeyState::More } else { KeyState::Ordinary };
                return Some(Cover::After(0));
            }
            KeyState::More if !option => return Some(Cover::After(0)),
            KeyState::Rest => return Some(Cover::After(0)),
            KeyState::Named if !Self::option(word) => {
                self.state = KeyState::Ordinary;
                return Some(Cover::After(0));
            }
            _ => self.state = KeyState::Ordinary,
        }
        if name == word {
            if flag {
                self.state = KeyState::First;
            } else if Self::option(word) && SecretSigns::names(word) {
                self.state = KeyState::Named;
            } else if Self::header(word) {
                self.state = KeyState::Rest;
            }
            if !matches!(self.state, KeyState::Ordinary) {
                return None;
            }
        }
        let assignment = word.strip_prefix("export ").or_else(|| word.strip_prefix(Self::ENV)).unwrap_or(word);
        let named = |variable: &str| !variable.contains(char::is_whitespace) && !Self::parameter(variable);
        let Some((variable, value)) = assignment.split_once('=').filter(|(variable, _)| !line && named(variable)) else {
            return self.within(word).map(Cover::Within);
        };
        let kept = word.len() - value.len();
        if flag || SecretSigns::names(variable) {
            return (!value.is_empty()).then_some(Cover::After(kept));
        }
        // An assignment's value is read by itself: it may be a line of its own (`ARGS="--api-key …"`), which the name before it would hide.
        self.within(value).map(|said| Cover::Within(format!("{}{said}", &word[..kept])))
    }

    /// `text` with its own secrets hidden: a key told by its first letters, an address's password, and what a line inside it holds.
    pub(super) fn within(&self, text: &str) -> Option<String> {
        let spotted = SecretSigns::covered(text, Self::MASK);
        let said = spotted.as_deref().unwrap_or(text);
        if !said.contains(char::is_whitespace) {
            return spotted;
        }
        if self.depth == Self::DEEPEST {
            return Some(Self::MASK.to_string());
        }
        match Self::line(said, self.depth + 1) {
            Some(line) => Some(line).filter(|line| line != text),
            // Words no shell would split are a person's text (`it's fine`), and hidden where they name a secret.
            None => (spotted.is_some() || said.split_whitespace().any(SecretSigns::names)).then(|| Self::MASK.to_string()),
        }
    }

    /// A line that is nobody's words yet, inside `depth` others; `None` where it cannot be told what of it is a key.
    pub(super) fn line(text: &str, depth: usize) -> Option<String> {
        let mut words = ShellSplit::split(text).ok()?;
        let mut keys = Self::anybodys(depth);
        let said = keys.shell(&mut words, text)?;
        (!matches!(keys.state, KeyState::Ambiguous)).then_some(said)
    }

    /// Preserve the wrapper of a quoted word or assignment. The shell may spell one value as several adjacent quoted fragments.
    fn replacement(raw: &str, prefix: &str) -> String {
        let mask = Self::MASK;
        for quote in ['\'', '"'] {
            if let Some(value) = raw.strip_prefix(prefix)
                && value.starts_with(quote)
                && value.ends_with(quote)
            {
                return format!("{prefix}{quote}{mask}{quote}");
            }
            if let (Some(pair), Some(name)) = (raw.strip_prefix(Self::ENV), prefix.strip_prefix(Self::ENV))
                && pair.starts_with(quote)
                && pair.ends_with(quote)
            {
                return format!("{}{quote}{name}{mask}{quote}", Self::ENV);
            }
            if raw.starts_with(quote) && raw.ends_with(quote) {
                return format!("{quote}{prefix}{mask}{quote}");
            }
        }
        format!("{prefix}{mask}")
    }

    /// `said` in the spelling the word it stands for had: as it was where that was bare, in the same quotes where they held it whole.
    fn respelled(raw: &str, word: &str, said: &str) -> String {
        if raw == word {
            return said.to_string();
        }
        let quote =
            ['\'', '"'].into_iter().find(|quote| raw.strip_prefix(*quote).and_then(|raw| raw.strip_suffix(*quote)) == Some(word));
        quote.map_or_else(|| ShellWord::quote(said), |quote| format!("{quote}{said}{quote}"))
    }

    pub(super) fn literal(&mut self, words: &mut [String]) {
        for word in words {
            match self.cover(word) {
                Some(Cover::After(kept)) => *word = Self::replacement(word, &word[..kept]),
                Some(Cover::Within(said)) => *word = said,
                None => {}
            }
        }
    }

    /// Validate every position, including ordinary words. Copy unchanged spans literally, so whitespace and quoting stay intact.
    pub(super) fn shell(&mut self, words: &mut [String], text: &str) -> Option<String> {
        let mut out = String::with_capacity(text.len());
        let mut rest = 0;
        let mut args = words.iter_mut();
        let mut aligned = true;
        ShellSplit::scan(text, |decoded, span| {
            let Some(word) = args.next().filter(|word| **word == decoded) else {
                aligned = false;
                return;
            };
            let Some(cover) = self.cover(&decoded) else { return };
            let raw = &text[span.clone()];
            out.push_str(&text[rest..span.start]);
            rest = span.end;
            match cover {
                Cover::After(kept) => {
                    out.push_str(&Self::replacement(raw, &decoded[..kept]));
                    *word = format!("{}{}", &decoded[..kept], Self::MASK);
                }
                Cover::Within(said) => {
                    out.push_str(&Self::respelled(raw, &decoded, &said));
                    *word = said;
                }
            }
        })
        .ok()?;
        out.push_str(&text[rest..]);
        (aligned && args.next().is_none()).then_some(out)
    }
}
