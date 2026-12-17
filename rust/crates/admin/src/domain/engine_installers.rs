//! Who installed each version of an engine on each machine (#390): the controller's own record, written when a machine's scout takes an
//! install the controller handed it — an operator's from /engines, or an agent's (#296) with its operation's ID. A machine's scout says what
//! it installed (`installedEngines`) and never who asked; this says who, and nothing else. A version no record names was installed before
//! the records were kept, or by hand: not known, said as null, never as an operator's.
//!
//! Strict as the trials are (`EngineTrials`): a record that does not read refuses the whole, named — never read as nobody.

use super::author::Author;
use super::param_entries::ParamEntries;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// The records, as the controller's document keeps them: machine → `engine@version` → the author, when, and the operation.
pub struct EngineInstallers;

impl EngineInstallers {
    const SECTION: &'static str = "engineInstallers";
    /// How many versions one machine's record keeps: the oldest go first.
    const MOST: usize = 64;

    /// The records, each held to its shape.
    fn stored(doc: &Document) -> Result<Map<String, Value>, AppError> {
        let Some(said) = doc.get(Self::SECTION) else { return Ok(Map::new()) };
        let hosts = said.as_object().ok_or_else(|| Self::unreadable("not a table of machines"))?;
        for (host, versions) in hosts {
            let versions = versions.as_object().ok_or_else(|| Self::unreadable(&format!("{host}: not a table of versions")))?;
            for (tag, record) in versions {
                let kind = record.get("kind").and_then(Value::as_str);
                if !matches!(kind, Some("operator" | "agent")) || !record.get("at").is_some_and(Value::is_i64) {
                    return Err(Self::unreadable(&format!("{host}: {tag} names no author or no moment")));
                }
            }
        }
        Ok(hosts.clone())
    }

    fn unreadable(why: &str) -> AppError {
        AppError::with_status(format!("the stored installers of engine versions are unreadable: {why}"), 500)
    }

    /// `by` installed `tag` (`engine@version`) on the machine `host` at `now`, by the operation `operation` where an agent's request made it.
    /// A version installed again is the new author's.
    pub fn record(
        doc: &mut Document,
        host: &str,
        tag: &str,
        by: &Author<'_>,
        operation: Option<&str>,
        now: i64,
    ) -> Result<(), AppError> {
        Self::stored(doc)?;
        let mut record = by.at(json!(now));
        if let Some(operation) = operation {
            Coerce::put(&mut record, "operationId", json!(operation));
        }
        let hosts = ParamEntries::section(doc, Self::SECTION)?;
        let versions = hosts.entry(host.to_string()).or_insert_with(|| json!({}));
        let versions = versions.as_object_mut().ok_or_else(|| Self::unreadable(&format!("{host}: not a table of versions")))?;
        versions.shift_remove(tag);
        versions.insert(tag.to_string(), record);
        while versions.len() > Self::MOST {
            let Some(oldest) = versions.keys().next().cloned() else { break };
            versions.shift_remove(&oldest);
        }
        Ok(())
    }

    /// The record of `tag` on `host` taken away: its folder was removed.
    pub fn forget(doc: &mut Document, host: &str, tag: &str) -> Result<(), AppError> {
        Self::stored(doc)?;
        if let Some(versions) = doc.get_mut(Self::SECTION).and_then(|hosts| hosts.get_mut(host)).and_then(Value::as_object_mut) {
            versions.shift_remove(tag);
        }
        Ok(())
    }

    /// Who installed each version on the machine `host`: `engine@version` → the record; none kept is an empty table.
    pub fn of_host(doc: &Document, host: &str) -> Result<Value, AppError> {
        Ok(Self::stored(doc)?.get(host).cloned().unwrap_or_else(|| json!({}))) // absent-ok: a machine nobody installed on through the controller
    }

    /// Who installed `tag` on `host`; null where no record names it.
    pub fn of(doc: &Document, host: &str, tag: &str) -> Result<Value, AppError> {
        Ok(Self::stored(doc)?.get(host).and_then(|versions| versions.get(tag)).cloned().unwrap_or(Value::Null)) // absent-ok: not known, said as null
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    #[test]
    fn a_version_names_who_installed_it_and_one_never_recorded_is_not_known() {
        let mut doc = Document::new();
        assert_eq!(EngineInstallers::of(&doc, "box", "maya@v1").unwrap(), Value::Null, "nobody recorded: not known");
        EngineInstallers::record(&mut doc, "box", "maya@v1", &Author::Agent { id: "a1", name: "Codex" }, Some("ei01"), 100)
            .unwrap();
        assert_eq!(
            EngineInstallers::of(&doc, "box", "maya@v1").unwrap(),
            json!({"kind": "agent", "agentId": "a1", "name": "Codex", "at": 100, "operationId": "ei01"})
        );
        EngineInstallers::record(&mut doc, "box", "maya@v1", &Author::Operator("owner"), None, 200).unwrap();
        assert_eq!(EngineInstallers::of(&doc, "box", "maya@v1").unwrap()["user"], "owner", "installed again: the new author");
        assert_eq!(EngineInstallers::of(&doc, "other", "maya@v1").unwrap(), Value::Null, "negative: another machine");
        EngineInstallers::forget(&mut doc, "box", "maya@v1").unwrap();
        assert_eq!(EngineInstallers::of_host(&doc, "box").unwrap(), json!({}));
    }

    #[test]
    fn a_machine_keeps_its_newest_versions_and_a_record_that_does_not_read_is_named() {
        let mut doc = Document::new();
        for at in 0..70 {
            EngineInstallers::record(&mut doc, "box", &format!("e@{at}"), &Author::Operator("owner"), None, at).unwrap();
        }
        let kept = EngineInstallers::of_host(&doc, "box").unwrap();
        assert_eq!(kept.as_object().unwrap().len(), 64);
        assert!(kept.get("e@69").is_some() && kept.get("e@5").is_none(), "the oldest went");
        doc.insert("engineInstallers".into(), json!({"box": {"e@1": {"kind": "nobody"}}}));
        assert_eq!(EngineInstallers::of(&doc, "box", "e@1").unwrap_err().status, 500, "never read as nobody");
    }
}
