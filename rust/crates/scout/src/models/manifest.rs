//! A folder ledger entry covers only the exact members of a completed, reproducible
//! manifest. No recursive deletion: even a new file between checks must survive.
use super::{ModelFetcher, Resolved, Space, recovery::Member};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use wire::Percent;

#[derive(PartialEq)]
pub(super) struct Manifest {
    root: PathBuf,
    marker: Member,
    listing: Value,
    dirs: BTreeSet<PathBuf>,
}

impl Manifest {
    pub(super) fn read(root: &Path, models: &ModelFetcher, disk: &Space) -> Option<(Self, Vec<Member>)> {
        let marker = Member::new(root.join(ModelFetcher::FOLDER_MARK))?;
        if marker.path.metadata().ok()?.len() > 8 << 20 {
            return None;
        }
        let bytes = fs::read(&marker.path).ok()?;
        let listing: Value = serde_json::from_slice(&bytes).ok()?;
        if !listing.get("links")?.as_array()?.is_empty() || super::files::OneSpaceJson::text(&listing).ok()?.as_bytes() != bytes {
            return None;
        }
        let mut expected = BTreeSet::from([marker.path.clone()]);
        let mut members = Vec::new();
        for file in listing.get("files")?.as_array()? {
            let rel = file.get("path")?.as_str()?;
            if !ModelFetcher::finished_name(Path::new(rel)) {
                return None;
            }
            let path = ModelFetcher::inside(root, rel).ok()?;
            if !expected.insert(path.clone())
                || file.get("size")?.as_u64()? != path.symlink_metadata().ok()?.len()
                || Space::same(Some(disk), models.disks.under(&path).as_ref()) != Some(true)
                || models.is_flying(&path)
                || models.is_flying(&path.with_extension("tmp"))
            {
                return None;
            }
            members.push(Member::new(path)?);
        }
        let mut todo = vec![root.to_path_buf()];
        let mut dirs = BTreeSet::new();
        while let Some(dir) = todo.pop() {
            for entry in fs::read_dir(&dir).ok()? {
                let item = entry.ok()?;
                let path = item.path();
                if item.file_type().ok()?.is_dir() {
                    if !expected.iter().any(|name| name.starts_with(&path)) {
                        return None;
                    }
                    dirs.insert(path.clone());
                    todo.push(path);
                } else if !expected.remove(&path) {
                    return None;
                }
            }
        }
        if !expected.is_empty() || members.is_empty() {
            return None;
        }
        Some((Self { root: root.into(), marker, listing, dirs }, members))
    }

    pub(super) fn available(&self, models: &ModelFetcher) -> bool {
        let base = models.cache_dir();
        let Some(raw) = self.root.strip_prefix(base).ok().and_then(Path::to_str) else { return false };
        let Ok(controller) = models.controller(raw) else { return false };
        let url = format!("{controller}/api/models/folder?path={}", Percent::encode_path(raw));
        models
            .http
            .json("GET", &url, &models.token_fields(), &[], Duration::from_secs(5))
            .is_ok_and(|current| current == self.listing)
    }

    pub(super) fn unchanged(&self) -> bool {
        self.marker.unchanged() && self.dirs.iter().all(|dir| dir.symlink_metadata().is_ok_and(|m| m.is_dir()))
    }

    pub(super) fn unlink(&self, members: &[Member], protected: &impl Fn() -> BTreeSet<PathBuf>) -> bool {
        let root = Resolved::of(&self.root);
        let busy = || protected().iter().any(|p| p.starts_with(&root) || root.starts_with(p));
        if busy() || !self.unchanged() || fs::remove_file(&self.marker.path).is_err() {
            return false;
        }
        for member in members {
            if busy() || !member.unchanged() || fs::remove_file(&member.path).is_err() {
                return false;
            }
        }
        for dir in self.dirs.iter().rev() {
            drop(fs::remove_dir(dir));
        }
        fs::remove_dir(&self.root).is_ok()
    }
}
