//! A path renamed inside a store (issue #216), as the GC's references see it: the saved cells that name something there name it at the new
//! path, read and written by the one reading of a slot's words for its files (`ModelGc::named_paths`); and who reads at a place, which a
//! rename waits for none of.

use super::*;
use crate::store::topology::Topology;
use rules::StorePath;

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

    /// The cells a rename of `from` to `to` would leave with the old path, as "host:cell", once the paths their fields say have followed: those
    /// that name what lies there, `from` itself or one of `files` in it, in a text (`BuildTexts`, #758), and those whose start still reads
    /// something there, by the words of its engine's line (`read_by_start`, #762). A rename writes into neither.
    pub fn left_behind(&self, from: &str, to: &str, files: &[String]) -> Vec<String> {
        let (_, models_root) = self.launch();
        self.app.admin.read(|doc| {
            let stays = |slot: &Value| {
                let mut after = slot.clone();
                self.follow_slot(&mut after, &models_root, from, to);
                let settings = BuildFields::of_value(after.get("config").unwrap_or(&Value::Null));
                self.read_by_start(&settings).iter().any(|path| StorePath::lies_in(path, from))
                    || self.texts(doc, &after).is_some_and(|texts| texts.name(from) || files.iter().any(|file| texts.name(file)))
            };
            Self::slots(doc).filter(|(_, slot)| stays(slot)).map(|(id, slot)| Self::owner_of(id, slot)).collect()
        })
    }

    /// The cells READING something at `place` right now, as "host:cell": what lies in it, a folder or a file, and a folder a cell reads
    /// whole that holds it. A rename inside a store waits for none of them: it is refused.
    pub fn holders_in(&self, place: &str) -> Vec<String> {
        let found = self.references();
        let there = |rel: &String| StorePath::lies_in(rel, place) || StorePath::lies_in(place, rel);
        // The place itself too: a text that names something at it names it (`BuildTexts::name`).
        let named: Vec<String> = found.refs.into_iter().filter(there).chain([place.to_string()]).collect();
        self.holders(&named)
    }
}
