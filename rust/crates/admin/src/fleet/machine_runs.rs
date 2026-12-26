//! Which assembly ran when and on which card: the strip under a card's name and the last run in the row of an assembly (issue #737). Both are read
//! of one record (`store/run_journal.rs`), which every report of a machine is followed in (`follow`).
//!
//! The rule of a run is `domain/machine_runs.rs`. Here is what it does not know: what the controller calls an assembly, and which cards a start of it
//! lands on. Both are asked once, as the run begins — its settings may be another model's, or deleted, by the time it ends —, and the strip of a
//! card shows every run on it, of the group's assemblies and of the others alike.

use super::machine_cells::SlotModel;
use super::on_demand::OnDemandGroups;
use super::server_cells::{AssemblyRuns, ServerCells};
use crate::app::App;
use crate::config::shown::ShownLine;
use crate::domain::machine_runs::{Process, Settled, Told};
use crate::domain::run_lines::{End, Gap, Run};
use crate::domain::run_record::RunRecord;
use crate::models::notes::ModelNotes;
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::run_journal::{Beside, Followed, Named, RunJournal, Stop};
use plumbing::Log;
use rules::{AppError, Coerce, ModelName};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc;
use std::time::Duration;

/// The runs of one controller's machines.
pub struct MachineRuns<'app> {
    app: &'app App,
    journal: RunJournal<'app>,
    now: i64,
}

impl<'app> MachineRuns<'app> {
    /// How far back a strip goes.
    const DAY: i64 = 86_400;
    /// How often what was said goes to the journal's file.
    pub const WRITE_EVERY: Duration = Duration::from_secs(1);
    /// How long the way out waits for the journal's disk. The container gives the whole way out 10 s.
    const LAST_WORD: Duration = Duration::from_secs(3);

    /// The runs of the machines of `app` at `now`.
    pub fn of(app: &'app App, now: i64) -> Self {
        Self { app, journal: RunJournal::of(app), now }
    }

    /// Follows `report` of machine `host`, and answers what became of the runs it names and of the ones it does not name any more. Its starts are
    /// held to the ones of before already (`HostReport::steady`): a start that a late report puts later is another run here. The document is
    /// asked first and let go: the record of runs has a lock of its own, and neither is ever taken under the other. So this is not to be called
    /// under the document's lock. Refused in the last moment of this controller, once its journal is closed: the next one asks every machine as it starts.
    pub fn follow(&self, host: &str, report: &Value) -> Result<Followed, AppError> {
        let cells: Vec<Named> =
            AssemblyRuns::nodes(report).into_iter().map(|(cell, node)| Self::named(report, cell, node)).collect();
        let known = self.app.admin.read(|doc| {
            let settled = cells.iter().map(|named| (named.cell.clone(), self.settled(doc, report, &named.cell))).collect();
            let before = doc.get("topology").and_then(|topology| topology.get("hosts")).and_then(|hosts| hosts.get(host));
            let told = |record| AssemblyRuns::nodes(record).into_iter().map(|(cell, node)| (cell, Self::told(node))).collect();
            Beside { settled, told: before.map(told) }
        });
        let stopping = || AppError::with_status("the controller is stopping", 503);
        self.journal.follow(host, self.now, cells, known).ok_or_else(stopping)
    }

    /// Says in `report` when the run of each cell began as the record has it, in place of what the report reckons. A run has one start, and every page
    /// counts from it: the report reckons it anew each time, and says another once a clock is put right.
    pub fn say_starts(report: &mut Value, followed: &Followed) {
        let put = |node: &mut Value| {
            let from = ServerCells::node_cell(node).and_then(|cell| followed.began.get(&cell));
            if let Some(from) = from.filter(|_| node.get("startedAt").is_some()) {
                Coerce::put(node, "startedAt", json!(from));
            }
        };
        report.get_mut("llamaNodes").and_then(Value::as_array_mut).into_iter().flatten().for_each(put);
        report.get_mut("llamaNode").into_iter().for_each(put);
    }

    fn named(report: &Value, cell: String, node: &Value) -> Named {
        let process = Process::of(&cell, node, OnDemandGroups::found_on(report, node));
        Named { process, told: Self::told(node), cell }
    }

    fn told(node: &Value) -> Told {
        Told::of(node, AssemblyRuns::failed(node))
    }

