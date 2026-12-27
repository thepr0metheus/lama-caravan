//! What a run of an assembly goes on (#760). A build is put on another engine ID while its process runs — by the strip of /engines, or by
//! hand in its settings —, and the process goes on from the version it began on until it is started again. What is read of the run goes by
//! that version: the address its health is asked at, how its page talks to it, what its measurement and its peak are kept under, the mark of
//! its model, the version a failed load is remembered by, and whether the folder of a version may go. What is read of the next start goes by
//! the engine ID the build is kept on (`engineId`).
//!
//! No scout says which version a process runs from. It is kept here, in the build's slot, at the first report that names a run: a start takes
//! the version of the engine ID its build is on then. Ugly as it is said: a build moved between its start and that report is taken as started
//! on the new version. The window is short — a start asked here is read back at once (`CellOps::launch`) — and the machine itself refuses to
//! delete the folder a running process names.

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use super::*;
use crate::domain::engine_choices::EnginePins;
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

impl RunEngine {
    /// The slot's field.
    const FIELD: &'static str = "runsOn";
    /// The print stays on the controller. The board gets only the comparison, never a launch setting through this field.
    const SETTINGS: &'static str = "runSettings";

    const SENT: &'static str = "sentSettings";

    /// A controller start knows the build it actually sent. Tie its print to the lease, even if the first report beat the acknowledgement.
    pub(crate) fn accepted(app: &App, host: &str, cell: &str, read: &Value, port: &Value) {
        let Some(port) = port.as_u64().filter(|port| *port > 0) else { return };
        let Ok(fields) = AssemblyFields::read(&app.runners) else { return };
        let print = Self::restart_print(&fields, read);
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
                Coerce::put(slot, Self::SETTINGS, json!(print));
                Self::take_sent(&mut topology, cell);
            } else {
                // The lease belongs to the start. A late reply cannot put a port or any other field in a build edited since then.
                let sent = topology.named(Self::SENT);
                sent.retain(|_, item| item["host"] != host || item["port"] != port);
                sent.insert(cell.to_owned(), json!({"host": host, "port": port, "print": print}));
            }
        });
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

    pub(crate) fn restart_pending(slot: &Value, fields: &AssemblyFields) -> Option<bool> {
        let began = slot.get(Self::SETTINGS)?.as_str()?;
        Some(began != Self::restart_print(fields, slot) || Self::number_of(slot) == Self::GONE)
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
            if !here || !runs || (Self::kept(slot).is_some() && !Self::begins(before.get(&cell).copied(), node)) {
                continue;
            }
            let began = Self::of_start(doc, runners, slot, now);
            let mut topology = Topology::of(doc);
            let sent = Self::take_sent(&mut topology, &cell);
            if let Some(slot) = topology.find_slot(&cell) {
                let print = sent
                    .as_ref()
                    .filter(|sent| sent["host"] == host && sent.get("port") == node.get("port"))
                    .and_then(|sent| sent.get("print"));
                if let Some(print) = print {
                    Coerce::put(slot, Self::SETTINGS, print.clone());
                } else if let Some(fields) = fields {
                    let print = Self::restart_print(fields, slot);
                    Coerce::put(slot, Self::SETTINGS, json!(print));
                } else {
                    Coerce::take(slot, Self::SETTINGS);
                }
                match began {
                    Some(began) => Coerce::put(slot, Self::FIELD, began.json()),
                    None => {
                        Coerce::take(slot, Self::FIELD);
                    }
                }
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
            (true, true) => AssemblyRuns::newly_failed(Some(before), node),
            // The run that was up is the one that fell.
            (false, true) => false,
            (false, false) => matches!((pid(before), pid(node)), (Some(was), Some(is)) if was != is),
        }
    }

    /// The run of build `cell` on machine `host` as `now` last heard it, in the place of what `doc`, saved on another day, says of it: whether it runs, what
    /// that run began on, whether it is a check's with other passes (#778), and which run of it got ready last (#772). By the words of that day the next
    /// report would name a new run, begun on whatever engine ID `doc` has the build on. Nothing where `doc` has no such build on that machine.
    pub(crate) fn stays(doc: &mut Document, now: &Document, host: &str, cell: &str) {
        let heard = Topology::slots_in(now).and_then(|slots| slots.get(cell));
        let record = Topology::hosts_in(now).and_then(|hosts| hosts.get(host));
        let mut topology = Topology::of(doc);
        let here = |slot: &&mut Value| HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host;
        let Some((slot, heard)) = topology.find_slot(cell).filter(here).zip(heard) else { return };
        for key in [Self::FIELD, Self::SETTINGS, VariantRun::FIELD, RunMeasure::FIELD] {
            match heard.get(key) {
                Some(said) => Coerce::put(slot, key, said.clone()),
                None => drop(Coerce::take(slot, key)),
            }
        }
        if let Some(brought) = topology.hosts().get_mut(host) {
            AssemblyRuns::say(brought, cell, record.and_then(|record| AssemblyRuns::node(record, cell)));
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
