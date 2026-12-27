//! What a run of an assembly goes on (#760). A build is put on another engine ID while its process runs — by the strip of /engines, or by
//! hand in its settings —, and the process goes on from the version it began on until it is started again. What is read of the run goes by
//! that version: the address its health is asked at, how its page talks to it, what its measurement and its peak are kept under, the mark of
//! its model, the version a failed load is remembered by, and whether the folder of a version may go. What is read of the next start goes by
//! the engine ID the build is kept on (`engineId`).
//!
//! No scout says which version a process runs from. It is kept here, in the build's slot, at the first report that names a run: a start asked
//! here says what it was sent on (`accepted`), any other takes the version of the engine ID its build is on then. Ugly as it is said: a build
//! moved between a start its machine made by itself and that report is taken as started on the new version. The window is short, and the machine
//! itself refuses to delete the folder a running process names.
//!
//! The settings of a build are changed under its run just so, and what the run took is what the settings it began on take (#787): the print of those stands
//! beside its version. A start asked here says them itself (`accepted`). A machine that starts a build by itself asks here first what to start it by, and the
//! answer says them (`told`). Where nobody answered, its watchdog starts the fallen process as it ran, and what is kept of the run before goes on (#793). Any
//! other run its machine began alone — at its boot, by the request it kept — is taken by the settings saved at its first report.
//!
//! A settings file says which builds there are and how each starts next. It is of another day, and no load of it starts or stops a process: what
//! was heard of the runs stays as it is (`stay`, #787).

mod line;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use self::line::{RunLine, RunPrints};
use super::*;
use crate::domain::engine_choices::EnginePins;
use crate::fleet::start_refusal::StartRefusal;
use crate::store::base::Document;
use std::borrow::Cow;

/// The engine ID a run began on, and the version it named then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunEngine {
    /// The number of the engine ID and the key of its row: a number is given again to another row. None for a build on no engine ID.
    pub(crate) id: Option<(String, String)>,
    /// Its engine.
    pub(crate) engine: String,
    /// The version that engine ID named then, the package's by its number; none for an engine of no versions. A machine that lacks the
    /// package's version runs its build of before instead (`EngineUse`).
    pub(crate) version: Option<String>,
    /// This controller's moment of the first report that named the run.
    pub(crate) at: i64,
}

/// A start asked here and not answered yet: the version it goes on, and the settings it carries.
pub(crate) struct SentRun {
    began: Option<RunEngine>,
    prints: Option<RunPrints>,
}

impl SentRun {
    /// What is kept of the start (`RunEngine::SENT`) until a report of machine `host` names its run. `port`: the one leased to it, null where its machine has not
    /// said it. None where nobody can say the settings.
    fn waits(self, host: &str, port: Option<u64>) -> Option<Value> {
        let RunPrints { settings, line, weighs } = self.prints?;
        let began = self.began.map(|began| began.json());
        Some(
            json!({"host": host, "port": port, "print": settings, RunLine::FIELD: line, RunEngine::WEIGHS: weighs, RunEngine::FIELD: began}),
        )
    }
}

impl RunEngine {
    /// The slot's field.
    const FIELD: &'static str = "runsOn";
    /// The print of the settings its run began on. It stays on the controller, and so do those inside the record of the run: the board gets only the comparison,
    /// never a launch setting through these fields.
    const SETTINGS: &'static str = "runSettings";

    /// The topology's section of the starts sent from here that no report has named yet, by their cells.
    pub(crate) const SENT: &'static str = "sentSettings";
    /// The print of what the run weighs by (`RunMeasure::print_now`), of the settings it began on; in the record of a start on its way too. It stands inside the
    /// record of the run: a release put back writes that anew at each run it hears of, and leaves no print of the run before.
    const WEIGHS: &'static str = "weighs";

