//! Commands of the aliases copied to an engine ID: all of another ID's at once when the ID is made (`copyCommandsFrom`), or the ones a
//! person chose in the window «Команды алиасов» from an agent's offers or another ID (`preview`, `take`, `decline`, #714).

use super::offers::{CommandTarget, OfferState, OfferWords};
use super::{EngineIdRow, EngineIds, EngineIdsState, RowKey};
use crate::domain::aliases::{AliasCommandRule, AliasRecord, AliasTemplate};
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use net::Sha256;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

impl EngineIds {
    /// Check the raw commands that would reach the target before touching the ID, its slots or any alias.
    /// Reading through the alias list would silently skip a row if even one of its commands failed to parse.
    pub(super) fn check_target_commands(
        doc: &Document,
        registry: &RunnerRegistry,
        source: &str,
        engine: Option<&str>,
    ) -> Result<(), AppError> {
        let entries = doc.get("paramEntries").and_then(Value::as_object);
        for (id, entry) in entries.into_iter().flatten() {
            let Some(command) = entry.get("commands").and_then(|commands| commands.get(source)).filter(|cmd| !cmd.is_null())
            else {
                continue;
            };
            AliasTemplate::read(entry.get("template"))
                .and_then(|template| {
                    let part = crate::domain::aliases::AliasPart::read(entry.get("part"), &template)?;
                    let parsed = AliasCommandRule::for_alias(command, &template, part.as_ref(), registry, source, engine)?;
                    let role = crate::domain::aliases::Aliases::parse_role_field(entry.get("role"))?;
                    parsed.check_places(role, source)
                })
                .map_err(|error| AppError { message: format!("alias {id}: {error}"), ..error })?;
        }
        Ok(())
    }

    /// The ID whose commands a new one starts with. One with none left is refused: the new ID came without a command and without a word.
    pub(super) fn parse_copy_from(
        doc: &Document,
        state: &EngineIdsState,
        body: &Value,
        is_edit: bool,
    ) -> Result<Option<String>, AppError> {
        let Some(raw) = body.get("copyCommandsFrom").filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let source = raw.as_str().map(Coerce::strip).filter(|s| !s.is_empty());
        let source = source.ok_or_else(|| AppError::new("copyCommandsFrom must be an engine id number"))?;
        if is_edit {
            return Err(AppError::new("copyCommandsFrom is only for a new engine id"));
        }
        if !state.ids.iter().any(|r| r.number == source) {
            return Err(AppError::with_status(format!("no engine id {source}"), 404));
        }
        if Self::commands_of(doc, source).is_empty() {
            return Err(AppError::with_status(format!("engine id {source} has no commands to copy"), 409)
                .said("engineIdNothingToCopy", [("id", source)]));
        }
        Ok(Some(source.to_string()))
    }

    pub(super) fn copy_commands(doc: &mut Document, from: &str, to: &str) -> Result<(), AppError> {
        let Some(entries) = doc.get_mut("paramEntries").and_then(Value::as_object_mut) else {
            return Ok(());
        };
        for entry in entries.values_mut() {
            if let Some(cmds) = entry.get_mut("commands").and_then(Value::as_object_mut)
                && let Some(cmd) = cmds.get(from).cloned()
            {
                cmds.insert(to.to_string(), cmd);
            }
        }
        Ok(())
    }
}

/// Where the commands a person chooses come from.
enum TakeSource {
    /// The agent's offers on the target that wait.
    Offers,
    /// Another engine ID's commands.
    Id(Box<EngineIdRow>),
}

impl TakeSource {
    const OFFERS: &'static str = "offers";

    /// Whether its commands are for `target`'s engine: an agent's offers are.
    fn same_engine(&self, target: &EngineIdRow) -> bool {
        match self {
            Self::Offers => true,
            Self::Id(row) => row.same_engine(target),
        }
    }
}

/// How one alias's row stands in the window.
enum RowStatus {
    /// It can be taken: the command as it would be written on the target.
    Ready(Value),
    /// The target has a command of the alias already: never written over.
    Exists,
    /// The agent says the engine has none.
    NoCommand,
    /// The dictionary's rule refuses the command on the target, in its words.
    Refused(String),
}

