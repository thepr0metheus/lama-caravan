//! An agent's offers of commands for an engine ID's aliases (`commandOffers`, #714). An agent that installed an engine reads its
//! `--help` and offers, for each alias, the command the engine takes or why it takes none; it never writes the dictionary of aliases.
//! A person chooses in the window «Команды алиасов» which offers go into the dictionary (`take`) and which do not (`decline`).
//!
//! Each offer is checked by the dictionary's own rule for the alias on the ID (`CommandTarget`) before anything is written. An alias has
//! one offer at most, and it remembers how it stands: waiting, taken, declined. A `put` that names the field adds its list: an alias it
//! names gets the offer in place of its waiting one, and every offer it does not name stays — the agent's text asks only for the aliases
//! with no command and no offer (plan 21064, rule 2), and a person, not an agent, leaves an offer out. An offer for an alias a person
//! decided is refused with 409 by its alias. A `put` that does not name the field keeps them all, as it keeps the line. A row keeps 512
//! offers at most, counted after the `put`. The offers live in the row: they go with it, and survive a restart.

use super::{EngineIdLaunch, EngineIdRow};
use crate::domain::aliases::{AliasCommand, AliasCommandRule, AliasPart, AliasRecord, AliasTemplate, Aliases, OperatorFlags};
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};

/// How an offer stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferState {
    /// Waits for a person's choice.
    Waiting,
    /// Copied into the dictionary by a person.
    Taken,
    /// Left out by a person.
    Declined,
}

impl OfferState {
    const ALL: [Self; 3] = [Self::Waiting, Self::Taken, Self::Declined];

    /// Its word in the row and in a list.
    pub fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Taken => "taken",
            Self::Declined => "declined",
        }
    }

    fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }
}

/// What an agent offers for one alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfferWords {
    /// The alias's command for the ID, in the dictionary's form (`AliasCommand::json`).
    Command(Value),
    /// Why the engine takes none, in the agent's words: a person reads them, and never takes them.
    NoCommand(String),
}

/// One alias's offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOffer {
    /// The alias's ID (`u-…`).
    pub alias: String,
    /// Its command, or why there is none.
    pub words: OfferWords,
    /// How it stands.
    pub state: OfferState,
}

impl CommandOffer {
    fn json(&self) -> Value {
        let mut out = Map::new();
        out.insert("alias".to_string(), json!(self.alias));
        match &self.words {
            OfferWords::Command(command) => out.insert("command".to_string(), command.clone()),
            OfferWords::NoCommand(why) => out.insert("none".to_string(), json!(why)),
        };
        out.insert("state".to_string(), json!(self.state.word()));
        Value::Object(out)
    }

    fn read_stored(raw: &Value) -> Result<Self, String> {
        let fields = raw.as_object().filter(|fields| fields.len() == 3).ok_or("an offer is not one")?;
        let alias =
            fields.get("alias").and_then(Value::as_str).filter(|alias| !alias.is_empty()).ok_or("an offer names no alias")?;
        let words = match (fields.get("command"), fields.get("none")) {
            (Some(command), None) if command.is_object() => OfferWords::Command(command.clone()),
            (None, Some(Value::String(why))) if CommandOffers::fits_none(why) => OfferWords::NoCommand(why.clone()),
            _ => return Err(format!("the offer of {alias} says neither a command nor why there is none")),
        };
        let state = fields.get("state").and_then(Value::as_str).and_then(OfferState::read);
        let state = state.ok_or_else(|| format!("the offer of {alias} has no state"))?;
        Ok(Self { alias: alias.to_string(), words, state })
    }
}

/// An ID's offers, in the order they came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOffers {
    offers: Vec<CommandOffer>,
}

impl CommandOffers {
    /// The field of a row and of a `put`.
    pub const FIELD: &'static str = "commandOffers";
    /// The most offers one row keeps.
    pub(super) const MOST: usize = 512;
    /// The longest words of an offer of no command.
    pub(super) const NONE_MOST: usize = 200;

    /// No offers: a new row, an old one.
    pub fn none() -> Self {
        Self { offers: Vec::new() }
    }

    /// Every offer, in the order they came.
    pub fn all(&self) -> &[CommandOffer] {
        &self.offers
    }

    /// The list a row says.
    pub fn json(&self) -> Value {
        Value::Array(self.offers.iter().map(CommandOffer::json).collect())
    }

