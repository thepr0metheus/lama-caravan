//! Whom a move to another store would leave with a link that leads nowhere (#793). Every path stays what it was in such a move, so a build that says the model's own
//! path finds it in the other store. A link stays where it stands, and the build that finds its model through it would not start, with no word of it on the page.

use super::super::texts::Sought;
use super::*;
use crate::models::walk::RelPath;
use std::path::Path;

impl ModelGc<'_> {
    /// The cells that find something at `rels`, paths of the store at `root`, through a link that leads there: by a field or by a text, the file itself or a
    /// folder they take whole that holds such a link.
    pub fn cut_off(&self, rels: &[String], root: &Path) -> Vec<String> {
        let shelf = self.shelf_of_a_move(root);
        let ways: Vec<(&String, String)> =
            rels.iter().flat_map(|rel| shelf.ways(rel).into_iter().skip(1).map(move |way| (rel, way))).collect();
        if ways.is_empty() {
            return Vec::new();
        }
        // The name alone, `--alias a.gguf`, says nothing of the link to its folder: it stays as true once the file is in the other store.
        let is_one_name = |rel: &str, way: &str| RelPath::name(way) == RelPath::name(rel);
        let sought: Vec<Sought> = ways.iter().map(|(rel, way)| Sought::of(way).keeping_its_name(is_one_name(rel, way))).collect();
        let (_, models_root) = self.launch();
        // A copy, for the registry of the engines has locks of its own, and none is taken while the document is held.
        let doc = self.app.admin.read(Document::clone);
        let finds_by_one = |slot: &Value| {
            let settings = BuildFields::of_value(slot.get("config").unwrap_or(&Value::Null));
            let named = self.named_paths(slot, &models_root).into_iter().map(|named| named.rel);
            let is_one =
                |said: &String| ways.iter().any(|(_, way)| StorePath::lies_in(said, way) || StorePath::lies_in(way, said));
            let in_a_text =
                || self.texts(&doc, slot, &shelf).is_some_and(|texts| sought.iter().any(|way| texts.hold(way, &shelf)));
            named.chain(self.read_by_start(&settings)).any(|said| is_one(&said)) || in_a_text()
        };
        Self::slots(&doc).filter(|(_, slot)| finds_by_one(slot)).map(|(id, slot)| Self::owner_of(id, &slot)).collect()
    }
}
