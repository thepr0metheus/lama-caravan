//! A rename inside one store (issue #216): the path changes in one `rename(2)` on the store's own disk, and what names it follows
//! (`MoveFollow`). No copy, no proof and no wait for a share's cache: not a byte of the file is written. A restart that finds the path
//! already changed does the following again, which finds nothing left to change where it was done.

use super::*;
use crate::models::moves::follow::MoveFollow;
use crate::models::walk::Walker;
use rules::StorePath;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

impl<'app> Mover<'app> {
    /// Renames one item and closes it: done, or skipped with the reason, the source left where it was.
    pub(super) fn rename(&self, item: usize) -> Result<(), Stop> {
        let Some((from, to)) = self.locked().items.get(item).map(|row| (row.key.clone(), row.to.clone())) else {
            return Ok(());
        };
        let (root, _) = self.roots();
        if !self.retrying(item, Self::stores_here)? {
            return Ok(());
        }
        self.check_cancel()?;
        let (old, new) = (root.join(&from), root.join(&to));
        let there = |path: &Path| path.symlink_metadata().is_ok();
        match (there(&old), there(&new)) {
            (false, false) => {
                self.close(item, "skipped", "local-gone", "");
                return Ok(());
            }
            (true, true) => {
                self.close(item, "skipped", "name-taken", &to);
                return Ok(());
            }
            (true, false) => {
                // Asked again just before the path changes: a cell may have started since the plan, or taken the path into its own words.
                let kind = Coerce::text(self.locked().source.get("kind"));
                if let Some(refused) = MoveFollow::of(self.app).held(&kind, &from, &to, &self.around(&root, &from)) {
                    self.close(item, "skipped", &refused.code, &refused.cells.join(", "));
                    return Ok(());
                }
                if !self.renamed(item, &old, &new)? {
                    return Ok(());
                }
            }
            // Renamed before a restart: the path has changed, so what follows it is done again — whoever reads — and finds what was done.
            (false, true) => {}
        }
        self.follow(&from, &to);
        if let Some(parent) = old.parent() {
            self.prune_dirs(parent, &root);
        }
        self.close(item, "done", "", "");
        Ok(())
    }

    /// The models that lie at `from`, and all that lies beside it, as the disk says it now: a listing says the models alone, and a build may take more than them
    /// from beside its own (#768).
    fn around(&self, root: &Path, from: &str) -> Vec<String> {
        let formats = self.app.runners.weight_formats();
        let Some(folder) = root.join(from).parent().map(Path::to_path_buf) else { return Vec::new() };
        let there = Walker::files(&folder).into_iter().filter_map(|(path, _)| Walker::relative(&path, root));
        there.filter(|rel| !StorePath::lies_in(rel, from) || formats.walked(rel)).collect()
    }

    /// The one rename, the folders on the way made first; `false` when the item closed instead. Another disk inside the store is no rename:
    /// the path stays, and the item says why.
    fn renamed(&self, item: usize, old: &Path, new: &Path) -> Result<bool, Stop> {
        if old.is_symlink() {
            self.close(item, "skipped", "link", &old.display().to_string());
            return Ok(false);
        }
        loop {
            let done = new.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::rename(old, new));
            match done {
                Ok(()) => return Ok(true),
                Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                    self.close(item, "skipped", "cross-device", &error.to_string());
                    return Ok(false);
                }
                Err(error) => {
                    if !self.trouble(item, &error)? {
                        return Ok(false);
                    }
                }
            }
        }
    }

    /// What follows the new path, written down with the job.
    fn follow(&self, from: &str, to: &str) {
        let (store, kind) = {
            let job = self.locked();
            (Coerce::text(job.source.get("id")), Coerce::text(job.source.get("kind")))
        };
        let followed = MoveFollow::of(self.app).all(&store, &kind, from, to);
        self.edit(|job| job.followed = followed);
    }
}
