//! The values a build gives its aliases (`slot.values`, issue #650 step 1, plan #627 B6): one word or one switch per alias ID. A word
//! is kept as it was written (`0.70` stays `0.70`), so a line built from it says the same bytes the fields said.

use super::{AliasRecord, PlacedValue};
use rules::AppError;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One alias's value in a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildValue {
    /// The word of a Number, Text, List or File alias, as written.
    Word(String),
    /// The state of an on/off alias.
    Switch(bool),
    /// A selected place with its file, number or list choice.
    Placed(PlacedValue),
}

impl BuildValue {
    /// The value one JSON value says: a string or a number is a word, `true` and `false` a switch. `null` and an empty word say no
    /// value at all, which is not a value of its own: the alias then writes nothing.
    pub fn read(raw: &Value) -> Result<Option<Self>, AppError> {
        match raw {
            Value::Null => Ok(None),
            Value::Bool(on) => Ok(Some(Self::Switch(*on))),
            Value::String(word) => {
                let word = word.trim();
                Ok((!word.is_empty()).then(|| Self::Word(word.to_string())))
            }
            Value::Number(number) => Ok(Some(Self::Word(number.to_string()))),
            Value::Object(_) => PlacedValue::read(raw).map(Self::Placed).map(Some),
            Value::Array(_) => Err(AppError::new("an alias value is a word, a number, true or false")),
        }
    }

    /// Whether it writes a word by `command`: not where its alias has none, nor where the command says nothing of this value, as a switch with no word for
    /// «выкл».
    fn writes(&self, command: Option<&super::AliasCommand>) -> bool {
        command.is_some_and(|command| match self {
            Self::Placed(_) => true,
            Self::Word(_) | Self::Switch(_) => command.render_words(&self.json()).map_or(true, |words| !words.is_empty()),
        })
    }

    /// The value as it is stored and as a command renders it (`AliasCommand::render_words`).
    pub fn json(&self) -> Value {
        match self {
            Self::Word(word) => json!(word),
            Self::Switch(on) => json!(on),
            Self::Placed(placed) => placed.json(),
        }
    }
}

/// The values of one build, by alias ID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildValues {
    by_alias: BTreeMap<String, BuildValue>,
}

impl BuildValues {
    /// The key a build keeps its values under (`topology.serverSlots[<cell>].values`).
    pub const KEY: &'static str = "values";

    /// Why the migration could not put this build on values.
    pub const REFUSED_KEY: &'static str = "valuesRefused";

    /// A build left on fields has no values, even if damaged data also contains a values object.
    pub fn stored(slot: &Value) -> Result<Option<Self>, AppError> {
        if slot.get(Self::REFUSED_KEY).is_some_and(|reasons| !reasons.is_null())
            || !slot.get(Self::KEY).is_some_and(Value::is_object)
        {
            return Ok(None);
        }
        Self::of_slot(slot).map(Some)
    }

