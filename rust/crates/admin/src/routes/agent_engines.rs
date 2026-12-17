//! An agent's install of an engine by link (#296): routes reached only with an agent's token, each under the grant `engines.install`
//! (`AgentEngines`). The administrator's word on a package an agent asks for stands with the engines' own routes
//! (`EngineInstallRoutes`, `/api/engines/trust-requests`).

use super::agent_access::AgentAccessRoutes;
use crate::app::App;
use crate::fleet::agent_engines::{AgentEngines, Said};
use crate::store::agent_access::AgentRequest;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// Look, check, install, and how the engine stands.
pub struct AgentEngineRoutes;

impl AgentEngineRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/agent/engines/status", Self::status)],
        post: &[
            ("/api/agent/engines/inspect", Self::inspect),
            ("/api/agent/engines/check", Self::check),
            ("/api/agent/engines/install", Self::install),
        ],
        delete: &[],
    };

    fn said(h: &mut Exchange<'_>, answer: Option<Said>) {
        match answer {
            Some((status, body)) => h.send_json(&body, status),
            None => h.agent_unauthenticated(),
        }
    }

    fn inspect(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = AgentEngines::of(app).inspect(AgentAccessRoutes::identity(h)?, &body)?;
        Self::said(h, answer);
        Ok(())
    }

    fn check(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = AgentEngines::of(app).check(AgentAccessRoutes::identity(h)?, &body)?;
        Self::said(h, answer);
        Ok(())
    }

    fn install(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = AgentEngines::of(app).install(AgentAccessRoutes::identity(h)?, &body)?;
        Self::said(h, answer);
        Ok(())
    }

    /// `hostId`, `engine`: a request that names no resource is refused before any grant is read.
    fn status(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let named = |key: &str| AgentRequest::resource_id(&json!(h.parsed.param(key)), key);
        let (host, engine) = match (named("hostId"), named("engine")) {
            (Ok(host), Ok(engine)) => (host, engine),
            (Err(error), _) | (_, Err(error)) => {
                h.send_json(&json!({"ok": false, "error": error.message, "code": "invalid_parameter"}), 400);
                return Ok(());
            }
        };
        let answer = AgentEngines::of(app).status(AgentAccessRoutes::identity(h)?, &host, &engine)?;
        Self::said(h, answer);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
