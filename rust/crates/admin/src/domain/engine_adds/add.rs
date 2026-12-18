//! An engine added to the caravan, and taken out of it (#224). An admin adds an engine of the catalog by its id, or a package by link by
//! its text and the link it was read from; either way the licence the package says is agreed to as it was shown — the licence and the
//! version, by whom and when — and a licence the person did not see is refused, not taken. A link that is a package of the catalog's adds
//! that one: no new package comes. The licence of another version than the package's (#306) is agreed to on its own, recorded the same
//! way. An engine leaves the caravan only when no machine has a version of it; its saved assemblies stay, and say their engine is not
//! added.

use super::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_icon::{EngineIcon, IconGiven};
use crate::domain::engine_versions::EnginePackage;
use crate::domain::runner::{LinkRules, LinkSeen, PackageFacts, PackageRefusal, RunnerRegistry};
use crate::store::base::Document;
use rules::{AppError, Coerce, EngineFolder, PinForms};
use serde_json::{Map, Value, json};

/// What a person asks to add, as the body says it.
struct AddAsked {
    engine: Option<String>,
    toml: Option<String>,
    link: Option<LinkSeen>,
    package_icon: Option<Value>,
    /// The licence agreed to and its version, as the page showed them; none when nothing was agreed to.
    license: Option<(String, Option<String>)>,
}

impl AddAsked {
    fn of(body: &Value) -> Result<Self, AppError> {
        let word = |key: &str| Some(Coerce::stripped(body.get(key))).filter(|said| !said.is_empty());
        let toml = body.get("toml").and_then(Value::as_str).filter(|text| !text.trim().is_empty()).map(str::to_string);
        let link = match body.get("link").filter(|said| !said.is_null()) {
            Some(link) => Some(EngineAdds::link_of(link)?),
            None => None,
        };
        let license = match body.get("license").filter(|said| !said.is_null()) {
            Some(said) => {
                let spdx = Coerce::stripped(said.get("spdx"));
                if spdx.is_empty() {
                    return Err(AppError::new("license.spdx is the licence agreed to"));
                }
                let version = Some(Coerce::stripped(said.get("version"))).filter(|version| !version.is_empty());
                Some((spdx, version))
            }
            None => None,
        };
        Ok(Self { engine: word("engine"), toml, link, license, package_icon: body.get("packageIconFile").cloned() })
    }
}

impl EngineAdds {
    /// Stable category for a package refusal. Its diagnostic details are for the caller only.
    pub(crate) const PACKAGE_REFUSED: &'static str = "enginePackageRefused";

    /// The link a package was read from: a repository's address over TLS or ssh, the tag looked at, and its commit.
    pub(crate) fn link_of(said: &Value) -> Result<LinkSeen, AppError> {
        let word = |key: &str| Coerce::stripped(said.get(key));
        let (url, tag, commit) = (word("url"), word("tag"), word("commit"));
        Self::address(&url)?;
        if tag.is_empty() || tag.chars().any(|letter| letter.is_whitespace() || letter.is_control()) {
            return Err(AppError::new(format!("link.tag is the tag looked at, one word: {tag:?}")));
        }
        if !PinForms::commit(&commit) {
            return Err(AppError::new(format!("link.commit is the tag's commit, 40 hex digits: {commit:?}")));
        }
        Ok(LinkSeen { url, tag, commit })
    }

    /// `{engine | toml, link?, license?}` added by `who` at `now`; answers `{ok, engine, added}`, the entry as a page reads it.
    /// The icon comes ready and without an address (#723): the caller has read the body's field and made any picture to size, and an
    /// icon by address is set in the engine's editor, so the adding refuses one.
    pub fn add(
        doc: &mut Document,
        registry: &RunnerRegistry,
        body: &Value,
        who: &str,
        now: i64,
        icon: IconGiven,
    ) -> Result<Value, AppError> {
        let asked = AddAsked::of(body)?;
        let mut set = Self::stored(doc)?;
        let (id, entry) = match (&asked.engine, &asked.toml) {
            (Some(engine), None) => Self::of_catalog(registry, &set, engine, &asked, who, now)?,
            (None, Some(text)) => Self::of_link(registry, &set, text, &asked, who, now)?,
            _ => return Err(AppError::new("say engine (an engine of the catalog) or toml (a package by link), one of the two")),
        };
        icon.store(doc, &id);
        set.insert(id.clone(), entry.clone());
        doc.insert(Self::KEY.to_string(), Value::Object(set));
        if doc.contains_key(crate::domain::engine_ids::EngineIds::KEY) {
            crate::domain::engine_ids::EngineIds::ensure_for_engine(doc, registry, &id)?;
        }
        Ok(json!({"ok": true, "engine": id, "added": Self::shown(&entry)}))
    }

