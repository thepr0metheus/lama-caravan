//! What an agent asks to install (#296), and the package it names as the caravan reads it now: the engine, where its package comes from,
//! its exact text, the link it was read from and what it says. Whether the caravan trusts that exact package is read off what an
//! administrator added (`EngineAdds`): the catalog's own package once it is added and its licence agreed to, or a package by link whose
//! text and link are the ones added, its licence agreed to. Anything else is a new or a changed package, which an administrator trusts first.

use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_look::EngineLook;
use crate::domain::engine_versions::EnginePackage;
use crate::domain::runner::{LinkSeen, PackageFacts, RunnerRegistry};
use crate::store::base::Document;
use net::Sha256;
use rules::{AppError, EnginePlan};
use serde_json::{Value, json};

/// What the body of an agent's install names: an engine the caravan holds a package of, by its id, or a package by link — its text and
/// the link it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustAsk {
    /// An engine by its id: the catalog's package of it, or the one added by link.
    Engine(String),
    /// A package by link: its text and the link it was read from, as `POST /api/agent/engines/inspect` said them.
    Package {
        /// The package's text.
        toml: String,
        /// The repository, the tag looked at and its commit.
        link: LinkSeen,
    },
}

impl TrustAsk {
    /// `{engine}` or `{toml, link}`, one of the two; the rest of the body is its caller's.
    pub fn read(body: &Value) -> Result<Self, AppError> {
        let said = |key: &str| body.get(key).filter(|said| !said.is_null());
        match (said("engine"), said("toml")) {
            (Some(engine), None) => {
                if said("link").is_some() {
                    return Err(AppError::new("link goes with toml: an engine named by its id is the package the caravan holds"));
                }
                let id = engine.as_str().unwrap_or_default().to_string(); // absent-ok: a word that is no text is refused as no engine's id
                EngineCatalog::id(&id).map_err(|_| AppError::new(format!("engine is an engine's id: {engine}")))?;
                Ok(Self::Engine(id))
            }
            (None, Some(toml)) => {
                let text = toml.as_str().filter(|text| !text.trim().is_empty());
                let text = text.ok_or_else(|| AppError::new("toml is the package's text"))?;
                let link = EngineAdds::link_of(said("link").ok_or_else(|| AppError::new("link is required with toml"))?)?;
                Ok(Self::Package { toml: text.to_string(), link })
            }
            _ => Err(AppError::new(
                "say engine (an engine the caravan holds a package of) or toml with its link (a package by link), one of the two",
            )),
        }
    }

    /// The engine's id the ask names: its own, or the one its text says (`engine.id`); "" when the text says none.
    pub fn engine(&self) -> String {
        match self {
            Self::Engine(id) => id.clone(),
            Self::Package { toml, .. } => EngineAdds::said_id(toml),
        }
    }
}

/// Where a package comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageFrom {
    /// The caravan's catalog: built into the program.
    Catalog,
    /// A link: kept in the controller's data, or asked by an agent.
    Link,
}

impl PackageFrom {
    /// The word a request and an answer say it by.
    pub fn word(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Link => "link",
        }
    }
}

/// The package an ask names, as the caravan reads it now.
#[derive(Debug, Clone)]
pub struct AskedPackage {
    /// The engine's id.
    pub engine: String,
    /// Where it comes from.
    pub from: PackageFrom,
    /// Its exact text.
    pub text: String,
    /// The link it was read from; none for the catalog's package.
    pub link: Option<LinkSeen>,
    /// What it says.
    pub facts: PackageFacts,
}

impl AskedPackage {
    /// The package `ask` names. Refused: an engine the caravan holds no package of (404), one whose package says no source — the caravan
    /// installs none of it — or whose stored package no longer reads (409); a package by link that an add would refuse, with its place.
    pub fn of(doc: &Document, registry: &RunnerRegistry, ask: &TrustAsk) -> Result<Self, AppError> {
        let package = match ask {
            TrustAsk::Engine(id) => Self::kept(doc, registry, id)?,
            TrustAsk::Package { toml, link } => {
                let (engine, facts) = EngineAdds::held(registry, toml, link)?;
                Self { engine, from: PackageFrom::Link, text: toml.clone(), link: Some(link.clone()), facts }
            }
        };
        if package.facts.plan.is_none() {
            return Err(AppError::with_status(
                format!("{}: its package says no source — the caravan does not install it", package.engine),
                409,
            ));
        }
        Ok(package)
    }

