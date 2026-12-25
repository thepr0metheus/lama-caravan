//! What a runner's row says beyond words: how the board talks to its cell, what a launcher cell says differently from another, and the
//! start line a package says (`[start]`).

use regex::RegexBuilder;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// How the board's voice window talks to a running cell of a runner. `TalkSpec::NONE` says nothing: the card offers no window.
#[derive(Debug, Clone, Copy)]
pub struct TalkSpec {
    /// Which of the window's ways of talking its server answers.
    pub modes: &'static [&'static str],
    /// The system prompt its model wants before a spoken answer.
    pub system: &'static str,
    /// The voices in each mode, the first the server's default.
    pub voices: &'static [(&'static str, &'static [&'static str])],
    /// The request's field for a voice.
    pub voice_field: &'static str,
    /// How many messages of the talk one request carries.
    pub turns: i64,
    /// The start of the answer that makes the model answer in a voice.
    pub answer_cue: &'static str,
    /// The model's own tokens its words carry, as a pattern the reader takes out.
    pub text_noise: &'static str,
    /// Where the server lists its voices, when they are the cell's to say.
    pub voices_path: &'static str,
    /// Whether the server takes a voice from a sample.
    pub clone: bool,
}

impl TalkSpec {
    /// Nothing to say.
    pub const NONE: Self = Self {
        modes: &[],
        system: "",
        voices: &[],
        voice_field: "voice",
        turns: 8,
        answer_cue: "",
        text_noise: "",
        voices_path: "",
        clone: false,
    };
    /// A voice's name as a cell that keeps voices takes it.
    pub const VOICE_NAME: &'static str = "[A-Za-z0-9_.-]{1,64}";

    /// The voices of a mode.
    pub fn voices_of(&self, mode: &str) -> &'static [&'static str] {
        self.voices.iter().find(|(said, _)| *said == mode).map_or(&[], |(_, names)| *names)
    }

    /// Whether `name` is of a voice's shape.
    pub fn is_voice_name(name: &str) -> bool {
        (1..=64).contains(&name.len())
            && name.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '.' | '-'))
    }

    /// True when `name` may go as the voice of a request in `mode`: one of the runner's voices, or, where the cell says its voices itself, any name of a voice's shape: the cell knows its own and refuses another.
    pub fn names_voice(&self, mode: &str, name: &str) -> bool {
        self.voices_of(mode).contains(&name) || (!self.voices_path.is_empty() && Self::is_voice_name(name))
    }

    pub(super) fn as_json(&self) -> Value {
        let voices: Map<String, Value> = self.voices.iter().map(|(mode, names)| ((*mode).to_string(), json!(names))).collect();
        let mut row = json!({"modes": self.modes, "system": self.system, "voices": voices, "turns": self.turns});
        if let Value::Object(fields) = &mut row {
            if !self.voices_path.is_empty() {
                fields.insert("asksVoices".to_string(), json!(true));
                fields.insert("voiceName".to_string(), json!(Self::VOICE_NAME));
            }
            if self.clone {
                fields.insert("clone".to_string(), json!(true));
            }
        }
        row
    }
}

/// How the board talks live with a running cell of a runner, over the cell's own WebSocket. An empty path says nothing.
#[derive(Debug, Clone, Copy)]
pub struct LiveSpec {
    /// The cell's WebSocket path: the controller's alone.
    pub path: &'static str,
    /// Which talk it speaks there.
    pub protocol: &'static str,
}

/// A page the cell's server serves itself, reached over https by a name of its own on the reverse proxy in front of the controller,
/// which passes the page's requests on to the cell (fleet/cell_page.rs): the config field that holds that address. An empty field says nothing.
#[derive(Debug, Clone, Copy)]
pub struct PageSpec {
    /// The config field.
    pub field: &'static str,
}

impl PageSpec {
    /// Matched whole, ignoring case and in ASCII alone: here and in the browser alike.
    pub const PATTERN: &'static str =
        r"https://(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)*[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?::[0-9]{1,5})?(?:/[!-~]*)?";

    /// Whether `text` is an address of the form, matched whole.
    fn has_form(text: &str) -> Result<bool, AppError> {
        let whole = format!("^(?:{})$", Self::PATTERN);
        let pattern = RegexBuilder::new(&whole)
            .case_insensitive(true)
            .unicode(false)
            .build()
            .map_err(|error| AppError::with_status(error.to_string(), 500))?;
        Ok(pattern.is_match(text))
    }

