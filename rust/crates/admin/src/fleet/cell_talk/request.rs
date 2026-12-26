//! A message of the window on its way to a cell: read, held to what the cell is, and made into the bytes its endpoint takes. A picture is
//! megabytes and an answer takes minutes, so what the window sent is held in those bytes alone, and let go with them once they are sent
//! (`CellTalk::ask`, issue #746).

use super::*;
use crate::fleet::remote_cells::RemoteCells;

/// One request, ready to be sent.
pub(super) struct TalkRequest<'app> {
    pub(super) way: CellDoorway,
    pub(super) mode: &'static TalkMode,
    pub(super) spec: &'app TalkSpec,
    /// Whether its engine, in no catalog, is only tried with a text (`SavedLine::try_text`).
    pub(super) trial: bool,
    pub(super) model: Option<String>,
    /// The word its machine is named by in the token counters.
    pub(super) machine: String,
    pub(super) data: Vec<u8>,
    pub(super) kind: String,
}

impl<'app> CellTalk<'app> {
    /// What an engine in no catalog is tried with.
    const TRIED: TalkSpec = TalkSpec { modes: &["text-chat"], ..TalkSpec::NONE };

    fn mode(body: &Value) -> Result<&'static TalkMode, AppError> {
        let wanted = Coerce::text(body.get("mode"));
        TalkMode::ALL.iter().find(|mode| mode.id == wanted).ok_or_else(|| {
            let ids: Vec<&str> = TalkMode::ALL.iter().map(|mode| mode.id).collect();
            AppError::new(format!("mode must be one of {}", ids.join(", ")))
        })
    }

    /// The window's `body` as `mode` sends it to a cell of `config`: refused where the cell's engine does not answer so.
    fn read(&self, body: &Value, mode: &TalkMode, config: &Value, trial: bool) -> Result<(&'app TalkSpec, TalkAsk), AppError> {
        let runner = self.runner_of(config);
        let spec = if trial { &Self::TRIED } else { &runner.row().talk };
        if !spec.modes.contains(&mode.id) {
            return Err(AppError::new(format!("a {} cell does not answer {}", Self::who(runner), mode.id)));
        }
        let ask = TalkAsk::read(body, mode)?;
        if !ask.sample.is_empty() && !spec.clone {
            return Err(AppError::new(format!("a {} cell does not speak in the voice of a sample", Self::who(runner))));
        }
        Ok((spec, ask))
    }

    /// The cell the window's `body` is for, stopped or not: refused where the cell would not take the message once it runs. Whether its model
    /// reads pictures only its running server says, so that is left to the sending (`request`).
    pub fn check(&self, body: &Value) -> Result<String, AppError> {
        let mode = Self::mode(body)?;
        let id = Self::named(&Coerce::text(body.get("cellId")))?;
        let (config, trial) = self.app.admin.read(|doc| RunningCell::slot(doc, &id).map(|slot| self.build(doc, slot)))?;
        let (_, ask) = self.read(body, mode, &config, trial)?;
        let reads = if trial { ReadsImages::No } else { ReadsImages::NotSaid };
        Attachments::parts(&ask.attachments, reads, &id)?;
        Ok(id)
    }

    /// The window's `body` as the request of its running cell; the body itself is let go here.
    pub(super) fn request(&self, body: Value) -> Result<TalkRequest<'app>, AppError> {
        let mode = Self::mode(&body)?;
        let cell_id = Coerce::text(body.get("cellId"));
        let (way, RunningCell { config, node, host, .. }, trial) = self.cell_node(&cell_id)?;
        let (spec, mut ask) = self.read(&body, mode, &config, trial)?;
        let reads = if trial {
            ReadsImages::No
        } else if ask.attachments.iter().any(|item| item.is_image()) && !self.runner_of(&config).row().command_path {
            let pid = node.get("pid").and_then(Value::as_i64);
            let answer = RemoteCells::of(self.app).llama_modalities(&way, pid);
            ReadsImages::of(answer.words.as_ref().or_else(|| node.get("modalities")))
        } else {
            ReadsImages::of(node.get("modalities"))
        };
        ask.attachment_parts = Attachments::parts(&ask.attachments, reads, &cell_id)?;
        let model = self.runner_of(&config).talk_model(&BuildFields::of_value(&config))?;
        let (data, kind) = mode.request(&ask, spec, model.as_deref())?;
        Ok(TalkRequest { way, mode, spec, trial, model, machine: Self::machine_word(&host), data, kind })
    }

    /// Whether cell `id`, reported running, takes requests yet, by its own health: not while it loads its model, nor while nothing answers
    /// there. One that says it is broken is asked all the same: its own words are the answer.
    pub fn answers(&self, id: &str) -> bool {
        self.health(id).is_some_and(|said| !matches!(said.as_str(), "loading" | "downloading" | "down"))
    }

    /// Whether it is ready by that health, for a run its scout did not see get ready (`RemoteCells::command_cell_ready`, #755).
    /// A fresh status returned to the group can be newer than the last machine report.
    pub(crate) fn healthy(&self, id: &str, run: Option<&Value>) -> bool {
        let Some((way, path, listening)) = self.health_door(id) else { return false };
        let target = run.and_then(|node| node.get("healthPath")).and_then(Value::as_str).unwrap_or(&path);
        let listening = run.and_then(|node| node.get("listening")).and_then(Value::as_bool).or(listening);
        RemoteCells::of(self.app).command_cell_ready(&way, target, listening)
    }

    /// What cell `id`, reported running, says of its health, in one word (`RemoteCells::command_cell_health`); none where it cannot be asked.
    fn health(&self, id: &str) -> Option<String> {
        let (way, path, listening) = self.health_door(id)?;
        Some(Coerce::text(RemoteCells::of(self.app).command_cell_health(&way, &path, listening, false).get("status")))
    }

    /// Where the health of cell `id`, reported running, is asked: the way to it, the path, "" where none is said, and whether its machine sees it
    /// listen.
    fn health_door(&self, id: &str) -> Option<(CellDoorway, String, Option<bool>)> {
        let (way, cell, _) = self.cell_node(id).ok()?;
        Some((way, self.health_path(&cell.id).ok()?, cell.node.get("listening").and_then(Value::as_bool)))
    }

    /// The path the run of cell `id` says its health at: the one its engine ID's own line names, else its engine's; "" where none is said.
    pub(crate) fn health_path(&self, id: &str) -> Result<String, AppError> {
        let id = Self::named(id)?;
        self.app.admin.read(|doc| {
            if let Ok(cell) = RunningCell::in_doc(doc, &id)
                && let Some(path) = cell.node.get("healthPath").and_then(Value::as_str)
            {
                return Ok(path.to_string());
            }
            let slot = RunEngine::slot_of_run(doc, &self.app.runners, RunningCell::slot(doc, &id)?);
            Ok(EngineIds::health_path(doc, &self.app.runners, &slot))
        })
    }
}
