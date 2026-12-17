//! Automatic eviction needs two witnesses. The local inode must still be the finished download,
//! and the controller must still serve the very same source. A legacy path alone proves neither.
use super::{CacheKeeper, ModelFetcher, Resolved, Space};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use wire::Percent;

impl ModelFetcher {
    const RECEIPTS: &'static str = "modelDownloadSources";

    pub(super) fn identity(path: &Path) -> Option<Value> {
        Self::stamp(&path.symlink_metadata().ok()?)
    }

    pub(super) fn stamp(m: &fs::Metadata) -> Option<Value> {
        (m.is_file() && m.nlink() == 1 && m.len() > 0)
            .then(|| json!([m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec(), m.mtime(), m.mtime_nsec()]))
    }

    pub(super) fn remember_source(&self, path: &Path, source: Option<String>) {
        let Some(key) = path.to_str() else { return };
        let proof = source.zip(Self::identity(path));
        if proof.is_none() && !self.state.read(|doc| doc.get(Self::RECEIPTS).and_then(|map| map.get(key)).is_some()) {
            return;
        }
        self.state.change(|doc| {
            if let Some(map) = doc.entry(Self::RECEIPTS).or_insert_with(|| json!({})).as_object_mut() {
                match proof {
                    Some((version, local)) => {
                        map.insert(key.to_string(), json!({"source":version,"local":local}));
                    }
                    None => {
                        map.remove(key);
                    }
                }
            }
        });
    }

    pub(super) fn finished_name(rel: &Path) -> bool {
        rel.components().all(|part| {
            let std::path::Component::Normal(name) = part else { return false };
            let name = name.to_string_lossy();
            !name.starts_with('.') && !name.ends_with(".tmp") && !name.ends_with(".part")
        })
    }

    fn probe(&self, path: &Path) -> Option<(String, String)> {
        let local = Self::identity(path)?;
        let raw = path.strip_prefix(self.cache_dir()).ok()?.to_str()?;
        let url = format!("{}/api/models/download?path={}", self.controller(raw).ok()?, Percent::encode_path(raw));
        let mut fields = self.token_fields();
        fields.push(("Range", "bytes=0-0".to_string()));
        let mut answer = self.http.ask("GET", &url, &fields, &[], Duration::from_secs(5)).ok()?;
        let version = answer.head.headers.get("X-Caravan-Source")?;
        let size = path.metadata().ok()?.len();
        if answer.head.status != 206
            || version.is_empty()
            || answer.head.headers.get("Content-Range")? != format!("bytes 0-0/{size}")
        {
            return None;
        }
        std::io::Read::read_exact(&mut answer.body, &mut [0]).ok()?;
        (Self::identity(path)? == local).then_some((url, version))
    }
}

#[derive(PartialEq)]
pub(super) struct Member {
    pub(super) path: PathBuf,
    pub(super) local: Value,
    source: Option<(String, String)>,
}

impl Member {
    pub(super) fn new(path: PathBuf) -> Option<Self> {
        Some(Self { local: ModelFetcher::identity(&path)?, path, source: None })
    }

    fn prove(&mut self, models: &std::sync::Arc<ModelFetcher>, until: f64) -> Result<bool, String> {
        let Some(key) = self.path.to_str() else { return Ok(false) };
        let receipt = models.state.read(|doc| doc.get(ModelFetcher::RECEIPTS)?.get(key).cloned());
        if receipt.as_ref().is_some_and(|r| r.get("local") != Some(&self.local)) {
            return Ok(false);
        }
        let Some((url, version)) = models.probe(&self.path) else { return Ok(false) };
        if let Some(record) = receipt {
            if record.get("source").and_then(Value::as_str) != Some(version.as_str()) {
                return Ok(false);
            }
        } else {
            let check = super::comparison::Comparison::new(
                models.clone(),
                self.path.clone(),
                self.local.clone(),
                url.clone(),
                version.clone(),
            );
            if !check.verified(until)? || models.probe(&self.path) != Some((url.clone(), version.clone())) {
                return Ok(false);
            }
        }
        self.source = Some((url, version));
        Ok(true)
    }

    pub(super) fn unchanged(&self) -> bool {
        ModelFetcher::identity(&self.path).as_ref() == Some(&self.local)
    }
}

pub(super) struct Candidate<'a> {
    pub(super) shelf: &'a CacheKeeper,
    pub(super) path: PathBuf,
    pub(super) bytes: u64,
    pub(super) last: Option<i64>,
    members: Vec<Member>,
    folder: Option<super::manifest::Manifest>,
}

