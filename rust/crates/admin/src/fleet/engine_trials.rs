//! The trial of an engine's version on a machine (#223, docs/engine-packages.md «Пробный запуск»): the controller plans it, its scout
//! runs it, and the controller keeps how it went (`EngineTrials`). The plan is what a cell of the engine would start — the start a cell's
//! own start builds (`ScoutStart::trial_start`), on the version's folder — with a model of the library of a kind the package names
//! (`ModelKinds`) that the caravan knows to do the trial's job, one a working assembly runs first, the smallest of them (`ModelWork`,
//! #313), a small window and one request at a time by the set's rule where the package carries them (`legacy field mapping`,
//! `legacy field mapping`: in their field, or as words of the operator's where its line takes them, #398), the one request of the
//! engine's job (`rules::TrialAsk`), what the engine computes on as its package says it (`rules::TrialDevices`, #414: a card only, the
//! processor only, or a card with room and else the processor) and the room it asks of a card: the package's fixed figure, else the model
//! and a margin, and none for an engine on the processor alone — and the cards it runs on none of, those the machine's on-demand groups
//! switched on hold (#345), whatever room they have.
//!
//! What cannot be planned is refused in words and kept as the trial's verdict, refused: an engine added by link that nothing starts — its
//! package says no start line and its cells are not llama.cpp's; a package that says not what its engine does, in the words of that gap
//! on /engines (`PackageFacts::jobs_unsaid`, #451); a job no trial request is made for; no trial model of the engine's
//! kinds in the library; none of them known to do the job; an engine on the processor alone on a machine whose scout does not run its
//! trial there (older than `ON_PROCESSOR`); an on-demand group switched on on a machine whose scout does not keep a trial off its cards
//! (older than `HOLDS_BACK`). Nothing is downloaded to make one up, and no model is guessed by its name. What a machine says of a trial —
//! in the status a page follows, or in its report — is kept once, when it is new.

mod handed;
mod model_work;
mod settings;
pub(crate) use settings::TrialCommands;
#[cfg(test)]
mod tests;

pub use handed::{HandedTrials, MarkBefore, TrialSeat, TrialStage, TrialThere};

use super::engine_installs::EngineInstalls;
use super::on_demand::OnDemandGroups;
use super::start::ScoutStart;
use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_trials::EngineTrials;
use crate::domain::engine_versions::EnginePackage;
use crate::domain::installed_engines::InstalledEngines;
use crate::domain::on_demand::OnDemandGroup;
use crate::domain::runner::{MemoryRule, RunnerRegistry, RunnerRow};
use crate::models::checkpoints::ModelCheckpoints;
use crate::models::model_list::ModelList;
use crate::models::model_tables::ModelTables;
use crate::store::base::Document;
use model_work::{ModelWork, TrialBuild};
use plumbing::log::Log;
use rules::{AppError, Coerce, TrialAsk, TrialDevices, TrialFigures, TrialHeldCard, TrialPlan, TrialState, TrialVerdict};
use serde_json::{Value, json};

/// The trials of this controller's machines.
pub struct EngineTrialRuns<'app> {
    app: &'app App,
}

impl<'app> EngineTrialRuns<'app> {
    /// The scout that runs a trial: it reads a plan, and its report says the verdict. 2.65.0 asks a chat the trial's question and passes
    /// it only on its answer, and says the plan's words of how its model was chosen (#315): a scout of before passed a chat on any words.
    pub const SCOUT: [u32; 3] = [2, 65, 0];
    /// The scout that keeps a trial off the cards on-demand groups switched on hold (#345, `TrialPlan::held_cards`): an older one would
    /// refuse a plan that names them by its field, and before, ran a trial on such a card. While a group of its machine is on, the
    /// trial is refused in words that say to update the scout; with none on, its plan names no card and an older scout runs it as ever.
    pub const HOLDS_BACK: [u32; 3] = [2, 70, 0];
    /// The scout that runs the trial of an engine on the processor alone there (#414, `TrialDevices::CpuOnly`): an older one would refuse
    /// the plan by its field (`cpuOnly`), and before, ran such a trial on a card with room and named that card in its verdict. Such a
    /// trial is refused in words that say to update the scout; the plan of an engine that takes a card says no such field, and an older
    /// scout runs it as ever.
    pub const ON_PROCESSOR: [u32; 3] = [2, 73, 0];
    /// How long the engine may take to answer its health: a small model, loaded once.
    const HEALTH_SECONDS: u64 = 600;
    /// How long its one request may take.
    const ASK_SECONDS: u64 = 300;
    /// What a card must have free beside the model's own size: the CUDA context and a small window's cache.
    const MARGIN_MIB: i64 = 1024;
    const ASK: u64 = 30;
    const FOLLOW: u64 = 10;

