//! Another copy of the model on the same machine while a build restarts (#772). The machine's entry serves all copies of a model under one name and hands each request
//! to one of them itself: while one is down or loads, the requests go to the other and wait for nothing.

use super::phase::Phase;
use super::restart::Restart;
use super::{Document, Topology};
use crate::fleet::machine_models::{MachineModels, MachineOutputs};
use crate::fleet::start::ScoutVersion;
use rules::Coerce;
use serde_json::Value;

impl Restart {
    /// From this version on a machine passes over a copy that loads while another of the model answers.
    const PASSES_OVER: [u32; 3] = [2, 85, 0];

    /// Whether its machine hands every request for its model to another copy now, by the machine's last report. Not before it is down: its machine cannot be told to
    /// pass over a copy that answers.
    pub(super) fn served_beside(&self, doc: &Document) -> bool {
        let Some(host) = Topology::hosts_in(doc).and_then(|hosts| hosts.get(&self.host)) else { return false };
        let word = |row: &Value, key: &str| row.get(key).map_or_else(String::new, |said| Coerce::text(Some(said)));
        let models = host.get("entryModels").and_then(Value::as_array).into_iter().flatten();
        let mut copies = models
            .filter(|model| MachineOutputs::output_id(&self.host, &word(model, "id")) == self.output)
            .filter_map(|model| model.get("copies").and_then(Value::as_array))
            .flatten();
        matches!(self.phase, Phase::Starting | Phase::Loading)
            && !ScoutVersion::older(&word(host, "scoutVersion"), &Self::PASSES_OVER)
            && copies.any(|copy| {
                word(copy, "id") != self.cell && word(copy, "state") == "running" && copy.get(MachineModels::LOADING).is_none()
            })
    }
}