    /// The address as a config keeps it, trimmed ("" for none), or a refusal that names the field and the form.
    pub fn checked(&self, raw: Option<&Value>) -> Result<String, AppError> {
        let text = if Coerce::truthy(raw) { Coerce::stripped(raw) } else { String::new() };
        if text.is_empty() || Self::has_form(&text)? {
            return Ok(text);
        }
        Err(AppError::new(format!(
            "{} must be the https address of the cell's page, https://name[:port][/path] — not {}",
            self.field,
            rules::PyRepr::of(&text)
        )))
    }

    /// The same for a save the board was asked by the name in `host` (the save's own `Host`), refused too when the page has that name:
    /// while the cell ran, every request to the board by it would go to the cell's page (fleet/cell_page.rs), the board's own too.
    pub fn checked_beside_board(&self, raw: Option<&Value>, host: &str) -> Result<String, AppError> {
        let text = self.checked(raw)?;
        match (PageName::of_address(&text), PageName::of_host(host)) {
            (Some(page), Some(board)) if page == board => Err(AppError::new(format!(
                "{} names the board's own address, {board}: the cell's page needs a name of its own on the reverse proxy",
                self.field
            ))),
            _ => Ok(text),
        }
    }
}

/// The name a cell's page is reached by: the host of its address, in small letters. A browser that opened the address says that name in
/// the `Host` of each request, and the reverse proxy passes it on as it came (DSM: `proxy_set_header Host $http_host`), so a request is
/// known for the page's by it, whatever its path. A port is the proxy's: it is no part of the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageName(String);

impl PageName {
    const SCHEME: &'static str = "https://";

    /// The name of an address of the page's form (`PageSpec::PATTERN`); `None` for an address of another form, or none.
    pub fn of_address(address: &str) -> Option<Self> {
        let text = address.trim();
        if !PageSpec::has_form(text).ok()? {
            return None;
        }
        // The form holds no user, no `?` and no `#` before its path: the name runs to its port or its path.
        let name = text.get(Self::SCHEME.len()..)?.split([':', '/']).next()?;
        Self::of_name(name)
    }

    /// The name a request asks for, from its `Host`: its port cut off, and a last dot, which names the same host; `None` for a `Host`
    /// that names nothing.
    pub fn of_host(host: &str) -> Option<Self> {
        let host = host.trim();
        let name = if host.starts_with('[') { host.split_inclusive(']').next()? } else { host.split(':').next()? };
        Self::of_name(name.strip_suffix('.').unwrap_or(name))
    }

    fn of_name(name: &str) -> Option<Self> {
        (!name.is_empty()).then(|| Self(name.to_ascii_lowercase()))
    }
}

impl std::fmt::Display for PageName {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}

/// A launcher's command and the name it uses in refusals.
#[derive(Debug, Clone, Copy)]
pub struct LauncherSpec {
    /// The script.
    pub launcher: &'static str,
    /// What it is given after the port; "{model}" is the model's folder.
    pub args: &'static [&'static str],
    /// "picked" or "entry".
    pub folder_rule: &'static str,
    /// The runner's name in a refusal.
    pub display_name: &'static str,
}

/// The start line a package says (`[start]`, docs/engine-packages.md, #397): the head, the groups of words after it, the environment of
/// the start, and what `{model}` is for the file a cell picked. The format holds it (package/start_rules.rs); the line is built from it
/// by its one reader (`StartLine`, start_line.rs, #398), for the runner of a package no class of the program takes (`PackageRunner`).
#[derive(Debug, Clone, Copy)]
pub struct StartSpec {
    /// Package settings accepted as plain words from a draft.
    pub fields: &'static [&'static str],
    /// The head of the line: one command with its holes, which always stands.
    pub command: &'static str,
    /// The engine's name in start refusals and the fallback label of its cell.
    pub display_name: Option<&'static str>,
    /// The groups of words after the head, in the package's order: each stands in the line only where each of its holes has a value.
    pub args: &'static [StartGroup],
    /// The variables of the start, name and text with holes, in the package's order.
    pub env: &'static [(&'static str, &'static str)],
    /// What `{model}` is for the file a cell picked.
    pub folder_rule: FolderRule,
    /// The line of a build still on its fields, where the head takes the commands of aliases (`{commands}`, #651 step 3): the line of
    /// before, word for word. Transitional: #651 step 5 takes the fields away, and this with them. None: the head is every build's line.
    pub fields_line: Option<FieldsLine>,
}

