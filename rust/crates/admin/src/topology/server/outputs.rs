//! The cells as the routers' outputs read them (`ModelFacts::cell_facts`): what each does, takes in and serves, by its own word and its settings. No file of
//! a model is looked for here (issue #793): the on-demand groups write their marks with these outputs under the lock every group waits at, and the disk with
//! the models may hang. The board draws the files too, and is made apart (`TopologyServer::state`).

use super::*;

/// The fleet's cells as one reading found them.
#[derive(Default)]
pub struct FleetCells {
    /// Its cells in the form of the whole answer (`TopologyServer::state`), each with no more than an output says of it.
    pub state: Value,
    /// The models at work that had not said what they are, each by its run, the cell and its process: it did not answer, was loading or failed. No word of
    /// the board's: what is made of this reading for good is made again until each has said (`RouterOutputs::sync`).
    pub unsaid: Vec<String>,
}

impl TopologyServer<'_> {
    /// What the outputs are made of, and which of the cells at work have not said what they are.
    pub fn cells(&self) -> FleetCells {
        let (hosts, slots, gone) = self.app.admin.read(|doc| {
            // absent-ok: a caravan of no machine has no output of one.
            let hosts = Topology::hosts_in(doc).cloned().unwrap_or_default();
            // absent-ok: and one of no build none of a build.
            let mut slots = Topology::slots_in(doc).cloned().unwrap_or_default();
            slots.values_mut().filter(|slot| Self::on_an_id(slot)).for_each(|slot| self.project_config(doc, slot));
            (hosts, slots, DeletedRuns::without_a_row(self.app, doc))
        });
        let live = Self::live_rows(&hosts, &slots, &gone);
        let (mut rows, mut unsaid) = (Vec::new(), Vec::new());
        for row in &live {
            let said = self.live_words(row, self.is_command(&row.config));
            rows.push(json!({
                "cellId": row.cell, "slotConfig": row.config, "cellMeta": said.meta, "modalities": said.modalities,
                "ctxServed": Self::positive_int(row.node.get("ctxMax")),
            }));
            if said.health.unsaid {
                unsaid.push(format!("{} {}", row.cell, Coerce::str_of(row.node.get("pid"))));
            }
        }
        for (cell, slot) in Self::parked(&slots, &live) {
            let config = Self::config_of(slot);
            let meta = self.cell_meta(None, &config, self.is_command(&config));
            rows.push(json!({"cellId": cell, "slotConfig": config, "cellMeta": meta}));
        }
        FleetCells { state: json!({"llamaServers": rows}), unsaid }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
