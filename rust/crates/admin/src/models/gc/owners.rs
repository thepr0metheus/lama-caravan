//! Who names a listed model, `referencedBy` (issue #238): the one reading of the saved cells (`ModelGc::references`), said the same way for a
//! file of this controller's disk (`/api/models/unused`) and for a library's (`/api/model-stores/files`). The models page's question before a
//! rename names by it the assemblies that follow the path, and most models lie in a library.

use super::texts::{Rest, Sought};
use super::*;
use crate::domain::weight_endings::WeightEndings;
use crate::models::safetensors_header::SafetensorsHeader;
use crate::models::walk::RelPath;
use rules::StorePath;
use std::cell::LazyCell;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// Who names each path of a listing, out of one reading of the saved cells.
pub struct Owners<'found> {
    found: &'found References,
    /// Who names any part of each split model, by the model's group (`ModelGc::part_group`).
    groups: BTreeMap<String, Vec<String>>,
    /// Whether a cell counts only where nothing else of the library may be what its words mean (`for_good`).
    for_good: bool,
}

impl<'found> Owners<'found> {
    /// Of one reading.
    pub fn of(found: &'found References) -> Self {
        Self { found, groups: Self::group_owners(found, false), for_good: false }
    }

    /// Of one reading, those that lose the path for good when it goes. A cell that says no more than the end of a path, `mmproj.gguf` or `../Q4`, is an owner
    /// of every file it may mean (`BuildTexts::name`), and loses nothing for good while another of them is there: its record went with another model's file (#768).
    pub(super) fn for_good(found: &'found References) -> Self {
        Self { found, groups: Self::group_owners(found, true), for_good: true }
    }

    /// `owners` with the parts of one split model taken together, by its group.
    fn group_owners(found: &References, for_good: bool) -> BTreeMap<String, Vec<String>> {
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (rel, who) in found.paths(for_good) {
            let group = groups.entry(ModelGc::part_group(rel)).or_default();
            for owner in who {
                if !group.contains(owner) {
                    group.push(owner.clone());
                }
            }
        }
        groups
    }

    /// Who names the file `rel`, as "host:cell": the cells that name it, or — for a part of a split model — those that name any of its parts,
    /// a cell naming the first part for the whole model. Empty when no saved cell names it: what the cells say, not a reading that failed.
    /// Every cell that names ANY part is said for each part (`group_owners` gathers them all, this file's own namers among them): a deletion
    /// takes the whole model's assemblies, and the page must name exactly those it will take (issue #271) — not only the ones naming this part.
    /// So does a cell that names a copy of it elsewhere on its machine, where the name tells the file (`Shelf`, #768).
    pub fn of_file(&self, rel: &str) -> Vec<String> {
        let ways = self.found.shelf.ways(rel);
        let mut who: Vec<String> = Vec::new();
        for owner in ways.iter().filter_map(|way| self.groups.get(&ModelGc::part_group(way))).flatten() {
            if !who.contains(owner) {
                who.push(owner.clone());
            }
        }
        let mut who = self.with_others(who, rel, &ways);
        let sought = Sought::of(rel);
        for (owner, texts) in &self.found.said {
            if !who.contains(owner) && texts.say_its_name(&sought) && self.found.shelf.is_told_by_name(rel) {
                who.push(owner.clone());
            }
        }
        who
    }

    /// Who names the model folder `rel` (a checkpoint, a hub's cache): the cells that name the folder itself or something in it, in a field
    /// or in a text. The folder moves and goes whole: a checkpoint's folder that also holds the projector an assembly names was nobody's,
    /// and the projector went with it (#762).
    ///
    /// So does a cell that names a copy of a file in it elsewhere on its machine, where the name tells the file (`of_file`, #768). A name every such folder has,
    /// `config.json`, tells no model, though the library may hold one alone.
    pub fn of_folder(&self, rel: &str) -> Vec<String> {
        let shelf = &self.found.shelf;
        let mut who = self.with_others(Vec::new(), rel, &shelf.ways(rel));
        let told = LazyCell::new(|| {
            let names = shelf.names_told_in(rel).into_iter().filter(|name| !WeightEndings::is_kept_aside(name));
            names.map(Sought::of).collect::<Vec<_>>()
        });
        for (owner, texts) in &self.found.said {
            let says_one = || told.iter().any(|name| texts.say_its_name(name));
            if !who.contains(owner) && says_one() {
                who.push(owner.clone());
            }
        }
        who
    }

