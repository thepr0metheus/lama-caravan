//! A path renamed inside a store (issue #216), as the GC's references see it: the saved cells that name something there name it at the new
//! path, read and written by the one reading of a slot's words for its files (`ModelGc::named_paths`); who reads at a place, which a rename waits for
//! none of; and whom it would leave without their files (`left`).

use super::*;
use crate::store::topology::Topology;
use rules::StorePath;

/// Whom a move to another store would leave with a link that leads nowhere.
mod cut_off;
/// Whom a rename would leave without what they find now, and why.
pub(super) mod left;

impl<'app> ModelGc<'app> {
    /// Every saved cell that names something at `from` names it at `to` from now on (issue #216): its model, the files its runner declares and
    /// vLLM's model path, read as `references` reads them and written back as the cell wrote them. The cells it changed, as `references`
    /// names their owners. A rename is refused while any of them may be reading (`holders`), so what changes here is a stopped cell's word for
    /// where its model is; the controller's own launch config is never rewritten — `holders` counts it as reading, and the rename does not start.
    pub fn rename_references(&self, from: &str, to: &str) -> Vec<String> {
        let (_, models_root) = self.launch();
        let changed = self.app.admin.saving(|doc| {
            let mut changed = Vec::new();
            for (id, slot) in Topology::of(doc).slots().iter_mut() {
                if self.follow_slot(slot, &models_root, from, to) {
                    changed.push(Self::owner_of(id, slot));
                }
            }
            changed
        });
        if !changed.is_empty() {
            // Written now, not at the writer's next pass: the move's manifest says the rename is done, and a restart must find the cells
            // saying so too. A write that fails is the writer's next pass all the same.
            drop(self.app.admin.save());
        }
        changed
    }

    /// A slot's paths that lie at `from`, made to lie at `to`; whether one did.
    fn follow_slot(&self, slot: &mut Value, models_root: &str, from: &str, to: &str) -> bool {
        let mut moved = false;
        for named in self.named_paths(slot, models_root) {
            let Some(rel) = StorePath::moved(&named.rel, from, to) else {
                continue;
            };
            let place = match named.field {
                None => slot.get_mut("model"),
                Some(field) => slot.get_mut("config").and_then(|config| config.get_mut(field)),
            };
            if let Some(place) = place {
                *place = named.words(&rel);
                moved = true;
            }
        }
        moved
    }

    /// The cells READING something at `place` right now, as "host:cell": what lies in it, a folder or a file, and a folder a cell reads
    /// whole that holds it. A rename inside a store waits for none of them: it is refused.
    pub fn holders_in(&self, place: &str) -> Vec<String> {
        let found = self.references();
        // The place itself says who reads a folder around it, and who names something at it in a text (`Owners`). That folder is not asked for: with it would
        // come the cells that read its other files (#768).
        let there = |rel: &String| StorePath::lies_in(rel, place);
        let named: Vec<String> = found.refs.into_iter().filter(there).chain([place.to_string()]).collect();
        self.holders(&named)
    }
}
