//! The cell servers a command cell runs, fetched from the controller before it starts.
//!
//! Before this, every host obtained those files on its own, and nothing compared the copies: a client that had not pulled in a while quietly ran an old cell server while the board showed it as current. Failure here never
//! blocks a start: an out-of-date cell is worth more than no cell, and every such fallback is logged with the reason, because silence is how the drift lasted that long.

use crate::errors::AppError;
use crate::http_client::HttpClient;
use crate::log::Log;
use net::Sha256;
use rules::Coerce;
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use wire::Percent;

/// One file declared in `adapterAssets.files` on a start request (#719).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterAssetFile {
    /// Flat filename (`[A-Za-z0-9._-]+`, never `.` or `..`).
    pub name: String,
    /// Expected lowercase 64-hex SHA-256 digest.
    pub sha256: String,
    /// Whether the synced file is marked `0755`.
    pub executable: bool,
}

/// Validated `adapterAssets` specification from a controller start payload (#719).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterAssetsSpec {
    /// Engine ID (`E1`, `E34`, …), naming the isolated folder `~/caravan-adapters/<engineId>/`.
    pub engine_id: String,
    /// Adapter revision number to fetch from `/api/cell-assets/engine-id`.
    pub rev: u64,
    /// Complete list of files belonging to this revision.
    pub files: Vec<AdapterAssetFile>,
}

impl AdapterAssetsSpec {
    /// Folder under `$HOME` isolating per-engine-ID adapter files from `$HOME` itself.
    pub const ROOT_DIR: &'static str = "caravan-adapters";
    /// Maximum number of files in one adapter revision.
    pub const MAX_FILES: usize = 16;
    /// Maximum size of a single adapter file (256 KiB).
    pub const MAX_FILE_BYTES: usize = 256 * 1024;
    /// Maximum combined size of one adapter revision (1 MiB).
    pub const MAX_TOTAL_BYTES: usize = 1024 * 1024;

    /// Validate a flat adapter filename (`[A-Za-z0-9._-]+`, never `.` or `..`).
    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= 128
            && name != "."
            && name != ".."
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    }

    /// Validate an engine ID (`E` followed by positive ASCII digits).
    pub fn valid_engine_id(id: &str) -> bool {
        id.strip_prefix('E')
            .is_some_and(|digits| !digits.is_empty() && !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit()))
    }

    /// Validate a 64-char lowercase hex SHA-256 digest.
    pub fn valid_sha256(hex: &str) -> bool {
        hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    }

    /// Parse and strictly validate `payload.adapterAssets`; `Ok(None)` when absent or null.
    pub fn parse(raw: Option<&Value>) -> Result<Option<Self>, AppError> {
        let Some(said) = raw.filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let obj = said.as_object().ok_or_else(|| AppError::new("adapterAssets must be an object"))?;
        let engine_id = obj
            .get("engineId")
            .and_then(Value::as_str)
            .filter(|id| Self::valid_engine_id(id))
            .ok_or_else(|| AppError::new("adapterAssets.engineId is invalid"))?;
        let rev = obj
            .get("rev")
            .and_then(Value::as_u64)
            .filter(|r| *r >= 1)
            .ok_or_else(|| AppError::new("adapterAssets.rev must be a positive integer"))?;
        let raw_files = obj
            .get("files")
            .and_then(Value::as_array)
            .filter(|list| !list.is_empty() && list.len() <= Self::MAX_FILES)
            .ok_or_else(|| AppError::new("adapterAssets.files must list 1 to 16 files"))?;
        let mut files = Vec::with_capacity(raw_files.len());
        let mut seen = HashSet::new();
        for item in raw_files {
            let file_obj = item.as_object().ok_or_else(|| AppError::new("adapterAssets.files entry must be an object"))?;
            let name = file_obj
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| Self::valid_name(n))
                .ok_or_else(|| AppError::new("adapterAssets file has an invalid flat name"))?;
            if !seen.insert(name.to_string()) {
                return Err(AppError::new(format!("adapterAssets has duplicate file {name:?}")));
            }
            let sha256 = file_obj
                .get("sha256")
                .and_then(Value::as_str)
                .filter(|h| Self::valid_sha256(h))
                .ok_or_else(|| AppError::new(format!("adapterAssets file {name:?} has an invalid sha256")))?;
            let executable = file_obj.get("executable").and_then(Value::as_bool).unwrap_or(false); // absent-ok: non-executable by default
            files.push(AdapterAssetFile { name: name.to_string(), sha256: sha256.to_string(), executable });
        }
        Ok(Some(Self { engine_id: engine_id.to_string(), rev, files }))
    }
}