impl RowStatus {
    fn word(&self) -> &'static str {
        match self {
            Self::Ready(_) => "ready",
            Self::Exists => "exists",
            Self::NoCommand => "none",
            Self::Refused(_) => "refused",
        }
    }
}

/// One alias the window shows.
struct ShownRow {
    alias: String,
    name: Value,
    source: Value,
    none: Value,
    target: Value,
    status: RowStatus,
    checked: bool,
}

impl ShownRow {
    fn json(&self) -> Value {
        let refusal = match &self.status {
            RowStatus::Refused(why) => json!(why),
            RowStatus::Ready(_) | RowStatus::Exists | RowStatus::NoCommand => Value::Null,
        };
        json!({
            "alias": self.alias,
            "name": self.name,
            "source": self.source,
            "none": self.none,
            "target": self.target,
            "status": self.status.word(),
            "refusal": refusal,
            "checked": self.checked,
        })
    }
}

/// What the window «Команды алиасов» shows of one target and one source (#714), and its digest: SHA-256 of the target (number, key,
/// engine, version, line), of the source (and its key) and of every row. `take` builds it again and writes only when the digest is the
/// one shown: a change of any of them between the two refuses the write with 409.
struct CommandsShown {
    target: EngineIdRow,
    source: TakeSource,
    rows: Vec<ShownRow>,
}

impl CommandsShown {
    /// The rows of `body`'s target (`number`) and source (`from`: `offers` or another ID's number). `keys` for a write: the target's
    /// key (`rowId`) and another ID's (`fromRowId`) are asked then.
    fn of(doc: &Document, registry: &RunnerRegistry, state: &EngineIdsState, body: &Value, keys: bool) -> Result<Self, AppError> {
        let word = |key: &str| body.get(key).and_then(Value::as_str).map(Coerce::strip).filter(|word| !word.is_empty());
        let number = word("number").ok_or_else(|| AppError::new("number is required"))?;
        let find = |number: &str| {
            state
                .ids
                .iter()
                .find(|row| row.number == number)
                .cloned()
                .ok_or_else(|| AppError::with_status(format!("no engine id {number}"), 404))
        };
        let target = find(number)?;
        RowKey::check(&target, body, keys)?;
        let source = match word("from").ok_or_else(|| AppError::new("from is required: offers or an engine id's number"))? {
            TakeSource::OFFERS => TakeSource::Offers,
            same if same == number => return Err(AppError::new(format!("{number} takes no commands from itself"))),
            other => {
                let row = find(other)?;
                RowKey::check_said(&row, "fromRowId", body.get("fromRowId"), keys)?;
                TakeSource::Id(Box::new(row))
            }
        };
        let rows = Self::rows(doc, registry, &target, &source);
        Ok(Self { target, source, rows })
    }