    /// An engine of the program or of its catalog, by its id.
    fn of_catalog(
        registry: &RunnerRegistry,
        set: &Map<String, Value>,
        id: &str,
        asked: &AddAsked,
        who: &str,
        now: i64,
    ) -> Result<(String, Value), AppError> {
        if !registry.knows(id) {
            let words =
                if set.contains_key(id) { format!("{id} was added by link") } else { format!("no engine {id:?} in the catalog") };
            return Err(AppError::with_status(words, 404));
        }
        if registry.get(id).row().engine_cell {
            return Err(AppError::with_status(
                format!("{id} is the user's own engine, installed by him: the caravan adds none of it and takes none away"),
                409,
            ));
        }
        if let Some(link) = &asked.link
            && !registry.catalog_by_link(&link.url).contains(&id)
        {
            return Err(AppError::with_status(format!("{} is not the repository of {id}'s package", link.url), 409));
        }
        let facts = registry.catalog_facts(id);
        let licence = facts.and_then(|facts| facts.license.clone());
        let version = facts.and_then(|facts| facts.version().map(str::to_string));
        let consent = Self::consent(id, licence.as_deref(), version.as_deref(), asked.license.as_ref(), who, now)?;
        let entry = match set.get(id) {
            Some(kept) => Self::with_consent(kept, consent, asked.link.as_ref()),
            None => {
                let mut entry =
                    json!({"from": "catalog", "by": who, "at": now, "agreed": consent.into_iter().collect::<Vec<_>>()});
                if let Some(link) = &asked.link {
                    Coerce::put(&mut entry, "link", Self::link_json(link));
                }
                entry
            }
        };
        Ok((id.to_string(), entry))
    }

    /// A package by link: its text, held as a package of the engine's own is, from the link it was read from.
    fn of_link(
        registry: &RunnerRegistry,
        set: &Map<String, Value>,
        text: &str,
        asked: &AddAsked,
        who: &str,
        now: i64,
    ) -> Result<(String, Value), AppError> {
        let link =
            asked.link.as_ref().ok_or_else(|| AppError::new("link is required with toml: the repository it was read from"))?;
        let (id, facts) = Self::held(registry, text, link)?;
        // A new text of a package by link replaces its own (#325); a package of another repository does not take its id over unsaid.
        let kept = set.get(&id).filter(|entry| entry.get("from") == Some(&json!("link")));
        if let Some(url) = kept.and_then(|entry| entry.get("link")).and_then(|kept| kept.get("url")).and_then(Value::as_str)
            && url != link.url
        {
            return Err(AppError::with_status(
                format!("{id} is added already from {url}: a package of another repository takes an id of its own"),
                409,
            ));
        }
        let consent = Self::consent(&id, facts.license.as_deref(), facts.version(), asked.license.as_ref(), who, now)?;
        let kept = set.get(&id).and_then(|entry| entry.get("agreed")).and_then(Value::as_array).cloned();
        let mut agreed = kept.unwrap_or_default(); // absent-ok: a package added by link the first time has agreed to nothing yet.
        agreed.extend(consent.filter(|consent| !Self::has_consent(&agreed, consent)));
        let mut entry =
            json!({"from": "link", "by": who, "at": now, "agreed": agreed, "link": Self::link_json(link), "package": text});
        if let Some(icon @ EngineIcon::Image(_)) = EngineIcon::linked(&facts, asked.package_icon.as_ref())? {
            Coerce::put(&mut entry, "packageIcon", icon.value());
        }
        Ok((id, entry))
    }

    /// The diagnostic prefix is public. The address supplied by the caller is not.
    pub(crate) const ADDRESS_REQUIRED: &'static str = "a repository's address is https:// or ssh://, one word: ";

