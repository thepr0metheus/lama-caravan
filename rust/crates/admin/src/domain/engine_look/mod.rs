//! What the caravan makes of a repository a scout looked at (#224, docs/engine-packages.md): where the engine's description was found —
//! the catalog of the caravan, the repository's own `caravan-engine.toml`, or nowhere, and then a draft with its gaps named —, the package
//! as it stands, its check by the reading an add holds it to, the lines a scout will run to install it, and the words for an agent that
//! finishes it. The order is the epic's: a link to a package of the catalog adds that package; else the repository's own description; else
//! a draft.

mod brief;
mod choice;
mod draft;
mod license;
mod seen;

pub use brief::AgentBrief;
pub use choice::EngineChoice;
use draft::TomlText;
pub use draft::{Gap, PackageDraft};
pub use license::LicenseGuess;
pub use seen::RepoSeen;

use super::engine_adds::EngineAdds;
use super::engine_icon::EngineIcon;
use super::runner::{LinkSeen, PackageFacts, PackageShelf, RunnerRegistry};
use crate::store::base::Document;
use rules::{AppError, Coerce, EnginePlan};
use serde_json::{Value, json};

/// Where the engine's description was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// A package of the caravan's catalog installs this repository: it is added, no new package comes.
    Catalog,
    /// The repository carries its own package.
    Repository,
    /// Neither: the caravan's draft.
    Draft,
}

impl Found {
    fn word(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Repository => "repository",
            Self::Draft => "draft",
        }
    }
}

/// The making.
pub struct EngineLook;

impl EngineLook {
    /// The answer to an inspection of `url` on the machine `host_id`, from what its scout `said`; of the engines of the catalog made there,
    /// the one `chosen` is read, else the one `EngineChoice` reads by default.
    pub fn answer(
        doc: &Document,
        registry: &RunnerRegistry,
        host_id: &str,
        url: &str,
        said: &Value,
        chosen: &str,
    ) -> Result<Value, AppError> {
        let seen = RepoSeen::read(url, said)?;
        let link = LinkSeen { url: url.to_string(), tag: seen.tag.clone(), commit: seen.commit.clone() };
        let set = EngineAdds::set(doc)?;
        let choice = EngineChoice::of(doc, registry, url, chosen)?;
        let catalog = choice.read().map(str::to_string);
        let (found, toml, gaps) = match (&catalog, &seen.package) {
            (Some(id), _) => (Found::Catalog, Self::catalog_text(id), Vec::new()),
            (None, Some(own)) => (Found::Repository, Self::with_source(&own.text, &link), Vec::new()),
            (None, None) => {
                let draft = PackageDraft::of(&seen, |id| registry.knows(id));
                (Found::Draft, draft.text, draft.gaps)
            }
        };
        let file = said.get("iconFile").filter(|file| !file.is_null());
        let check = match &catalog {
            Some(id) => Self::catalog_check(registry, id, &link),
            None => Self::check_of(registry, &toml, &link, file),
        };
        let engine = catalog.clone().or_else(|| check.get("engine").and_then(Value::as_str).map(str::to_string));
        let engine = engine.unwrap_or_else(|| EngineAdds::said_id(&toml));
        let license = seen.license.as_ref().map(|file| json!({"file": file.file, "spdx": LicenseGuess::of(&file.text)}));
        let mut answer = json!({
            "ok": true, "hostId": host_id, "found": found.word(), "engine": engine, "engines": choice.json(registry),
            "added": EngineAdds::said(&set, &engine),
            "toml": toml, "editable": found != Found::Catalog, "gaps": gaps.iter().map(Gap::json).collect::<Vec<_>>(), "check": check,
            "look": {
                "url": url, "tag": seen.tag, "commit": seen.commit, "tags": seen.tags, "moreTags": seen.more_tags, "files": seen.files,
                "license": license, "readme": seen.readme.as_ref().map(|file| json!({"file": file.file})),
            },
            "brief": AgentBrief::of(&link, &toml),
        });
        if found == Found::Repository
            && check.get("iconImage").is_some()
            && let Some(file) = file
        {
            Coerce::put(&mut answer, "packageIconFile", file.clone());
        }
        Ok(answer)
    }

    /// The tag a look asks for: the one `asked`; else the tag the package of `engine` pins — the engine of the catalog the look reads
    /// (`EngineChoice::read`); else none, which the scout reads as the repository's newest.
    pub fn tag_to_look(registry: &RunnerRegistry, engine: Option<&str>, asked: &str) -> String {
        if !asked.is_empty() {
            return asked.to_string();
        }
        match engine.and_then(|id| registry.plan(id)).map(|plan| &plan.source) {
            Some(rules::EngineSource::Git { tag, .. }) => tag.clone(),
            _ => String::new(),
        }
    }

