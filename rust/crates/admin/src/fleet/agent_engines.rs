//! An agent installs an engine by link (#296, docs/agent-access.md «Установка движка агентом»): every request comes with an agent's token and
//! is held to the grant `engines.install`. The agent looks at a repository and checks a package by the wizard's own readings
//! (`EngineLooks`, #224). It installs by itself only a package the caravan trusts (`EngineTrust`), and then the wizard's own install runs
//! (`EngineInstalls::install`): one plan for both. A new or changed package opens a request an administrator decides, and nothing goes to a
//! machine. A machine outside the grants is refused before its scout is asked. A version the machine holds whole, or installs now, is
//! answered as it stands: a repeat never installs twice.

mod refusal;
mod standing;

pub use refusal::EngineRefusal;

use super::engine_installs::EngineInstalls;
use super::engine_looks::EngineLooks;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_look::{Gap, LicenseGuess};
use crate::domain::engine_trust::{AskedPackage, EngineTrust, TrustAsk, TrustStanding};
use crate::domain::runner::LinkSeen;
use crate::store::agent_access::{AgentCall, AgentIdentity, AgentRequest};
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::HashMap;

/// An answer of the controller's: its status and its body.
pub type Said = (u16, Value);

/// An install the controller took: what goes to the scout, and the operation it is journalled under.
struct Accepted {
    host: String,
    engine: String,
    target: Value,
    operation: String,
}

/// The gaps that still need attention in a package the wizard accepted. Its generated draft records guesses in its leading comments.
struct PackageReview<'text> {
    doc: toml::Table,
    notes: HashMap<&'text str, &'text str>,
}

impl<'text> PackageReview<'text> {
    const PLACES: [(&'static str, &'static str); 6] = [
        ("engine.jobs", "Name the jobs the engine does."),
        ("words.about.en", "Describe what the engine is in English."),
        ("license.spdx", "Confirm the licence terms for this version."),
        ("install", "Write the steps that build this source."),
        ("start.command", "Write the command that starts the server."),
        ("models.give", "Say how the engine takes a model: file or folder."),
    ];

    fn of(text: &'text str) -> Option<Self> {
        let doc = text.parse().ok()?;
        let mut lines = text.trim_start().lines();
        let draft =
            lines.next().is_some_and(|line| line.starts_with("# The caravan's draft of ") && line.ends_with(" Its gaps:"));
        let notes = lines
            .take_while(|line| draft && line.starts_with("#   "))
            .filter_map(|line| line.strip_prefix("#   ")?.split_once(": "))
            .collect();
        Some(Self { doc, notes })
    }

    fn field(&self, at: &str) -> Option<&toml::Value> {
        let mut names = at.split('.');
        let root = self.doc.get(names.next()?)?;
        names.try_fold(root, |value, name| value.get(name))
    }

    fn gaps(&self) -> Vec<Value> {
        Self::PLACES
            .iter()
            .filter_map(|&(at, words)| {
                let field = self.field(at);
                let note = self.notes.get(at).copied();
                // A draft can supply a build or a licence provisionally. The heading records what the editor still needs to review.
                let gap = match at {
                    "install" => self.field("source.git").is_some() && (field.is_none() || note.is_some()),
                    "license.spdx" => note.is_some() && field.and_then(toml::Value::as_str).is_some_and(LicenseGuess::copyleft),
                    _ => field.is_none(),
                };
                gap.then(|| Gap { at: at.to_string(), says: note.unwrap_or(words).to_string() }.json())
            })
            .collect()
    }

    fn say(text: &'text str, answer: &mut Value) {
        let read = answer.get("check").and_then(|check| check.get("ok")).and_then(Value::as_bool) == Some(true);
        let gaps = read.then(|| Self::of(text)).flatten().map(|review| review.gaps());
        let verdict = match gaps.as_deref() {
            None => "refused",
            Some([]) => "complete",
            Some(_) => "incomplete",
        };
        Coerce::put(answer, "verdict", json!(verdict));
        Coerce::put(answer, "gaps", json!(gaps));
    }
}

/// The engine requests of agents.
pub struct AgentEngines<'app> {
    app: &'app App,
}