    /// What a slot keeps of the runs of its build as they were heard: what the last one began on and by which settings, whether it is a check's with
    /// other passes (#778), when one stopped last, and why a start was refused last.
    const HEARD: [&'static str; 5] = [Self::FIELD, Self::SETTINGS, VariantRun::FIELD, AssemblyRuns::FIELD, StartRefusal::FIELD];
    /// What it keeps of their figures, each with the print of the settings it was measured on.
    const MEASURED: [&'static str; 2] = [RunMeasure::FIELD, PeakKeep::FIELD];

    /// What a start of build `saved` sent now goes on. Read before the machine answers: its engine ID may name another version by then.
    pub(crate) fn of_sent(app: &App, saved: &Value) -> SentRun {
        let now = app.now_whole();
        let fields = AssemblyFields::read(&app.runners).ok();
        app.admin.read(|doc| SentRun {
            prints: fields.map(|fields| RunPrints::of(doc, &fields, saved)),
            began: Self::of_start(doc, &app.runners, saved, now),
        })
    }

    /// A controller start knows the build it actually sent. Tie what it goes on, `sent`, to the lease, even if the first report beat the acknowledgement.
    pub(crate) fn accepted(app: &App, (host, cell): (&str, &str), sent: SentRun, port: &Value) {
        let Some(port) = port.as_u64().filter(|port| *port > 0) else { return };
        let host = HostIds::canonical(host);
        app.admin.change(|doc| {
            let heard =
                Topology::hosts_in(doc).and_then(|hosts| hosts.get(&host)).and_then(|record| AssemblyRuns::node(record, cell));
            let here = heard.is_some_and(|node| AssemblyRuns::up(node) && node.get("port").and_then(Value::as_u64) == Some(port));
            let mut topology = Topology::of(doc);
            let Some(slot) = topology.find_slot(cell) else { return };
            if HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) != host {
                return;
            }
            if here {
                let SentRun { prints: Some(prints), began } = sent else { return };
                if let Some((began, heard)) = began.zip(Self::kept(slot)) {
                    Coerce::put(slot, Self::FIELD, Self { at: heard.at, ..began }.json());
                }
                // Into the record that was just written: a part of the prints stands there.
                prints.keep(slot);
                Self::take_sent(&mut topology, cell);
            } else if let Some(item) = sent.waits(&host, Some(port)) {
                // The lease belongs to the start. A late reply cannot put a port or any other field in a build edited since then.
                let sent = topology.named(Self::SENT);
                sent.retain(|_, item| item["host"] != host || item["port"] != port);
                sent.insert(cell.to_owned(), item);
            }
        });
    }

    /// Machine `host` asked what to start build `cell` by, after a fall or at its boot, and was given the settings saved then, `told`: the run it names next goes
    /// by them (#793). Which port it leases for it only that report says.
    pub(crate) fn told(app: &App, (host, cell): (&str, &str), told: SentRun) {
        let Some(item) = told.waits(&HostIds::canonical(host), None) else { return };
        app.admin.change(|doc| Topology::of(doc).named(Self::SENT).insert(cell.to_owned(), item));
    }

    fn take_sent(topology: &mut Topology<'_>, cell: &str) -> Option<Value> {
        let waiting = topology.raw().get_mut(Self::SENT)?.as_object_mut()?;
        let pending = waiting.remove(cell);
        if waiting.is_empty() {
            topology.drop_section(Self::SENT);
        }
        pending
    }

    /// Compare launch inputs, including the environment and the memory ceiling, separately from measurements and peaks.
    fn restart_print(fields: &AssemblyFields, slot: &Value) -> String {
        let settings = fields.restart_inputs(slot);
        let said = json!([PeakKeep::engine_of(slot), settings]);
        net::Sha256::of(said.to_string().as_bytes())
    }

    /// Whether the run of build `slot` waits for a restart: the settings saved since it began are others, and so is the line they start (#787). None where it is
    /// not kept what the run began on.
    pub(crate) fn restart_pending(doc: &Document, fields: &AssemblyFields, slot: &Value) -> Option<bool> {
        let began = slot.get(Self::SETTINGS)?.as_str()?;
        if Self::number_of(slot) == Self::GONE {
            return Some(true);
        }
        let lines = || RunLine::kept(slot).and_then(Value::as_str).zip(RunLine::print(doc, fields, slot));
        Some(began != Self::restart_print(fields, slot) && lines().is_none_or(|(began, now)| began != now))
    }

    /// The same of build `cell` as it is saved now, for the answer of that save: what its row on the board says next (#787). None as well where no machine says
    /// that its process is up.
    pub(crate) fn pending_of(app: &App, cell: &str) -> Option<bool> {
        let fields = AssemblyFields::read(&app.runners).ok()?;
        app.admin.read(|doc| {
            let mut nodes = Topology::hosts_in(doc)?.values().flat_map(AssemblyRuns::nodes);
            let up = nodes.any(|(named, node)| named == cell && AssemblyRuns::up(node));
            Topology::slots_in(doc)?.get(cell).filter(|_| up).and_then(|slot| Self::restart_pending(doc, &fields, slot))
        })
    }

    /// The print of what the last run of build `slot` weighs by: what its measurement and its peak are kept under (#787). A run that does not say it — a release
    /// before heard of it first, or it began on no engine — is taken by the settings of now.
    pub(super) fn weighs(fields: &AssemblyFields, slot: &Value) -> String {
        let kept = slot.get(Self::FIELD).and_then(|run| run.get(Self::WEIGHS)).and_then(Value::as_str);
        kept.map_or_else(|| RunMeasure::print_now(fields, slot), str::to_string)
    }

    /// A move wrote the settings of a build in other words (`RunMeasure::carried`): a run that began on them as they stood `before` goes on them as they stand.
    pub(super) fn carried(fields: &AssemblyFields, slot: &mut Value, before: &Value) {
        if Self::weighs(fields, before) == RunMeasure::print_now(fields, before) {
            let print = RunMeasure::print_now(fields, slot);
            if let Some(run) = slot.get_mut(Self::FIELD) {
                Coerce::put(run, Self::WEIGHS, json!(print));
            }
        }
    }

    /// What stands in what is kept of a run for the number of its engine ID, once that number is another row's: no engine ID's.
    const GONE: &'static str = "gone";

    /// What the last run of build `slot` began on; none where no run of it was heard since this is kept, or the record does not read.
    pub(crate) fn kept(slot: &Value) -> Option<Self> {
        let said = slot.get(Self::FIELD)?;
        let word = |key: &str| said.get(key).and_then(Value::as_str).map(str::to_string);
        Some(Self {
            id: word("number").zip(word("rowId")),
            engine: word("engine")?,
            version: word("version"),
            at: said.get("at").and_then(Value::as_i64)?,
        })
    }

    fn json(&self) -> Value {
        let (number, key) = self.id.as_ref().map_or((None, None), |(number, key)| (Some(number), Some(key)));
        json!({"number": number, "rowId": key, "engine": self.engine, "version": self.version, "at": self.at})
    }

    /// Its engine and its version by their names, as the record of a run that got ready keeps them (`RunMeasure::proved`).
    pub(super) fn named(&self) -> Value {
        json!({"engine": self.engine, "version": self.version})
    }

    /// What a start of build `slot` goes on now; none where its engine ID is gone or names no engine, and nothing starts it.
    pub(crate) fn of_start(doc: &Document, runners: &RunnerRegistry, slot: &Value, at: i64) -> Option<Self> {
        let (engine, version, row) = EngineIds::slot_target(doc, runners, slot).ok()?;
        let pins = EnginePins::of(doc, runners).ok()?;
        let version = version.resolved(pins.pin(&engine)).map(str::to_string);
        // A build that names no engine ID is read on its engine's first one, and is a build on none all the same.
        let row = row.filter(|row| row.number == PeakKeep::engine_of(slot));
        Some(Self { id: row.map(|row| (row.number.clone(), row.row_id())), engine, version, at })
    }

    /// Keeps, in the slots of machine `host`, what each run its `report` names for the first time began on: `previous` is the record before
    /// it, `now` this controller's moment. A run heard before it was kept here is taken as begun on the engine ID its build is on now.
    pub(crate) fn follow(
        doc: &mut Document,
        runners: &RunnerRegistry,
        fields: Option<&AssemblyFields>,
        host: &str,
        (previous, report): (&Value, &Value),
        now: i64,
    ) {
        let host = HostIds::canonical(host);
        let before: BTreeMap<String, &Value> = AssemblyRuns::nodes(previous).into_iter().collect();
        for (cell, node) in AssemblyRuns::nodes(report) {
            let Some(slot) = Topology::slots_in(doc).and_then(|slots| slots.get(&cell)) else {
                continue;
            };
            let here = HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host;
            let runs = AssemblyRuns::up(node) || AssemblyRuns::failed(node);
            if !here || !runs {
                continue;
            }
            if Self::kept(slot).is_some() && !Self::begins(before.get(&cell).copied(), node) {
                Self::know_line(doc, fields, &cell);
                continue;
            }
            let began = Self::of_start(doc, runners, slot, now);
            // A run nobody here sent is taken as begun by what its build says now.
            let prints = fields.map(|fields| RunPrints::of(doc, fields, slot));
            let mut topology = Topology::of(doc);
            let sent = Self::take_sent(&mut topology, &cell)
                .filter(|sent| sent["host"] == host && (sent["port"].is_null() || sent.get("port") == node.get("port")));
            if sent.is_none() && AssemblyRuns::raised(node) && Self::goes_on(topology.find_slot(&cell), now) {
                Self::know_line(doc, fields, &cell);
                continue;
            }
            // A start sent by a release of before says no version: its run takes the one of its build, as a start made elsewhere does.
            let began = sent.as_ref().and_then(Self::kept).map(|sent| Self { at: now, ..sent }).or(began);
            if let Some(slot) = topology.find_slot(&cell) {
                match began {
                    Some(began) => Coerce::put(slot, Self::FIELD, began.json()),
                    None => drop(Coerce::take(slot, Self::FIELD)),
                }
                // Into the record that was just written: a part of the prints stands there.
                match sent.as_ref().and_then(RunPrints::sent).or(prints) {
                    Some(prints) => prints.keep(slot),
                    None => RunPrints::forget(slot),
                }
            }
        }
    }

    /// Its machine started the process of build `slot` again as it ran, for nobody told it other settings: what that run began on goes on, heard anew at `now`.
    /// False where nothing is kept of it.
    fn goes_on(slot: Option<&mut Value>, now: i64) -> bool {
        let Some(slot) = slot.filter(|slot| Self::kept(slot).is_some()) else { return false };
        if let Some(run) = slot.get_mut(Self::FIELD) {
            Coerce::put(run, "at", json!(now));
        }
        true
    }

    /// The run of build `cell` goes on. A release of before kept no line of it, nor what it weighs by: while its build is as the run began, both are those of
    /// the build now.
    fn know_line(doc: &mut Document, fields: Option<&AssemblyFields>, cell: &str) {
        let slot = Topology::slots_in(doc).and_then(|slots| slots.get(cell));
        let Some((fields, slot)) = fields.zip(slot.filter(|slot| RunLine::kept(slot).is_none())) else { return };
        if slot.get(Self::SETTINGS).and_then(Value::as_str) == Some(Self::restart_print(fields, slot).as_str()) {
            let prints = RunPrints::of(doc, fields, slot);
            if let Some(slot) = Topology::of(doc).find_slot(cell) {
                prints.keep(slot);
            }
        }
    }

    /// Whether `node` names another run than the report before it named (`before`): a start where none was up or fallen, one that is up after
    /// a fall, one that fell anew, or another process.
    fn begins(before: Option<&Value>, node: &Value) -> bool {
        let Some(before) = before.filter(|old| AssemblyRuns::up(old) || AssemblyRuns::failed(old)) else {
            return true;
        };
        let pid = |node: &Value| node.get("pid").and_then(Value::as_i64);
        match (AssemblyRuns::failed(before), AssemblyRuns::failed(node)) {
            (true, false) => true,
            (true, true) => AssemblyRuns::newly_failed(Some(before), node) && !AssemblyRuns::same_fall(before, node),
            // The run that was up is the one that fell.
            (false, true) => false,
            (false, false) => matches!((pid(before), pid(node)), (Some(was), Some(is)) if was != is),
        }
    }

    /// What was heard of the runs of every build stays as `now` has it when `doc`, the document of a settings file, comes in its place (#787). By the words of the
    /// file's day the page said that a model runs on the settings loaded, /engines named another version under it and a move left it on that, what its process
    /// holds was kept as the measurement of settings it never ran on, and its group read it on a card it had left.
    ///
    /// A build that stands takes the file's measurement with the file's settings: that is what they took. One with a run keeps its own, and so does one of
    /// `owed`, by its machine and its cell: its restart goes by the run before it (#772).
    ///
    /// Of a machine that is not known now the file's word stands: a caravan put up on another computer knows the runs by that alone. So does its word of a
    /// process whose build is not known now: whether it is the one of the file's day the machine's next report tells (`begins`).
    pub(crate) fn stay(doc: &mut Document, now: &Document, owed: &BTreeSet<(String, String)>) {
        let machine = |slot: &Value| HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
        let brought = Topology::slots_in(doc).into_iter().flatten();
        let builds: Vec<(String, String)> = brought.map(|(cell, slot)| (machine(slot), cell.clone())).collect();
        for build in builds {
            let (host, cell) = &build;
            let record = Topology::hosts_in(now).and_then(|hosts| hosts.get(host));
            let node = record.and_then(|record| AssemblyRuns::node(record, cell));
            let runs = node.is_some_and(|node| AssemblyRuns::up(node) || AssemblyRuns::failed(node));
            let heard = Topology::slots_in(now).and_then(|slots| slots.get(cell)).filter(|slot| machine(slot) == *host);
            let mut keys = Self::HEARD.to_vec();
            if runs || owed.contains(&build) {
                keys.extend(Self::MEASURED);
                // The card a group put it on is a group's word. Where the group of the file has not that card, or the build is in none there, the file's word
                // stands: its next start goes by it, and would go on a card that another holds.
                let stands = heard.is_some_and(|slot| OnDemandGroups::may_stand(doc, cell, slot));
                keys.extend(stands.then_some(OnDemandGroups::PLACED));
            }
            let mut topology = Topology::of(doc);
            if let Some((slot, heard)) = topology.find_slot(cell).zip(heard) {
                for key in keys {
                    match heard.get(key) {
                        Some(said) => Coerce::put(slot, key, said.clone()),
                        None => drop(Coerce::take(slot, key)),
                    }
                }
            }
            let known = record.is_some() && (heard.is_some() || !runs);
            if let Some(brought) = topology.hosts().get_mut(host).filter(|_| known) {
                AssemblyRuns::say(brought, cell, node);
            }
        }
    }

    /// The number of the engine ID the last run of build `slot` began on, what a record of that run is kept under: "" for none, and the
    /// build's own where no run was heard since this is kept.
    pub(crate) fn number_of(slot: &Value) -> String {
        match Self::kept(slot) {
            Some(run) => run.id.map_or_else(String::new, |(number, _)| number),
            None => PeakKeep::engine_of(slot),
        }
    }

    /// `number` is given to a new engine ID (`EngineIdsState::issue`, #708): what the builds keep of their runs on the row that had it before
    /// is kept under it no more, or a build put on the new one would read a run of another version as its own. The version a measured run began
    /// on stays: it is kept by its name.
    pub(crate) fn forget_number(doc: &mut Document, number: &str) {
        let slots = doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).and_then(Value::as_object_mut);
        for slot in slots.into_iter().flat_map(|slots| slots.values_mut()) {
            let kept = [(RunMeasure::FIELD, RunMeasure::ENGINE), (PeakKeep::FIELD, RunMeasure::ENGINE), (Self::FIELD, "number")];
            for (record, key) in kept {
                let record = slot.get_mut(record).filter(|record| record.get(key).and_then(Value::as_str) == Some(number));
                if let Some(record) = record {
                    Coerce::put(record, key, json!(Self::GONE));
                }
            }
        }
    }

    /// Build `slot` as its process runs it: on the engine ID its run began on, while that row stands. The rest of it is as saved, as after any
    /// change of a running build's settings. For a build that runs: the next start goes by `slot` itself.
    pub(crate) fn slot_of_run<'slot>(doc: &Document, runners: &RunnerRegistry, slot: &'slot Value) -> Cow<'slot, Value> {
        let began = Self::kept(slot).and_then(|run| run.id).filter(|(number, _)| *number != PeakKeep::engine_of(slot));
        let stands = began.filter(|(number, key)| {
            // absent-ok: engine IDs that do not read name no row, and the build is read as it is saved.
            EngineIds::find(doc, runners, number).ok().flatten().is_some_and(|row| row.row_id() == *key)
        });
        let Some((number, _)) = stands else {
            return Cow::Borrowed(slot);
        };
        let mut run = slot.clone();
        Coerce::put(&mut run, "engineId", json!(number));
        Cow::Owned(run)
    }
}
