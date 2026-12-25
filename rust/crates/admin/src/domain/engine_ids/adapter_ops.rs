//! Adapter revision operations on an engine ID: save new revision, review (with strict agent self-review ban), revert to an older
//! revision, and read one file's bytes (`POST /api/engine-ids/adapter/{save,review,revert}`, `GET /api/engine-ids/adapter/file`).

use super::adapter::{AdapterFile, AdapterReview, AdapterRevision, EngineIdAdapter};
use super::adapter_store::AdapterStore;
use super::{EngineIdRow, EngineIds, RowKey};
use crate::domain::author::Author;
use crate::domain::engine_choices::EnginePins;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

struct StagedFile {
    name: String,
    bytes: Vec<u8>,
    executable: bool,
}

impl EngineIds {
    /// Save a new unreviewed adapter revision (`POST /api/engine-ids/adapter/save`).
    pub fn adapter_save(
        doc: &mut Document,
        registry: &RunnerRegistry,
        store: &AdapterStore,
        body: &Value,
        author: &Author<'_>,
        now: i64,
    ) -> Result<Value, AppError> {
        let number = Self::required_number(body)?;
        let staged = Self::parse_adapter_files(body)?;
        let mut state = Self::state(doc, registry)?;
        let row = Self::row_mut(&mut state.ids, &number)?;
        RowKey::check(row, body, false)?;
        let launch =
            row.launch.as_mut().ok_or_else(|| AppError::with_status(format!("engine id {number} has no custom launch"), 409))?;
        let mut files = Vec::with_capacity(staged.len());
        for item in staged {
            let sha256 = store.put(&item.bytes)?;
            files.push(AdapterFile { name: item.name, sha256, size: item.bytes.len() as u64, executable: item.executable });
        }
        let adapter = launch.adapter.get_or_insert_with(|| EngineIdAdapter { current: 0, revisions: Vec::new() });
        let next_rev = adapter.revisions.iter().map(|r| r.rev).max().unwrap_or(0).max(adapter.current) + 1; // absent-ok: first revision is 1
        adapter.revisions.push(AdapterRevision {
            rev: next_rev,
            created_at: now,
            created_by: author.json(),
            review: None,
            files,
        });
        adapter.current = next_rev;
        Self::trim_revisions(adapter);
        let saved = row.clone();
        doc.insert(Self::KEY.to_string(), state.value());
        Self::with_saved_row(doc, registry, &saved)
    }

    /// Mark the active adapter revision reviewed (`POST /api/engine-ids/adapter/review`, #714): `{number, rowId, rev, files}`, the
    /// revision the reviewer read and its files by name and SHA-256. One write checks the three: the row of that number is the making
    /// the reviewer read (`rowId`), `rev` is the active revision, and its files are exactly `files`. Anything else answers 409 and
    /// marks nothing, so the start stays closed. An agent never marks a revision it saved: the author checked is the active
    /// revision's, after a revert too.
    pub fn adapter_review(
        doc: &mut Document,
        registry: &RunnerRegistry,
        body: &Value,
        reviewer: &Author<'_>,
        now: i64,
    ) -> Result<Value, AppError> {
        let number = Self::required_number(body)?;
        let target_rev = Self::required_rev(body)?;
        let read = Self::files_read(body)?;
        let mut state = Self::state(doc, registry)?;
        let row = Self::row_mut(&mut state.ids, &number)?;
        RowKey::check(row, body, true)?;
        let adapter = row
            .launch
            .as_mut()
            .and_then(|launch| launch.adapter.as_mut())
            .ok_or_else(|| AppError::with_status(format!("engine id {number} has no adapter"), 404))?;
        let changed = |why: String| AppError::with_status(format!("{why}: the adapter changed, ask for a new review text"), 409);
        if target_rev != adapter.current {
            return Err(changed(format!("v{target_rev} is not the active revision of {number} (v{})", adapter.current)));
        }
        let revision = adapter
            .revisions
            .iter_mut()
            .find(|r| r.rev == target_rev)
            .ok_or_else(|| AppError::with_status(format!("adapter revision v{target_rev} not found on {number}"), 404))?;
        let kept: BTreeMap<&str, &str> = revision.files.iter().map(|file| (file.name.as_str(), file.sha256.as_str())).collect();
        if kept != read.iter().map(|(name, sha)| (name.as_str(), sha.as_str())).collect() {
            return Err(changed(format!("the files of v{target_rev} on {number} are not the ones read")));
        }
        if let Author::Agent { id, .. } = reviewer
            && revision.created_agent_id() == Some(*id)
        {
            return Err(AppError::with_status(
                "self-review is forbidden: another agent or an operator must review this adapter revision",
                403,
            ));
        }
        revision.review = Some(AdapterReview { reviewed_at: now, reviewed_by: reviewer.json() });
        let saved = row.clone();
        doc.insert(Self::KEY.to_string(), state.value());
        Self::with_saved_row(doc, registry, &saved)
    }

