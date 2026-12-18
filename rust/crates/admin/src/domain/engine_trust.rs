//! Who trusts a package an agent installs (#296, docs/agent-access.md «Установка движка агентом»). An agent installs by itself only a
//! package the caravan trusts already (`AskedPackage::trusted`): one an administrator added, its licence agreed to. A new or changed
//! package — another text, another commit — waits for an administrator: the agent's ask opens a request, kept under
//! `engineTrustRequests` of the controller's document, and nothing goes to a machine. The request names the exact package — its text, its
//! SHA-256, the link and its commit, the lines its install runs —, so what an administrator trusts is what was asked; one more ask of the
//! same package is the same request. Approving it adds the package as the wizard on /engines does (`EngineAdds::add`), the administrator's
//! account agreeing to its licence as it was shown; then the agent's next ask finds it trusted. The screen that shows the requests is #330.

mod asked;
#[cfg(test)]
mod tests;

pub use asked::{AskedPackage, PackageFrom, TrustAsk};

use super::engine_adds::EngineAdds;
use super::engine_look::EngineLook;
use super::param_entries::ParamEntries;
use super::runner::RunnerRegistry;
use crate::domain::engine_icon::IconGiven;
use crate::store::base::Document;
use net::Sha256;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// How the caravan stands with one package for an agent.
#[derive(Debug, Clone, PartialEq)]
pub enum TrustStanding {
    /// An administrator trusts it: the agent installs it by itself.
    Trusted,
    /// Nobody asked for it yet.
    Unasked,
    /// The request of it, as kept: pending, refused, or approved once and no longer what the caravan holds.
    Asked(Value),
}

impl TrustStanding {
    /// The word an answer says it by: `trusted`, `untrusted`, or the request's state.
    pub fn word(&self) -> String {
        match self {
            Self::Trusted => "trusted".to_string(),
            Self::Unasked => "untrusted".to_string(),
            Self::Asked(request) => Coerce::text(request.get("state")),
        }
    }

    /// As an answer says it: `{state, requestId, request}`.
    pub fn json(&self) -> Value {
        let request = match self {
            Self::Asked(request) => request.clone(),
            Self::Trusted | Self::Unasked => Value::Null,
        };
        json!({"state": self.word(), "requestId": request.get("id").cloned().unwrap_or(Value::Null), "request": request})
    }
}

/// The requests, as the document keeps them.
pub struct EngineTrust;

