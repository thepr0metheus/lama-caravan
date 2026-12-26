//! A build whose start nobody here reads (#768): a line of its engine ID's own hands the model to a program of the operator's, and that program takes
//! what it likes from beside the model — the words of a tokenizer, a second network, a folder of small files. No row of the registry declares
//! which (`RunnerRow::model_files`), and the clean-up offered to delete them under the build that reads them. So all of the model's folder is
//! the build's: a file too many is kept, one too few is a live one deleted.
//!
//! One such build does not close the library: a model that is a folder is that folder alone, and one at the library's top has the files beside it and
//! no folder there.

use super::texts::Sought;
use super::*;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use std::cell::LazyCell;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// A file of the library that such a cell may mean by its name alone, right behind a folder nobody says: `$DIR/x.gguf`. What lies in its folder is beside it
/// (#768). Each file of the name may be the one.
#[derive(Debug)]
pub(super) struct Meant {
    pub(super) owner: String,
    pub(super) file: String,
    /// Where the program looks beside it: the folder it lies in, or the one a link leads to.
    pub(super) folder: String,
}

/// A cell whose start nobody here reads, and the paths its fields name its model by.
pub(super) struct OwnStart {
    owner: String,
    models: Vec<String>,
}

impl ModelGc<'_> {
    /// Those of `doc`. What lies around their models is told by the walk of the models folder, once the document is let go (`add_own_starts`).
    pub(super) fn own_starts(&self, doc: &Document, models_root: &str) -> Vec<OwnStart> {
        let unread = |slot: &Value| !EngineIds::reads_are_known(doc, &self.app.runners, slot);
        Self::slots(doc)
            .filter(|(_, slot)| unread(slot))
            .map(|(id, slot)| OwnStart { owner: Self::owner_of(id, &slot), models: self.models_of(&slot, models_root) })
            .collect()
    }

    /// The paths a slot names its model by: what its runner's own field says, which a start hands a line as `{model}`
    /// (`CellOps::scout_start_body`), and the words of its record and of `MODEL_FILE`.
    pub(super) fn models_of(&self, slot: &Value, models_root: &str) -> Vec<String> {
        let settings = BuildFields::of_value(slot.get("config").unwrap_or(&Value::Null));
        let own = [Some(Field::MODEL_FILE.name()), self.app.runners.for_config(&settings).row().model_field];
        let named = self.named_paths(slot, models_root).into_iter();
        named.filter(|named| named.field.is_none() || own.contains(&named.field)).map(|named| named.rel).collect()
    }

    /// Where the files of `models` lie, each link on the way to one among them: a program looks beside the path it is handed, or follows the link first and
    /// looks beside the file. A model that is a folder is no file of one.
    pub(super) fn places_of_models(&self, models: &[String], shelf: &Shelf) -> Vec<String> {
        let files = models.iter().filter(|rel| shelf.is_a_file(rel));
        files.flat_map(|rel| shelf.followed(rel)).filter(|at| !at.starts_with('/')).collect()
    }

    /// `starts` with all that lies around their models: the folder each file lies in, or every file at the top of the library. The path of a model that is a
    /// folder names all of it already, and what lies beside that folder is another model. A file may be a link: a program looks beside the path it is
    /// handed, or follows the link first and looks beside the file, so both folders are the build's.
    pub(super) fn add_own_starts(&self, starts: Vec<OwnStart>, found: &mut References) {
        for OwnStart { owner, models } in starts {
            for at in &self.places_of_models(&models, &found.shelf) {
                if let Some((folder, _)) = at.rsplit_once('/') {
                    found.add(Some(&json!(folder)), &owner);
                } else {
                    found.loose.insert(owner.clone());
                }
            }
            self.add_meant(&owner, found);
            found.unread.insert(owner);
        }
        let shelf = &found.shelf;
        let loose = LazyCell::new(|| {
            let ways = shelf.loose().flat_map(|rel| shelf.ways(rel));
            ways.map(|way| Sought::of(&way)).collect::<Vec<_>>()
        });
        let says_a_loose_one = |texts: &BuildTexts| loose.iter().any(|way| texts.name_as_a_file(way, shelf));
        let who = found.said.iter().filter(|(owner, texts)| found.unread.contains(owner) && says_a_loose_one(texts));
        let who: Vec<String> = who.map(|(owner, _)| owner.clone()).collect();
        found.loose.extend(who);
    }

    /// What lies beside the files `owner` may mean by a name alone (`Meant`).
    fn add_meant(&self, owner: &str, found: &mut References) {
        let texts = found.said.iter().filter(|(who, _)| who == owner);
        let files: Vec<String> = texts.flat_map(|(_, texts)| texts.right_behind(&found.shelf)).collect();
        for file in files {
            for at in self.places_of_models(std::slice::from_ref(&file), &found.shelf) {
                if let Some((folder, _)) = at.rsplit_once('/') {
                    found.meant.push(Meant { owner: owner.to_string(), file: file.clone(), folder: folder.to_string() });
                } else {
                    found.loose.insert(owner.to_string());
                }
            }
        }
    }
}