    /// The offers a stored row keeps: none for an old one.
    pub(super) fn read_stored(raw: Option<&Value>) -> Result<Self, String> {
        let Some(raw) = raw else {
            return Ok(Self::none());
        };
        let list = raw.as_array().filter(|list| list.len() <= Self::MOST).ok_or("commandOffers is not a list of offers")?;
        let offers = list.iter().map(CommandOffer::read_stored).collect::<Result<Vec<_>, _>>()?;
        let mut seen = HashSet::new();
        if let Some(twice) = offers.iter().find(|offer| !seen.insert(offer.alias.as_str())) {
            return Err(format!("{} is offered twice", twice.alias));
        }
        Ok(Self { offers })
    }

    /// Writes the offers into a stored row: none when there are none, so an old caravan reads the row as it wrote it.
    pub(super) fn store(&self, row: &mut Map<String, Value>) {
        if !self.offers.is_empty() {
            row.insert(Self::FIELD.to_string(), self.json());
        }
    }

    /// The offers with `aliases`' waiting ones settled as `state`: what `take` leaves (`Taken`), or `decline` of all (`Declined`).
    pub(super) fn settled(&self, aliases: &[String], state: OfferState) -> Self {
        let mut offers = self.offers.clone();
        for offer in offers.iter_mut().filter(|offer| offer.state == OfferState::Waiting && aliases.contains(&offer.alias)) {
            offer.state = state;
        }
        Self { offers }
    }

    /// How many commands wait for a person's choice: an offer of no command is none, and stays as it is when a person took the rest.
    pub fn commands_waiting(&self) -> usize {
        let waits = |offer: &&CommandOffer| offer.state == OfferState::Waiting && matches!(offer.words, OfferWords::Command(_));
        self.offers.iter().filter(waits).count()
    }

    /// The aliases whose offers wait.
    pub(super) fn waiting(&self) -> Vec<String> {
        self.offers.iter().filter(|offer| offer.state == OfferState::Waiting).map(|offer| offer.alias.clone()).collect()
    }

    /// What a `put` leaves of the offers: `kept` (the row's, none for a new row) when `raw` is not given; else `kept` with `raw`'s list
    /// added — an alias's waiting offer changed in its place, a new alias's offer after the rest. Every offer is checked, and the row's
    /// count, before any is kept (`CommandTarget`): the stored row is read back by the same bound (`read_stored`).
    pub(super) fn offered(kept: Self, raw: Option<&Value>, target: &CommandTarget<'_>) -> Result<Self, AppError> {
        let list = match raw {
            None => return Ok(kept),
            Some(Value::Array(list)) if list.len() <= Self::MOST => list,
            Some(_) => return Err(AppError::new(format!("{} must be a list of at most {} offers", Self::FIELD, Self::MOST))),
        };
        if !list.is_empty() {
            target.reached()?;
        }
        let mut offers = kept.offers;
        let mut seen = HashSet::new();
        for item in list {
            let offer = Self::read_input(item, target)?;
            if !seen.insert(offer.alias.clone()) {
                return Err(AppError::new(format!("alias {} is offered twice", offer.alias)));
            }
            match offers.iter_mut().find(|old| old.alias == offer.alias) {
                Some(done) if done.state != OfferState::Waiting => {
                    return Err(AppError::with_status(
                        format!("alias {}: a person {} its offer on {} already", offer.alias, done.state.word(), target.label),
                        409,
                    ));
                }
                Some(waiting) => *waiting = offer,
                None => offers.push(offer),
            }
        }
        if offers.len() > Self::MOST {
            return Err(AppError::new(format!(
                "{}: a row keeps at most {} offers, and these would make {}",
                target.label,
                Self::MOST,
                offers.len()
            )));
        }
        Ok(Self { offers })
    }