    /// Who names a file of weights in a folder around the file `rel` of a machine's own copy of the library: a model of such files is its folder whole, and its
    /// library may be gone, so that no walk tells it (`MachineCopy`, #768).
    pub fn of_model_around(&self, rel: &str) -> Vec<String> {
        let (shelf, sought) = (&self.found.shelf, Sought::of(rel));
        let is_one =
            |named: &String| named.ends_with(SafetensorsHeader::ENDING) && StorePath::lies_in(rel, &RelPath::parent(named));
        let in_a_field = self.found.paths(self.for_good).filter(|(named, _)| is_one(named)).flat_map(|(_, who)| who);
        let in_a_text = self.found.said.iter().filter(|(_, texts)| texts.name_weights_beside(&sought, shelf));
        in_a_field.chain(in_a_text.map(|(owner, _)| owner)).cloned().collect()
    }

    /// `who`, and every other cell that names something at any of `ways`, the paths the file or folder `rel` goes by (`Shelf::ways`): a build may read it
    /// through a link (#768). In a field: what lies there, or a folder around it, which a cell reads whole —
    /// MiniCPM-o's build picks one file of ten, and its start takes their folder (#762). In a text (`BuildTexts`, #758) as much as in a field. A cell
    /// whose start nobody here reads names the folder of a file its texts say (`OwnStart`, #768), the folder a link they say leads to a file in, and where
    /// its model lies at the library's top, every file there.
    fn with_others(&self, mut who: Vec<String>, rel: &str, ways: &[String]) -> Vec<String> {
        let at = |named: &str, rel: &str| StorePath::lies_in(named, rel) || StorePath::lies_in(rel, named);
        let there = |named: &str| ways.iter().any(|rel| at(named, rel));
        for owner in self.found.paths(self.for_good).filter(|(named, _)| there(named)).flat_map(|(_, who)| who) {
            if !who.contains(owner) {
                who.push(owner.clone());
            }
        }
        if ways.iter().any(|rel| !rel.contains('/') && RelPath::ends_as_a_file(rel)) {
            let loose: Vec<String> = self.found.loose.iter().filter(|owner| !who.contains(owner)).cloned().collect();
            who.extend(loose);
        }
        let shelf = &self.found.shelf;
        let gone = || Rc::new(shelf.ways_here(rel).iter().map(|way| BuildTexts::plain(way)).collect());
        let rest = self.for_good.then(|| Rest { shelf: Rc::clone(shelf), gone: gone() });
        let sought: Vec<Sought> = ways.iter().map(|way| Sought::of(way).but_for(rest.clone())).collect();
        // Few builds ask for them.
        let links = LazyCell::new(|| {
            let links = ways.iter().flat_map(|way| shelf.links_beside(way));
            links.map(|link| Sought::of(&link).but_for(rest.clone())).collect::<Vec<_>>()
        });
        // A file of the name that stays may be the one meant.
        let is_the_one =
            |file: &str| rest.as_ref().is_none_or(|Rest { shelf, gone }| !shelf.has_another(file, RelPath::name(file), gone));
        for (owner, texts) in &self.found.said {
            let says_a_link = || links.iter().any(|link| texts.name_as_a_file(link, shelf));
            let mut meant = self.found.meant.iter().filter(|meant| meant.owner == *owner);
            let mut is_meant = || meant.any(|meant| there(&meant.folder) && is_the_one(&meant.file));
            let mut is_beside = || sought.iter().any(|rel| texts.name_beside(rel, shelf)) || says_a_link() || is_meant();
            let mut is_needed =
                || sought.iter().any(|rel| texts.hold(rel, shelf)) || self.found.unread.contains(owner) && is_beside();
            if !who.contains(owner) && is_needed() {
                who.push(owner.clone());
            }
        }
        let untold: Vec<String> = self.untold().filter(|owner| !who.contains(owner)).cloned().collect();
        who.extend(untold);
        who
    }