    /// `{toml, link}`: a package as a person edited it, held as an add holds it, with what its install would run.
    pub fn check(registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let toml = body.get("toml").and_then(Value::as_str).filter(|text| !text.trim().is_empty());
        let toml = toml.ok_or_else(|| AppError::new("toml is required: the package to check"))?;
        let link = EngineAdds::link_of(body.get("link").unwrap_or(&Value::Null))?;
        Ok(
            json!({"ok": true, "check": Self::check_of(registry, toml, &link, body.get("packageIconFile")), "brief": AgentBrief::of(&link, toml)}),
        )
    }

    /// The check of a package by link: its facts and its install's lines, or the refusal an add would meet, with its place.
    fn check_of(registry: &RunnerRegistry, toml: &str, link: &LinkSeen, file: Option<&Value>) -> Value {
        let checked = EngineAdds::held(registry, toml, link).and_then(|(id, facts)| {
            let icon =
                EngineIcon::linked(&facts, file).map_err(|error| error.said("enginePackageRefused", [("at", "engine.icon")]))?;
            let mut row = Self::facts_json(&id, &facts);
            EngineIcon::say(&mut row, icon.as_ref());
            Ok(row)
        });
        match checked {
            Ok(row) => row,
            Err(error) => {
                let said = error.said.as_ref().map(|said| said.params.clone()).unwrap_or_default(); // absent-ok: a refusal of no place says its words alone.
                let at = |key: &str| said.get(key).cloned().unwrap_or_default(); // absent-ok: as above.
                json!({"ok": false, "error": error.message, "at": at("at"), "why": at("why"), "detail": at("detail")})
            }
        }
    }

    /// The check of a package of the catalog: it reads, or the program would not have started; its pin is said beside the look's, a tag
    /// that moved since the package was written being a thing the person sees before an install.
    fn catalog_check(registry: &RunnerRegistry, id: &str, link: &LinkSeen) -> Value {
        let Some(facts) = registry.catalog_facts(id) else {
            return json!({"ok": false, "error": format!("{id} is no package of the catalog")});
        };
        let mut said = Self::facts_json(id, facts);
        if let Some(EnginePlan { source: rules::EngineSource::Git { tag, commit, .. }, .. }) = &facts.plan {
            Coerce::put(&mut said, "pin", json!({"tag": tag, "commit": commit, "looked": *commit == link.commit}));
        }
        said
    }

    /// What a package that reads says, as the page shows it before an install: its licence, version, jobs and words, the lines the scout
    /// will run, and what the machine must have.
    pub(crate) fn facts_json(id: &str, facts: &PackageFacts) -> Value {
        let plan = facts.plan.as_ref();
        let mut row = json!({
            "ok": true, "engine": id, "license": facts.license, "licenseModels": facts.license_models,
            "copyleft": facts.license.as_deref().is_some_and(LicenseGuess::copyleft), "version": facts.version(), "jobs": facts.jobs,
            "name": facts.name.json(), "about": facts.about.json(),
            "commands": plan.map(EnginePlan::said).unwrap_or_default(), // absent-ok: a package with no source runs nothing.
            "needs": plan.and_then(|plan| plan.json().get("needs").cloned()),
        });
        EngineIcon::say(&mut row, EngineIcon::package(facts).as_ref());
        row
    }

    /// The text of the catalog's package `id`, as the program carries it.
    pub(crate) fn catalog_text(id: &str) -> String {
        let text = PackageShelf::BUILT_IN.iter().find(|(own, _)| *own == id).map(|(_, text)| *text);
        text.map_or_else(String::new, str::to_string)
    }

    /// The repository's own package, its source said where it says none: where it was read, at the tag and commit looked at. A file in a
    /// repository cannot say the commit of the tag it will stand at; the caravan pins the commit it saw.
    fn with_source(text: &str, link: &LinkSeen) -> String {
        let says_source = text.parse::<toml::Table>().is_ok_and(|doc| doc.contains_key("source"));
        if says_source {
            return text.to_string();
        }
        let quote = TomlText::quoted;
        format!(
            "{}\n\n# Where the caravan read this package (#224): the repository, at the tag looked at and its commit.\n[source.git]\nurl = {}\ntag = {}\ncommit = {}\n",
            text.trim_end(),
            quote(&link.url),
            quote(&link.tag),
            quote(&link.commit)
        )
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
