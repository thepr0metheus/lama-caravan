//! A cell found running by one look at the admin document: what the voice window's request and a page's request (cell_page.rs) reach
//! it by.

use crate::app::App;
use crate::fleet::cell_doorway::CellDoorway;
use crate::fleet::server_cells::{ServerCells, VariantRun};
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, PyRepr};
use serde_json::{Value, json};

/// A cell the board has a config of, on a machine of the board that reports it running.
pub struct RunningCell {
    /// Its id.
    pub id: String,
    /// Its slot's config; an empty object for a slot with none.
    pub config: Value,
    /// The machine's report of the cell, including the process ID.
    pub node: Value,
    /// Its machine.
    pub host: Value,
    /// Its machine's id, as its slot names it.
    pub host_id: String,
}

impl RunningCell {
    /// Cell `id` as one look at `doc` finds it, or why it cannot be reached: the board has no config of it, its machine is not on the
    /// board, or it is not running there. It changes nothing: a page's request reads every cell of the page's name so, under the
    /// document's lock, from one moment of it (issue #735).
    pub fn in_doc(doc: &Document, id: &str) -> Result<Self, AppError> {
        let slot = Self::slot(doc, id)?;
        let host_id = Coerce::stripped(slot.get("hostId"));
        let host = Topology::hosts_in(doc).and_then(|hosts| hosts.get(&host_id)).filter(|host| host.is_object());
        let host = host.ok_or_else(|| AppError::with_status(format!("no machine {} on the board", PyRepr::of(&host_id)), 404))?;
        let node = Self::node(host, id).filter(|node| Coerce::truthy(node.get("running")));
        let node =
            node.ok_or_else(|| AppError::with_status(format!("cell {id} is not running on {host_id}: start it first"), 409))?;
        Ok(Self { id: id.to_string(), config: Self::config_of(slot), node, host: host.clone(), host_id })
    }

    /// The same for whoever works with the models: a run a check of the nominations started answers the check alone (#778).
    pub fn for_people(doc: &Document, id: &str) -> Result<Self, AppError> {
        let cell = Self::in_doc(doc, id)?;
        if VariantRun::marked(&cell.node).is_none() {
            return Ok(cell);
        }
        let words = format!("cell {id} runs for a check of the nominations now: a request or a message to it ends that run");
        Err(AppError::with_status(words, 409))
    }

    /// The slot of cell `id`, or why there is none to go by.
    pub(super) fn slot<'doc>(doc: &'doc Document, id: &str) -> Result<&'doc Value, AppError> {
        Topology::slots_in(doc).and_then(|slots| slots.get(id)).filter(|slot| slot.is_object()).ok_or_else(|| {
            AppError::with_status(format!("the board has no config of cell {id}: it does not know what runs there"), 409)
        })
    }

    /// The config of a slot; an empty object for a slot with none.
    pub(super) fn config_of(slot: &Value) -> Value {
        slot.get("config").filter(|config| Coerce::truthy(Some(*config))).cloned().unwrap_or_else(|| json!({}))
    }

    /// The way to it, through its machine's scout, as the cell listens on the machine's loopback (`cell_doorway.rs`); refused when the
    /// machine has not said its scout's address.
    pub fn way(&self, app: &App) -> Result<CellDoorway, AppError> {
        CellDoorway::of(app, &self.host, &self.id)
            .ok_or_else(|| AppError::with_status(format!("machine {} has not said its scout's address", self.host_id), 409))
    }

    /// The node of cell `id` in a machine's report.
    fn node(host: &Value, id: &str) -> Option<Value> {
        let matches = |node: &&Value| node.is_object() && ServerCells::node_cell(node).as_deref() == Some(id);
        match host.get("llamaNodes").and_then(Value::as_array) {
            Some(nodes) => nodes.iter().find(matches).cloned(),
            None => host.get("llamaNode").filter(|node| matches(node)).cloned(),
        }
    }
}
