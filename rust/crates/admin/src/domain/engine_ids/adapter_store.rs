//! Content-addressed storage for engine ID adapter files (`<data_dir>/engine-id-adapters/<sha256>`, issue #719).
//!
//! File bytes never live inside `admin.json`; every write goes through a temporary file in the same directory and an atomic
//! `rename`, and every read verifies the SHA-256 digest before returning bytes to a route or scout.

use super::adapter::AdapterFile;
use net::Sha256;
use rules::AppError;
use std::fs;
use std::path::{Path, PathBuf};

/// Content-addressed blob store on the controller's data disk.
pub struct AdapterStore {
    root: PathBuf,
}

impl AdapterStore {
    /// Directory name under `data_dir`.
    pub const DIR: &'static str = "engine-id-adapters";

    /// Store located at `<data_dir>/engine-id-adapters`.
    pub fn of(data_dir: &Path) -> Self {
        Self { root: data_dir.join(Self::DIR) }
    }

    /// Path of the directory holding adapter blobs.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Store `bytes` atomically under their SHA-256 digest and return the lowercase hex digest.
    pub fn put(&self, bytes: &[u8]) -> Result<String, AppError> {
        if bytes.len() > AdapterFile::MAX_BYTES {
            return Err(AppError::new(format!("adapter file exceeds {} bytes", AdapterFile::MAX_BYTES)));
        }
        let sha = Sha256::of(bytes);
        if !AdapterFile::valid_sha256(&sha) {
            return Err(AppError::with_status("internal sha256 formatting error", 500));
        }
        fs::create_dir_all(&self.root)
            .map_err(|err| AppError::with_status(format!("cannot create adapter store: {err}"), 500))?;
        let target = self.root.join(&sha);
        if target.exists()
            && let Ok(existing) = fs::read(&target)
            && Sha256::of(&existing) == sha
        {
            return Ok(sha);
        }
        let pid = std::process::id();
        let tmp = self.root.join(format!("{sha}.{pid}.tmp"));
        fs::write(&tmp, bytes).map_err(|err| AppError::with_status(format!("cannot write adapter blob: {err}"), 500))?;
        fs::rename(&tmp, &target).map_err(|err| {
            drop(fs::remove_file(&tmp));
            AppError::with_status(format!("cannot commit adapter blob: {err}"), 500)
        })?;
        Ok(sha)
    }

    /// Read and integrity-check the blob identified by `sha256`.
    pub fn read(&self, sha256: &str) -> Result<Vec<u8>, AppError> {
        if !AdapterFile::valid_sha256(sha256) {
            return Err(AppError::new("invalid adapter file digest"));
        }
        let path = self.root.join(sha256);
        let bytes = fs::read(&path).map_err(|err| {
            let status = if err.kind() == std::io::ErrorKind::NotFound { 404 } else { 500 };
            AppError::with_status(format!("adapter blob {sha256} unavailable: {err}"), status)
        })?;
        if Sha256::of(&bytes) != sha256 {
            return Err(AppError::with_status(format!("adapter blob {sha256} failed integrity check"), 500));
        }
        Ok(bytes)
    }
}
