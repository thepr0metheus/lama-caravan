//! Versioned adapter metadata attached to an engine ID's custom launch (`engineIds.ids[*].launch.adapter`, issue #719).
//!
//! Each adapter keeps up to 10 immutable revisions of flat files (`[A-Za-z0-9._-]+`, ≤ 16 files, ≤ 256 KiB per file, ≤ 1 MiB
//! per revision). Only digests and metadata live in `admin.json`; the bytes live in `AdapterStore`.

use serde_json::{Map, Value, json};
use std::collections::HashSet;

/// One file inside an adapter revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterFile {
    /// Flat filename (`[A-Za-z0-9._-]+`, never `.` or `..`).
    pub name: String,
    /// Lowercase 64-hex SHA-256 of the file's bytes in `AdapterStore`.
    pub sha256: String,
    /// File size in bytes.
    pub size: u64,
    /// Whether the scout marks the synced file `0755`.
    pub executable: bool,
}

impl AdapterFile {
    /// Longest allowed adapter file name.
    pub const NAME_MAX: usize = 128;
    /// Maximum size of one adapter file (256 KiB).
    pub const MAX_BYTES: usize = 256 * 1024;

    /// Whether `name` is a strictly flat filename safe for isolated adapter directories.
    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name.len() <= Self::NAME_MAX
            && name != "."
            && name != ".."
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    }

    /// The language a file named `name` is written in, by the end of the name. `None` where the end says none: nobody guesses.
    pub fn language(name: &str) -> Option<&'static str> {
        const ENDS: [(&str, &str); 9] = [
            ("py", "python"),
            ("sh", "shell"),
            ("bash", "shell"),
            ("js", "javascript"),
            ("rb", "ruby"),
            ("json", "json"),
            ("toml", "toml"),
            ("yaml", "yaml"),
            ("yml", "yaml"),
        ];
        let (_, end) = name.rsplit_once('.')?;
        ENDS.iter().find(|(said, _)| *said == end).map(|(_, language)| *language)
    }

    /// Whether `hex` is a 64-character lowercase SHA-256 digest.
    pub fn valid_sha256(hex: &str) -> bool {
        hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    }

    /// Stored JSON representation.
    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "sha256": self.sha256,
            "size": self.size,
            "executable": self.executable,
        })
    }

    pub(super) fn read_stored(raw: &Value) -> Result<Self, String> {
        let obj = raw.as_object().ok_or_else(|| "adapter file is not an object".to_string())?;
        let name = obj.get("name").and_then(Value::as_str).ok_or_else(|| "adapter file has no name".to_string())?;
        if !Self::valid_name(name) {
            return Err(format!("bad adapter file name {name:?}"));
        }
        let sha256 = obj.get("sha256").and_then(Value::as_str).ok_or_else(|| format!("{name}: missing sha256"))?;
        if !Self::valid_sha256(sha256) {
            return Err(format!("{name}: bad sha256"));
        }
        let size = obj.get("size").and_then(Value::as_u64).ok_or_else(|| format!("{name}: bad size"))?;
        if size > Self::MAX_BYTES as u64 {
            return Err(format!("{name}: size exceeds limit"));
        }
        let executable = obj.get("executable").and_then(Value::as_bool).ok_or_else(|| format!("{name}: bad executable flag"))?;
        Ok(Self { name: name.to_string(), sha256: sha256.to_string(), size, executable })
    }
}

/// Review stamp on one adapter revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterReview {
    /// Whole-second UNIX timestamp when reviewed.
    pub reviewed_at: i64,
    /// Structured author (`Author::json()`).
    pub reviewed_by: Value,
}

impl AdapterReview {
    /// Stored JSON representation.
    pub fn json(&self) -> Value {
        json!({
            "reviewedAt": self.reviewed_at,
            "reviewedBy": self.reviewed_by,
        })
    }

    pub(super) fn read_stored(raw: &Value) -> Result<Self, String> {
        let obj = raw.as_object().ok_or_else(|| "review is not an object".to_string())?;
        let reviewed_at = obj.get("reviewedAt").and_then(Value::as_i64).ok_or_else(|| "bad reviewedAt".to_string())?;
        let reviewed_by = obj.get("reviewedBy").filter(|v| !v.is_null()).ok_or_else(|| "missing reviewedBy".to_string())?;
        Ok(Self { reviewed_at, reviewed_by: reviewed_by.clone() })
    }
}

/// One immutable snapshot of an engine ID's adapter files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterRevision {
    /// Monotonically increasing revision number (`1`, `2`, …).
    pub rev: u64,
    /// Whole-second UNIX timestamp when saved.
    pub created_at: i64,
    /// Structured author (`Author::json()`).
    pub created_by: Value,
    /// Review approval, required before starting a cell with this revision.
    pub review: Option<AdapterReview>,
    /// Files belonging to this revision.
    pub files: Vec<AdapterFile>,
}

impl AdapterRevision {
    /// Maximum number of files in one revision.
    pub const MAX_FILES: usize = 16;
    /// Maximum combined size of all files in one revision (1 MiB).
    pub const MAX_TOTAL_BYTES: usize = 1024 * 1024;

