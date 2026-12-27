//! Browser uploads into the same model/author/quant tree as hub downloads. Chunks stay hidden until the complete file is committed; a destination is never overwritten.

use crate::app::App;
use net::{Base64Std, Randomness};
use rules::AppError;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// Serialises chunk offsets and final publication, including two browser tabs.
#[derive(Default)]
pub struct ImportMemory {
    lock: Mutex<()>,
}

/// Imports on the controller's model disk; the same destination HF uses.
pub struct ModelImport<'app> {
    app: &'app App,
}

impl<'app> ModelImport<'app> {
    const CHUNK: usize = 4 << 20;
    pub(super) const WORK: &'static str = ".caravan-imports";

    /// Imports in this controller's model store.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Public or private HTTP sources selected by the operator, without embedded credentials or inherited HF authentication.
    pub fn source_url(raw: &str) -> Result<&str, AppError> {
        let address = raw
            .strip_prefix("https://")
            .or_else(|| raw.strip_prefix("http://"))
            .ok_or_else(|| AppError::new("a direct source must use HTTP or HTTPS"))?;
        let authority = address.split('/').next().unwrap_or("");
        if authority.is_empty() || authority.contains('@') || raw.chars().any(char::is_control) {
            return Err(AppError::new("invalid direct source; embedded account credentials are not accepted"));
        }
        Ok(raw)
    }

    /// Start explicit URL sources through the resumable download queue, without a hub credential.
    pub fn start_urls(&self, asked: &Value) -> Result<Value, AppError> {
        use super::downloads::{DownloadFile, Downloads, Landing};
        let folder = Self::folder(asked)?;
        let raw = asked
            .get("files")
            .and_then(Value::as_array)
            .filter(|files| !files.is_empty() && files.len() <= 10000)
            .ok_or_else(|| AppError::new("files is required"))?;
        let mut files = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for row in raw {
            let name =
                Self::component(row.get("name").and_then(Value::as_str).ok_or_else(|| AppError::new("name is required"))?)?;
            let url = Self::source_url(row.get("url").and_then(Value::as_str).ok_or_else(|| AppError::new("url is required"))?)?;
            if !names.insert(name) {
                return Err(AppError::new("duplicate destination file name"));
            }
            files.push(DownloadFile {
                path: name.to_string(),
                name: name.to_string(),
                dest_dir: folder.clone(),
                size: 0,
                source_url: Some(url.to_string()),
                sum: None,
            });
        }
        let files = Landing::of(files).map_err(AppError::new)?;
        let root = self.root()?;
        for file in files.files() {
            let target = Self::inside(&root, &file.dest_path())?;
            if target.exists() {
                return Err(AppError::with_status(format!("file already exists: {}", file.dest_path()), 409));
            }
        }
        let job = Downloads::of(self.app).start(Downloads::DIRECT_SOURCE, files, &root.to_string_lossy(), "")?;
        Ok(json!({"ok": true, "jobId": job, "folder": folder}))
    }

    fn error(error: std::io::Error) -> AppError {
        AppError::with_status(error.to_string(), 500)
    }

    /// Every component is one visible portable name; no path or hidden bookkeeping can be selected as a model.
    pub fn component(raw: &str) -> Result<&str, AppError> {
        if raw.is_empty()
            || raw.len() > 240
            || raw.starts_with(['.', '#', '@'])
            || raw.contains(['/', '\\'])
            || raw.chars().any(char::is_control)
        {
            return Err(AppError::new("model, author, quant and file must each be one visible name without path separators"));
        }
        Ok(raw)
    }

    /// The exact model / author / quant destination, with each component checked.
    pub fn folder(asked: &Value) -> Result<String, AppError> {
        let mut parts = Vec::new();
        for key in ["model", "author", "quant"] {
            let word = asked.get(key).and_then(Value::as_str).ok_or_else(|| AppError::new(format!("{key} is required")))?;
            parts.push(Self::component(word)?);
        }
        Ok(parts.join("/"))
    }