    /// The trials of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// `{hostId, engine, version}`: the trial of a version the machine reports installed whole, planned and handed to its scout (2.65.0
    /// or newer); the job's status at once, followed with `status`. A trial that cannot be planned is kept as refused and answered as
    /// `trial`. Refused as a request: no `hostId`, `engine` or `version` (400), no such machine (404), an older scout, a version the
    /// machine does not have whole (409); what the scout refuses — an install or a trial running — comes back in its words.
    pub fn start(&self, body: &Value) -> Result<Value, AppError> {
        let said = |key: &str| Coerce::stripped(body.get(key));
        let (host_id, engine, version) = (said("hostId"), said("engine"), said("version"));
        if engine.is_empty() || version.is_empty() {
            return Err(AppError::new("engine and version are required"));
        }
        let scout = EngineInstalls::scout_of(self.app, &host_id, Self::SCOUT, "try engines")?;
        let host_id = scout.host_id().to_string();
        let record =
            self.app.admin.read(|doc| doc.get("topology").and_then(|topology| topology.get("hosts")?.get(&host_id)).cloned());
        let record = record.unwrap_or_else(|| json!({})); // absent-ok: the scout's call found the machine; a record gone since has no installs.
        if InstalledEngines::folder(record.get("installedEngines"), &engine, &version).is_none() {
            let machine = crate::domain::engine_choices::EngineChoices::machine(&record, &host_id);
            return Err(AppError::with_status(
                format!("{engine} {version} is not installed whole on {machine}: install it first"),
                409,
            ));
        }
        let answer =
            |key: &str, value: Value| json!({"ok": true, "hostId": host_id, "engine": engine, "version": version, key: value});
        let handing = match self.plan(&host_id, &engine, &version)?.and_then(|plan| self.hand(&host_id, plan)) {
            Ok(handing) => handing,
            Err(why) => return Ok(answer("trial", self.refuse(&host_id, &engine, &version, &why)?)),
        };
        let job = scout.post_as_said("/api/engines/trial", &json!({"trial": handing.plan.json()}), Self::ASK)?;
        handing.taken();
        Ok(answer("job", job))
    }

