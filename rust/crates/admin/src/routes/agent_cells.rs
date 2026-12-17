//! An agent's start, stop and restart of assemblies, and its operations' state (issue #289): routes reached only with an agent's token.

use super::agent_access::AgentAccessRoutes;
use crate::app::App;
use crate::fleet::agent_run::{AgentRun, RunAsk, Said, Unread};
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

/// Start, stop, restart and the operation's state.
pub struct AgentCellRoutes;

impl AgentCellRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/agent/operations", Self::operation)],
        post: &[
            ("/api/agent/cells/start", Self::start),
            ("/api/agent/cells/stop", Self::stop),
            ("/api/agent/cells/restart", Self::restart),
        ],
        delete: &[],
    };

    fn said(h: &mut Exchange<'_>, answer: Option<Said>) {
        match answer {
            Some((status, body)) => h.send_json(&body, status),
            None => h.agent_unauthenticated(),
        }
    }

    /// The token is read before the body's shape, so a request that does not read is journalled as the account's refusal.
    fn run(app: &App, h: &mut Exchange<'_>, ask: Result<RunAsk, Unread>) -> Result<(), AppError> {
        let board = h.field_or_empty("Host");
        let agent = AgentAccessRoutes::identity(h)?;
        let run = AgentRun::of(app, &board);
        let answer = match ask {
            Ok(ask) => run.run(agent, &ask)?,
            Err(unread) => run.unread(agent, unread)?,
        };
        Self::said(h, answer);
        Ok(())
    }

    fn start(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::run(app, h, RunAsk::start(&body))
    }

    fn stop(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::run(app, h, RunAsk::stop(&body))
    }

    fn restart(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::run(app, h, RunAsk::restart(&body))
    }

    fn operation(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let id = h.parsed.param("id").ok_or_else(|| AppError::new("id is required"))?;
        let board = h.field_or_empty("Host");
        let agent = AgentAccessRoutes::identity(h)?;
        let answer = AgentRun::of(app, &board).status(agent, &id)?;
        Self::said(h, answer);
        Ok(())
    }
}