    fn rows(doc: &Document, registry: &RunnerRegistry, target: &EngineIdRow, source: &TakeSource) -> Vec<ShownRow> {
        let entries = doc.get("paramEntries").and_then(Value::as_object);
        let alias = |id: &str| entries.and_then(|entries| entries.get(id)).filter(|entry| AliasRecord::is_new_shape(entry));
        let said: Vec<(String, OfferWords)> = match source {
            TakeSource::Offers => target
                .offers
                .all()
                .iter()
                .filter(|offer| offer.state == OfferState::Waiting && alias(&offer.alias).is_some())
                .map(|offer| (offer.alias.clone(), offer.words.clone()))
                .collect(),
            TakeSource::Id(row) => entries
                .into_iter()
                .flatten()
                .filter(|(_, entry)| AliasRecord::is_new_shape(entry))
                .filter_map(|(id, entry)| {
                    let command =
                        entry.get("commands").and_then(|commands| commands.get(&row.number)).filter(|c| !c.is_null())?;
                    Some((id.clone(), OfferWords::Command(command.clone())))
                })
                .collect(),
        };
        let rule = CommandTarget::of(doc, registry, target);
        let same_engine = source.same_engine(target);
        said.into_iter()
            .filter_map(|(id, words)| {
                let entry = alias(&id)?;
                let kept = entry.get("commands").and_then(|commands| commands.get(&target.number)).filter(|c| !c.is_null());
                let (source, none, status) = match (&words, kept) {
                    (OfferWords::Command(command), Some(_)) => (command.clone(), Value::Null, RowStatus::Exists),
                    (OfferWords::NoCommand(why), Some(_)) => (Value::Null, json!(why), RowStatus::Exists),
                    (OfferWords::NoCommand(why), None) => (Value::Null, json!(why), RowStatus::NoCommand),
                    (OfferWords::Command(command), None) => match rule.command(&id, command) {
                        Ok(checked) => (command.clone(), Value::Null, RowStatus::Ready(checked.json())),
                        Err(refused) => (command.clone(), Value::Null, RowStatus::Refused(refused.message)),
                    },
                };
                let checked = same_engine && matches!(status, RowStatus::Ready(_));
                let name = entry.get("name").cloned().unwrap_or(Value::Null);
                let target = kept.cloned().unwrap_or(Value::Null);
                Some(ShownRow { alias: id, name, source, none, target, status, checked })
            })
            .collect()
    }

    fn from(&self) -> (Value, Value) {
        match &self.source {
            TakeSource::Offers => (json!(TakeSource::OFFERS), Value::Null),
            TakeSource::Id(row) => (json!(row.number), json!(row.row_id())),
        }
    }

    fn digest(&self) -> String {
        let (from, from_key) = self.from();
        let launch = self.target.launch.as_ref().map(|launch| launch.command.clone());
        let shown = json!({
            "target": [self.target.number, self.target.row_id(), self.target.engine, self.target.version.json(), launch],
            "from": [from, from_key],
            "rows": self.rows.iter().map(ShownRow::json).collect::<Vec<_>>(),
        });
        Sha256::of(shown.to_string().as_bytes())
    }

    fn json(&self, state: &EngineIdsState, doc: &Document) -> Value {
        let (from, from_key) = self.from();
        json!({
            "ok": true,
            "number": self.target.number,
            "rowId": self.target.row_id(),
            "engine": self.target.engine,
            "version": self.target.version.json(),
            "from": from,
            "fromRowId": from_key,
            "sameEngine": self.source.same_engine(&self.target),
            "sources": self.sources(state, doc),
            "rows": self.rows.iter().map(ShownRow::json).collect::<Vec<_>>(),
            "digest": self.digest(),
        })
    }

    /// What the window offers as a source: the agent's offers, then each other ID with commands — the same engine's first.
    fn sources(&self, state: &EngineIdsState, doc: &Document) -> Vec<Value> {
        let waiting = self.target.offers.waiting().len();
        let mut ids: Vec<&EngineIdRow> = state
            .ids
            .iter()
            .filter(|row| row.number != self.target.number && !EngineIds::commands_of(doc, &row.number).is_empty())
            .collect();
        ids.sort_by_key(|row| !row.same_engine(&self.target));
        let mut out = vec![json!({"from": TakeSource::OFFERS, "waiting": waiting})];
        out.extend(ids.into_iter().map(|row| {
            json!({
                "from": row.number,
                "rowId": row.row_id(),
                "name": row.name,
                "engine": row.engine,
                "version": row.version.json(),
                "commands": EngineIds::commands_of(doc, &row.number).len(),
                "sameEngine": row.same_engine(&self.target),
            })
        }));
        out
    }

    /// The commands of `aliases` as they would be written, or the refusal of the first that cannot be.
    fn chosen(&self, aliases: &[String]) -> Result<Vec<(String, Value)>, AppError> {
        aliases
            .iter()
            .map(|alias| {
                let row = self
                    .rows
                    .iter()
                    .find(|row| &row.alias == alias)
                    .ok_or_else(|| AppError::new(format!("alias {alias} is not among the rows shown")))?;
                match &row.status {
                    RowStatus::Ready(command) => Ok((alias.clone(), command.clone())),
                    RowStatus::Exists => Err(AppError::with_status(
                        format!("alias {alias} has a command on {} already: it is not written over", self.target.number),
                        409,
                    )),
                    RowStatus::NoCommand => Err(AppError::new(format!("alias {alias}: the agent offers no command"))),
                    RowStatus::Refused(why) => Err(AppError::new(why.clone())),
                }
            })
            .collect()
    }
}