    /// `plan` handed to the scout of `host_id` from now on (#361): under the document's one lock, the cards the machine's groups switched
    /// on hold are read into it again (`TrialPlan::held_cards`) and the trial's mark is kept (`HandedTrials`), which no group of the
    /// machine is switched on against until the machine says the trial is over — or says the card it runs on, which alone holds a group
    /// off from then on (#362). A group switched on since the plan was made is in it, then; and one switched on after, is refused. A
    /// plan made before an install, to run after it, stays true so however long the install takes. The words of the update for a scout
    /// older than `HOLDS_BACK` while a group is on, as `plan` says them.
    pub fn hand(&self, host_id: &str, plan: TrialPlan) -> Result<TrialHanding<'app>, String> {
        let (tag, now) = (plan.tag(), self.app.now_whole());
        let (held, before) = self.app.admin.saving(|doc| {
            let held = Self::held_of(&OnDemandGroups::of(self.app).holding_in(doc, host_id));
            (held, HandedTrials::hand(doc, host_id, &tag, now))
        });
        let plan = TrialPlan { held_cards: held, ..plan };
        let handing = TrialHanding { app: self.app, host_id: host_id.to_string(), plan, before: Some(before) };
        self.holds_back(host_id, &handing.plan.held_cards)?;
        Ok(handing)
    }

    /// The trial job of `host_id`, with its lines after the first `since` (from the first when it says none); its verdict, once it ended,
    /// kept. A scout that does not answer is said in the answer, as an install's job is.
    pub fn status(&self, host_id: &str, since: &str) -> Result<Value, AppError> {
        let since: u64 = match Coerce::strip(since) {
            "" => 0,
            said => said.parse().map_err(|_| AppError::new(format!("since is a count of lines: {said}")))?,
        };
        let scout = EngineInstalls::scout_of(self.app, host_id, Self::SCOUT, "try engines")?;
        let status = scout.read(&format!("/api/engines/trial-status?since={since}"), Self::FOLLOW);
        if let Some(verdict) = status.get("verdict").filter(|verdict| verdict.is_object()) {
            let (caravan, now) = (self.app.running_version(), self.app.now_whole());
            self.app.admin.saving(|doc| Self::heard(doc, &self.app.runners, (&caravan, now), scout.host_id(), verdict));
        }
        Ok(status)
    }

    /// A verdict a machine said, in a trial's status or in its report (`engineTrial.verdict`), kept for `host_id` when it is new — with
    /// what its package's memory rule makes of it, the caravan's version and the moment, `(caravan, now)`. One that does not read, or a
    /// store that does not, is said in the log and changes nothing.
    pub fn heard(doc: &mut Document, registry: &RunnerRegistry, (caravan, now): (&str, i64), host_id: &str, said: &Value) {
        let verdict = match TrialVerdict::read(said) {
            Ok(verdict) => verdict,
            Err(why) => return Log::line(&format!("[engine-trial] {host_id}: a verdict that does not read is not kept: {why}")),
        };
        let rule = Self::memory_rule(doc, registry, &verdict.engine);
        let record = EngineTrials::record(&verdict, rule, caravan, now);
        if let Err(error) = EngineTrials::keep(doc, host_id, &verdict, record) {
            Log::line(&format!("[engine-trial] {host_id}: the trial of {} is not kept: {}", verdict.tag(), error.message));
        }
    }

    /// A trial refused before any machine was asked, kept as the version's verdict: the record as a page reads it.
    pub fn refuse(&self, host_id: &str, engine: &str, version: &str, why: &str) -> Result<Value, AppError> {
        let now = self.app.now_whole();
        let verdict = TrialVerdict {
            engine: engine.to_string(),
            version: version.to_string(),
            job: String::new(),
            model: String::new(),
            state: TrialState::Refused,
            why: why.to_string(),
            started_at: now,
            ended_at: now,
            on: None,
            figures: TrialFigures::default(),
            caches: Vec::new(),
            answer: String::new(),
            log: Vec::new(),
        };
        let caravan = self.app.running_version();
        self.app.admin.saving(|doc| {
            let rule = Self::memory_rule(doc, &self.app.runners, engine);
            let record = EngineTrials::record(&verdict, rule, &caravan, now);
            EngineTrials::keep(doc, host_id, &verdict, record.clone()).map(|_| record)
        })
    }

    /// A runnable package has a row. A refused trial of a package with no runner can still say its declared rule.
    fn memory_rule(doc: &Document, registry: &RunnerRegistry, engine: &str) -> Option<MemoryRule> {
        let facts = EnginePackage::facts(doc, registry, engine).ok().flatten()?;
        if registry.knows(engine) {
            return registry.get(engine).row().memory.rule();
        }
        facts.memory
    }

    /// The row's fixed figure, else the size of the trial model and a margin. None where neither says a size.
    fn card_room(row: &RunnerRow, model: &Value) -> Option<i64> {
        row.memory
            .trial_mib()
            .or_else(|| model.get("size").and_then(Value::as_i64).map(|bytes| bytes.div_euclid(1 << 20) + 1 + Self::MARGIN_MIB))
    }

    /// The plan of the trial of `engine`'s `version` on `host_id`, or the words of why it cannot be planned. An engine of no package is
    /// 404.
    pub fn plan(&self, host_id: &str, engine: &str, version: &str) -> Result<Result<TrialPlan, String>, AppError> {
        let facts = self.app.admin.read(|doc| EnginePackage::facts(doc, &self.app.runners, engine))?;
        let facts = facts.ok_or_else(|| AppError::with_status(format!("no engine {engine:?} in the catalog"), 404))?;
        // The packages added by link as the controller's data holds them now: a fork of llama.cpp among them is a runner (#322), and so is
        // a package that says its start line (#398).
        self.app.admin.read(|doc| EngineAdds::linked(doc, &self.app.runners))?;
        if !self.app.runners.knows(engine) {
            return Ok(Err(format!(
                "{engine} is added by link, and nothing starts it: its package says no start line ([start]) and its cells are not llama.cpp's (`cell.llama_config`)"
            )));
        }
        let runner = self.app.runners.get(engine);
        let row = runner.row();
        let jobs: Vec<&str> = facts.jobs.iter().map(String::as_str).collect();
        // No job to ask. A package that says none is refused for that silence, in the words of its gap on /engines (#451).
        let Some(job) = TrialAsk::first_of(&jobs) else {
            return Ok(Err(facts.jobs_unsaid().map_or_else(
                || format!("no trial request is made for what {engine} does ({}): the caravan asks none of it", jobs.join(", ")),
                |unsaid| format!("{engine}: {unsaid}"),
            )));
        };
        let (Some(field), false) = (row.model_field, row.artifacts.contains(&"*")) else {
            return Ok(Err(format!("{engine} takes any model, and a trial picks none for it")));
        };
        let (model, choice) = match self.model(host_id, engine, version, row.artifacts, job) {
            Ok(chosen) => chosen,
            Err(why) => return Ok(Err(why)),
        };
        let path = Coerce::text(model.get("path"));
        let config = Self::config(&self.app.runners, engine, field, &path, &facts)?;
        // The model in its field, and as the start of a server with no command line takes it beside (`modelPath`).
        let body = json!({"hostId": host_id, "modelPath": path, "config": config});
        let start = match ScoutStart::trial_start(self.app, &body, job) {
            Ok(start) => start,
            Err(refused) => return Ok(Err(refused.message)),
        };
        let talk_model = match runner.talk_model(&config) {
            Ok(said) => said,
            Err(refused) => return Ok(Err(refused.message)),
        };
        let (devices, need_mib, held_cards) = match self.room(host_id, row, &model) {
            Ok(room) => room,
            Err(why) => return Ok(Err(why)),
        };
        Ok(Ok(TrialPlan {
            engine: engine.to_string(),
            version: version.to_string(),
            job: job.to_string(),
            model: path,
            talk_model,
            start,
            need_mib,
            devices,
            health_seconds: Self::HEALTH_SECONDS,
            ask_seconds: Self::ASK_SECONDS,
            choice,
            held_cards,
        }))
    }

    /// What a scout older than `HOLDS_BACK` does not do, in the words of its refusal.
    const HOLDS_BACK_DOES: &'static str = "keep a trial off the cards an on-demand group switched on holds";
    /// What a scout older than `ON_PROCESSOR` does not do, in the words of its refusal.
    const ON_PROCESSOR_DOES: &'static str = "run the trial of an engine on the processor alone there";

    /// What a trial of `row`'s engine on `host_id` computes on, as its package says it (#414), the room it asks of a card — none for an
    /// engine on the processor alone, which asks nothing of one — and the cards it runs on none of. The words of why not: a row that says a
    /// card only and the processor only at once, which the format refuses; a scout older than `ON_PROCESSOR` for an engine on the
    /// processor alone; one older than `HOLDS_BACK` while a group of the machine is on.
    fn room(
        &self,
        host_id: &str,
        row: &RunnerRow,
        model: &Value,
    ) -> Result<(TrialDevices, Option<i64>, Vec<TrialHeldCard>), String> {
        let devices = TrialDevices::of(row.gpu_only, row.cpu_only).map_err(|why| format!("{}: {why}", row.id))?;
        let need_mib = match devices {
            TrialDevices::CpuOnly => {
                EngineInstalls::scout_of(self.app, host_id, Self::ON_PROCESSOR, Self::ON_PROCESSOR_DOES)
                    .map_err(|older| older.message)?;
                None
            }
            TrialDevices::CardOnly | TrialDevices::CardOrCpu => Self::card_room(row, model),
        };
        Ok((devices, need_mib, self.held_cards(host_id)?))
    }

    /// The cards of `host_id` a trial runs on none of: those of its on-demand groups switched on (#345), read where the start of an
    /// assembly reads them (`OnDemandGroups::holding`). None where no group of the machine is on. While one is, the words of the update
    /// for a scout older than `HOLDS_BACK`: it would refuse the plan by its field, and before, took the group's card.
    fn held_cards(&self, host_id: &str) -> Result<Vec<TrialHeldCard>, String> {
        let held = Self::held_of(&OnDemandGroups::of(self.app).holding(host_id));
        self.holds_back(host_id, &held)?;
        Ok(held)
    }

    /// The cards `groups` switched on hold, each with its group.
    fn held_of(groups: &[OnDemandGroup]) -> Vec<TrialHeldCard> {
        let held = groups.iter().flat_map(|group| group.cards().iter().map(|card| (*card, group.id.clone())));
        held.map(|(card, group)| TrialHeldCard { card, group }).collect()
    }

    /// Whether the scout of `host_id` keeps a trial off the cards `held`: any scout, where none are; else one of `HOLDS_BACK` or newer.
    /// The words of the update otherwise.
    fn holds_back(&self, host_id: &str, held: &[TrialHeldCard]) -> Result<(), String> {
        if held.is_empty() {
            return Ok(());
        }
        EngineInstalls::scout_of(self.app, host_id, Self::HOLDS_BACK, Self::HOLDS_BACK_DOES)
            .map(|_| ())
            .map_err(|older| older.message)
    }

    /// The model a trial of `engine` for `job` starts: of the library's models of `kinds`, one the caravan knows to do the job and no
    /// assembly rules out, one an assembly of this engine runs first (`ModelWork`, #313, #315, #318), with the words of how it was chosen;
    /// the words of why there is none.
    fn model(&self, host_id: &str, engine: &str, version: &str, kinds: &[&str], job: &str) -> Result<(Value, String), String> {
        let root = self.app.models_dir();
        // An engine whose package keeps a table of models tries a word of its table whose folders are whole here (#437); any other, a
        // model of the library.
        let tabled = self.app.runners.knows(engine).then(|| ModelTables::trial_rows(self.app.runners.get(engine).row(), &root));
        let rows = tabled.flatten().unwrap_or_else(|| Ok(self.library()))?;
        let root = root.to_string_lossy();
        let chosen = self.app.admin.read(|doc| {
            let kept = EngineTrials::of(doc, host_id, engine, version).map_err(|why| why.message)?;
            let passed_model = kept.as_ref().and_then(|record| {
                let verdict = record.get("verdict")?;
                (TrialState::of(verdict.get("state")?.as_str()?) == Some(TrialState::Passed))
                    .then_some(verdict.get("model")?.as_str()?)
            });
            let build = TrialBuild { engine, version, passed_model };
            ModelWork::read(doc, &self.app.runners, &root).pick(&rows, kinds, job, build)
        })?;
        let choice = match chosen.row.get("word").and_then(Value::as_str) {
            Some(word) => format!("{engine} {word} from the library: {}", chosen.words),
            None => chosen.words,
        };
        Ok((chosen.row.clone(), choice))
    }

    /// The models of the library: the GGUF listing's rows and the checkpoints' folders.
    fn library(&self) -> Vec<Value> {
        let (models, _) = ModelList::of(self.app).current();
        models.iter().cloned().chain(ModelCheckpoints::of(self.app).st_artifacts(&BuildFields::new())).collect()
    }
}

