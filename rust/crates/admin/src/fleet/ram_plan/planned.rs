//! The cell a plan is drawn for (step A1.1): the one cell of its machine that is no neighbour of itself. Apart from the plan's arithmetic,
//! as it says which kept cell a plan is of, by the rule of one assembly (`ServerCells::same_assembly`).

use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::fleet::server_cells::ServerCells;
use rules::{CellId, Coerce};
use serde_json::{Value, json};

/// The cell a plan is drawn for: the one cell of its machine that is no neighbour of itself (step A1.1). Its running copy is set
/// aside — its promise out of the neighbours', its footprint off the residents — as the scout sets aside the cell it restarts, by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannedCell {
    /// The asker names it by its id: the cell form that edits it, a start of it. An edited setting makes another assembly, never another
    /// cell (issue #376: a cell with its window changed was weighed against its own running copy, a bound of 3825 MiB for 50995).
    Named(String),
    /// The asker names none — a new cell's form, the launch builder, an agent's draft, a trial: the kept cell of the config's very
    /// assembly on the machine, the one a start of that assembly runs (issue #110), else none. Of an asker that names no engine ID
    /// either: the assembly on the first ID of its engine, which a save keeps such a build on.
    Unnamed,
    /// As `Unnamed`, on the engine ID the asker names (#724): the build window's pick. A kept cell on another ID of the same engine is
    /// another assembly, and its running copy stays a neighbour of the planned one.
    UnnamedOn(String),
    /// A draft already matched against its values.
    Draft(Option<String>),
}

impl PlannedCell {
    /// The cell a request names in `cellId`; one that names none, or no cell's id, is unnamed — on the engine ID it names in `engineId`,
    /// where it names one.
    pub fn asked(body: &Value) -> Self {
        let on = Coerce::stripped(body.get("engineId"));
        let unnamed = if on.is_empty() { Self::Unnamed } else { Self::UnnamedOn(on) };
        body.get("cellId").and_then(CellId::read).map_or(unnamed, Self::Named)
    }

    /// Its id among the cells of `host_id`; `None` where none is named and the machine keeps no cell of `config`'s assembly on the
    /// engine ID it is planned on.
    pub(super) fn id(&self, app: &App, host_id: &str, config: &BuildFields) -> Option<String> {
        let on = match self {
            Self::Named(id) => return Some(id.clone()),
            Self::Draft(twin) => return twin.clone(),
            Self::Unnamed => None,
            Self::UnnamedOn(number) => Some(json!(number)),
        };
        // absent-ok: a controller that cannot read the assembly fields has no twin to set aside, and the absence errs the
        // narrow way of this rule: a promise counted for nothing narrows the bound towards a warning, never the other way.
        // The form's scale asks by the fields it plans: the twin is the cell whose fields are those (`same_assembly` by the fields alone,
        // whatever values the question carries beside them).
        ServerCells::of(app).same_assembly(host_id, config, None, on.as_ref()).ok().flatten()
    }
}