/// One sync.
pub struct CellAssets<'a> {
    /// The controller's address.
    pub controller: String,
    /// The fields its requests carry.
    pub fields: Vec<(&'static str, String)>,
    /// Where the files go.
    pub home: PathBuf,
    /// How to ask.
    pub http: &'a HttpClient,
}

impl CellAssets<'_> {
    const TIMEOUT: Duration = Duration::from_secs(10);
    /// Launcher stem, the runner the controller's manifest uses: a LAST RESORT, only when the manifest does not say. A hardcoded copy once bit us: `transcribe` shipped on the controller and was never added here, and the client ran
    /// whatever a human had once copied in, for four days, with a green board.
    const LAUNCHER_RUNNER: [(&'static str, &'static str); 4] =
        [("moonshine", "moonshine"), ("whisper", "whisper"), ("tts", "custom"), ("transcribe", "transcribe")];

    /// `run_<stem>.sh` as a command line names it: the stem, "" when it names no launcher of ours.
    pub fn launcher_stem(command: &str) -> String {
        let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
        let mut searched = 0;
        while let Some(found) = command.get(searched..).and_then(|rest| rest.find("run_")) {
            let at = searched + found;
            searched = at + 4;
            // absent-ok: the search stands at a letter's start, so both halves read.
            let (before, tail) = command.split_at(at);
            if before.chars().next_back().is_some_and(is_word) {
                continue;
            }
            // absent-ok: `run_` was found here.
            let rest = tail.strip_prefix("run_").unwrap_or_default();
            let length = rest
                .find(|letter: char| !(letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_'))
                .unwrap_or(rest.len());
            let (stem, after) = rest.split_at(length);
            let ends = after.strip_prefix(".sh").is_some_and(|past| !past.chars().next().is_some_and(is_word));
            if !stem.is_empty() && ends {
                return stem.to_string();
            }
        }
        String::new()
    }

    /// Which runner owns `run_<stem>.sh`, according to the controller itself.
    fn runner_from_manifest(stem: &str, manifest: &Value) -> Option<String> {
        let launcher = format!("run_{stem}.sh");
        let runners = manifest.get("runners")?.as_object()?;
        runners
            .iter()
            .find(|(_, names)| {
                names.as_array().is_some_and(|names| names.iter().any(|name| name.as_str() == Some(launcher.as_str())))
            })
            .map(|(runner, _)| runner.clone())
    }

    fn digest(path: &Path) -> String {
        // absent-ok: a file that does not read has no digest, and is fetched.
        fs::read(path).map_or_else(|_| String::new(), |bytes| Sha256::of(&bytes))
    }

    /// Brings `$HOME`'s copies of this command's cell files up to the controller's: `{name: "current"|"updated"|"kept: <why>"}`. Never fails.
    pub fn sync(&self, command: &str) -> Map<String, Value> {
        let mut out = Map::new();
        let stem = Self::launcher_stem(command);
        if stem.is_empty() {
            return out;
        }
        let base = self.controller.trim_end_matches('/');
        if base.is_empty() {
            Log::line("[llama-node] cell-assets: no controllerUrl — keeping local copies");
            return out;
        }
        let manifest = match self.http.json("GET", &format!("{base}/api/cell-assets"), &self.fields, &[], Self::TIMEOUT) {
            Ok(manifest) => manifest,
            Err(error) => {
                Log::line(&format!("[llama-node] cell-assets: manifest unavailable ({error}) — keeping local copies"));
                return out;
            }
        };
        // The controller is the side that gains runners: asked first, before the table above.
        let by_table = || Self::LAUNCHER_RUNNER.iter().find(|(said, _)| *said == stem).map(|(_, runner)| (*runner).to_string());
        let Some(runner) = Self::runner_from_manifest(&stem, &manifest).or_else(by_table) else {
            Log::line(&format!(
                "[llama-node] cell-assets: run_{stem}.sh belongs to no runner the controller publishes — keeping local copies (upgrade the controller, or this cell runs whatever is already in $HOME)"
            ));
            return out;
        };
        let wanted = manifest.get("runners").and_then(|runners| runners.get(&runner)).and_then(Value::as_array).cloned();
        for name in wanted.into_iter().flatten().filter_map(|name| name.as_str().map(str::to_string)) {
            let said = manifest.get("assets").and_then(|assets| assets.get(&name));
            let word = self.brought(base, &name, said);
            out.insert(name, Value::String(word));
        }
        out
    }

    fn brought(&self, base: &str, name: &str, said: Option<&Value>) -> String {
        let want = said
            .and_then(|said| said.get("sha256"))
            .filter(|hash| Coerce::truthy(Some(*hash)))
            .map_or_else(String::new, |hash| Coerce::text(Some(hash)));
        let target = self.home.join(name);
        if !want.is_empty() && Self::digest(&target) == want {
            return "current".to_string();
        }
        match self.fetched(base, name, &want, said, &target) {
            Ok(word) => word,
            Err(error) => {
                Log::line(&format!("[llama-node] cell-assets: {name} not fetched ({error}) — keeping local copy"));
                format!("kept: {error}")
            }
        }
    }

    fn fetched(&self, base: &str, name: &str, want: &str, said: Option<&Value>, target: &Path) -> Result<String, String> {
        const MOST: u64 = 256 << 20;
        let url = format!("{base}/api/cell-assets/file?name={}", Percent::encode_path(name));
        let answer = self.http.ask("GET", &url, &self.fields, &[], Self::TIMEOUT).map_err(|error| error.to_string())?;
        let payload = answer.text(MOST).map_err(|error| error.to_string())?;
        if !want.is_empty() && Sha256::of(&payload) != want {
            // A truncated body would otherwise overwrite a working launcher with rubbish.
            Log::line(&format!("[llama-node] cell-assets: {name} arrived with the wrong hash — keeping local copy"));
            return Ok("kept: hash mismatch".to_string());
        }
        let temporary = target.with_file_name(format!("{name}.new"));
        fs::write(&temporary, payload).map_err(|error| error.to_string())?;
        if name.ends_with(".sh") || said.is_some_and(|said| Coerce::truthy(said.get("executable"))) {
            fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755)).map_err(|error| error.to_string())?;
        }
        // Atomic: never a half-written launcher.
        fs::rename(&temporary, target).map_err(|error| error.to_string())?;
        Log::line(&format!("[llama-node] cell-assets: {name} updated from controller"));
        Ok("updated".to_string())
    }

    /// Synchronize an engine ID's adapter files into isolated `<home>/caravan-adapters/<engineId>/` (#719).
    /// Fails hard on any download error, size violation, or SHA-256 mismatch — never silently falls back.
    pub fn sync_adapter(&self, spec: &AdapterAssetsSpec) -> Result<PathBuf, AppError> {
        let base = self.controller.trim_end_matches('/');
        if base.is_empty() {
            return Err(AppError::new("adapter sync failed: controllerUrl is not configured"));
        }
        let dir = self.home.join(AdapterAssetsSpec::ROOT_DIR).join(&spec.engine_id);
        fs::create_dir_all(&dir).map_err(|err| AppError::new(format!("adapter dir {}: {err}", dir.display())))?;
        let mut total_bytes: usize = 0;
        let mut keep = HashSet::with_capacity(spec.files.len());
        for file in &spec.files {
            keep.insert(file.name.as_str());
            let size = self.sync_adapter_file(base, &dir, spec, file)?;
            total_bytes = total_bytes.saturating_add(size);
            if total_bytes > AdapterAssetsSpec::MAX_TOTAL_BYTES {
                return Err(AppError::new("adapter sync failed: revision exceeds 1 MiB limit"));
            }
        }
        Self::remove_stale_adapter_files(&dir, &keep)?;
        Ok(dir)
    }

    fn sync_adapter_file(
        &self,
        base: &str,
        dir: &Path,
        spec: &AdapterAssetsSpec,
        file: &AdapterAssetFile,
    ) -> Result<usize, AppError> {
        let target = dir.join(&file.name);
        if let Ok(existing) = fs::read(&target)
            && Sha256::of(&existing) == file.sha256
        {
            let mode = if file.executable { 0o755 } else { 0o644 };
            fs::set_permissions(&target, fs::Permissions::from_mode(mode))
                .map_err(|err| AppError::new(format!("adapter chmod {}: {err}", file.name)))?;
            return Ok(existing.len());
        }
        let url = format!(
            "{base}/api/cell-assets/engine-id?id={}&rev={}&name={}",
            Percent::encode_path(&spec.engine_id),
            spec.rev,
            Percent::encode_path(&file.name)
        );
        let answer = self
            .http
            .ask("GET", &url, &self.fields, &[], Self::TIMEOUT)
            .map_err(|err| AppError::new(format!("adapter fetch {} failed: {err}", file.name)))?;
        let payload = answer
            .text((AdapterAssetsSpec::MAX_FILE_BYTES + 1) as u64)
            .map_err(|err| AppError::new(format!("adapter read {} failed: {err}", file.name)))?;
        if payload.len() > AdapterAssetsSpec::MAX_FILE_BYTES {
            return Err(AppError::new(format!("adapter file {} exceeds 256 KiB limit", file.name)));
        }
        let got = Sha256::of(&payload);
        if got != file.sha256 {
            return Err(AppError::new(format!("adapter file {} hash mismatch: expected {}, got {got}", file.name, file.sha256)));
        }
        let temporary = dir.join(format!("{}.new", file.name));
        fs::write(&temporary, &payload).map_err(|err| AppError::new(format!("adapter write {}: {err}", file.name)))?;
        let mode = if file.executable { 0o755 } else { 0o644 };
        fs::set_permissions(&temporary, fs::Permissions::from_mode(mode))
            .map_err(|err| AppError::new(format!("adapter chmod {}: {err}", file.name)))?;
        fs::rename(&temporary, &target).map_err(|err| AppError::new(format!("adapter commit {}: {err}", file.name)))?;
        Log::line(&format!("[llama-node] adapter-assets: {}/v{}/{} updated", spec.engine_id, spec.rev, file.name));
        Ok(payload.len())
    }

    fn remove_stale_adapter_files(dir: &Path, keep: &HashSet<&str>) -> Result<(), AppError> {
        let entries = fs::read_dir(dir).map_err(|err| AppError::new(format!("adapter dir scan: {err}")))?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let keep_it = name.to_str().is_some_and(|s| keep.contains(s));
            if !keep_it {
                let path = entry.path();
                if path.is_dir() {
                    drop(fs::remove_dir_all(&path));
                } else {
                    drop(fs::remove_file(&path));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launcher_is_found_by_its_whole_name() {
        assert_eq!(CellAssets::launcher_stem("bash $HOME/run_moonshine.sh \"$PORT\" en"), "moonshine");
        assert_eq!(CellAssets::launcher_stem("python3 ~/run_tts_2.sh"), "tts_2");
        assert_eq!(CellAssets::launcher_stem("xrun_whisper.sh"), "");
        assert_eq!(CellAssets::launcher_stem("run_whisper.shell"), "");
        assert_eq!(CellAssets::launcher_stem("run_Upper.sh run_b.sh"), "b");
        assert_eq!(CellAssets::launcher_stem("python3 server.py"), "");
    }

    #[test]
    fn the_manifest_is_asked_before_the_table() {
        let manifest = serde_json::json!({"runners": {"strata": ["run_strata.sh", "other.py"], "x": []}});
        assert_eq!(CellAssets::runner_from_manifest("strata", &manifest).as_deref(), Some("strata"));
        assert_eq!(CellAssets::runner_from_manifest("whisper", &manifest), None);
    }
}