    /// The files a review mark says it read: `[{name, sha256}]`, by name.
    fn files_read(body: &Value) -> Result<BTreeMap<String, String>, AppError> {
        let said = match body.get("files") {
            None | Some(Value::Null) => return Err(AppError::new("files is required: the name and sha256 of each file read")),
            Some(Value::Array(list)) if !list.is_empty() && list.len() <= AdapterRevision::MAX_FILES => list,
            Some(_) => {
                return Err(AppError::new(format!("files is a list of 1 to {} files read", AdapterRevision::MAX_FILES)));
            }
        };
        let mut read = BTreeMap::new();
        for file in said {
            let name = file.get("name").and_then(Value::as_str).filter(|name| AdapterFile::valid_name(name));
            let sha = file
                .get("sha256")
                .and_then(Value::as_str)
                .filter(|sha| sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()));
            let (Some(name), Some(sha)) = (name, sha) else {
                return Err(AppError::new("each of files is {name, sha256}: a file's name and its SHA-256 in hex"));
            };
            if read.insert(name.to_string(), sha.to_ascii_lowercase()).is_some() {
                return Err(AppError::new(format!("files names {name} twice")));
            }
        }
        Ok(read)
    }

    /// Switch the active revision back to an existing retained revision (`POST /api/engine-ids/adapter/revert`).
    pub fn adapter_revert(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let number = Self::required_number(body)?;
        let rev = Self::required_rev(body)?;
        let mut state = Self::state(doc, registry)?;
        let row = Self::row_mut(&mut state.ids, &number)?;
        RowKey::check(row, body, false)?;
        let adapter = row
            .launch
            .as_mut()
            .and_then(|launch| launch.adapter.as_mut())
            .ok_or_else(|| AppError::with_status(format!("engine id {number} has no adapter"), 404))?;
        if !adapter.revisions.iter().any(|r| r.rev == rev) {
            return Err(AppError::with_status(format!("adapter revision v{rev} not found on {number}"), 404));
        }
        adapter.current = rev;
        let saved = row.clone();
        doc.insert(Self::KEY.to_string(), state.value());
        Self::with_saved_row(doc, registry, &saved)
    }

    /// Read one adapter file's metadata and verified bytes (`GET /api/engine-ids/adapter/file` and `/api/cell-assets/engine-id`).
    pub fn adapter_file(
        doc: &Document,
        registry: &RunnerRegistry,
        store: &AdapterStore,
        number: &str,
        rev: Option<u64>,
        name: &str,
    ) -> Result<(u64, AdapterFile, Vec<u8>), AppError> {
        if !AdapterFile::valid_name(name) {
            return Err(AppError::new(format!("invalid adapter file name {name:?}")));
        }
        let row =
            Self::find(doc, registry, number)?.ok_or_else(|| AppError::with_status(format!("no engine id {number}"), 404))?;
        let adapter = row
            .launch
            .as_ref()
            .and_then(|launch| launch.adapter.as_ref())
            .ok_or_else(|| AppError::with_status(format!("engine id {number} has no adapter"), 404))?;
        let target_rev = rev.unwrap_or(adapter.current); // absent-ok: file read defaults to active revision
        let revision = adapter
            .revision(target_rev)
            .ok_or_else(|| AppError::with_status(format!("adapter revision v{target_rev} not found on {number}"), 404))?;
        let file = revision
            .file(name)
            .ok_or_else(|| AppError::with_status(format!("adapter file {name:?} not found in v{target_rev}"), 404))?;
        let bytes = store.read(&file.sha256)?;
        Ok((target_rev, file.clone(), bytes))
    }

    fn required_number(body: &Value) -> Result<String, AppError> {
        body.get("number")
            .and_then(Value::as_str)
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .ok_or_else(|| AppError::new("number is required"))
    }

    fn required_rev(body: &Value) -> Result<u64, AppError> {
        match body.get("rev") {
            None | Some(Value::Null) => Err(AppError::new("rev is required")),
            Some(v) => v.as_u64().filter(|r| *r >= 1).ok_or_else(|| AppError::new("rev must be a positive integer")),
        }
    }

    fn row_mut<'a>(ids: &'a mut [EngineIdRow], number: &str) -> Result<&'a mut EngineIdRow, AppError> {
        ids.iter_mut().find(|r| r.number == number).ok_or_else(|| AppError::with_status(format!("no engine id {number}"), 404))
    }

    fn parse_adapter_files(body: &Value) -> Result<Vec<StagedFile>, AppError> {
        let raw = body.get("files").and_then(Value::as_array).ok_or_else(|| AppError::new("files must be a list"))?;
        if raw.is_empty() || raw.len() > AdapterRevision::MAX_FILES {
            return Err(AppError::new(format!("adapter must have 1 to {} files", AdapterRevision::MAX_FILES)));
        }
        let mut out = Vec::with_capacity(raw.len());
        let mut seen = HashSet::new();
        let mut total: usize = 0;
        for item in raw {
            let obj = item.as_object().ok_or_else(|| AppError::new("each adapter file must be an object"))?;
            let name = obj.get("name").and_then(Value::as_str).ok_or_else(|| AppError::new("adapter file name must be text"))?;
            if !AdapterFile::valid_name(name) {
                return Err(AppError::new(format!("invalid adapter file name {name:?}: use only [A-Za-z0-9._-]+")));
            }
            if !seen.insert(name.to_string()) {
                return Err(AppError::new(format!("duplicate adapter file {name:?}")));
            }
            let content = obj
                .get("content")
                .and_then(Value::as_str)
                .ok_or_else(|| AppError::new(format!("adapter file {name:?} content must be text")))?;
            let bytes = content.as_bytes().to_vec();
            if bytes.len() > AdapterFile::MAX_BYTES {
                return Err(AppError::new(format!(
                    "adapter file {name:?} is {} bytes, limit is {} bytes",
                    bytes.len(),
                    AdapterFile::MAX_BYTES
                )));
            }
            total = total.saturating_add(bytes.len());
            if total > AdapterRevision::MAX_TOTAL_BYTES {
                return Err(AppError::new(format!(
                    "adapter revision total size exceeds {} bytes",
                    AdapterRevision::MAX_TOTAL_BYTES
                )));
            }
            let executable = match obj.get("executable") {
                None | Some(Value::Null) => name.ends_with(".sh"),
                Some(Value::Bool(flag)) => *flag,
                Some(_) => return Err(AppError::new(format!("adapter file {name:?} executable must be a boolean"))),
            };
            out.push(StagedFile { name: name.to_string(), bytes, executable });
        }
        Ok(out)
    }

    fn trim_revisions(adapter: &mut EngineIdAdapter) {
        adapter.revisions.sort_by_key(|r| r.rev);
        while adapter.revisions.len() > EngineIdAdapter::MAX_REVISIONS {
            if let Some(pos) = adapter.revisions.iter().position(|r| r.rev != adapter.current) {
                adapter.revisions.remove(pos);
            } else {
                break;
            }
        }
    }

    pub(super) fn with_saved_row(doc: &Document, registry: &RunnerRegistry, saved: &EngineIdRow) -> Result<Value, AppError> {
        let mut out = Self::list(doc, registry)?;
        let pins = EnginePins::of(doc, registry)?;
        Coerce::put(&mut out, "engineId", Self::describe_row(doc, &pins, saved));
        Ok(out)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
