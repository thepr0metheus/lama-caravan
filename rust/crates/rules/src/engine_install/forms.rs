//! The forms a package's pins and words are written in, read once for the package's reader in the controller (`runner::package`), the
//! trial and the scout's shelf: a commit, a checksum, a pin of one exact version, a step that asks for root, a word that names one folder,
//! a release of CUDA or Python. The guard (scripts/check_engine_packages.py) holds the same forms in Python; the
//! cases of contract/engine_package.json hold the two alike.

/// The pins: what holds an engine's bytes whatever carried them.
pub struct PinForms;

impl PinForms {
    /// A git commit: 40 small hex digits. A tag can move; a commit cannot.
    pub fn commit(text: &str) -> bool {
        Self::hex(text, 40)
    }

    /// A SHA-256: 64 small hex digits.
    pub fn sha256(text: &str) -> bool {
        Self::hex(text, 64)
    }

    fn hex(text: &str, length: usize) -> bool {
        text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }

    /// `name==version`, the name with extras in brackets if it has them: one version, said exactly, and no other operator.
    pub fn pin(text: &str) -> bool {
        let Some((name, version)) = text.split_once("==") else {
            return false;
        };
        let bare = match name.split_once('[') {
            Some((bare, extras)) => {
                let Some(extras) = extras.strip_suffix(']') else {
                    return false;
                };
                if extras.is_empty() || !extras.chars().all(|letter| letter.is_ascii_alphanumeric() || ",._-".contains(letter)) {
                    return false;
                }
                bare
            }
            None => name,
        };
        Self::name(bare)
            && !version.is_empty()
            && version.chars().all(|letter| letter.is_ascii_alphanumeric() || ".+!-".contains(letter))
    }

    /// The name of a package as a pin writes it, with no extras: a letter or a digit first, then letters, digits, `.`, `_` and `-`.
    pub fn name(text: &str) -> bool {
        text.chars().next().is_some_and(|first| first.is_ascii_alphanumeric())
            && text.chars().all(|letter| letter.is_ascii_alphanumeric() || "._-".contains(letter))
    }

    /// The version a pin pins; none for what is no pin.
    pub fn pinned(text: &str) -> Option<&str> {
        Self::pin(text).then(|| text.split_once("==").map(|(_, version)| version)).flatten()
    }

    /// Whether a step asks for root: `sudo` or `doas` as a word of it, past the shell's separators. An engine is installed as the machine's
    /// own user; what needs root is the system part, `[needs]`, which the owner of the machine installs.
    pub fn asks_root(run: &str) -> bool {
        run.split(|letter: char| letter.is_whitespace() || ";&|()`".contains(letter)).any(|word| matches!(word, "sudo" | "doas"))
    }
}

/// A word that names one folder and nothing past it: an engine's id, a version. An ASCII letter or digit first, then those and `._+-`, up
/// to `MOST`: no `/`, no `..`, nothing hidden, no word the shell would read as more than a word. `~/engines/<id>/<version>` is made of two.
pub struct EngineFolder;

impl EngineFolder {
    /// The longest word.
    pub const MOST: usize = 80;

    /// Whether `word` names one folder.
    pub fn holds(word: &str) -> bool {
        word.len() <= Self::MOST
            && word.chars().next().is_some_and(|first| first.is_ascii_alphanumeric())
            && word.chars().all(|letter| letter.is_ascii_alphanumeric() || "._+-".contains(letter))
    }
}

/// A release: one to three whole numbers, `12.4`, as a package's need says CUDA or Python. Nothing compares it with a machine's since
/// the scout stopped installing (#715): the need is said, and the owner of the machine reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    text: String,
}

impl Release {
    /// The release `text` is, exactly; none for anything else.
    pub fn read(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('.').collect();
        if !(1..=3).contains(&parts.len()) {
            return None;
        }
        for part in parts {
            if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) || part.parse::<u32>().is_err() {
                return None;
            }
        }
        Some(Self { text: text.to_string() })
    }

    /// As it was written.
    pub fn text(&self) -> &str {
        &self.text
    }
}
