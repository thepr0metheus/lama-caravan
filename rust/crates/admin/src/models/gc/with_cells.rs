//! Taking the assemblies with the files (issue #271, the owner: «надо позволять удалять. И тогда сборка тоже должна удалиться»): a file a
//! saved assembly names goes only together with every assembly naming it or any part of its model, each stopped on its machine and its
//! record dropped by the one flow of the machine page (`CellOps::slot_delete`). The controller's own launch config ("legacy") is no
//! assembly to delete: a file it names is refused even when the deletion asked for its cells.

use super::*;
use crate::fleet::cell_ops::CellOps;

/// The assemblies one deletion takes with its files: one reading of the saved cells, the ones already taken (an assembly naming two of
/// the picked files goes once), and what went, as the answer names it.
pub struct WithCells<'found> {
    found: &'found References,
    /// The part-group of every named path: a cell naming one part of a split model names the whole model.
    groups: BTreeSet<String>,
    owners: Owners<'found>,
    handled: BTreeSet<String>,
    taken: Vec<Value>,
}

impl<'found> WithCells<'found> {
    /// Of one reading of the saved cells.
    pub fn of(found: &'found References) -> Self {
        Self {
            found,
            groups: found.refs.iter().map(|rel| ModelGc::part_group(rel)).collect(),
            owners: Owners::of(found),
            handled: BTreeSet::new(),
            taken: Vec::new(),
        }
    }

    /// Whether a saved cell names this path, or any part of its model.
    pub fn names(&self, path: &str) -> bool {
        self.found.refs.contains(path) || self.groups.contains(&ModelGc::part_group(path))
    }

    /// Takes every assembly naming `rel` (or its clean spelling `clean`), unless the deletion did not ask for its cells: then the file is
    /// refused as before. The controller's own launch config among the namers refuses the file even when asked — there is no assembly to
    /// delete. An assembly already gone (404) is no failure; one that cannot be deleted keeps the file.
    pub fn take(&mut self, app: &App, rel: &str, clean: &str, with_cells: bool) -> Result<(), AppError> {
        if !with_cells {
            return Err(AppError::with_status(format!("refusing to delete a referenced model: {rel}"), 409));
        }
        // Every assembly naming this file or any part of its model, by the same reading the page names them (`Owners::of_file`).
        let who: BTreeSet<String> = self.owners.of_file(rel).into_iter().chain(self.owners.of_file(clean)).collect();
        let refusal = || {
            AppError::with_status(
                format!("refusing to delete {rel}: the controller's own launch config names it, no assembly to delete"),
                409,
            )
        };
        // Every namer must be an assembly before any goes: the controller's own config ("legacy", no cell id) refuses the whole file.
        let mut cells: Vec<(&str, &str)> = Vec::new();
        for owner in &who {
            let Some((host, cell)) = owner.rsplit_once(':') else { return Err(refusal()) };
            if CellId::read(&json!(cell)).is_none() {
                return Err(refusal());
            }
            cells.push((host, cell));
        }
        for (host, cell) in cells {
            if !self.handled.insert(cell.to_string()) {
                continue;
            }
            match CellOps::of(app).slot_delete(&json!({"cellId": cell})) {
                Ok(_) => self.taken.push(json!({"cellId": cell, "hostId": host})),
                // The record is already gone: the file is free to go.
                Err(error) if error.status == 404 => {}
                Err(error) => {
                    return Err(AppError::with_status(
                        format!("cannot delete assembly {host}:{cell} of {rel}: {}", error.message),
                        error.status,
                    ));
                }
            }
        }
        Ok(())
    }

    /// The assemblies taken, as the answer names them: `cellId` and `hostId` of each.
    pub fn taken(&self) -> &[Value] {
        &self.taken
    }
}