    /// The package the caravan holds of engine `id`: the catalog's, or the one added by link with the link it was read from.
    fn kept(doc: &Document, registry: &RunnerRegistry, id: &str) -> Result<Self, AppError> {
        if let Some(facts) = registry.catalog_facts(id) {
            let text = EngineLook::catalog_text(id);
            return Ok(Self { engine: id.to_string(), from: PackageFrom::Catalog, text, link: None, facts: facts.clone() });
        }
        let facts = EnginePackage::facts(doc, registry, id)?;
        let text = EngineAdds::package_text(doc, id)?;
        let (Some(facts), Some(text)) = (facts, text) else {
            let words = if registry.knows(id) {
                format!("{id}: its package says no source — the caravan does not install it")
            } else {
                format!("no engine {id:?} in the catalog: look at its link with engine_inspect, and ask for its package")
            };
            return Err(AppError::with_status(words, if registry.knows(id) { 409 } else { 404 }));
        };
        let set = EngineAdds::set(doc)?;
        let link = set.get(id).and_then(|entry| entry.get("link")).map(EngineAdds::link_of).transpose()?;
        Ok(Self { engine: id.to_string(), from: PackageFrom::Link, text, link, facts })
    }

    /// The plan its install runs: the one the wizard runs for the same package (`EngineInstalls::install`).
    pub fn plan(&self) -> Option<&EnginePlan> {
        self.facts.plan.as_ref()
    }

    /// The version it pins: the folder its install makes.
    pub fn version(&self) -> String {
        self.facts.version().unwrap_or_default().to_string() // absent-ok: `of` holds only a package with a plan, which names its version
    }

    /// The SHA-256 of its exact text.
    pub fn sha256(&self) -> String {
        Sha256::of(self.text.as_bytes())
    }

    /// The lines its install runs, as the page shows them before an install (`EnginePlan::said`).
    pub fn commands(&self) -> Vec<String> {
        self.plan().map(EnginePlan::said).unwrap_or_default() // absent-ok: `of` holds only a package with a plan
    }

    /// The link as an answer says it; null for the catalog's package.
    pub fn link_json(&self) -> Value {
        self.link.as_ref().map_or(Value::Null, |link| json!({"url": link.url, "tag": link.tag, "commit": link.commit}))
    }

    /// The one name of this exact package: its engine, where it comes from, its text and its link. Two asks of one package are one
    /// request; a changed text or another commit is another.
    pub fn request_id(&self) -> String {
        let named = json!([self.engine, self.from.word(), self.sha256(), self.link_json()]);
        let digest = Sha256::of(named.to_string().as_bytes());
        format!("tr{}", digest.get(..16).unwrap_or(&digest))
    }

    /// Whether the caravan trusts this exact package now: an administrator added it — the catalog's package added, or the same text from
    /// the same link — and agreed to its licence at the version it pins.
    pub fn trusted(&self, doc: &Document) -> Result<bool, AppError> {
        let set = EngineAdds::set(doc)?;
        let Some(entry) = set.get(&self.engine) else { return Ok(false) };
        let same = match self.from {
            PackageFrom::Catalog => true,
            PackageFrom::Link => {
                entry.get("from").and_then(Value::as_str) == Some("link")
                    && entry.get("package").and_then(Value::as_str) == Some(self.text.as_str())
                    && entry.get("link") == Some(&self.link_json())
            }
        };
        if !same {
            return Ok(false);
        }
        match &self.facts.license {
            Some(spdx) => EngineAdds::agreed(doc, &self.engine, spdx, Some(&self.version())),
            None => Ok(true),
        }
    }
}
