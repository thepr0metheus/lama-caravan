//! The versions of an engine beside the one its package pins (#306, docs/engine-packages.md «Другая версия»): what /engines offers to
//! install next to it on a machine, and the plan an install of one runs — the package's own plan with its source moved to that version
//! and nothing else, the version read by the plan's own reading. A package from git offers the tags of its repository, as a scout lists
//! them; one from an archive or from pip offers exactly the versions it names past its pin (`[[newer]]`), and an archive's of them only
//! where the package pins its archive; a frozen package offers none, for the reason it says.

#[cfg(test)]
mod tests;

use super::engine_adds::EngineAdds;
use super::runner::{NewerVersion, PackageFacts, RunnerRegistry};
use crate::store::base::Document;
use rules::{AppError, EnginePlan, EngineSource, PinForms};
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

/// What a page offers to install beside the version a package pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionOffer<'a> {
    /// The package is frozen on its pin, for these words: no version is offered.
    Frozen(&'a str),
    /// The tags of its repository at this address, as the scout of a machine lists them (`POST /api/engines/inspect`).
    Tags(&'a str),
    /// The versions the package names past its pin (`[[newer]]`) of a package from an archive or from pip; none named is none offered.
    Newer(&'a [NewerVersion]),
}

impl<'a> VersionOffer<'a> {
    /// The offer of a package; none for a package that says no source, of which the caravan installs nothing.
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
        facts.plan.as_ref().and_then(|plan| VersionOffer::of(facts).map(|offer| offer.json(plan))).unwrap_or(Value::Null)
    }

    /// As the page reads it: `{from: "frozen", why}`, `{from: "tags", url}`, or `{from: "newer", newer: [{version, released, notes,
    /// archive, installs}]}` — `installs` whether the caravan installs that version (a pip pin, or an archive the package pins).
    pub fn json(&self, plan: &EnginePlan) -> Value {
        match self {
            Self::Frozen(why) => json!({"from": "frozen", "why": why}),
            Self::Tags(url) => json!({"from": "tags", "url": url}),
            Self::Newer(newer) => {
                let offered = newer.iter().map(|one| {
                    let mut said = one.json();
                    rules::Coerce::put(&mut said, "installs", json!(Self::installs(plan, one)));
                    said
                });
                json!({"from": "newer", "newer": offered.collect::<Vec<_>>()})
            }
        }
    }

    /// Whether the caravan installs `newer` of a package of `plan`: a pip pin moved to its version, or an archive the package pins by its
    /// sum; an archive it names without one is offered, and not installed.
    fn installs(plan: &EnginePlan, newer: &NewerVersion) -> bool {
        match plan.source {
            EngineSource::Pip { .. } => true,
            EngineSource::Archive { .. } => newer.archive.is_some(),
            EngineSource::Git { .. } => false,
        }
    }

    /// The plan of `version` this offer installs without looking at a repository: a version the package names past its pin. Refused in
    /// words (409): a frozen package, a version it does not name — the versions of an engine from an archive or from pip come from the
    /// caravan's catalog —, an archive's version it names without its archive. A tag of a repository is looked at first (`at_tag`).
    pub fn plan_of(&self, plan: &EnginePlan, version: &str) -> Result<EnginePlan, AppError> {
        let engine = plan.engine.as_str();
        let newer = match self {
            Self::Frozen(why) => return Err(Self::frozen(engine, plan.version(), why)),
            Self::Tags(_) => {
                return Err(AppError::new(format!("{engine}: a tag of its repository is looked at before its install")));
            }
            Self::Newer(newer) => newer.iter().find(|one| one.version == version),
        };
        let Some(newer) = newer else {
            let named: Vec<&str> = match self {
                Self::Newer(newer) => newer.iter().map(|one| one.version.as_str()).collect(),
                _ => Vec::new(),
            };
            let past = if named.is_empty() { String::new() } else { format!(", and names past it {}", named.join(", ")) };
            return Err(AppError::with_status(
                format!(
                    "{engine} {version}: versions of this engine come from the caravan's catalog — its package installs {}{past}",
                    plan.version()
                ),
                409,
            ));
        };
        let source = match (&plan.source, &newer.archive) {
            (EngineSource::Archive { .. }, Some((url, sha256))) => {
                EngineSource::Archive { url: url.clone(), sha256: sha256.clone(), version: newer.version.clone() }
            }
            (EngineSource::Pip { packages }, _) => EngineSource::Pip { packages: Self::moved(packages, &newer.version)? },
            _ => {
                return Err(AppError::with_status(
                    format!(
                        "{engine} {version}: its package names it without its archive and its SHA-256 — the caravan installs it once the package pins them"
                    ),
                    409,
                ));
            }
        };
        Self::with_source(plan, source)
    }

    /// The package's pins with the first — the engine itself — at `version`: the rest are its packages as the package pins them.
    fn moved(packages: &[String], version: &str) -> Result<Vec<String>, AppError> {
        let mut moved = packages.to_vec();
        let first = moved.first_mut().ok_or_else(|| AppError::with_status("the package pins no pip package", 500))?;
        let name = first.split_once("==").map(|(name, _)| name.to_string()).filter(|_| PinForms::pin(first));
        let name = name.ok_or_else(|| AppError::with_status(format!("{first} is no pin of one version"), 500))?;
        *first = format!("{name}=={version}");
        Ok(moved)
    }

    /// The plan of the tag `tag` of a package from git, at the commit `commit` a scout saw it at: its source's tag and commit moved, the
    /// repository and every other part as the package says them; its version the tag, read as the pinned plan's is.
    pub fn at_tag(plan: &EnginePlan, tag: &str, commit: &str) -> Result<EnginePlan, AppError> {
        let EngineSource::Git { url, .. } = &plan.source else {
            return Err(AppError::with_status(format!("{}: its package installs from no repository", plan.engine), 409));
        };
        Self::with_source(plan, EngineSource::Git { url: url.clone(), tag: tag.to_string(), commit: commit.to_string() })
    }

    /// `plan` with `source` in place of its own, read back by the plan's own reading: a version that names no folder, a commit or a sum
    /// of no form, is refused as the scout would refuse it (400).
    fn with_source(plan: &EnginePlan, source: EngineSource) -> Result<EnginePlan, AppError> {
        let mut said = plan.json();
        rules::Coerce::put(&mut said, "source", source.json());
        EnginePlan::read(&said).map_err(|refused| AppError::new(format!("{}: {refused}", plan.engine)))
    }

    /// The refusal of another version of a frozen package, in its words.
    pub fn frozen(engine: &str, pin: &str, why: &str) -> AppError {
        AppError::with_status(format!("{engine} is frozen on {pin}, and installs no other version: {why}"), 409)
    }
}