impl<'app> AgentEngines<'app> {
    const ACTION: &'static str = EngineRefusal::ACTION;
    const LOOK: [&'static str; 4] = ["hostId", "url", "tag", "engine"];
    const CHECK: [&'static str; 2] = ["toml", "link"];
    const INSTALL: [&'static str; 4] = ["hostId", "engine", "toml", "link"];

    /// The requests of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// A body of only these fields.
    fn only(body: &Value, known: &[&str]) -> Result<(), AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("Expected an object"))?;
        match fields.keys().find(|key| !known.contains(&key.as_str())) {
            Some(unknown) => Err(AppError::new(format!("unknown field: {unknown}; the fields are {}", known.join(", ")))),
            None => Ok(()),
        }
    }

    /// The machine a body names.
    fn host(body: &Value) -> Result<String, AppError> {
        AgentRequest::resource_id(body.get("hostId").unwrap_or(&Value::Null), "hostId")
    }

    /// A refusal journalled as the account's, with its code and no operation. `None`: the token is not current.
    fn refused(&self, agent: &AgentIdentity, target: Value, refusal: &EngineRefusal) -> Result<Option<Said>, AppError> {
        self.app.agent_access.with_current(agent, self.app.now_whole(), |call| {
            call.refuse(Self::ACTION, target, refusal.code);
            Ok(refusal.said())
        })
    }

    /// What the grants hold now, by `holds`. `None`: the token is not current.
    fn holds(&self, agent: &AgentIdentity, holds: impl FnOnce(&AgentCall<'_>) -> bool) -> Result<Option<bool>, AppError> {
        self.app.agent_access.with_current(agent, self.app.now_whole(), |call| Ok(holds(call)))
    }

    /// `{hostId, url, tag?, engine?}`: a repository looked at by the scout of a machine the account may install on — one grant on that
    /// machine, for any engine: the engine is not known before the look —, answered as the wizard's look (`EngineLooks::inspect`) with the
    /// trust of the package it found (`trust`) and the way to install a matching added package (`installBy`).
    pub fn inspect(&self, agent: &AgentIdentity, body: &Value) -> Result<Option<Said>, AppError> {
        let host = match Self::only(body, &Self::LOOK).and_then(|()| Self::host(body)) {
            Ok(host) => host,
            Err(error) => return self.refused(agent, Value::Null, &EngineRefusal::of(&error)),
        };
        let mut target = json!({"hostId": host});
        match self.holds(agent, |call| call.holds_on_host(Self::ACTION, &host))? {
            None => return Ok(None),
            Some(false) => return self.refused(agent, target, &EngineRefusal::denied(Some(&host), None)),
            Some(true) => {}
        }
        let answer = match EngineLooks::of(self.app).inspect(body) {
            Ok(answer) => answer,
            Err(error) => return self.refused(agent, target, &EngineRefusal::of(&error)),
        };
        let chosen = Coerce::stripped(body.get("engine"));
        if !chosen.is_empty() {
            Coerce::put(&mut target, "engineId", json!(chosen));
        }
        let ask = Self::looked(&answer);
        self.finish_look(agent, target, &ask, answer)
    }

    /// What a look found, as an install would ask for it: the engine of the catalog by its id, else the package's text at the link looked at.
    fn looked(answer: &Value) -> Result<TrustAsk, AppError> {
        if answer.get("found").and_then(Value::as_str) == Some("catalog") {
            return Ok(TrustAsk::Engine(Coerce::text(answer.get("engine"))));
        }
        let link = EngineAdds::link_of(answer.get("look").unwrap_or(&Value::Null))?;
        Ok(TrustAsk::Package { toml: Coerce::text(answer.get("toml")), link })
    }

    /// `{toml, link}`: a package's text checked as an add would hold it (`EngineLooks::check`), with its verdict, gaps and trust. It
    /// reaches no machine: any grant of `engines.install` opens it.
    pub fn check(&self, agent: &AgentIdentity, body: &Value) -> Result<Option<Said>, AppError> {
        if let Err(error) = Self::only(body, &Self::CHECK) {
            return self.refused(agent, Value::Null, &EngineRefusal::of(&error));
        }
        match self.holds(agent, |call| call.holds_any(Self::ACTION))? {
            None => return Ok(None),
            Some(false) => return self.refused(agent, Value::Null, &EngineRefusal::denied(None, None)),
            Some(true) => {}
        }
        let mut answer = match EngineLooks::of(self.app).check(body) {
            Ok(answer) => answer,
            Err(error) => return self.refused(agent, Value::Null, &EngineRefusal::of(&error)),
        };
        let ask = TrustAsk::read(body);
        if let Ok(TrustAsk::Package { toml, .. }) = &ask {
            PackageReview::say(toml, &mut answer);
        }
        self.finish_look(agent, json!({}), &ask, answer)
    }

    /// Answer with the package's trust and journal the look under the same credential check. An inspection names its host and any
    /// engine the agent chose, and says whether the account may install the engine there. A check names its package's engine, if any.
    /// `None`: the token is not current.
    fn finish_look(
        &self,
        agent: &AgentIdentity,
        mut target: Value,
        ask: &Result<TrustAsk, AppError>,
        mut answer: Value,
    ) -> Result<Option<Said>, AppError> {
        let now = self.app.now_whole();
        self.app.admin.read(|doc| {
            self.app.agent_access.with_current(agent, now, |call| {
                let package = ask.as_ref().map_err(Clone::clone).and_then(|ask| AskedPackage::of(doc, &self.app.runners, ask));
                let engine = ask.as_ref().map(TrustAsk::engine).unwrap_or_default(); // absent-ok: a look that names no link asks for no engine
                let mut said = match &package {
                    Ok(package) => {
                        let mut said = EngineTrust::standing(doc, package)?.json();
                        Coerce::put(&mut said, "version", json!(package.version()));
                        Coerce::put(&mut said, "packageSha256", json!(package.sha256()));
                        said
                    }
                    Err(error) => json!({"state": "unread", "error": error.message}),
                };
                Coerce::put(&mut said, "engine", json!(engine));
                if let Some(host) = target.get("hostId").and_then(Value::as_str) {
                    let granted = call.allows(Self::ACTION, &json!({"hostId": host, "engineId": engine})).unwrap_or(false);
                    Coerce::put(&mut said, "granted", json!(granted));
                    if let Ok(TrustAsk::Package { link, .. }) = ask
                        && self.added_pin(doc, &answer, &engine, link)?
                    {
                        Coerce::put(&mut answer, "installBy", json!("engine"));
                    }
                } else if EngineCatalog::id(&engine).is_ok()
                    && let Ok(id) = AgentRequest::resource_id(&json!(engine), "engineId")
                {
                    Coerce::put(&mut target, "engineId", json!(id));
                }
                Coerce::put(&mut answer, "trust", said);
                call.journal_look(Self::ACTION, target);
                Ok((200, answer))
            })
        })
    }

    /// The look's added package must still be the one the caravan trusts. A tag that moved is a different pin even at the same URL.
    fn added_pin(&self, doc: &Document, answer: &Value, engine: &str, link: &LinkSeen) -> Result<bool, AppError> {
        let added = answer.get("added").and_then(|row| row.get("link")).and_then(|said| EngineAdds::link_of(said).ok());
        if added.as_ref() != Some(link) {
            return Ok(false);
        }
        let Ok(kept) = AskedPackage::of(doc, &self.app.runners, &TrustAsk::Engine(engine.to_string())) else {
            return Ok(false);
        };
        Ok(kept.link.as_ref() == Some(link) && kept.trusted(doc)?)
    }

    /// `{hostId, engine}` or `{hostId, toml, link}`: the package installed on the machine as the account's operation. Refused before
    /// anything is read of the package: a machine or an engine outside the grants (403). Answered without the machine: a package the
    /// caravan does not trust opens its request (202, `awaiting_approval`) or names its refusal (409, `trust_refused`); a version the
    /// machine holds whole (`installed`) or installs now (`installing`). Else the wizard's install goes to its scout.
    pub fn install(&self, agent: &AgentIdentity, body: &Value) -> Result<Option<Said>, AppError> {
        let read = Self::only(body, &Self::INSTALL).and_then(|()| Ok((Self::host(body)?, TrustAsk::read(body)?)));
        let (host, ask) = match read {
            Ok(read) => read,
            Err(error) => return self.refused(agent, Value::Null, &EngineRefusal::of(&error)),
        };
        let engine = ask.engine();
        if engine.is_empty() {
            let refusal = EngineRefusal::new(400, "package_refused", "the package names no engine: engine.id is required")
                .with("at", json!("engine.id"))
                .with("why", json!("required"))
                .with("detail", json!(""));
            return self.refused(agent, Value::Null, &refusal);
        }
        let target = json!({"hostId": host, "engineId": engine});
        let now = self.app.now_whole();
        let accepted = self.app.admin.saving(|doc| {
            self.app.agent_access.with_current(agent, now, |call| Ok(self.accept(doc, call, &host, &ask, target)))
        })?;
        match accepted {
            None => Ok(None),
            Some(Err(said)) => Ok(Some(said)),
            Some(Ok(accepted)) => self.hand(agent, accepted),
        }
    }

    /// The install, under the document's lock and the live grants: the grant, the package and its trust, the machine's own word. An
    /// untrusted package opens its request here, and nothing goes on.
    fn accept(
        &self,
        doc: &mut Document,
        call: &mut AgentCall<'_>,
        host: &str,
        ask: &TrustAsk,
        target: Value,
    ) -> Result<Accepted, Said> {
        if !call.allows(Self::ACTION, &target).unwrap_or(false) {
            let engine = ask.engine();
            return Err(Self::refuse(call, target, &EngineRefusal::denied(Some(host), Some(&engine))));
        }
        let package = match AskedPackage::of(doc, &self.app.runners, ask) {
            Ok(package) => package,
            Err(error) => return Err(Self::refuse(call, target, &EngineRefusal::of(&error))),
        };
        let mut target = target;
        Coerce::put(&mut target, "version", json!(package.version()));
        Coerce::put(&mut target, "packageSha256", json!(package.sha256()));
        let who = (call.identity().id.clone(), call.identity().name.clone());
        let refusal = match EngineTrust::ask(doc, &package, host, (&who.0, &who.1), self.app.now_whole()) {
            Ok(TrustStanding::Trusted) => None,
            Ok(TrustStanding::Asked(request)) => return Err(Self::asked(call, target, &package, host, request)),
            Ok(TrustStanding::Unasked) => Some(EngineRefusal::new(500, "operation_failed", "no request of the package was kept")),
            Err(error) if error.status == 409 => Some(EngineRefusal::new(409, "requests_full", error.message)),
            Err(error) => Some(EngineRefusal::of(&error)),
        };
        if let Some(refusal) = refusal {
            return Err(Self::refuse(call, target, &refusal));
        }
        if let Some(said) = Self::standing_there(doc, host, &package) {
            return Err(said);
        }
        let operation = Self::operation_id().map_err(|error| EngineRefusal::of(&error).said())?;
        call.journal(&operation, Self::ACTION, target.clone(), "accepted", None);
        Ok(Accepted { host: host.to_string(), engine: package.engine, target, operation })
    }

    /// A refusal journalled under the live grants, as its answer.
    fn refuse(call: &mut AgentCall<'_>, target: Value, refusal: &EngineRefusal) -> Said {
        call.refuse(Self::ACTION, target, refusal.code);
        refusal.said()
    }

    /// A new install's operation ID: `ei` and 16 hex digits.
    fn operation_id() -> Result<String, AppError> {
        let bytes = net::Randomness::bytes(8).ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))?;
        Ok(format!("ei{}", bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>()))
    }