    fn root(&self) -> Result<PathBuf, AppError> {
        let root = self.app.models_dir();
        fs::create_dir_all(&root).map_err(Self::error)?;
        fs::canonicalize(root).map_err(Self::error)
    }

    fn inside(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
        let path = super::walk::Resolved::under(root, relative);
        if !path.starts_with(root) {
            return Err(AppError::new("the import destination leaves the model store"));
        }
        Ok(path)
    }

    fn job(&self, id: &str) -> Result<PathBuf, AppError> {
        if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(AppError::new("invalid import ID"));
        }
        Self::inside(&self.root()?, &format!("{}/{id}", Self::WORK))
    }

    fn read(path: &Path) -> Result<Value, AppError> {
        let data = fs::read(path.join("manifest.json")).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                AppError::with_status("this upload no longer exists", 404)
            } else {
                Self::error(error)
            }
        })?;
        serde_json::from_slice(&data).map_err(|error| AppError::with_status(format!("unreadable import manifest: {error}"), 500))
    }

    fn save(path: &Path, value: &Value) -> Result<(), AppError> {
        let text = serde_json::to_vec(value).map_err(|error| AppError::new(error.to_string()))?;
        fs::write(path.join("manifest.new"), text).map_err(Self::error)?;
        fs::rename(path.join("manifest.new"), path.join("manifest.json")).map_err(Self::error)
    }

    fn offset(path: &Path) -> Result<u64, AppError> {
        match fs::metadata(path) {
            Ok(meta) => Ok(meta.len()),
            // A new staged file has no bytes yet. Other filesystem failures are not drawn as an empty upload.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(error) => Err(Self::error(error)),
        }
    }

    fn publish(root: &Path, ready: &[(PathBuf, PathBuf)]) -> Result<(), AppError> {
        let mut published = Vec::new();
        for (part, target) in ready {
            let result = (|| {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                    if !fs::canonicalize(parent)?.starts_with(root) {
                        return Err(std::io::Error::other("the destination leaves the model store"));
                    }
                }
                if !part.exists() {
                    fs::write(part, [])?;
                }
                fs::hard_link(part, target)
            })();
            if let Err(error) = result {
                for path in published {
                    drop(fs::remove_file(path));
                }
                return Err(Self::error(error));
            }
            published.push(target.clone());
        }
        Ok(())
    }

    /// Begin a batch, with an exact path preview already accepted by the browser. Existing files are refused rather than silently replaced.
    pub fn begin(&self, asked: &Value) -> Result<Value, AppError> {
        let _one = self.app.imports.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = Self::folder(asked)?;
        let root = self.root()?;
        let files = asked
            .get("files")
            .and_then(Value::as_array)
            .filter(|files| !files.is_empty() && files.len() <= 10000)
            .ok_or_else(|| AppError::new("files is required (1..10000 files)"))?;
        let mut rows = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for file in files {
            let name =
                Self::component(file.get("name").and_then(Value::as_str).ok_or_else(|| AppError::new("file name is required"))?)?;
            let size = file.get("size").and_then(Value::as_u64).ok_or_else(|| AppError::new("file size is required"))?;
            let relative = format!("{folder}/{name}");
            if !names.insert(name) || Self::inside(&root, &relative)?.exists() {
                return Err(AppError::with_status(format!("file already exists: {relative}"), 409));
            }
            rows.push(json!({"name": name, "size": size, "path": relative}));
        }
        let random = Randomness::bytes(16).ok_or_else(|| AppError::with_status("cannot create an import ID", 500))?;
        let id: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let path = self.job(&id)?;
        fs::create_dir_all(&path).map_err(Self::error)?;
        Self::save(&path, &json!({"files": rows, "folder": folder}))?;
        Ok(json!({"ok": true, "jobId": id, "folder": folder, "chunkBytes": Self::CHUNK}))
    }

    /// Exact offsets make retries idempotent: the browser asks status after a lost acknowledgement, then continues at the disk's offset.
    pub fn chunk(&self, asked: &Value) -> Result<Value, AppError> {
        let _one = self.app.imports.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let id = asked.get("jobId").and_then(Value::as_str).ok_or_else(|| AppError::new("jobId is required"))?;
        let path = self.job(id)?;
        let manifest = Self::read(&path)?;
        let index = asked.get("index").and_then(Value::as_u64).ok_or_else(|| AppError::new("index is required"))?;
        let row = manifest
            .get("files")
            .and_then(Value::as_array)
            .and_then(|files| files.get(index as usize))
            .ok_or_else(|| AppError::new("unknown import file"))?;
        let size = row.get("size").and_then(Value::as_u64).ok_or_else(|| AppError::new("import file has no size"))?;
        let encoded = asked
            .get("data")
            .and_then(Value::as_str)
            .filter(|data| data.len() <= Self::CHUNK.div_ceil(3) * 4)
            .ok_or_else(|| AppError::new("chunk exceeds 4 MiB"))?;
        let data = Base64Std::decode(encoded).ok_or_else(|| AppError::new("invalid chunk encoding"))?;
        if data.is_empty() || data.len() > Self::CHUNK {
            return Err(AppError::new("chunk must contain 1 byte to 4 MiB"));
        }
        let offset = asked.get("offset").and_then(Value::as_u64).ok_or_else(|| AppError::new("offset is required"))?;
        let target = path.join(format!("{index}.part"));
        let have = Self::offset(&target)?;
        if offset != have || offset.checked_add(data.len() as u64).is_none_or(|end| end > size) {
            return Err(AppError::with_status(format!("import offset changed: disk has {have} bytes"), 409));
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(target)
            .and_then(|mut file| file.write_all(&data))
            .map_err(Self::error)?;
        Ok(json!({"ok": true, "offset": have + data.len() as u64}))
    }

    /// Measured per-file offsets of a staged upload, also after a controller restart.
    pub fn status(&self, id: &str) -> Result<Value, AppError> {
        let path = self.job(id)?;
        let manifest = Self::read(&path)?;
        let rows: Vec<Value> = manifest
            .get("files")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, row)| {
                let bytes = Self::offset(&path.join(format!("{index}.part")))?;
                Ok(json!({"name": row.get("name"), "size": row.get("size"), "offset": bytes}))
            })
            .collect::<Result<Vec<Value>, AppError>>()?;
        Ok(json!({"ok": true, "files": rows, "chunkBytes": Self::CHUNK}))
    }

    /// Validate the whole batch before publishing any file. Hard links publish without ever replacing an existing destination, even in a race with another importer.
    pub fn finish(&self, id: &str) -> Result<Value, AppError> {
        let _one = self.app.imports.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let work = self.job(id)?;
        let manifest = Self::read(&work)?;
        let root = self.root()?;
        let rows = manifest.get("files").and_then(Value::as_array).ok_or_else(|| AppError::new("import has no files"))?;
        let mut ready = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let size = row.get("size").and_then(Value::as_u64).ok_or_else(|| AppError::new("import has no size"))?;
            let part = work.join(format!("{index}.part"));
            let target =
                Self::inside(&root, row.get("path").and_then(Value::as_str).ok_or_else(|| AppError::new("import has no path"))?)?;
            if Self::offset(&part)? != size {
                return Err(AppError::with_status("upload is incomplete", 409));
            }
            if target.exists() {
                return Err(AppError::with_status("the destination already exists", 409));
            }
            ready.push((part, target));
        }
        Self::publish(&root, &ready)?;
        fs::remove_dir_all(work).map_err(Self::error)?;
        Ok(json!({"ok": true, "files": ready.len(), "folder": manifest.get("folder")}))
    }

    /// Remove only this upload's hidden partial files.
    pub fn cancel(&self, id: &str) -> Result<Value, AppError> {
        let _one = self.app.imports.lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = fs::remove_dir_all(self.job(id)?)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(Self::error(error));
        }
        Ok(json!({"ok": true}))
    }
}
