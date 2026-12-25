//! The versions of an engine beside the one its package pins (#306, docs/engine-packages.md «Другая версия»): what /engines says of
//! them. A package from git names the tags of its repository; one from an archive or from pip names the versions it says past its pin
//! (`[[newer]]`); a frozen package names none, for the reason it says. The caravan installs none of them since #715: the words are for
//! the person who asks an agent to install one (window «Install an engine», #714).

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

use super::engine_adds::EngineAdds;
use super::runner::{NewerVersion, PackageFacts, RunnerRegistry};
use crate::store::base::Document;
use rules::{AppError, EngineSource};
use serde_json::{Value, json};

/// What the package of an engine says: a package of the catalog's, or one added by link.
pub struct EnginePackage;

impl EnginePackage {
    /// The facts of engine `id`'s package — of the catalog, or added by link and reading; none for an engine of the program that is no
    /// package yet (#229) or no engine at all. A package by link that no longer reads is refused in its words (409).
    pub fn facts(doc: &Document, registry: &RunnerRegistry, id: &str) -> Result<Option<PackageFacts>, AppError> {
        if let Some(facts) = registry.catalog_facts(id) {
            return Ok(Some(facts.clone()));
        }
        let linked = EngineAdds::linked(doc, registry)?;
        match linked.get(id).map(|package| &package.reading) {
            Some(Ok(facts)) => Ok(Some(facts.clone())),
            Some(Err(refusal)) => Err(refusal
                .update_memory()
                .unwrap_or_else(|| AppError::with_status(format!("{id}: its package does not read: {refusal}"), 409))),
            None => Ok(None),
        }
    }
}

/// What a package says of the versions beside the one it pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionOffer<'a> {
    /// The package is frozen on its pin, for these words: no version is offered.
    Frozen(&'a str),
    /// The tags of its repository at this address.
    Tags(&'a str),
    /// The versions the package names past its pin (`[[newer]]`) of a package from an archive or from pip; none named is none offered.
    Newer(&'a [NewerVersion]),
}

impl<'a> VersionOffer<'a> {
    /// The offer of a package; none for a package that says no source.
    pub fn of(facts: &'a PackageFacts) -> Option<Self> {
        let plan = facts.plan.as_ref()?;
        Some(match (&facts.frozen, &plan.source) {
            (Some(why), _) => Self::Frozen(why),
            (None, EngineSource::Git { url, .. }) => Self::Tags(url),
            (None, EngineSource::Archive { .. } | EngineSource::Pip { .. }) => Self::Newer(&facts.newer),
        })
    }

    /// What a package offers, as the catalog's row says it: `json`, or null for a package that says no source.
    pub fn said(facts: &PackageFacts) -> Value {
        VersionOffer::of(facts).map_or(Value::Null, |offer| offer.json())
    }

    /// As the page reads it: `{from: "frozen", why}`, `{from: "tags", url}`, or `{from: "newer", newer: [{version, released, notes,
    /// archive}]}`.
    pub fn json(&self) -> Value {
        match self {
            Self::Frozen(why) => json!({"from": "frozen", "why": why}),
            Self::Tags(url) => json!({"from": "tags", "url": url}),
            Self::Newer(newer) => json!({"from": "newer", "newer": newer.iter().map(NewerVersion::json).collect::<Vec<_>>()}),
        }
    }
}