    /// A package that waits for an administrator, journalled under its request's ID: `awaiting_approval` (202) while it is pending, the
    /// administrator's refusal (409, `trust_refused`) once refused.
    fn asked(call: &mut AgentCall<'_>, target: Value, package: &AskedPackage, host: &str, request: Value) -> Said {
        let id = Coerce::text(request.get("id"));
        if request.get("state").and_then(Value::as_str) == Some(EngineTrust::REFUSED) {
            call.refuse(Self::ACTION, target, "trust_refused");
            let why = Coerce::text(request.get("decided").and_then(|decided| decided.get("why")));
            let words =
                format!("an administrator refused this package of {}: {why}; a changed package asks again", package.engine);
            return EngineRefusal::new(409, "trust_refused", words).with("request", request).said();
        }
        call.journal(&id, Self::ACTION, target, "pending", Some("approval_required"));
        (
            202,
            json!({"ok": true, "status": "awaiting_approval", "hostId": host, "engine": package.engine, "version": package.version(),
                "request": request, "operationId": id}),
        )
    }

    /// The wizard's own install of the trusted package on its machine, and what came of it, journalled under the operation's ID: `ok`
    /// once the scout took the job, `failed` with the code of its refusal. A token revoked during the call leaves its acceptance alone in the
    /// journal: the controller did take the request.
    fn hand(&self, agent: &AgentIdentity, accepted: Accepted) -> Result<Option<Said>, AppError> {
        let asked = json!({"hostId": accepted.host, "engine": accepted.engine});
        let by = Author::Agent { id: &agent.id, name: &agent.name };
        let (status, body, result, code) = match EngineInstalls::of(self.app).install(&asked, &by, Some(&accepted.operation)) {
            Ok(mut answer) => {
                Coerce::put(&mut answer, "status", json!("installing"));
                Coerce::put(&mut answer, "operationId", json!(accepted.operation));
                (200, answer, "ok", None)
            }
            Err(error) => {
                let refusal = EngineRefusal::of_machine(&error).with("operationId", json!(accepted.operation));
                (refusal.status, refusal.answer(), "failed", Some(refusal.code))
            }
        };
        self.app.agent_access.with_current(agent, self.app.now_whole(), |call| {
            call.journal(&accepted.operation, Self::ACTION, accepted.target.clone(), result, code);
            Ok(())
        })?;
        Ok(Some((status, body)))
    }
}