    /// One pass of the thread that has the journal's file.
    pub fn work(&self) {
        self.pass(false);
    }

    fn pass(&self, last: bool) -> bool {
        let stops = if self.journal.unread() { self.app.admin.read(Self::stops) } else { Vec::new() };
        self.journal.pass(self.now, &stops, last)
    }

    /// The stops the document knows of: of each slot, the last its machine's reports said.
    fn stops(doc: &Document) -> Vec<Stop> {
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(Value::as_object);
        let stop = |(cell, slot): (&String, &Value)| {
            let at = AssemblyRuns::last_stop(slot).get("at")?.as_i64()?;
            Some((HostIds::canonical(&Coerce::stripped(slot.get("hostId"))), cell.clone(), at))
        };
        slots.into_iter().flatten().filter_map(stop).collect()
    }

    /// The last word before this controller ends: what waits, what is heard while the disk writes it, and when each machine was last heard. A disk that
    /// does not answer is not waited for longer than `LAST_WORD`: what it did not take the next controller shows as a time with no data.
    pub fn leave(&self) {
        let Some(app) = self.app.shared() else {
            return;
        };
        let (done, said) = mpsc::channel();
        let last_word = move || {
            while MachineRuns::of(&app, app.now_whole()).pass(true) {}
            done.send(()).unwrap_or_default(); // absent-ok: whoever waited has gone on without it
        };
        let started = std::thread::Builder::new().name("run-journal-end".to_string()).spawn(last_word);
        if started.is_err() || said.recv_timeout(Self::LAST_WORD).is_err() {
            Log::line(&format!("run journal: its disk did not take the last word in {} s", Self::LAST_WORD.as_secs()));
        }
    }

    /// The runs of `cell` of machine `host` that went on in the last `seconds`, whether they do still or are over: a report that comes so late names one.
    pub(crate) fn lately(&self, host: &str, cell: &str, seconds: i64) -> Vec<Run> {
        let mut runs = self.journal.read(host, self.now - seconds).runs;
        runs.retain(|run| run.cell == cell);
        runs
    }

    /// What changes with everything the strips of machine `host` draw — a run that began or ended, what an assembly of it is called — and with
    /// every start of the controller: a page that holds another one asks for the day again. It is compared, and never read.
    pub fn revision(app: &App, host: &str) -> String {
        let named = app.admin.read(|doc| Self::names(app, doc, host));
        Self::revision_of(app, &RunJournal::of(app).changes(host), &named)
    }

    fn revision_of(app: &App, changes: &str, named: &BTreeMap<String, String>) -> String {
        let mut names = DefaultHasher::new();
        named.hash(&mut names);
        format!("{}-{changes}-{:x}", (app.services.since() * 1_000.0) as i64, names.finish())
    }

    /// What the assemblies of machine `host` are called now, by their cells.
    fn names(app: &App, doc: &Document, host: &str) -> BTreeMap<String, String> {
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots"));
        let slots = slots.and_then(Value::as_object).into_iter().flatten();
        let here = slots.filter(|(_, slot)| HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host);
        here.map(|(cell, slot)| (cell.clone(), Self::name_of(app, Some(slot), None, cell))).collect()
    }

    /// The last day of machine `hostId`: `runs`, the ones that ended in it and the ones that go on (`to` null), each with the cards it ran on
    /// and what its assembly was called then (`kept`: by the caravan, which had a record of it, and not by its machine; `former`: it runs another model
    /// since, and is called otherwise);
    /// `gaps`, the times the machine was not heard; `since`, from when on every run is known; `failed`: the journal is not read, and what was before
    /// this controller started is not known yet; `heard`, when the machine was last heard, and `speaks`, for how many seconds a report speaks:
    /// silence longer than that is a time with no data too.
    pub fn day(&self, host: &str) -> Result<Value, AppError> {
        let host = HostIds::canonical(host);
        if host.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        ServerCells::refuse_controller_host(&host)?;
        let found = self.app.admin.read(|doc| {
            let record = doc.get("topology")?.get("hosts")?.get(&host)?;
            Some((Self::names(self.app, doc, &host), Coerce::whole(record.get("firstSeen"))))
        });
        let Some((names, first)) = found else {
            return Err(AppError::with_status(format!("no machine {host}: its scout never reported"), 404));
        };
        let known = self.journal.read(&host, self.now - Self::DAY);
        let run = |run: &Run| {
            let mut said = run.said();
            Coerce::put(&mut said, "former", json!(names.get(&run.cell).is_some_and(|now| *now != run.name)));
            said
        };
        Ok(json!({
            "ok": true,
            "hostId": host,
            // Of the reading itself: a report heard since makes another one, and the page asks again.
            "revision": Self::revision_of(self.app, &known.changes, &names),
            // What a machine did before this controller first heard of it is nobody's to say.
            "since": known.since.max(first),
            "heard": known.heard,
            "speaks": self.app.paths.host_report_ttl,
            "runs": known.runs.iter().map(run).collect::<Vec<_>>(),
            "gaps": known.gaps.iter().map(Gap::json).collect::<Vec<_>>(),
            "failed": known.failed,
        }))
    }

