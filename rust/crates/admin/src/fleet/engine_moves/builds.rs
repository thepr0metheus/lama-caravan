//! The builds of the engines as their versions see them (#760): what each starts on now, and what its last run began on. One reading for the
//! rule whether a version is needed (`VersionNeed`), for the plan of a move and for what the strip says.

use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::domain::runner::{Runner, RunnerRegistry};
use crate::fleet::server_cells::{AssemblyRuns, KeptCells, RunEngine, RunMeasure};
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::Value;
use std::collections::BTreeMap;

/// One saved build, as the versions of its engine see it.
pub(crate) struct BuildOn<'doc> {
    /// Its cell's id.
    pub(crate) cell: &'doc str,
    /// What the board keeps of it.
    pub(crate) slot: &'doc Value,
    /// Its machine.
    pub(crate) host: String,
    /// Its engine.
    pub(crate) engine: String,
    /// The version its next start takes; none for an engine of no versions.
    pub(crate) version: Option<String>,
    /// The engine ID it is kept on, its number and the key of its row; none for a build that names none.
    pub(crate) id: Option<(String, String)>,
    /// Whether its next start writes its values (`line_writes`).
    pub(crate) writes: bool,
    /// What its last run began on; none where no run of it was heard.
    pub(crate) ran: Option<RunEngine>,
    /// Whether its machine says that it runs, or that its start is on its way.
    pub(crate) up: bool,
}

impl<'doc> BuildOn<'doc> {
    /// Every build of `doc` that names an engine, in the board's order. Refused while the engine IDs do not read: nobody can say then who stands on
    /// a version. A build whose own engine ID is gone, or names no engine, starts on nothing and needs no version, and so does a record that waits for a
    /// person (`KeptCells::waits`).
    pub(crate) fn all(doc: &'doc Document, runners: &RunnerRegistry) -> Result<Vec<Self>, AppError> {
        EngineIds::rows(doc, runners)?;
        let pins = EnginePins::of(doc, runners)?;
        let mut nodes: BTreeMap<(String, String), &Value> = BTreeMap::new();
        for (host, record) in Topology::hosts_in(doc).into_iter().flatten() {
            nodes.extend(AssemblyRuns::nodes(record).into_iter().map(|(cell, node)| ((HostIds::canonical(host), cell), node)));
        }
        let slots = Topology::slots_in(doc).into_iter().flatten().filter(|(_, slot)| slot.is_object() && !KeptCells::waits(slot));
        Ok(slots
            .filter_map(|(cell, slot)| {
                let (engine, version, row) = EngineIds::slot_target(doc, runners, slot).ok()?;
                let version = version.resolved(pins.pin(&engine)).map(str::to_string);
                let named = EngineIds::kept_number(slot);
                let writes = Self::line_writes(row.as_ref(), runners.get(&engine));
                let id = row.filter(|row| named == row.number.as_str()).map(|row| (row.number.clone(), row.row_id()));
                let host = HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
                let up = nodes.get(&(host.clone(), cell.clone())).is_some_and(|node| AssemblyRuns::up(node));
                Some(Self { cell, slot, host, engine, version, id, writes, ran: RunEngine::kept(slot), up })
            })
            .collect())
    }

    /// Whether a start on engine ID `row`, of `runner`, writes the values of its build: the ID's own line names their place (`{commands}`), and an ID with no
    /// line of its own starts by its runner. Where it writes none they lie in the build, silent.
    pub(super) fn line_writes(row: Option<&EngineIdRow>, runner: &dyn Runner) -> bool {
        row.and_then(|row| row.launch.as_ref()).map_or_else(|| runner.starts_from_commands(), |launch| launch.uses_commands())
    }

    /// Whether its next start takes `version` of `engine`.
    pub(crate) fn stands_on(&self, engine: &str, version: &str) -> bool {
        self.engine == engine && self.version.as_deref() == Some(version)
    }

    /// Whether its last run began on `version` of `engine`.
    pub(crate) fn began_on(&self, engine: &str, version: &str) -> bool {
        self.ran.as_ref().is_some_and(|run| run.engine == engine && run.version.as_deref() == Some(version))
    }

    /// Whether its last run that got ready began on `version` of `engine`: until it gets ready elsewhere, the one version it is known to start on.
    pub(crate) fn proved_on(&self, engine: &str, version: &str) -> bool {
        RunMeasure::proved(self.slot) == Some((engine, version))
    }

    /// Its name and its cell's id, as a refusal names it.
    pub(crate) fn said(&self) -> String {
        Self::said_of(self.cell, self.slot)
    }

    /// The same of the build `slot` of `cell`.
    pub(crate) fn said_of(cell: &str, slot: &Value) -> String {
        EngineIds::assembly_name(slot).map_or_else(|| cell.to_string(), |name| format!("{name} ({cell})"))
    }
}
