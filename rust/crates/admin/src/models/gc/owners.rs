//! Who names a listed model, `referencedBy` (issue #238): the one reading of the saved cells (`ModelGc::references`), said the same way for a
//! file of this controller's disk (`/api/models/unused`) and for a library's (`/api/model-stores/files`). The models page's question before a
//! rename names by it the assemblies that follow the path, and most models lie in a library.

use super::texts::Sought;
use super::*;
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
}

impl<'found> Owners<'found> {
    /// Of one reading.
    pub fn of(found: &'found References) -> Self {
        Self { found, groups: ModelGc::group_owners(&found.owners) }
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
        let mut who = self.with_others(who, &ways);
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
    pub fn of_folder(&self, rel: &str) -> Vec<String> {
        self.with_others(Vec::new(), &self.found.shelf.ways(rel))
    }

    /// `who`, and every other cell that names something at any of `ways`, the paths one file or folder goes by (`Shelf::ways`): a build may read it
    /// through a link (#768). In a field: what lies there, or a folder around it, which a cell reads whole —
    /// MiniCPM-o's build picks one file of ten, and its start takes their folder (#762). In a text (`BuildTexts`, #758) as much as in a field. A cell
    /// whose start nobody here reads names the folder of a file its texts say (`OwnStart`, #768), the folder a link they say leads to a file in, and where
    /// its model lies at the library's top, every file there.
    fn with_others(&self, mut who: Vec<String>, ways: &[String]) -> Vec<String> {
        let at = |named: &str, rel: &str| StorePath::lies_in(named, rel) || StorePath::lies_in(rel, named);
        let there = |named: &str| ways.iter().any(|rel| at(named, rel));
        for owner in self.found.owners.iter().filter(|(named, _)| there(named)).flat_map(|(_, who)| who) {
            if !who.contains(owner) {
                who.push(owner.clone());
            }
        }
        if ways.iter().any(|rel| !rel.contains('/') && RelPath::ends_as_a_file(rel)) {
            let loose: Vec<String> = self.found.loose.iter().filter(|owner| !who.contains(owner)).cloned().collect();
            who.extend(loose);
        }
        let shelf = &self.found.shelf;
        let sought: Vec<Sought> = ways.iter().map(|way| Sought::of(way)).collect();
        // Few builds ask for them.
        let links = LazyCell::new(|| {
            let links = ways.iter().flat_map(|way| shelf.links_beside(way));
            links.map(|link| Sought::of(&link)).collect::<Vec<_>>()
        });
        for (owner, texts) in &self.found.said {
            let says_a_link = || links.iter().any(|link| texts.name_as_a_file(link, shelf));
            let is_beside = || sought.iter().any(|rel| texts.name_beside(rel, shelf)) || says_a_link();
            let is_needed =
                || sought.iter().any(|rel| texts.hold(rel, shelf)) || self.found.unread.contains(owner) && is_beside();
            if !who.contains(owner) && is_needed() {
                who.push(owner.clone());
            }
        }
        who
    }

    /// Every cell that names something.
    pub fn all(&self) -> BTreeSet<String> {
        self.found.owners.values().flatten().chain(self.found.said.iter().map(|(owner, _)| owner)).cloned().collect()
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
    /// page names before it deletes. By the rule the deletion itself goes by (`losing`), out of one reading of the saved cells.
    pub fn name_copies<'rows>(&self, rows: impl Iterator<Item = &'rows mut Value>) {
        if self.app.admin.store().unread().is_some() {
            return Self::unsay(rows);
        }
        let found = self.references();
        let owners = Owners::of(&found);
        let running = self.running_owners(owners.all());
        for row in rows {
            let by = self.losing(&owners, &Coerce::text(row.get("path")));
            let read_by: Vec<&String> = by.intersection(&running).collect();
            Coerce::put(row, "referencedBy", json!(by));
            Coerce::put(row, "readBy", json!(read_by));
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

    /// The libraries' rows with who names each of their models (`Owners::name_libraries`), out of one reading of the saved cells.
    pub fn name_libraries(&self, libraries: &mut [Value]) {
        let mut found = self.references();
        let files = libraries.iter().filter_map(|library| library.get("files").and_then(Value::as_array)).flatten();
        let shelf = Rc::make_mut(&mut found.shelf);
        files.for_each(|file| shelf.add(&Coerce::text(file.get("path"))));
        Owners::of(&found).name_libraries(libraries);
    }
}