    /// A stored reason may contain original command arguments, paths or secret values. Rebuild the
    /// diagnosis with known config names only. Opaque old messages have no safe text to reuse.
    fn field_names(raw: &str) -> Vec<&str> {
        let head = raw.split_once('=').map_or(raw, |(name, _)| name);
        head.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|name| crate::config::fields::ConfigFields::ALL.contains(name))
            .collect()
    }

    pub(crate) fn diagnosis(raw: &str) -> String {
        let names = Self::field_names(raw);
        let issue = if raw.contains("no alias") || raw.contains("no command") {
            "no matching alias command"
        } else if raw.contains("differ") {
            "fields require different alias values"
        } else if raw.contains("exceeds") || raw.contains("below") {
            "value outside the allowed range"
        } else if raw.starts_with("changed:") || raw.starts_with("lost:") || raw.starts_with("added:") {
            "the launch command changed"
        } else {
            "cannot verify the alias values"
        };
        let subject = if names.is_empty() { "Assembly".to_string() } else { names.join(", ") };
        format!("{subject}: {issue}. Check the aliases in Settings.")
    }

    /// Sanitise only diagnostic text. The structured admin comparison and saved record stay exact.
    pub(crate) fn diagnoses(raw: &Value) -> Vec<String> {
        raw.as_array().into_iter().flatten().filter_map(Value::as_str).map(Self::diagnosis).collect()
    }

    /// Only an explicit object (including an empty one) can start a build from alias commands.
    pub fn for_start(slot: &Value) -> Result<Self, AppError> {
        let reasons = slot.get(Self::REFUSED_KEY).filter(|value| !value.is_null());
        if let Some(values) = Self::stored(slot)? {
            return Ok(values);
        }
        let fields: Vec<_> = reasons
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .flat_map(Self::field_names)
            .collect();
        let translated = if fields.is_empty() { String::new() } else { format!(" ({})", fields.join(", ")) };
        let reasons = reasons.map(Self::diagnoses).unwrap_or_default().join(" "); // absent-ok: no saved diagnosis
        let detail = if reasons.is_empty() { reasons } else { format!(" {reasons}") };
        Err(AppError::with_status(
            format!("This assembly needs alias values.{detail} Open Settings and select “Put the assembly onto these values”."),
            409,
        )
        .said("buildStartNeedsValues", [("reasons", translated)]))
    }

    /// The values of a stored build. A build that keeps none has none: it is a build on its fields.
    pub fn of_slot(slot: &Value) -> Result<Self, AppError> {
        Self::read(slot.get(Self::KEY))
    }

    /// The values a JSON object says, by alias ID. Absent is no values; anything but an object is refused.
    pub fn read(raw: Option<&Value>) -> Result<Self, AppError> {
        let Some(raw) = raw.filter(|raw| !raw.is_null()) else {
            return Ok(Self::default());
        };
        let object = raw.as_object().ok_or_else(|| AppError::new("values must be an object of alias IDs"))?;
        let mut by_alias = BTreeMap::new();
        for (alias, value) in object {
            if let Some(value) = BuildValue::read(value).map_err(|error| AppError::new(format!("{alias}: {}", error.message)))? {
                by_alias.insert(alias.clone(), value);
            }
        }
        Ok(Self { by_alias })
    }

    /// The value of alias `alias`; none where the build gives it none.
    pub fn get(&self, alias: &str) -> Option<&BuildValue> {
        self.by_alias.get(alias)
    }

    /// Give alias `alias` the value `value`.
    pub fn put(&mut self, alias: &str, value: BuildValue) {
        self.by_alias.insert(alias.to_string(), value);
    }

    /// Clear an optional role when reverting to one card.
    pub fn remove(&mut self, alias: &str) {
        self.by_alias.remove(alias);
    }

    /// Ordinary scalar builds need no placement checks.
    pub fn placed(&self) -> bool {
        self.by_alias.values().any(|v| matches!(v, BuildValue::Placed(_)))
    }

    /// Whether the build gives no alias a value.
    pub fn is_empty(&self) -> bool {
        self.by_alias.is_empty()
    }

    /// Only a temporary single-card copy follows a group pin. Multi-card values stay ordered.
    pub(super) fn pin_parts(&mut self, card: u32) {
        for value in self.by_alias.values_mut() {
            if let BuildValue::Placed(placed) = value
                && matches!(placed.at, super::Destination::Card(_))
            {
                placed.at = super::Destination::Card(card);
            }
        }
    }

    /// The aliases given a value, in ID order.
    pub fn aliases(&self) -> impl Iterator<Item = &str> {
        self.by_alias.keys().map(String::as_str)
    }

    /// The values as stored.
    pub fn json(&self) -> Value {
        Value::Object(self.by_alias.iter().map(|(alias, value)| (alias.clone(), value.json())).collect::<Map<_, _>>())
    }

    /// One value against its alias on engine ID `engine_id`: an alias that exists, a value its template takes, a List word among the choices of
    /// that engine ID.
    fn check_one(id: &str, value: &BuildValue, aliases: &[AliasRecord], engine_id: &str) -> Result<(), AppError> {
        let alias =
            aliases.iter().find(|alias| alias.id == id).ok_or_else(|| AppError::with_status(format!("no alias {id}"), 404))?;
        let choices = alias.commands.get(engine_id).and_then(super::AliasCommand::choices);
        let scalar = if let BuildValue::Placed(place) = value {
            place.check(alias, engine_id)?;
            let Some(word) = &place.word else { return Ok(()) };
            json!(word)
        } else {
            value.json()
        };
        alias.template.check_input(&scalar, choices).map_err(|mut error| {
            error.message = format!("{} ({id}): {error}", alias.name);
            // A page says the refusal in its reader's words, and the alias by its name before them (static/js/i18n.js `errorWords`).
            if let Some(said) = &mut error.said {
                said.params.insert("inputAlias".to_string(), alias.name.clone());
            }
            error
        })
    }

    /// Each value against its alias on the build's engine ID `engine_id` (`check_one`). Two aliases that write one flag on it are refused together
    /// (`Aliases::check_value_flag_conflicts`).
    pub fn check(&self, aliases: &[AliasRecord], engine_id: &str) -> Result<(), AppError> {
        for (id, value) in &self.by_alias {
            Self::check_one(id, value, aliases, engine_id)?;
        }
        let valued: Vec<&str> = self.aliases().collect();
        if !self.placed() {
            return super::Aliases::check_value_flag_conflicts(aliases, engine_id, &valued);
        }
        let mut active = aliases.to_vec();
        for alias in &mut active {
            if let Some(BuildValue::Placed(selected)) = self.get(&alias.id) {
                let words = PlacedValue::pattern(alias, engine_id, selected.at)?.to_vec();
                alias.commands.insert(engine_id.to_owned(), super::AliasCommand::Words { words });
            }
        }
        super::Aliases::check_value_flag_conflicts(&active, engine_id, &valued)
    }

    /// The aliases whose values write a word in the lines of engine ID `engine_id`.
    pub(crate) fn written(&self, aliases: &[AliasRecord], engine_id: &str) -> BTreeSet<&str> {
        let command = |id: &str| aliases.iter().find(|alias| alias.id == id).and_then(|alias| alias.commands.get(engine_id));
        self.by_alias.iter().filter(|(id, value)| value.writes(command(id))).map(|(id, _)| id.as_str()).collect()
    }

    /// The values of a build of engine ID `from` that engine ID `to` takes, and the ones that turn there (`ValueTurn`, #760). A value that writes nothing
    /// on either is no setting of the build's line, and goes along unsaid. None stands for an engine ID whose line writes no value at all.
    pub(crate) fn taken_from(&self, aliases: &[AliasRecord], from: Option<&str>, to: Option<&str>) -> (Self, Vec<TurnedValue>) {
        let (mut taken, mut turned) = (Self::default(), Vec::new());
        for (id, value) in &self.by_alias {
            let alias = aliases.iter().find(|alias| alias.id == *id);
            let command = |engine_id: Option<&str>| alias.and_then(|alias| alias.commands.get(engine_id?));
            let writes = |engine_id: Option<&str>| value.writes(command(engine_id));
            let taken_there = to.is_none_or(|to| Self::check_one(id, value, aliases, to).is_ok());
            let turn = match (taken_there, command(to)) {
                (false, Some(_)) => Some(ValueTurn::NotTaken),
                (false, None) => Some(ValueTurn::NoCommand),
                (true, None) => writes(from).then_some(ValueTurn::NoCommand),
                (true, Some(_)) => (writes(to) && !writes(from)).then_some(ValueTurn::Begins),
            };
            if !turn.is_some_and(ValueTurn::leaves) {
                taken.put(id, value.clone());
            }
            if let Some(turn) = turn {
                let name = alias.map_or_else(|| id.clone(), |alias| alias.name.clone());
                turned.push(TurnedValue { alias: id.clone(), name, value: value.json(), turn });
            }
        }
        (taken, turned)
    }
}

/// What becomes of a value as its build goes to another engine ID, where that is not what it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueTurn {
    /// It is left behind: that engine ID has no command for its alias.
    NoCommand,
    /// It is left behind: that engine ID has a command for the alias, and does not take this value of it.
    NotTaken,
    /// It goes along and begins to act: it writes words there, and wrote none where its build stood.
    Begins,
}

impl ValueTurn {
    /// Whether the build loses the value.
    pub(crate) fn leaves(self) -> bool {
        match self {
            Self::NoCommand | Self::NotTaken => true,
            Self::Begins => false,
        }
    }
}

/// A value of a build that turns on another engine ID.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TurnedValue {
    /// Its alias, by ID and by name.
    pub(crate) alias: String,
    pub(crate) name: String,
    pub(crate) value: Value,
    pub(crate) turn: ValueTurn,
}

impl TurnedValue {
    /// The value in the words of a refusal: a word as it is, a part of the model by its file or its number, else by its place.
    pub(crate) fn text(&self) -> String {
        let said = self.value.get("value").or_else(|| self.value.get("place")).unwrap_or(&self.value);
        said.as_str().map_or_else(|| said.to_string(), str::to_string)
    }
}