/// A trial handed to a machine's scout (`EngineTrialRuns::hand`): its plan, and its mark kept until the scout takes it (`taken`). Dropped
/// untaken — the scout refused it, or was not reached, or the plan was refused before it was asked —, its mark goes, and the mark of the
/// same version it stood over comes back: a mark of a trial that never went would hold the machine's groups off for nothing, and the
/// version's install that still runs would hold them no longer.
pub struct TrialHanding<'app> {
    app: &'app App,
    host_id: String,
    /// The plan as handed: its held cards read with the mark.
    pub plan: TrialPlan,
    /// The mark it stood over, put back unless the scout takes it; none once it did.
    before: Option<MarkBefore>,
}

impl TrialHanding<'_> {
    /// The scout took it: its reports from now on say what became of it.
    pub fn taken(mut self) {
        let (tag, now) = (self.plan.tag(), self.app.now_whole());
        self.app.admin.saving(|doc| HandedTrials::taken(doc, &self.host_id, &tag, now));
        self.before = None;
    }
}

impl Drop for TrialHanding<'_> {
    fn drop(&mut self) {
        if let Some(before) = self.before.take() {
            let tag = self.plan.tag();
            self.app.admin.saving(|doc| HandedTrials::withdrawn(doc, &self.host_id, &tag, before));
        }
    }
}

/// What the report of a machine says of its trials, kept when its verdict is new.
pub struct TrialReports;

impl TrialReports {
    /// The verdict `report` carries (`engineTrial.verdict`), kept for the machine `host_id`.
    pub fn heard(doc: &mut Document, registry: &RunnerRegistry, at: (&str, i64), host_id: &str, report: &Value) {
        let verdict = report.get("engineTrial").and_then(|job| job.get("verdict")).filter(|verdict| verdict.is_object());
        if let Some(verdict) = verdict {
            EngineTrialRuns::heard(doc, registry, at, host_id, verdict);
        }
        // What became of a trial this controller handed there (#361): it runs, it waits for its install, or it is over.
        HandedTrials::heard(doc, host_id, report, at.1);
    }
}