impl<'a> Candidate<'a> {
    pub(super) fn inspect(
        shelf: &'a CacheKeeper,
        path: PathBuf,
        disk: &Space,
        protected: &BTreeSet<PathBuf>,
        runs: &BTreeMap<PathBuf, i64>,
    ) -> Option<Self> {
        let models = &shelf.models;
        let root = models.cache_dir();
        let rel = path.strip_prefix(&root).ok()?;
        if !ModelFetcher::finished_name(rel)
            || Resolved::of(&root).join(rel) != fs::canonicalize(&path).ok()?
            || !models.downloaded.has(&path)
            || models.is_flying(&path)
            || models.is_flying(&path.with_extension("tmp"))
            || Space::same(Some(disk), models.disks.under(&path).as_ref()) != Some(true)
            || models.relocation.is_moving()
        {
            return None;
        }
        let resolved = Resolved::of(&path);
        if protected.iter().any(|other| resolved.starts_with(other) || other.starts_with(&resolved)) {
            return None;
        }
        let meta = path.symlink_metadata().ok()?;
        let (members, folder) = if meta.is_dir() {
            let (folder, members) = super::manifest::Manifest::read(&path, models, disk)?;
            (members, Some(folder))
        } else {
            (vec![Member::new(path.clone())?], None)
        };
        let bytes = members.iter().try_fold(0u64, |sum, member| {
            sum.checked_add(models.disks.allocation_bytes(&member.path, &member.path.symlink_metadata().ok()?))
        })?;
        if bytes == 0 {
            return None;
        }
        let last = runs.get(&resolved).copied();
        Some(Self { shelf, path, bytes, last, members, folder })
    }

    pub(super) fn prove(&mut self, until: f64) -> Result<bool, String> {
        if self.folder.as_ref().is_some_and(|folder| !folder.available(&self.shelf.models)) {
            return Ok(false);
        }
        for member in &mut self.members {
            if self.shelf.models.clock.monotonic() >= until {
                return Err("model comparison in progress, check again".into());
            }
            if !member.prove(&self.shelf.models, until)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn still_safe(&self, disk: &Space, protected: &BTreeSet<PathBuf>) -> bool {
        let models = &self.shelf.models;
        let resolved = Resolved::of(&self.path);
        !protected.iter().any(|other| resolved.starts_with(other) || other.starts_with(&resolved))
            && !models.is_flying(&self.path.with_extension("tmp"))
            && models.downloaded.has(&self.path)
            && Space::same(Some(disk), models.disks.under(&self.path).as_ref()) == Some(true)
            && !models.relocation.is_moving()
            && self.folder.as_ref().is_none_or(|folder| folder.unchanged())
            && self.members.iter().all(|member| member.unchanged())
    }

    pub(super) fn available(&self, until: f64) -> Result<bool, String> {
        let models = &self.shelf.models;
        if self.folder.as_ref().is_some_and(|folder| !folder.available(models)) {
            return Ok(false);
        }
        for member in &self.members {
            if models.clock.monotonic() >= until {
                return Err("model comparison timed out, check again".into());
            }
            if member.source.is_none() || models.probe(&member.path) != member.source {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn remove(
        &self,
        disk: &Space,
        protected: &impl Fn() -> BTreeSet<PathBuf>,
        still_needed: impl Fn() -> Result<bool, String>,
    ) -> Result<bool, String> {
        let runs = self.shelf.last_runs(&self.shelf.uses.entries());
        let Some(now) = Self::inspect(self.shelf, self.path.clone(), disk, &protected(), &runs) else {
            return Ok(false);
        };
        if now.last != self.last || now.bytes != self.bytes || now.folder != self.folder {
            return Ok(false);
        }
        let models = &self.shelf.models;
        if !self.still_safe(disk, &protected()) || !still_needed()? || !self.still_safe(disk, &protected()) {
            return Ok(false);
        }
        if let Some(folder) = &self.folder {
            if !folder.unlink(&self.members, &protected) {
                // After a partial unlink the ledger must never authorise a later recursive replacement.
                if !self.path.join(ModelFetcher::FOLDER_MARK).is_file() {
                    models.downloaded.forget(&self.path);
                    self.shelf.forget_figures();
                }
                return Ok(false);
            }
        } else if fs::remove_file(&self.path).is_err() {
            return Ok(false);
        }
        models.downloaded.forget(&self.path);
        models.remember_source(&self.path, None);
        self.shelf.forget_figures();
        Ok(true)
    }
}