    /// Whether `url` is a repository's address the caravan reads: over TLS or ssh, one word. The scheme is the format's (`source.git.url`).
    pub(crate) fn address(url: &str) -> Result<(), AppError> {
        let address = ["https://", "ssh://"].iter().any(|scheme| url.len() > scheme.len() && url.starts_with(scheme));
        if !address || url.chars().any(char::is_whitespace) {
            return Err(AppError::new(format!("{}{url:?}", Self::ADDRESS_REQUIRED)));
        }
        Ok(())
    }

    /// A package by link held as an add holds it: its link no package of the catalog's, its id none of the caravan's own, the package its
    /// own and the link's (`LinkRules`). The one reading of an add and of a check (`EngineLook::check`), so a check that passes is an add
    /// that passes; its id and what it says.
    pub(crate) fn held(registry: &RunnerRegistry, text: &str, link: &LinkSeen) -> Result<(String, PackageFacts), AppError> {
        let catalog = registry.catalog_by_link(&link.url);
        if !catalog.is_empty() {
            let which = if catalog.len() == 1 { "that one" } else { "one of them" };
            return Err(AppError::with_status(
                format!("{} is the catalog's {}: add {which} — no new package comes", link.url, catalog.join(", ")),
                409,
            ));
        }
        if text.len() > Self::PACKAGE_BYTES {
            return Err(AppError::new(format!("the package is longer than {} KiB", Self::PACKAGE_BYTES / 1024)));
        }
        let id = Self::said_id(text);
        if registry.own(&id) {
            return Err(Self::refused(&PackageRefusal::taken(&id, LinkRules::FILE)));
        }
        let facts = LinkRules::hold(&id, text, Some(link)).map_err(|refusal| Self::refused(&refusal))?;
        Ok((id, facts))
    }

    /// The engine's id the text says, `engine.id`; "" when it says none, which the package's reading refuses by its place.
    pub(crate) fn said_id(text: &str) -> String {
        let doc: Option<toml::Table> = text.parse().ok();
        let engine = doc.as_ref().and_then(|doc| doc.get("engine")).and_then(toml::Value::as_table);
        engine.and_then(|engine| engine.get("id")).and_then(toml::Value::as_str).map_or_else(String::new, str::to_string)
    }

    /// A package's refusal as a request's, in its words and with its place, which a page shows beside the line.
    fn refused(refusal: &PackageRefusal) -> AppError {
        if let Some(error) = refusal.update_memory() {
            return error;
        }
        AppError::new(refusal.to_string()).said(
            Self::PACKAGE_REFUSED,
            [("at", refusal.at.clone()), ("why", refusal.why.word().to_string()), ("detail", refusal.detail.clone())],
        )
    }

    /// The consent to record: the licence the package says, at its version, agreed to as it was shown; none for an engine of which the
    /// program says no licence, and nothing agreed to.
    fn consent(
        id: &str,
        licence: Option<&str>,
        version: Option<&str>,
        said: Option<&(String, Option<String>)>,
        who: &str,
        now: i64,
    ) -> Result<Option<Value>, AppError> {
        let at = version.map_or_else(String::new, |version| format!(" {version}"));
        match (licence, said) {
            (None, None) => Ok(None),
            (None, Some(_)) => {
                Err(AppError::with_status(format!("the program says no licence of {id}: there is none to agree to"), 409))
            }
            (Some(spdx), None) => {
                Err(AppError::with_status(format!("{id}{at} is under {spdx}: it is added once its licence is agreed to"), 409))
            }
            (Some(spdx), Some((agreed, agreed_version))) if agreed == spdx && agreed_version.as_deref() == version => {
                Ok(Some(json!({"spdx": spdx, "version": version, "by": who, "at": now})))
            }
            (Some(spdx), Some((agreed, agreed_version))) => Err(AppError::with_status(
                format!(
                    "{id}{at} is under {spdx}, and what was agreed to is {agreed} {}: read the licence again",
                    agreed_version.as_deref().unwrap_or("of no version")
                ),
                409,
            )),
        }
    }

