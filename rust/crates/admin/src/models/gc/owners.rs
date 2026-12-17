//! Who names a listed model, `referencedBy` (issue #238): the one reading of the saved cells (`ModelGc::references`), said the same way for a
//! file of this controller's disk (`/api/models/unused`) and for a library's (`/api/model-stores/files`). The models page's question before a
//! rename names by it the assemblies that follow the path, and most models lie in a library.

use super::*;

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
    pub fn of_file(&self, rel: &str) -> Vec<String> {
        // absent-ok: a file no saved cell names, nor any part of its model, has nobody naming it.
        self.groups.get(&ModelGc::part_group(rel)).cloned().unwrap_or_default()
    }

    /// Whether a saved cell names this very path.
    pub fn named(&self, rel: &str) -> bool {
        self.found.refs.contains(rel)
    }

    /// Who names the model folder `rel` (a checkpoint, a hub's cache): the cells that name the folder itself.
    pub fn of_folder(&self, rel: &str) -> Vec<String> {
        // absent-ok: a folder no saved cell names has nobody naming it.
        self.found.owners.get(rel).cloned().unwrap_or_default()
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
    /// The libraries' rows with who names each of their models (`Owners::name_libraries`), out of one reading of the saved cells.
    pub fn name_libraries(&self, libraries: &mut [Value]) {
        let found = self.references();
        Owners::of(&found).name_libraries(libraries);
    }
}
