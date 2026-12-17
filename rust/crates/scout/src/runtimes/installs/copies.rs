//! The making of a copy's pieces on this machine (#225), for the controller to take: started with the version's plan, followed by its job,
//! each piece then fetched by its name, and the folder let go when the controller has them all. One copy at a time, in its own folder,
//! `~/engines/.caravan-copy`, emptied at each start: what a copy the controller never took left goes with the next.

use super::EngineInstalls;
use super::make::MakeWork;
use super::needs::NeedsCheck;
use super::shelf::MarkState;
use crate::errors::AppError;
use rules::{EngineFolder, EnginePlan, EngineSource};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

impl EngineInstalls {
    /// Starts making the pieces of `body.plan`'s copy a scout makes; the job's status at once. Refused before anything runs: a plan that
    /// does not read (400), a copy being made, a machine that lacks git, tar or python3 for it (409).
    pub fn make_copy(&self, body: &Map<String, Value>) -> Result<Value, AppError> {
        let said = body.get("plan").ok_or_else(|| AppError::new("plan is required: the version whose copy is made"))?;
        let plan = EnginePlan::read(said).map_err(|why| AppError::new(format!("the plan does not read: {why}")))?;
        if let Some(running) = self.copy_job.running_tag() {
            return Err(AppError::with_status(format!("a copy is already being made: {running}"), 409));
        }
        let installed = Some(self.shelf.folder(&plan.engine, plan.version())).filter(|folder| {
            let mark = super::EngineShelf::mark(folder).flatten();
            mark.and_then(|mark| mark.get("state").and_then(Value::as_str).and_then(MarkState::of)) == Some(MarkState::Installed)
        });
        let mut tools = vec!["tar"];
        if matches!(plan.source, EngineSource::Git { .. }) {
            tools.push("git");
        }
        if matches!(plan.source, EngineSource::Pip { .. }) && installed.is_none() {
            tools.push("python3");
        }
        let missing: Vec<&str> = tools.into_iter().filter(|tool| !NeedsCheck::on_path(tool, self.path())).collect();
        if !missing.is_empty() {
            return Err(AppError::with_status(
                format!("this machine lacks what a copy of {} takes: {}", plan.tag(), missing.join(", ")),
                409,
            ));
        }
        // What the copy before left goes: the controller took it, or never will.
        drop(fs::remove_dir_all(&self.copy_staging));
        fs::create_dir_all(&self.copy_staging).map_err(|error| Self::unwritable(&self.copy_staging, &error))?;
        let tag = plan.tag();
        let work = MakeWork {
            plan,
            staging: self.copy_staging.clone(),
            installed,
            commands: Arc::clone(&self.commands),
            http: Arc::clone(&self.http),
            environment: self.environment.clone(),
        };
        self.copy_job.start_work(Box::new(work), &tag)
    }

    /// The job with its lines after the first `since`; once it ended whole, the pieces it made (`pieces`: `{kind, name, sha256, bytes,
    /// …}`) and what the copy says of the version's Python packages (`wheels`, #323: `{state: held | none | unsaid, why, left}`), else
    /// none of either.
    pub fn copy_status_since(&self, since: u64) -> Value {
        let mut status = self.copy_job.status_since(since);
        let whole = status.get("done") == Some(&json!(true)) && status.get("rc") == Some(&json!(0));
        let made = whole.then(|| self.made()).flatten();
        for said in ["pieces", "wheels"] {
            let value = made.as_ref().and_then(|made| made.get(said).cloned());
            rules::Coerce::put(&mut status, said, value.unwrap_or(Value::Null));
        }
        status
    }

    /// The job, whole: an update of the scout waits while a copy is being made.
    pub fn copy_status(&self) -> Value {
        self.copy_job.status()
    }

    /// What the job said it made: none before a job ended whole.
    fn made(&self) -> Option<Value> {
        let raw = fs::read(self.copy_staging.join(MakeWork::PIECES)).ok()?;
        serde_json::from_slice(&raw).ok()
    }

    /// The file of the piece `name` the last job made: only a name it said. Refused while a copy is being made (409), a name it did not
    /// make (404).
    pub fn copy_piece(&self, name: &str) -> Result<PathBuf, AppError> {
        if let Some(running) = self.copy_job.running_tag() {
            return Err(AppError::with_status(format!("the copy of {running} is still being made"), 409));
        }
        let made = self.made().and_then(|made| made.get("pieces").cloned());
        let named = made
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|piece| piece.get("name").and_then(Value::as_str) == Some(name));
        if !named || !EngineFolder::holds(name) {
            return Err(AppError::with_status(format!("no piece {name:?} was made here"), 404));
        }
        Ok(self.copy_staging.join(name))
    }

    /// The copy's folder let go: the controller has its pieces. Refused while a copy is being made (409).
    pub fn copy_done(&self) -> Result<Value, AppError> {
        if let Some(running) = self.copy_job.running_tag() {
            return Err(AppError::with_status(format!("the copy of {running} is still being made"), 409));
        }
        let removed = self.copy_staging.exists();
        // A folder not there holds nothing to let go.
        drop(fs::remove_dir_all(&self.copy_staging));
        Ok(json!({"ok": true, "removed": removed}))
    }
}