    /// `{engine, version, spdx?}`: the licence of an added engine at another version than its package's (#306), agreed to by `who` at
    /// `now` and recorded as an add records one — the licence, the version, who and when; whoever agreed to them first stays the record.
    /// `spdx` is the licence the page showed for that version (a tag's, as its licence file reads); not said, the licence the package
    /// says. An install of the version holds the consent to the licence it reads itself, so a consent to another licence agrees to nothing
    /// it installs. Refused: no `engine` or `version` (400), a version that names no folder or a licence that is no SPDX expression (400),
    /// an engine not added (409), none said of an engine whose package says no licence (409). Answers `{ok, engine, added}`.
    pub fn agree(doc: &mut Document, registry: &RunnerRegistry, body: &Value, who: &str, now: i64) -> Result<Value, AppError> {
        let said = |key: &str| Coerce::stripped(body.get(key));
        let (id, version, spdx) = (said("engine"), said("version"), said("spdx"));
        if id.is_empty() || version.is_empty() {
            return Err(AppError::new("engine and version are required"));
        }
        if !EngineFolder::holds(&version) {
            return Err(AppError::new(format!("version names the folder of one version: {version:?}")));
        }
        let mut set = Self::stored(doc)?;
        let kept = set.get(&id).cloned().ok_or_else(|| {
            AppError::with_status(
                format!("{id} is not added to the caravan: add it on /engines first — its licence is agreed to there"),
                409,
            )
        })?;
        let spdx = match spdx.as_str() {
            "" => EnginePackage::facts(doc, registry, &id)?.and_then(|facts| facts.license).ok_or_else(|| {
                AppError::with_status(format!("the program says no licence of {id}: there is none to agree to"), 409)
            })?,
            _ => spdx,
        };
        if !PackageFacts::licence_reads(&spdx) {
            return Err(AppError::new(format!("spdx is a licence as SPDX writes it: {spdx:?}")));
        }
        let entry = Self::with_consent(&kept, Some(json!({"spdx": spdx, "version": version, "by": who, "at": now})), None);
        set.insert(id.clone(), entry.clone());
        doc.insert(Self::KEY.to_string(), Value::Object(set));
        if doc.contains_key(crate::domain::engine_ids::EngineIds::KEY) {
            crate::domain::engine_ids::EngineIds::ensure_for_engine(doc, registry, &id)?;
        }
        Ok(json!({"ok": true, "engine": id, "added": Self::shown(&entry)}))
    }

    /// An entry kept, with the consent added when it is not there yet, and the link it was added by now when it had none.
    fn with_consent(kept: &Value, consent: Option<Value>, link: Option<&LinkSeen>) -> Value {
        let mut entry = kept.clone();
        if let Some(consent) = consent
            && let Some(agreed) = entry.get_mut("agreed").and_then(Value::as_array_mut)
            && !Self::has_consent(agreed, &consent)
        {
            agreed.push(consent);
        }
        if let Some(link) = link.filter(|_| entry.get("link").is_none()) {
            Coerce::put(&mut entry, "link", Self::link_json(link));
        }
        entry
    }

    /// Whether `agreed` holds a consent to the licence and version of `consent` already: whoever agreed to them first stays its record.
    fn has_consent(agreed: &[Value], consent: &Value) -> bool {
        agreed.iter().any(|kept| kept.get("spdx") == consent.get("spdx") && kept.get("version") == consent.get("version"))
    }

    fn link_json(link: &LinkSeen) -> Value {
        json!({"url": link.url, "tag": link.tag, "commit": link.commit})
    }

    /// `{engine}` taken out of the caravan, refused while a machine reports a version of it installed: its versions are removed there
    /// first. A package added by link leaves wholly — its row, its name and notes of the catalog, the carriers of /params bound to it;
    /// an engine of the catalog stays in the catalog, not added, its carriers kept for when it comes back.
    pub fn remove(doc: &mut Document, body: &Value) -> Result<Value, AppError> {
        let id = Coerce::stripped(body.get("engine"));
        if id.is_empty() {
            return Err(AppError::new("engine is required"));
        }
        let mut set = Self::stored(doc)?;
        let entry =
            set.get(&id).cloned().ok_or_else(|| AppError::with_status(format!("{id} is not added to the caravan"), 404))?;
        let standing = Self::installed_on(doc, &id);
        if !standing.is_empty() {
            return Err(AppError::with_status(
                format!("{id} is installed on {}: remove its versions there first", standing.join(", ")),
                409,
            ));
        }
        if entry.get("from").and_then(Value::as_str) == Some("link") {
            EngineCatalog::detach_package(doc, &id)?;
        }
        set.shift_remove(&id);
        doc.insert(Self::KEY.to_string(), Value::Object(set));
        Ok(json!({"ok": true, "engine": id}))
    }
}