    /// What the controller knows of the assembly of `cell` as a run of it begins.
    fn settled(&self, doc: &Document, record: &Value, cell: &str) -> Settled {
        let slot = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(|slots| slots.get(cell));
        let node = AssemblyRuns::nodes(record).into_iter().find(|(id, _)| id == cell).map(|(_, node)| node);
        let cards = OnDemandGroups::lands_on(self.app, doc, record, cell);
        Settled { name: Self::name_of(self.app, slot, node, cell), cards, kept: slot.is_some() }
    }

    /// What an assembly is called where no row of the page says it: its model as /models lists it — its folder of the library, or the name of a
    /// repository of Hugging Face —, else as its machine's entry calls it. A cell no slot keeps is called by the model its scout says, and by the whole of
    /// its word where that, or the name in it, may be a piece of a line (`ShownLine::may_be_line`).
    fn name_of(app: &App, slot: Option<&Value>, node: Option<&Value>, cell: &str) -> String {
        let said = Coerce::text(node.and_then(|node| node.get("modelPath")));
        let path = slot.map_or_else(|| Coerce::strip(&said).to_string(), |slot| SlotModel::path(app, slot));
        let repository = path.split_once('/').map(|(_, name)| name).filter(|name| {
            !path.starts_with('/') && !name.is_empty() && !name.contains('/') && !name.to_lowercase().ends_with(".gguf")
        });
        let folder = || ModelNotes::model_of(&path, &app.paths.default_models_dir.to_string_lossy());
        let listed = repository.map_or_else(folder, str::to_string);
        let name = if listed.is_empty() { ModelName::of(slot.and_then(|slot| slot.get("config")), &path, cell) } else { listed };
        let doubtful = slot.is_none() && [&said, &name].into_iter().any(|word| ShownLine::may_be_line(word));
        if doubtful { path } else { name }
    }
}

/// When each assembly ran last, for its row on the board: the very run the strip of its card ends with.
pub struct LastStops(RunRecord);

impl LastStops {
    /// As the record of `app` has them now.
    pub fn of(app: &App) -> Self {
        Self(RunJournal::of(app).record())
    }

    /// The board's word on the last stop of `cell`, which stands in `slot`: `{state: "known", at, from}` — its last run ended then, as heard, and
    /// began at `from`, which is not said where nobody heard it; `{state: "unknown", heard}` — it ended while its machine was silent: no moment of
    /// its stop, but its place among the others, by the last report before.
    ///
    /// The slot keeps a stop as well (`AssemblyRuns::last_stop`), and the later of the two is the last. Its is the word of an assembly the record knows no
    /// run of: one that stopped before there was a record, one that never ran, one whose past is not read yet. And of one that stopped at a moment the
    /// record does not know: another release heard it, which keeps no journal, and nobody wrote down when that run began. A moment the record does
    /// know was the end of no run: the slot keeps when a start failed that came to no process, too.
    pub fn word(&self, cell: &str, slot: &Value) -> Value {
        let host = HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
        let kept = AssemblyRuns::last_stop(slot);
        let later = |end: End| kept.get("at").and_then(Value::as_i64).is_some_and(|at| at > end.at && !self.0.knows(&host, at));
        match self.0.last(&host, cell).and_then(|run| Some((run.from, run.end?))) {
            None => kept,
            Some((_, end)) if later(end) => kept,
            Some((_, end)) if !end.heard => json!({"state": "unknown", "heard": end.at}),
            Some((None, end)) => json!({"state": "known", "at": end.at}),
            Some((Some(from), end)) => json!({"state": "known", "at": end.at, "from": from}),
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
