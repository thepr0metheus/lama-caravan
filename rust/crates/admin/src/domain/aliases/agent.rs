//! A token's scoped view and transaction over the same records as the alias editor.

use super::{AliasIdMint, AliasRecord, Aliases, OperatorFlags};
use crate::config::shown::{ShownLine, viewer::ViewerSight};
use crate::domain::{engine_ids::EngineIds, param_groups::ParamGroups, runner::RunnerRegistry};
use crate::store::{agent_access::AgentCall, base::Document};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// An alias request evaluated under the current document and grants.
pub struct AgentAliases<'a, 'b> {
    registry: &'a RunnerRegistry,
    call: &'a AgentCall<'b>,
}

impl<'a, 'b> AgentAliases<'a, 'b> {
    /// The same view serves preview and save.
    pub fn new(registry: &'a RunnerRegistry, call: &'a AgentCall<'b>) -> Self {
        Self { registry, call }
    }

    const READ: &'static str = "params.read";
    const WRITE: &'static str = "aliases.write";
    const BATCH_MAX: usize = 50;

    /// Find by name, alias ID, group, engine ID, command flag or system role.
    pub fn find(&self, doc: &Document, query: &str, group: Option<&str>, role: Option<&str>) -> Result<Value, AppError> {
        if !self.call.holds_any(Self::READ) {
            return Err(AgentCall::denied());
        }
        let role = Aliases::parse_role_field(role.map(|id| json!(id)).as_ref())?;
        let mut groups = ParamGroups::list(doc)?;
        groups.retain(|row| self.allowed(Self::READ, &row["id"]));
        let selected = group.map(|name| Self::group_id(&groups, name).ok_or_else(AgentCall::denied)).transpose()?;
        let query = query.trim().to_lowercase();
        let (rows, _) = Aliases::rows(doc, self.registry)?;
        let aliases: Vec<Value> = rows
            .iter()
            .filter(|row| {
                let group = groups.iter().find(|item| item["id"] == row.group);
                group.is_some_and(|group| {
                    selected.is_none_or(|id| id == row.group)
                        && role.is_none_or(|role| row.role == Some(role))
                        && Self::matches(row, group, &query)
                })
            })
            .map(|row| Self::read_by(self.call, row.json()))
            .collect();
        let engines = EngineIds::list(doc, self.registry)?;
        let found = json!({"ok": true, "aliases": aliases, "groups": groups, "engineIds": engines.get("engineIds")});
        Ok(EngineIds::read_by(self.call, doc, found))
    }

    /// Whether the agent of `call` may change `alias`, a row of the dictionary: the right to is given by groups.
    pub fn may_change(call: &AgentCall<'_>, alias: &Value) -> bool {
        let group = alias.get("group").filter(|group| group.is_string());
        group.is_some_and(|group| call.allows(Self::WRITE, &json!({"groupId": group})).unwrap_or(false))
    }

    /// `alias` as the agent of `call` reads it: one it may not change, with the keys hidden in its commands, in the values it is given and in the words a person
    /// wrote of it (#772).
    fn read_by(call: &AgentCall<'_>, mut alias: Value) -> Value {
        if Self::may_change(call, &alias) {
            return alias;
        }
        let open = ViewerSight::open_alias(&alias);
        for (name, said) in alias.as_object_mut().into_iter().flatten() {
            match name.as_str() {
                "commands" => *said = ShownLine::commands(said, open),
                "valueNotes" if !open => *said = ShownLine::dots(said),
                "comment" => *said = said.as_str().and_then(ShownLine::word).map_or_else(|| said.clone(), Value::from),
                _ => {}
            }
        }
        alias
    }

    fn matches(row: &AliasRecord, group: &Value, query: &str) -> bool {
        [&row.id, &row.name, &row.group, &ParamGroups::label(group)].iter().any(|text| text.to_lowercase().contains(query))
            || row.commands.iter().any(|(id, command)| {
                id.to_lowercase().contains(query)
                    || command.declared_flags().iter().any(|flag| flag.to_lowercase().contains(query))
            })
    }