    /// Stored JSON representation.
    pub fn json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("rev".to_string(), json!(self.rev));
        obj.insert("createdAt".to_string(), json!(self.created_at));
        obj.insert("createdBy".to_string(), self.created_by.clone());
        obj.insert("review".to_string(), self.review.as_ref().map_or(Value::Null, AdapterReview::json));
        obj.insert("files".to_string(), json!(self.files.iter().map(AdapterFile::json).collect::<Vec<_>>()));
        Value::Object(obj)
    }

    /// Public API summary without author names in table rows.
    pub fn view_json(&self) -> Value {
        json!({
            "rev": self.rev,
            "createdAt": self.created_at,
            "reviewed": self.review.is_some(),
            "reviewedAt": self.review.as_ref().map(|r| r.reviewed_at),
            "files": self.files.iter().map(AdapterFile::json).collect::<Vec<_>>(),
        })
    }

    /// Find one file by exact flat name.
    pub fn file(&self, name: &str) -> Option<&AdapterFile> {
        self.files.iter().find(|f| f.name == name)
    }

    /// Agent ID that created this revision, if created by an agent account.
    pub fn created_agent_id(&self) -> Option<&str> {
        let obj = self.created_by.as_object()?;
        (obj.get("kind").and_then(Value::as_str) == Some("agent")).then(|| obj.get("agentId").and_then(Value::as_str)).flatten()
    }

    pub(super) fn read_stored(raw: &Value) -> Result<Self, String> {
        let obj = raw.as_object().ok_or_else(|| "adapter revision is not an object".to_string())?;
        let rev = obj.get("rev").and_then(Value::as_u64).filter(|r| *r >= 1).ok_or_else(|| "bad adapter rev".to_string())?;
        let created_at = obj.get("createdAt").and_then(Value::as_i64).ok_or_else(|| format!("rev {rev}: bad createdAt"))?;
        let created_by = obj.get("createdBy").filter(|v| !v.is_null()).ok_or_else(|| format!("rev {rev}: missing createdBy"))?;
        let review = match obj.get("review") {
            None | Some(Value::Null) => None,
            Some(said) => Some(AdapterReview::read_stored(said).map_err(|why| format!("rev {rev}: {why}"))?),
        };
        let raw_files = obj.get("files").and_then(Value::as_array).ok_or_else(|| format!("rev {rev}: files is not a list"))?;
        if raw_files.is_empty() || raw_files.len() > Self::MAX_FILES {
            return Err(format!("rev {rev}: file count must be 1..={}", Self::MAX_FILES));
        }
        let mut files = Vec::with_capacity(raw_files.len());
        let mut seen = HashSet::new();
        let mut total: u64 = 0;
        for entry in raw_files {
            let file = AdapterFile::read_stored(entry).map_err(|why| format!("rev {rev}: {why}"))?;
            if !seen.insert(file.name.clone()) {
                return Err(format!("rev {rev}: duplicate file {:?}", file.name));
            }
            total = total.saturating_add(file.size);
            files.push(file);
        }
        if total > Self::MAX_TOTAL_BYTES as u64 {
            return Err(format!("rev {rev}: total size exceeds limit"));
        }
        Ok(Self { rev, created_at, created_by: created_by.clone(), review, files })
    }
}

/// Versioned adapter attached to an engine ID's custom launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineIdAdapter {
    /// Active revision number used on cell start.
    pub current: u64,
    /// Up to 10 retained revisions in ascending `rev` order.
    pub revisions: Vec<AdapterRevision>,
}

impl EngineIdAdapter {
    /// Maximum number of revisions retained per engine ID.
    pub const MAX_REVISIONS: usize = 10;

    /// Active revision matching `current`.
    pub fn active(&self) -> Option<&AdapterRevision> {
        self.revisions.iter().find(|r| r.rev == self.current)
    }

    /// Whether the active revision has been reviewed and is ready to launch.
    pub fn ready(&self) -> bool {
        self.active().is_some_and(|r| r.review.is_some())
    }

    /// Find revision `rev`.
    pub fn revision(&self, rev: u64) -> Option<&AdapterRevision> {
        self.revisions.iter().find(|r| r.rev == rev)
    }

    /// Stored JSON representation.
    pub fn json(&self) -> Value {
        json!({
            "current": self.current,
            "revisions": self.revisions.iter().map(AdapterRevision::json).collect::<Vec<_>>(),
        })
    }

    /// Public API summary for `GET /api/engine-ids` and `GET /api/agent/engine-ids`.
    pub fn view_json(&self) -> Value {
        let active = self.active();
        let reviewed_at = active.and_then(|r| r.review.as_ref()).map(|rev| rev.reviewed_at);
        let files: Vec<Value> = active.map_or_else(Vec::new, |r| r.files.iter().map(AdapterFile::json).collect());
        let revisions: Vec<Value> = self.revisions.iter().map(AdapterRevision::view_json).collect();
        json!({
            "current": self.current,
            "ready": self.ready(),
            "reviewedAt": reviewed_at,
            "files": files,
            "revisions": revisions,
        })
    }

    pub(super) fn read_stored(raw: &Value) -> Result<Self, String> {
        let obj = raw.as_object().ok_or_else(|| "adapter is not an object".to_string())?;
        let current =
            obj.get("current").and_then(Value::as_u64).filter(|r| *r >= 1).ok_or_else(|| "bad adapter current".to_string())?;
        let list = obj.get("revisions").and_then(Value::as_array).ok_or_else(|| "adapter revisions is not a list".to_string())?;
        if list.is_empty() || list.len() > Self::MAX_REVISIONS {
            return Err(format!("adapter revisions must have 1..={} entries", Self::MAX_REVISIONS));
        }
        let mut revisions = Vec::with_capacity(list.len());
        let mut seen = HashSet::new();
        for item in list {
            let rev = AdapterRevision::read_stored(item)?;
            if !seen.insert(rev.rev) {
                return Err(format!("duplicate adapter rev {}", rev.rev));
            }
            revisions.push(rev);
        }
        if !revisions.iter().any(|r| r.rev == current) {
            return Err(format!("adapter current rev {current} not found in revisions"));
        }
        revisions.sort_by_key(|r| r.rev);
        Ok(Self { current, revisions })
    }
}
