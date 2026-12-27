//! What an account that may only read is told of a build, of a line and of a log (#772): the same answer with a mark in the place of every key and of
//! every word that may hold one. The door makes it of the answer a route gave (`web::Exchange`), so no route has to know who reads it, and the picture
//! the readers share is never changed.

mod requests;

use super::ShownLine;
use super::secrets::SecretSigns;
use crate::config::fields::ConfigFields;
use crate::domain::build_fields::{CompanionCards, Field, PackCards};
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use requests::OthersWords;
use rules::{AliasRole, BaseUrl, Coerce, EnvField, OnDemandMark, RoleWords};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The sight of an account that may only read. As it is by default it knows no alias, and every value of a build is hidden.
#[derive(Debug, Default)]
pub struct ViewerSight {
    /// The aliases whose values it reads: those no command of which gives its value to a secret.
    open: BTreeSet<String>,
    /// The roles the aliases hold, and whether the values of the holder are read. A build's settings say those values once more, by the role of each
    /// (`RoleWords`).
    roles: BTreeMap<String, bool>,
    /// What the answer passes on of another server's words.
    others: OthersWords,
    /// A nomination has free text of its own, and no build settings.
    nominations: bool,
}

impl ViewerSight {
    /// What stands in the place of a secret. The page says it as a word of its reader's language (`HiddenWords`, static/js/hidden-words.js), so it holds
    /// nothing a page splits by: no space, no comma, no line's end.
    pub const MARK: &'static str = "‹hidden›";
    /// The answers that tell the settings of a build, its lines or its log's words. Those with another server's words in them are named beside the rule
    /// for these (`OthersWords`).
    const ANSWERS: [&'static str; 13] = [
        "/api/topology",
        "/api/state",
        "/api/engine-ids",
        "/api/aliases",
        "/api/launch-sets",
        "/api/on-demand/groups",
        "/api/engine-moves",
        "/api/machine-runs",
        "/api/engines/installed",
        "/api/engine-catalog",
        "/api/model-notes",
        "/api/gpu-driver",
        "/api/cell-places",
    ];
    /// Words a person may have entered in the book or the launch the participant came from, and what a judge says of itself: its name and its model.
    const NOMINATION_WORDS: [&'static str; 13] =
        ["name", "meaning", "title", "text", "answer", "rule", "file", "engine", "user", "version", "agent", "model", "cards"];
    /// How the address of an installation's progress ends, whatever is installed: it tells the lines its programs print.
    const PROGRESS: &'static str = "update-status";
    /// The variables whose values say the card of a build, which the page draws it by.
    const CARD: [&'static str; 3] = ["CUDA_VISIBLE_DEVICES", "TTS_DEVICE", "DEVICE"];
    /// The settings that are a key, or a line or an address that may hold one: of an address no more is told than its server, and this one is only a path.
    const CLOSED: [Field; 3] = [Field::API_KEY, Field::EXTRA_ARGS, Field::HEALTH_PATH];

    /// The sight of the answer to a read of `path`, by the aliases of `doc`; none for an answer that tells nothing of the kind.
    pub fn of(path: &str, doc: &Document) -> Option<Self> {
        if ["/api/nominations", "/api/nominations/places"].contains(&path) {
            return Some(Self { nominations: true, ..Self::default() });
        }
        let others = OthersWords::of(path);
        (others != OthersWords::None || Self::ANSWERS.contains(&path) || path.ends_with(Self::PROGRESS)).then(|| {
            let mut sight = Self { others, ..Self::default() };
            let kept = doc.get("paramEntries").and_then(Value::as_object).into_iter().flatten();
            for (id, alias) in kept {
                let open = Self::open_alias(alias);
                if open {
                    sight.open.insert(id.clone());
                }
                sight.roles.extend(alias.get("role").and_then(Value::as_str).map(|role| (role.to_string(), open)));
            }
            sight
        })
    }

    /// Whether the value of `alias` may be read: it has a command, and no word of any of them names a secret.
    pub fn open_alias(alias: &Value) -> bool {
        let commands = alias.get("commands").filter(|commands| commands.as_object().is_some_and(|commands| !commands.is_empty()));
        commands.is_some_and(|commands| !SecretSigns::among(commands))
    }

    /// `answer` as this account reads it.
    pub fn seen(&self, answer: &Value) -> Value {
        self.below("", answer)
    }

    /// The same of what stands under the field `holder`; the rows of a list stand under the list's.
    fn below(&self, holder: &str, said: &Value) -> Value {
        match said {
            Value::Object(row) => {
                let seen = row.iter().filter_map(|(name, said)| Some((name.clone(), self.field(holder, row, name, said)?)));
                Value::Object(seen.collect())
            }
            Value::Array(rows) => Value::Array(rows.iter().map(|row| self.below(holder, row)).collect()),
            plain => plain.clone(),
        }
    }

    /// One field of `row` by its name and the name the row stands under; none for one that is not told at all. A field that has no row here is told as it is,
    /// so a new one is decided on: a test holds the list of them (`tests/tables/viewer_fields.txt`).
    fn field(&self, holder: &str, row: &Map<String, Value>, name: &str, said: &Value) -> Option<Value> {
        if let Some(seen) = self.others.field(self, holder, row, name, said) {
            return Some(seen);
        }
        Some(match (holder, name) {
            (_, "healthPath") => Self::closed(said),
            // Which answers are kept and under which lock, and what a hidden participant keeps: no page of a viewer opens either.
            ("", "answers") | (_, "kept") if self.nominations => return None,
            _ if self.nominations && Self::NOMINATION_WORDS.contains(&name) => Self::open(said),
            (_, "cloudHeaders" | "lastTextPreview") => return None,
            (_, "slotConfig") | ("" | "configs", "config") => self.settings(said),
            (_, "slotValues") | ("sets", "values" | "seed") | ("makerNow", _) => Self::values(|id| self.open.contains(id), said),
            (_, "savedCommand") | ("launch", "command") | ("service", "cmdline") => Self::program(said),
            // The label of a command its owner wrote is that command's first letters.
            (_, "cellLabel") if Self::own_command(row) => row.get("savedCommand").map_or_else(|| Self::closed(said), Self::program),
            ("aliases", "commands") => Self::commands(said, self.tells(row.get("id"))),
            ("commandOffers", "command") => Self::commands(said, self.tells(row.get("alias"))),
            ("aliases", "valueNotes") => if self.tells(row.get("id")) { Self::open(said) } else { Self::hidden(said) },
            // The words of two roles stand in the row of a build beside its settings too.
            (_, "specType") if self.closes(AliasRole::DraftType) => Self::closed(said),
            ("cellMeta", "targetLang") if self.closes(AliasRole::TargetLanguage) => Self::closed(said),
            // Of a command that only starts a machine names the first letters of its line in the place of a model.
            (_, "model" | "modelPath") if Self::named_by_a_line(row) => Self::closed(said),
            // A run of an assembly the caravan kept no record of is called by the words of its machine too, and the journal of an older release may hold a
            // piece cut out of them: no sign tells that from a name.
            ("runs", "name") if row.get("kept") == Some(&Value::Bool(false)) => Self::closed(said),
            // Of a file that does not read its name is said and a place in it, and never a word of it (`files::Unread`): told whole.
            ("unreadLists", _) => said.clone(),
            // A port of the old kind keeps its key in its route.
            (_, "apiKey") => Self::closed(said),
            ("cloudAccounts", "baseUrl") | ("oauthConfig", "tokenUrl") | ("git" | "archive" | "link", "url") => Self::address(said),
            // The path an engine is asked for its health at, as the settings of a build say it too (`CLOSED`).
            ("launch", "health") => Self::closed(said),
            // What else an account signs in with: no page of a viewer reads it.
            ("oauthConfig", _) => Self::hidden(said),
            // The words of an engine, as its log and its machine pass them on.
            (_, "commandHistory" | "lastError" | "startingTail")
            | ("crash", "reason" | "tail" | "startFailed")
            | ("status" | "run" | "waits" | "history" | "startRefusal" | "refused" | "why", "error")
            // An installation ends in the words of the programs it ran, the addresses they went to among them.
            | ("installed" | "installedEngines", "error")
            // Why an engine beside the caravan's own did not do what it was asked, in the words of its server.
            | ("serverError" | "actionError" | "downloadError", "error")
            // Why the text of a package does not read, in the words of that text.
            | ("engines", "unreadable")
            | ("loadFailures", "line")
            // A refusal's own words may repeat the value it refuses, or what the engine said.
            | ("params", "value" | "word" | "token" | "reasons" | "why" | "error" | "command") => Self::hidden(said),
            (OnDemandMark::FIELD, "why") if row.get("state").and_then(Value::as_str) == Some("failed") => Self::hidden(said),
            // Why a client's requests came to nothing, counted beside the client: another server may have named it.
            ("items", "reason") if row.contains_key("method") => OthersWords::kind(said),
            // The last lines an installation printed, and the caravan's own refusals.
            ("", "lines") | (_, "error" | "summary")
            // What a person wrote freely of a build, of a model, of an alias, of an engine.
            | ("", "cellNotes" | "cellModelNotes" | "notes" | "comments") | (_, "comment" | "note") => Self::open(said),
            // Of a model too. A refusal names so the words it is told with, and those have rows of their own above.
            ("", "params") if row.contains_key("comments") => Self::open(said),
            _ => self.below(name, said),
        })
    }

    /// Whether an alias whose values may not be read holds `role`.
    fn closes(&self, role: AliasRole) -> bool {
        self.roles.get(role.id()) == Some(&false)
    }

    /// Whether the values of the alias `id` may be read.
    fn tells(&self, id: Option<&Value>) -> bool {
        id.and_then(Value::as_str).is_some_and(|id| self.open.contains(id))
    }

    /// What an alias gives its engines (`ShownLine::commands`), with this account's mark in the place of the dots.
    fn commands(said: &Value, open: bool) -> Value {
        Self::leaves(&ShownLine::commands(said, open), |word| word.as_str().map_or_else(|| word.clone(), Self::marked))
    }

    /// Whether `row` is a build of a command its owner wrote.
    fn own_command(row: &Map<String, Value>) -> bool {
        let config = row.get("slotConfig").and_then(Value::as_object);
        config.is_some_and(|config| RunnerRegistry::runner_id_in(config) == RunnerRegistry::OWN_COMMAND)
    }

    /// Whether the model of `row` stands there in words of its machine that may be a line or a piece of one. A build the caravan keeps is named by its
    /// record, and never by such words (`TopologyServer::live_facts`).
    fn named_by_a_line(row: &Map<String, Value>) -> bool {
        let kept = row.get("slotConfig").and_then(Value::as_object).is_some_and(|settings| !settings.is_empty());
        !kept && row.get("modelPath").and_then(Value::as_str).is_some_and(ShownLine::may_be_line)
    }

    /// The mark in the place of each word of `said`: what there is stays told, its numbers too, and an empty word is still no word.
    fn hidden(said: &Value) -> Value {
        Self::leaves(said, |word| if word.is_string() { Self::closed(word) } else { word.clone() })
    }

    /// The mark in the place of a value whole, whatever it is, where there is one.
    fn closed(said: &Value) -> Value {
        if said.is_null() || said.as_str() == Some("") { said.clone() } else { Value::from(Self::MARK) }
    }

    /// `text`, whose secrets are dots, with this account's mark in their place.
    fn marked(text: &str) -> Value {
        Value::from(text.replace(ShownLine::MASK, Self::MARK))
    }

    /// A value that may be read, but for the secrets inside it.
    fn open(said: &Value) -> Value {
        Self::leaves(said, |word| match word.as_str().and_then(ShownLine::word) {
            Some(seen) => Self::marked(&seen),
            None => word.clone(),
        })
    }

    /// Of a server's address, where the server is and nothing else.
    fn address(said: &Value) -> Value {
        said.as_str().and_then(BaseUrl::origin).map_or_else(|| Self::closed(said), Value::from)
    }

    /// The cards the parts of a build lie on: their numbers, the shares of a pair and its mode.
    fn cards(said: &Value) -> Value {
        Self::leaves(said, |word| match word.as_str() {
            Some(mode) if !PackCards::MODES.contains(&mode) => Self::closed(word),
            _ => word.clone(),
        })
    }

    /// `said` with each word and each number of it as `seen` tells it: its fields and its rows stay.
    pub(super) fn leaves(said: &Value, seen: fn(&Value) -> Value) -> Value {
        match said {
            Value::Array(rows) => Value::Array(rows.iter().map(|row| Self::leaves(row, seen)).collect()),
            Value::Object(fields) => {
                Value::Object(fields.iter().map(|(name, said)| (name.clone(), Self::leaves(said, seen))).collect())
            }
            plain => seen(plain),
        }
    }

    fn each(said: &Value, seen: impl Fn(&str, &Value) -> Value) -> Value {
        match said {
            Value::Object(fields) => {
                Value::Object(fields.iter().map(|(name, said)| (name.clone(), seen(name, said))).collect::<Map<_, _>>())
            }
            other => Self::closed(other),
        }
    }

    /// The settings of a build. A field the caravan does not know is hidden: a new one is, until it is let here.
    fn settings(&self, said: &Value) -> Value {
        Self::each(said, |name, said| match name {
            RoleWords::KEY => Self::values(|role| self.roles.get(role) == Some(&true), said),
            _ if name == CompanionCards::KEY.name() => Self::cards(said),
            "ENV" => Self::variables(said),
            "COMMAND" => Self::program(said),
            _ if Self::CLOSED.iter().any(|field| field.name() == name) => Self::closed(said),
            _ if ConfigFields::holds(name) => Self::open(said),
            _ => Self::closed(said),
        })
    }

    /// The values of a build, each under its alias or the role of it, and told where `open` says so of that name.
    fn values(open: impl Fn(&str) -> bool, said: &Value) -> Value {
        Self::each(said, |name, said| if open(name) { Self::open(said) } else { Self::closed(said) })
    }

    /// The variables of a build: their names, and the values of those that say its card.
    fn variables(said: &Value) -> Value {
        let Some(text) = said.as_str() else { return Self::closed(said) };
        let mut card = false;
        let seen = text.split_inclusive(['\n', ',']).map(|row| {
            let end = row.trim_end_matches(['\n', ',']).len();
            let (row, sign) = row.split_at(end);
            let plain = |value: &str| {
                value.len() <= 64
                    && value.chars().all(|letter| {
                        letter.is_ascii_alphanumeric() || matches!(letter, ' ' | '"' | '\'' | ':' | '-' | '_' | '.')
                    })
            };
            let seen = match EnvField::pairs(Some(&Value::from(row))).pop() {
                Some((name, value)) => {
                    card = Self::CARD.contains(&name.as_str()) && plain(&value) && SecretSigns::covered(&value, "").is_none();
                    if card || value.is_empty() { row.to_string() } else { format!("{name}={}", Self::MARK) }
                }
                // `CUDA_VISIBLE_DEVICES=0,1`: the list of cards goes on.
                None if row.trim().is_empty()
                    || (card && row.chars().all(|letter| matches!(letter, '0'..='9' | ' ' | '"' | '\''))) =>
                {
                    row.to_string()
                }
                None => {
                    card = false;
                    Self::MARK.to_string()
                }
            };
            seen + sign
        });
        Value::from(seen.collect::<String>())
    }

    /// The name of the program a line starts, and nothing else of the line.
    fn program(said: &Value) -> Value {
        let line = Coerce::stripped(Some(said));
        if line.is_empty() { Self::closed(said) } else { Self::marked(&ShownLine::program(&line)) }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