impl EngineIds {
    /// `POST /api/engine-ids/commands/preview`: the rows the window shows for `{number, from}`, their digest, and the sources it offers.
    pub fn commands_preview(doc: &Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let state = Self::state(doc, registry)?;
        Ok(CommandsShown::of(doc, registry, &state, body, false)?.json(&state, doc))
    }

    /// `POST /api/engine-ids/commands/take`: `{number, rowId, from, fromRowId?, aliases, digest}` — the chosen rows written into the
    /// dictionary, all of them or none, only while the rows are the ones shown; the offers taken are marked so.
    pub fn commands_take(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let mut state = Self::state(doc, registry)?;
        let shown = CommandsShown::of(doc, registry, &state, body, true)?;
        let digest = body.get("digest").and_then(Value::as_str).ok_or_else(|| AppError::new("digest is required"))?;
        if digest != shown.digest() {
            return Err(AppError::with_status("the commands changed since they were shown: look at them again", 409));
        }
        let aliases = Self::aliases_asked(body)?;
        let chosen = shown.chosen(&aliases)?;
        let number = shown.target.number.clone();
        let mut saved = shown.target;
        if let Some(entries) = doc.get_mut("paramEntries").and_then(Value::as_object_mut) {
            for (alias, command) in chosen {
                if let Some(entry) = entries.get_mut(&alias) {
                    if !entry.get("commands").is_some_and(Value::is_object) {
                        Coerce::put(entry, "commands", Value::Object(Map::new()));
                    }
                    Coerce::put(&mut entry["commands"], &number, command);
                }
            }
        }
        if matches!(shown.source, TakeSource::Offers) {
            saved.offers = saved.offers.settled(&aliases, OfferState::Taken);
            Self::keep_row(doc, &mut state, &saved);
        }
        Self::with_saved_row(doc, registry, &saved)
    }

    /// `POST /api/engine-ids/offers/decline`: `{number, rowId}` — every offer that waits is left out.
    pub fn offers_decline(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let mut state = Self::state(doc, registry)?;
        let number = body.get("number").and_then(Value::as_str).map(Coerce::strip).filter(|word| !word.is_empty());
        let number = number.ok_or_else(|| AppError::new("number is required"))?;
        let mut saved = state.ids.iter().find(|row| row.number == number).cloned();
        let row = saved.as_mut().ok_or_else(|| AppError::with_status(format!("no engine id {number}"), 404))?;
        RowKey::check(row, body, true)?;
        row.offers = row.offers.settled(&row.offers.waiting(), OfferState::Declined);
        let row = row.clone();
        Self::keep_row(doc, &mut state, &row);
        Self::with_saved_row(doc, registry, &row)
    }

    fn aliases_asked(body: &Value) -> Result<Vec<String>, AppError> {
        let list = body.get("aliases").and_then(Value::as_array).filter(|list| !list.is_empty());
        let list = list.ok_or_else(|| AppError::new("aliases is a list of the aliases chosen, at least one"))?;
        let mut seen = HashSet::new();
        list.iter()
            .map(|alias| {
                let alias = alias.as_str().ok_or_else(|| AppError::new("each alias is its ID"))?;
                if !seen.insert(alias) {
                    return Err(AppError::new(format!("alias {alias} is chosen twice")));
                }
                Ok(alias.to_string())
            })
            .collect()
    }

    /// `row` in place of its number's in `state`, written into `doc`.
    fn keep_row(doc: &mut Document, state: &mut EngineIdsState, row: &EngineIdRow) {
        if let Some(slot) = state.ids.iter_mut().find(|kept| kept.number == row.number) {
            *slot = row.clone();
        }
        doc.insert(Self::KEY.to_string(), state.value());
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
