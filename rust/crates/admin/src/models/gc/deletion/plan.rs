//! The files selected for a deletion, the assemblies to stop and the subset whose outputs leave their pools.

use super::*;
use crate::models::stores::StoreRegistry;

impl ModelGc<'_> {
    /// Only a saved assembly that goes with these files can leave a pool. A stop alone keeps its output.
    pub(crate) fn deleted_with(&self, body: &Value) -> Result<Vec<String>, AppError> {
        let (plan, picks) = Deletion::planned(self, body)?;
        let found = self.references_over(Rc::clone(&plan.shelf));
        Ok(plan.removed_ids(&found, &picks))
    }
}

impl<'gc> Deletion<'gc> {
    pub(super) fn planned(gc: &'gc ModelGc<'gc>, body: &Value) -> Result<(Self, Vec<Picked>), AppError> {
        let Some(said) = body.get("files").and_then(Value::as_array).filter(|said| !said.is_empty()) else {
            return Err(AppError::new("files must be a non-empty list"));
        };
        let agreed = Agreed::read(body.get("withCells"))?;
        let models_dir = gc.app.models_dir();
        let root = std::fs::canonicalize(&models_dir).unwrap_or(models_dir);
        let picks = Picked::all(gc.app, &root, said)?;
        // A build may read a file of this disk through a link of a library, and a look alone tells the links (#787).
        StoreRegistry::of(gc.app).look_again();
        let shelf = Rc::new(gc.shelf());
        let deletion = Self {
            gc,
            root,
            checked: Rc::clone(&shelf),
            shelf,
            agreed,
            answers: PoolChanges::default(),
            stops: BTreeMap::new(),
            silent: BTreeMap::new(),
            asked: picks.len(),
            deleted: Vec::new(),
            freed: 0,
            kept: Vec::new(),
            cells: Vec::new(),
        };
        Ok((deletion, picks))
    }

    pub(super) fn check(&self, picks: &[Picked]) -> Result<Vec<String>, AppError> {
        let found = self.gc.references_over(Rc::clone(&self.shelf));
        let owners = Owners::of(&found);
        for pick in picks {
            let losing = self.losing(&owners, pick);
            if let Some(against) = self.agreed.against(&losing) {
                return Err(self.agreed.refusal(&pick.rel, &against));
            }
        }
        Ok(self.removed_ids(&found, picks))
    }

    fn removed_ids(&self, found: &References, picks: &[Picked]) -> Vec<String> {
        let gone = Owners::for_good(found);
        picks.iter().flat_map(|pick| self.losing(&gone, pick)).map(|owner| Self::address(&owner).1.to_string()).collect()
    }
}