    /// The starts that may read any file. None of them loses its record with one: what a build reads next its settings say.
    fn untold(&self) -> impl Iterator<Item = &'found String> {
        self.found.untold.iter().filter(|_| !self.for_good)
    }

    /// Every cell that names something.
    pub fn all(&self) -> BTreeSet<String> {
        let named = self.found.paths(self.for_good).flat_map(|(_, who)| who);
        named.chain(self.found.said.iter().map(|(owner, _)| owner)).chain(self.untold()).cloned().collect()
    }

    /// The libraries' rows (`StoreRegistry::library_files`) with `referencedBy` on each of their files and model folders, as this disk's
    /// listing says it.
    pub fn name_libraries(&self, libraries: &mut [Value]) {
        for library in libraries.iter_mut() {
            let Some(files) = library.get_mut("files").and_then(Value::as_array_mut) else {
                continue;
            };
            for file in files.iter_mut() {
                let rel = Coerce::text(file.get("path"));
                let by = if Coerce::truthy(file.get("kind")) { self.of_folder(&rel) } else { self.of_file(&rel) };
                Coerce::put(file, "referencedBy", json!(by));
            }
        }
    }
}

impl ModelGc<'_> {
    /// Who loses something when `rel` goes from this disk, a model's file or its folder. A file in the folder of an engine's table is a part
    /// of that folder's model (#529): it is in no list by itself, and it is lost by whoever names the folder.
    pub fn losing(&self, owners: &Owners, rel: &str) -> BTreeSet<String> {
        let folder = ModelTables::new(&self.app.runners).holding(rel);
        owners.of_file(rel).into_iter().chain(owners.of_folder(folder.as_deref().unwrap_or(rel))).collect()
    }

    /// `rows` of paths of this disk with who loses something when each goes, `referencedBy`, and who of them reads it now, `readBy`: what a
    /// page names before it deletes. By the rule the deletion itself goes by (`losing`), out of one reading of the saved cells. The row of a
    /// folder says too which links of the library lead to it or into it, `linkedFrom`: it is the copy of another model as well (issue #772).
    pub fn name_copies<'rows>(&self, rows: impl Iterator<Item = &'rows mut Value>) {
        if self.app.admin.store().unread().is_some() {
            return Self::unsay(rows);
        }
        let found = self.references();
        let owners = Owners::of(&found);
        let running = self.running_owners(owners.all());
        for row in rows {
            let rel = Coerce::text(row.get("path"));
            let by = self.losing(&owners, &rel);
            let read_by: Vec<&String> = by.intersection(&running).collect();
            Coerce::put(row, "referencedBy", json!(by));
            Coerce::put(row, "readBy", json!(read_by));
            if Coerce::truthy(row.get("kind")) {
                let links: Vec<String> = found.shelf.ways_here(&rel).into_iter().skip(1).collect();
                Coerce::put(row, "linkedFrom", json!(links));
            }
        }
    }

    /// `rows` of a caravan that did not read its settings (`Store::unread`): who names a file is null, not known, and never nobody, for the cells
    /// in memory are not the operator's. A page counts for unused what is said to be, `false`.
    pub(super) fn unsay<'rows>(rows: impl Iterator<Item = &'rows mut Value>) {
        for row in rows {
            for word in ["referenced", "referencedBy", "readBy"] {
                Coerce::put(row, word, Value::Null);
            }
        }
    }

    /// The list of a models folder that is not there. That the settings are unread it says too: the System page hears it in this list alone, and a
    /// disk that is not mounted keeps nothing from it.
    pub(super) fn no_folder(&self, models_dir: &Path) -> Value {
        let mut said = json!({"ok": false, "path": models_dir.to_string_lossy(), "error": "models dir not found", "files": []});
        if let Some(unread) = self.app.admin.store().unread() {
            Coerce::put(&mut said, "ownersUnknown", unread.refusal().answer());
        }
        said
    }

    /// The libraries' rows with who names each of their models (`Owners::name_libraries`), out of one reading of the saved cells.
    pub fn name_libraries(&self, libraries: &mut [Value]) {
        let rows = libraries.iter().filter_map(|library| library.get("files").and_then(Value::as_array)).flatten();
        let shelf = Rc::new(self.shelf_of_rows(rows));
        Owners::of(&self.references_over(shelf)).name_libraries(libraries);
    }
}
