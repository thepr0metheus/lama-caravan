//! Give the caller just the matching aliases and observed flag names.

use super::{ParamAgent, ParamEngine};
use crate::domain::param_groups::ParamGroups;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl ParamAgent<'_> {
    /// Search alias ids and names, their flags, and the help of a selected build.
    pub fn search(&self, query: &str, engine_id: Option<&str>, host_id: Option<&str>, limit: usize) -> Result<Value, AppError> {
        self.search_in(query, engine_id, host_id, limit, None)
    }

    /// Search one authorized group, without listing the other groups or their aliases.
    pub fn search_in(
        &self,
        query: &str,
        engine_id: Option<&str>,
        host_id: Option<&str>,
        limit: usize,
        group: Option<&str>,
    ) -> Result<Value, AppError> {
        if query.len() > 160 || !(1..=30).contains(&limit) {
            return Err(AppError::new("q is limited to 160 bytes and limit must be 1-30"));
        }
        self.host(host_id)?;
        let engine = engine_id.map(|id| self.engine(id, host_id)).transpose()?;
        let query = query.trim().to_lowercase();
        let in_group = |row: &&Value| group.is_none_or(|group| row["group"] == group);
        let mut rows = self.aliases.iter().filter(in_group).filter_map(|row| Self::found(row, &query, engine_id));
        let aliases: Vec<Value> = rows.by_ref().take(limit).collect();
        let mut more = rows.next().is_some();
        let mut flags = Vec::new();
        if let Some(engine) = &engine
            && (group.is_none() || host_id.is_some())
        {
            let claimed = |flag| {
                self.aliases
                    .iter()
                    .filter(in_group)
                    .any(|row| Self::flags(Self::carrier(row, engine.id)).any(|said| said == flag))
            };
            let mut matches = engine.flags().filter(|flag| flag.to_lowercase().contains(&query) && !claimed(*flag)).peekable();
            // If the caller asks for one precise flag, report its absence as a fact about this build's help.
            if matches.peek().is_none() && ParamEngine::is_flag(&query) && !claimed(query.as_str()) {
                flags.push(Self::found_flag(engine, &query));
            } else {
                flags.extend(matches.by_ref().take(limit).map(|flag| Self::found_flag(engine, flag)));
                more |= matches.next().is_some();
            }
        }
        let engines: Vec<Value> = match &engine {
            Some(engine) => vec![engine.identity()],
            None => self
                .engines
                .iter()
                .filter_map(|row| row["id"].as_str())
                .map(|id| self.engine(id, host_id).map(|engine| engine.identity()))
                .collect::<Result<_, _>>()?,
        };
        let groups: Vec<Value> =
            ParamGroups::list(self.doc)?.into_iter().filter(|row| group.is_none_or(|group| row["id"] == group)).collect();
        if group.is_some() && groups.is_empty() {
            return Err(AppError::with_status("Unknown parameter group", 404));
        }
        let mut answer = json!({"ok": true, "aliases": aliases, "flags": flags, "engines": engines, "host": host_id,
            "groups": groups, "more": more});
        if group.is_none() {
            Coerce::put(&mut answer, "unread", json!(self.unread));
        }
        Ok(answer)
    }

    fn found(row: &Value, query: &str, engine: Option<&str>) -> Option<Value> {
        let named = !query.is_empty()
            && ["id", "label", "labelKey"]
                .iter()
                .any(|key| row[*key].as_str().is_some_and(|word| word.to_lowercase().contains(query)));
        let bindings: serde_json::Map<String, Value> = row["carriers"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(id, carrier)| {
                engine.is_none_or(|engine| engine == id.as_str())
                    && (named || query.is_empty() || Self::flags(carrier).any(|flag| flag.contains(query)))
            })
            .map(|(id, carrier)| (id.clone(), Self::binding(carrier)))
            .collect();
        if !named && bindings.is_empty() && (!query.is_empty() || engine.is_some()) {
            return None;
        }
        Some(json!({"id": row["id"], "label": row["label"], "labelKey": row["labelKey"], "group": row["group"],
            "kind": row["kind"], "bindings": bindings}))
    }

    /// One engine's carrier of an alias, as a reader of the dictionary is told it: whether it only documents, who wrote it, its flags,
    /// and the fields or the arguments that carry it.
    pub(super) fn binding(carrier: &Value) -> Value {
        let mut words: Vec<&str> = Self::flags(carrier).collect();
        words.sort_unstable();
        words.dedup();
        json!({"status": if carrier["documentedOnly"] == true { "referenceOnly" } else { "configured" },
            "source": carrier["source"].as_str().unwrap_or(if carrier["args"].is_array() { "owner" } else { "registry" }),
            "flags": words, "choices": carrier["choices"], "fields": carrier["fields"], "args": carrier["args"]})
    }

    fn found_flag(engine: &ParamEngine<'_>, flag: &str) -> Value {
        let mut evidence = engine.evidence(flag);
        Coerce::put(&mut evidence, "flag", json!(flag));
        evidence
    }
}