    fn group_id<'g>(groups: &'g [Value], name: &str) -> Option<&'g str> {
        let name = name.trim();
        if let Some(group) = groups.iter().find(|group| group["id"] == name) {
            return group["id"].as_str();
        }
        let mut matched = groups.iter().filter(|group| ParamGroups::label(group).to_lowercase() == name.to_lowercase());
        let id = matched.next()?.get("id")?.as_str()?;
        matched.next().is_none().then_some(id)
    }

    fn allowed(&self, action: &'static str, group: &Value) -> bool {
        self.call.allows(action, &json!({"groupId": group})).unwrap_or(false)
    }

    fn require_write(&self, group: &Value) -> Result<(), AppError> {
        self.call.require(Self::WRITE, &json!({"groupId": group}))
    }

    /// Plan every draft against a private copy. The caller publishes the copy only if every draft succeeds.
    pub fn stage(&self, doc: &Document, mint: &AliasIdMint, body: &Value) -> Result<(Document, Value), AppError> {
        if !self.call.holds_any(Self::WRITE) {
            return Err(AgentCall::denied());
        }
        let drafts = body
            .get("aliases")
            .map(|value| {
                if body.as_object().is_some_and(|fields| fields.len() == 1) { value.as_array() } else { None }
                    .ok_or_else(|| AppError::new("aliases must be a list"))
            })
            .transpose()?;
        let items = drafts.map_or_else(|| std::slice::from_ref(body), Vec::as_slice);
        if !(1..=Self::BATCH_MAX).contains(&items.len()) {
            return Err(AppError::new("expected one alias or a list of 1–50 aliases"));
        }
        let groups = ParamGroups::list(doc)?;
        let mut next = doc.clone();
        let mut results = Vec::with_capacity(items.len());
        for draft in items {
            results.push(self.put(&mut next, mint, &groups, draft)?);
        }
        let answer = if drafts.is_some() {
            json!({"ok": true, "results": results, "unchanged": &next == doc})
        } else {
            results.pop().ok_or_else(|| AppError::new("expected an alias"))?
        };
        Ok((next, answer))
    }

    fn put(&self, next: &mut Document, mint: &AliasIdMint, groups: &[Value], draft: &Value) -> Result<Value, AppError> {
        let mut body = draft.clone();
        let fields = body.as_object_mut().ok_or_else(|| AppError::new("alias must be an object"))?;
        if fields.keys().any(|key| {
            !["id", "name", "comment", "group", "template", "part", "commands", "place", "role", "valueNotes"]
                .contains(&key.as_str())
        }) {
            return Err(AppError::new("unknown alias field"));
        }
        let group = fields
            .get("group")
            .and_then(Value::as_str)
            .and_then(|group| Self::group_id(groups, group))
            .ok_or_else(|| AppError::new("unknown or ambiguous parameter group"))?;
        self.require_write(&json!(group))?;
        fields.insert("group".into(), json!(group));

        let create = fields.get("id").is_none_or(Value::is_null);
        let name = Aliases::clean_name(fields.get("name"))?;
        let (rows, _) = Aliases::rows(next, self.registry)?;
        let previous = if create {
            rows.iter().find(|row| row.name.to_lowercase() == name.to_lowercase())
        } else {
            let id =
                fields.get("id").and_then(Value::as_str).map(Coerce::strip).ok_or_else(|| AppError::new("id must be text"))?;
            let row = rows.iter().find(|row| row.id == id).ok_or_else(|| AppError::with_status(format!("no alias {id}"), 404))?;
            Some(row)
        };
        if let Some(row) = previous {
            self.require_write(&json!(row.group))?;
            OperatorFlags::check(&row.json())?;
            fields.insert("id".into(), json!(row.id));
        }
        OperatorFlags::check(&body)?;
        let mut answer = Aliases::put(next, self.registry, mint, &body).map_err(|error| self.scoped_error(error, &rows))?;
        let unchanged = previous.is_some_and(|row| answer.get("alias") == Some(&row.json()));
        if create && previous.is_some() && !unchanged {
            return Err(AppError::with_status("an alias with this name already exists; use its ID to edit it", 409));
        }
        if let Some(warnings) = answer.get_mut("warnings").and_then(Value::as_array_mut) {
            warnings.retain(|warning| {
                rows.iter().any(|row| warning["aliasId"] == row.id && self.allowed(Self::READ, &json!(row.group)))
            });
        }
        Coerce::put(&mut answer, "unchanged", json!(unchanged));
        Ok(answer)
    }

    fn scoped_error(&self, error: AppError, rows: &[AliasRecord]) -> AppError {
        if error.status == 409
            && rows.iter().any(|row| !self.allowed(Self::READ, &json!(row.group)) && error.message.contains(&row.id))
        {
            AppError::with_status("the draft conflicts with the current alias dictionary", 409)
        } else {
            error
        }
    }

    /// Check the grants and protected flags of both holders before the shared role operation.
    pub fn authorize_role(&self, doc: &Document, body: &Value) -> Result<(), AppError> {
        if !self.call.holds_any(Self::WRITE) {
            return Err(AgentCall::denied());
        }
        let (role, to) = Aliases::parse_role_target(body)?;
        let (rows, _) = Aliases::rows(doc, self.registry)?;
        for row in rows.iter().filter(|row| row.role == Some(role) || to.as_deref() == Some(row.id.as_str())) {
            self.require_write(&json!(row.group))?;
            OperatorFlags::check(&row.json())?;
        }
        Ok(())
    }
}