impl EngineTrust {
    const SECTION: &'static str = "engineTrustRequests";
    /// How many requests the document keeps: the oldest decided go first, and a pending one is never dropped.
    const MOST: usize = 64;
    /// A request an administrator has not decided yet.
    pub const PENDING: &'static str = "pending";
    /// A request an administrator approved: the package was added.
    pub const APPROVED: &'static str = "approved";
    /// A request an administrator refused.
    pub const REFUSED: &'static str = "refused";
    const STATES: [&'static str; 3] = [Self::PENDING, Self::APPROVED, Self::REFUSED];

    /// The requests kept, each held to its shape: a request that does not read refuses the whole, named — never read as no request.
    fn stored(doc: &Document) -> Result<Map<String, Value>, AppError> {
        let Some(said) = doc.get(Self::SECTION) else { return Ok(Map::new()) };
        let rows = said.as_object().ok_or_else(|| Self::unreadable("not a table of requests"))?;
        for (id, row) in rows {
            let state = row.get("state").and_then(Value::as_str).filter(|state| Self::STATES.contains(state));
            let sha = row.get("packageSha256").and_then(Value::as_str).filter(|sha| rules::PinForms::sha256(sha));
            if row.get("id").and_then(Value::as_str) != Some(id.as_str()) || state.is_none() || sha.is_none() {
                return Err(Self::unreadable(&format!("{id} names no state or no package")));
            }
        }
        Ok(rows.clone())
    }

    fn unreadable(why: &str) -> AppError {
        AppError::with_status(format!("the stored engine trust requests are unreadable: {why}"), 500)
    }

    /// How the caravan stands with `package` now. Reads only.
    pub fn standing(doc: &Document, package: &AskedPackage) -> Result<TrustStanding, AppError> {
        if package.trusted(doc)? {
            return Ok(TrustStanding::Trusted);
        }
        Ok(Self::stored(doc)?.get(&package.request_id()).cloned().map_or(TrustStanding::Unasked, TrustStanding::Asked))
    }

    /// An agent's ask to install `package` on `host`: trusted, or the request of it — opened where nobody asked yet, and asked again where
    /// an approval no longer holds (the engine was taken out, or its package changed since). A pending request of a package the caravan
    /// came to trust otherwise — an administrator added it on /engines — is closed so, named.
    pub fn ask(
        doc: &mut Document,
        package: &AskedPackage,
        host: &str,
        agent: (&str, &str),
        now: i64,
    ) -> Result<TrustStanding, AppError> {
        let standing = Self::standing(doc, package)?;
        let id = package.request_id();
        let kept = Self::stored(doc)?.get(&id).cloned();
        let row = match (&standing, kept) {
            (TrustStanding::Trusted, Some(kept)) if kept.get("state").and_then(Value::as_str) == Some(Self::PENDING) => {
                let decided =
                    json!({"by": null, "at": now, "why": "trusted otherwise: an administrator added this package on /engines"});
                Self::decided(kept, Self::APPROVED, decided)
            }
            (TrustStanding::Trusted, _) => return Ok(standing),
            (TrustStanding::Asked(_), Some(kept)) if kept.get("state").and_then(Value::as_str) != Some(Self::APPROVED) => {
                return Ok(standing);
            }
            (_, kept) => Self::opened(package, host, agent, now, kept.is_some()),
        };
        Self::put(doc, &id, row.clone())?;
        Ok(if standing == TrustStanding::Trusted { standing } else { TrustStanding::Asked(row) })
    }

    /// A new request of `package`, pending; `again` where an approval of it no longer holds.
    fn opened(package: &AskedPackage, host: &str, (agent, name): (&str, &str), now: i64, again: bool) -> Value {
        let mut row = json!({
            "id": package.request_id(), "engine": package.engine, "from": package.from.word(), "version": package.version(),
            "license": package.facts.license, "packageSha256": package.sha256(), "package": package.text, "link": package.link_json(),
            "commands": package.commands(), "needs": package.plan().and_then(|plan| plan.json().get("needs").cloned()),
            "hostId": host, "agent": {"agentId": agent, "name": name}, "at": now, "state": Self::PENDING, "decided": null,
        });
        if again {
            Coerce::put(&mut row, "askedAgain", json!(true));
        }
        row
    }

    fn decided(mut row: Value, state: &str, decided: Value) -> Value {
        Coerce::put(&mut row, "state", json!(state));
        Coerce::put(&mut row, "decided", decided);
        row
    }

    /// `row` kept under `id`. Past the ceiling the oldest decided request goes; when every request is pending, a new one is refused (409).
    fn put(doc: &mut Document, id: &str, row: Value) -> Result<(), AppError> {
        Self::stored(doc)?;
        let rows = ParamEntries::section(doc, Self::SECTION)?;
        if !rows.contains_key(id) && rows.len() >= Self::MOST {
            let decided = rows.iter().find(|(_, row)| row.get("state").and_then(Value::as_str) != Some(Self::PENDING));
            let Some(oldest) = decided.map(|(id, _)| id.clone()) else {
                return Err(AppError::with_status(
                    format!("{} packages wait for an administrator already: ask again once some are decided", Self::MOST),
                    409,
                ));
            };
            rows.shift_remove(&oldest);
        }
        rows.insert(id.to_string(), row);
        Ok(())
    }

    /// Every request, the newest first.
    pub fn list(doc: &Document) -> Result<Vec<Value>, AppError> {
        Ok(Self::stored(doc)?.into_iter().rev().map(|(_, row)| row).collect())
    }

    /// `{id, decision, license?, why?}`: an administrator's word on a pending request, `who` the session's account. `refuse` keeps the
    /// request refused with `why`; `approve` adds its exact package as the wizard adds one (`EngineAdds::add`), the licence agreed to as
    /// `license` says it was shown. Refused: no `id` or no `decision` of the two (400), no such request (404), a request decided already
    /// (409); an approval of a package that is no longer what was asked — the catalog's text or the commands this release derives from it
    /// differ (409) — and what an add refuses, in its words. Answers `{ok, request, added}`.
    pub fn decide(doc: &mut Document, registry: &RunnerRegistry, body: &Value, who: &str, now: i64) -> Result<Value, AppError> {
        let id = Coerce::stripped(body.get("id"));
        if id.is_empty() {
            return Err(AppError::new("id is required"));
        }
        let decision = Coerce::stripped(body.get("decision"));
        if decision != "approve" && decision != "refuse" {
            return Err(AppError::new("decision is approve or refuse"));
        }
        let row = Self::stored(doc)?.get(&id).cloned().ok_or_else(|| AppError::with_status(format!("no request {id}"), 404))?;
        let state = Coerce::text(row.get("state"));
        if state != Self::PENDING {
            return Err(AppError::with_status(format!("request {id} is {state} already"), 409));
        }
        if decision == "refuse" {
            let why = Coerce::first_letters(&Coerce::stripped(body.get("why")), 500).to_string();
            let row = Self::decided(row, Self::REFUSED, json!({"by": who, "at": now, "why": why}));
            Self::put(doc, &id, row.clone())?;
            return Ok(json!({"ok": true, "request": row, "added": null}));
        }
        let added = EngineAdds::add(doc, registry, &Self::addition(registry, &row, body)?, who, now, IconGiven::Kept)?;
        let row = Self::decided(row, Self::APPROVED, json!({"by": who, "at": now, "why": null}));
        Self::put(doc, &id, row.clone())?;
        Ok(json!({"ok": true, "request": row, "added": added.get("added").cloned().unwrap_or(Value::Null)})) // absent-ok: an add answers its entry
    }

    /// The add that approves `row`: its exact package, held again now — the catalog's text the one the request named, the commands this
    /// release derives from it the ones it showed —, with the licence as the administrator's `body` says it was shown.
    fn addition(registry: &RunnerRegistry, row: &Value, body: &Value) -> Result<Value, AppError> {
        let engine = Coerce::text(row.get("engine"));
        let text = Coerce::text(row.get("package"));
        let changed = |what: &str| {
            AppError::with_status(format!("{what} of {engine} changed since the request: the agent asks again"), 409)
        };
        let license = body.get("license").cloned().unwrap_or(Value::Null); // absent-ok: none said agrees to none, which an add refuses where a licence is due
        let (ask, said) = if row.get("from").and_then(Value::as_str) == Some(PackageFrom::Catalog.word()) {
            if Sha256::of(EngineLook::catalog_text(&engine).as_bytes()) != Coerce::text(row.get("packageSha256")) {
                return Err(changed("the catalog's package"));
            }
            (TrustAsk::Engine(engine.clone()), json!({"engine": engine, "license": license}))
        } else {
            let link = EngineAdds::link_of(row.get("link").unwrap_or(&Value::Null))?;
            let said = json!({"toml": text, "link": row.get("link"), "license": license});
            (TrustAsk::Package { toml: text, link }, said)
        };
        let commands = match &ask {
            TrustAsk::Package { toml, link } => EngineAdds::held(registry, toml, link)?.1.plan.map(|plan| plan.said()),
            TrustAsk::Engine(id) => registry.plan(id).map(rules::EnginePlan::said),
        };
        if commands.map(|lines| json!(lines)).as_ref() != row.get("commands") {
            return Err(changed("the commands an install runs"));
        }
        Ok(said)
    }
}