    fn read_input(raw: &Value, target: &CommandTarget<'_>) -> Result<CommandOffer, AppError> {
        let fields = raw
            .as_object()
            .filter(|fields| fields.keys().all(|key| matches!(key.as_str(), "alias" | "command" | "none")))
            .ok_or_else(|| AppError::new("an offer is {alias, command} or {alias, none}"))?;
        let alias = fields.get("alias").and_then(Value::as_str).map(Coerce::strip).filter(|alias| !alias.is_empty());
        let alias = alias.ok_or_else(|| AppError::new("an offer names its alias"))?;
        target.entry(alias)?;
        let words = match (fields.get("command"), fields.get("none")) {
            (Some(command), None) => {
                let checked = target.command(alias, command)?.json();
                let asked = json!({"commands": {target.label: checked.clone()}});
                OperatorFlags::check(&asked).map_err(|error| CommandTarget::named(alias, error))?;
                OfferWords::Command(checked)
            }
            (None, Some(Value::String(why))) if Self::fits_none(Coerce::strip(why)) => {
                OfferWords::NoCommand(Coerce::strip(why).to_string())
            }
            (None, Some(_)) => {
                return Err(AppError::new(format!("alias {alias}: none is 1–{} characters of text", Self::NONE_MOST)));
            }
            _ => return Err(AppError::new(format!("alias {alias}: an offer says a command or why there is none, one of them"))),
        };
        Ok(CommandOffer { alias: alias.to_string(), words, state: OfferState::Waiting })
    }

    fn fits_none(why: &str) -> bool {
        !why.is_empty() && why.chars().count() <= Self::NONE_MOST && !why.chars().any(char::is_control)
    }
}

/// The engine ID a command of an alias is meant for, and the dictionary's rule for it: the alias's template, its part, its role, the
/// engine's reserved flags (`AliasCommandRule::for_alias`, `Aliases::check_role_fit`). An offer and a command a person takes from
/// another ID are both checked by it, so neither reaches the dictionary in a form the dictionary would refuse.
pub(super) struct CommandTarget<'a> {
    pub(super) doc: &'a Document,
    pub(super) registry: &'a RunnerRegistry,
    /// The ID's number, or the words for one not made yet.
    pub(super) label: &'a str,
    pub(super) engine: Option<&'a str>,
    pub(super) launch: Option<&'a EngineIdLaunch>,
}

impl<'a> CommandTarget<'a> {
    /// The words of a new row, whose number is given only when it is written.
    pub(super) const NEW: &'static str = "the new engine id";

    /// The target of `row`.
    pub(super) fn of(doc: &'a Document, registry: &'a RunnerRegistry, row: &'a EngineIdRow) -> Self {
        Self { doc, registry, label: &row.number, engine: row.engine.as_deref(), launch: row.launch.as_ref() }
    }

    /// The alias `alias` of the dictionary (404 when there is none).
    pub(super) fn entry(&self, alias: &str) -> Result<&'a Value, AppError> {
        self.doc
            .get("paramEntries")
            .and_then(|entries| entries.get(alias))
            .filter(|entry| AliasRecord::is_new_shape(entry))
            .ok_or_else(|| AppError::with_status(format!("no alias {alias}"), 404))
    }

    /// Whether a command of an alias reaches the target's engine: always for an ID that starts by its runner; for one that starts by
    /// its own line, only through `{commands}` in it (`AdapterAssets::expand_command`). Else the refusal, which an offer gets and a
    /// row of the window shows until the place is back (the review of !1205, 3).
    pub(super) fn reached(&self) -> Result<(), AppError> {
        match self.launch {
            Some(launch) if !launch.uses_commands() => Err(AppError::new(format!(
                "{}: add {{commands}} to the launch line first: without it no alias's command reaches the engine",
                self.label
            ))),
            Some(_) | None => Ok(()),
        }
    }

    /// `raw` as the command of `alias` on the target, or the refusal of it, named by the alias: the target's line takes no command
    /// (`reached`), or the dictionary's rule refuses this one.
    pub(super) fn command(&self, alias: &str, raw: &Value) -> Result<AliasCommand, AppError> {
        let entry = self.entry(alias)?;
        self.reached().map_err(|error| Self::named(alias, error))?;
        let checked = AliasTemplate::read(entry.get("template")).and_then(|template| {
            let part = AliasPart::read(entry.get("part"), &template)?;
            let command = AliasCommandRule::for_alias(raw, &template, part.as_ref(), self.registry, self.label, self.engine)?;
            match Aliases::parse_role_field(entry.get("role"))? {
                Some(role) => {
                    Aliases::check_role_fit(role, &template, &BTreeMap::from([(self.label.to_string(), command.clone())]))?
                }
                None => command.check_places(None, self.label)?,
            }
            Ok(command)
        });
        checked.map_err(|error| Self::named(alias, error))
    }

    /// `error` named by the alias it refuses.
    pub(super) fn named(alias: &str, error: AppError) -> AppError {
        AppError { message: format!("alias {alias}: {}", error.message), ..error }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
pub(super) mod tests;