/// The line of a build on fields of a package whose line takes the commands of aliases (`[start.fields_line]`, #651 step 3): a head
/// and its groups, read as a start line is; its variables and the rule of `{model}` are the start's own.
#[derive(Debug, Clone, Copy)]
pub struct FieldsLine {
    /// The head, which always stands.
    pub command: &'static str,
    /// The groups of words after the head, in the package's order.
    pub args: &'static [StartGroup],
}

/// A group of words of a start line (`[[start.args]]`): words that stand together or not at all.
#[derive(Debug, Clone, Copy)]
pub struct StartGroup {
    /// The words, holes among them.
    pub words: &'static [&'static str],
    /// The values of the group's one field hole for which the group is not written: the engine's own default, said by leaving the
    /// flag out (`auto`, `0`). Empty: the group stands at any value.
    pub unless: &'static [&'static str],
    /// The switch of the package's own (a config field of a meaning of kind `boolean`) on which the group stands; none: no switch.
    pub when: Option<&'static str>,
}

/// What `{model}` of a start line is for the file a cell picked (`start.folder_rule`, as `launcher.folder_rule` before it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderRule {
    /// The picked file or folder itself.
    Picked,
    /// The folder two steps above the picked file: a model of several files is picked by one of them and started by all
    /// (`<model>/<author>/<variant>/<file>`).
    Entry,
}

impl FolderRule {
    /// Every rule, in the order the format names their words (contract/engine_package.json, `start.folder_rule` and
    /// `launcher.folder_rule`): a test holds the two alike.
    pub const ALL: [Self; 2] = [Self::Picked, Self::Entry];

    /// Its word in a package. A `match`, so a rule added without its word does not compile.
    pub fn word(self) -> &'static str {
        match self {
            Self::Picked => "picked",
            Self::Entry => "entry",
        }
    }

    /// The rule `word` names; none for a word that names none.
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|rule| rule.word() == word)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    fn name(text: &str) -> String {
        text.to_string()
    }

    #[test]
    fn a_request_names_its_page_by_its_host_whatever_its_port_or_case() {
        for (host, said) in [
            ("personaplex.example.org", "personaplex.example.org"),
            ("PersonaPlex.Example.ORG", "personaplex.example.org"),
            ("personaplex.example.org:443", "personaplex.example.org"),
            (" personaplex.example.org:8443 ", "personaplex.example.org"),
            ("personaplex.example.org.", "personaplex.example.org"),
            ("10.0.0.5:7990", "10.0.0.5"),
            ("[::1]:18190", "[::1]"),
        ] {
            assert_eq!(PageName::of_host(host).map(|page| page.to_string()), Some(name(said)), "{host}");
        }
        for host in ["", "  ", ":443", "."] {
            assert_eq!(PageName::of_host(host), None, "negative: {host:?} names nothing");
        }
    }

    #[test]
    fn an_address_names_its_page_by_its_host_and_an_address_of_another_form_names_none() {
        let page = PageName::of_address(" https://PersonaPlex.example.org:8443/talk?voice=NATF2.pt ").unwrap();
        assert_eq!(page.to_string(), "personaplex.example.org");
        assert_eq!(Some(page), PageName::of_host("personaplex.example.org"), "the browser's Host is the address's name");
        for address in ["", "http://personaplex.example.org", "https://user@personaplex.example.org", "personaplex.example.org"] {
            assert_eq!(PageName::of_address(address), None, "negative: {address:?} is no page's address");
        }
    }

    #[test]
    fn a_save_refuses_a_page_named_as_the_board_it_was_asked_by() {
        let spec = PageSpec { field: "PAGE_URL" };
        let address = json!("https://caravan.example.org/talk");
        let refused = spec.checked_beside_board(Some(&address), "Caravan.example.org").unwrap_err();
        assert_eq!(refused.status, 400);
        assert_eq!(
            refused.message,
            "PAGE_URL names the board's own address, caravan.example.org: the cell's page needs a name of its own on the reverse proxy"
        );
        assert_eq!(spec.checked_beside_board(Some(&address), "board.example.org").unwrap(), "https://caravan.example.org/talk");
        assert_eq!(
            spec.checked_beside_board(Some(&address), "").unwrap(),
            "https://caravan.example.org/talk",
            "a save asked by no name"
        );
        assert_eq!(spec.checked_beside_board(None, "caravan.example.org").unwrap(), "", "no address is no refusal");
        assert_eq!(
            spec.checked_beside_board(Some(&json!("http://x.example.org")), "").unwrap_err().status,
            400,
            "the form first"
        );
    }
}
