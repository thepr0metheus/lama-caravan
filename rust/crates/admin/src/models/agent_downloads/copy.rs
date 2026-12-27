//! What lies at a file's place in the library, told by what the controller knows and not by a guess. A file counts as a copy of the hub's
//! file only by a record of the check of content (`CopyProofs`) that read the hub's sha256 in it as it is now; a file of the right size
//! alone may be a download cut short and renamed, a copy written over, or one put there by hand.

use super::super::downloads::{DownloadFile, Downloads, PlaceTaken};
use super::super::hf::Namesakes;
use super::super::verify::{CopyProofs, ModelVerify};
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::os::unix::fs::MetadataExt;

/// What lies at one file's place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CopyState {
    /// A check read the hub's sha256 in the file as it is now.
    Present,
    /// A file of another size, or one a check read another sha256 in: an agent does not write over it.
    Differs { size: i64, sha256: Option<String> },
    /// A file of the hub's size no check has read as it is now. `provable`: the hub gives a sha256 to check it against.
    Unverified { provable: bool },
    /// A check of the repository runs.
    Checking { job: String },
    /// A running job fetches it.
    Downloading { job: String, done: i64, total: i64 },
    /// Nothing yet; the bytes a partial already holds.
    Missing { partial: i64 },
}

impl CopyState {
    fn said(&self) -> Value {
        match self {
            Self::Present => json!({"state": "present"}),
            Self::Differs { size, sha256 } => json!({"state": "differs", "size": size, "sha256": sha256}),
            Self::Unverified { provable: true } => json!({"state": "unverified", "provable": true,
                "reason": "no check has read this file as it is now: model_download checks it against the hub's sha256"}),
            Self::Unverified { provable: false } => json!({"state": "unverified", "provable": false,
                "reason": "the hub gives no sha256 for this file: the controller cannot prove the copy"}),
            Self::Checking { job } => json!({"state": "checking", "checkId": job}),
            Self::Downloading { job, done, total } => {
                json!({"state": "downloading", "jobId": job, "bytesDone": done, "bytesTotal": total})
            }
            Self::Missing { partial } => json!({"state": "missing", "partialBytes": partial}),
        }
    }

    /// How far from a proven copy: a download's answer says the least advanced of its files.
    pub(super) fn rank(&self) -> u8 {
        match self {
            Self::Downloading { .. } | Self::Missing { .. } => 0,
            Self::Checking { .. } => 1,
            Self::Unverified { .. } | Self::Differs { .. } => 2,
            Self::Present => 3,
        }
    }

    /// The word of the rank, for a download's `status`.
    pub(super) fn status(rank: u8) -> &'static str {
        match rank {
            0 => "downloading",
            1 => "checking",
            2 => "unverified",
            _ => "present",
        }
    }
}

/// One weight file of the repository, where it lands and what lies there.
pub(super) struct Placed {
    pub(super) row: Value,
    pub(super) file: DownloadFile,
    pub(super) copy: CopyState,
}

impl Placed {
    /// The file as the answers name it: a proven model file names its `modelId`, the ID a draft takes.
    pub(super) fn said(&self) -> Value {
        let row = &self.row;
        let mut out = json!({"path": row["path"], "name": row["name"], "kind": row["kind"], "quant": row["quant"],
            "size": self.file.size, "sha256": CopyLook::hub_sha256(row), "dest": self.file.dest_path(), "copy": self.copy.said()});
        let model = (self.copy == CopyState::Present && row["kind"] == "model").then(|| self.file.dest_path());
        Coerce::put(&mut out, "modelId", json!(model));
        out
    }
}

/// A look at the library's places of one repository: the running jobs and the repository's running check, read once.
pub(super) struct CopyLook<'app> {
    app: &'app App,
    repo: String,
    jobs: Map<String, Value>,
    checking: Option<String>,
}

impl<'app> CopyLook<'app> {
    /// The look, with the jobs as they are now.
    pub(super) fn of(app: &'app App, repo: &str, jobs: Map<String, Value>) -> Self {
        let check = ModelVerify::of(app).status("", repo);
        let checking = check
            .get("job")
            .filter(|job| job.is_object() && !Coerce::truthy(job.get("done")))
            .map(|job| Coerce::text(job.get("id")));
        Self { app, repo: repo.to_string(), jobs, checking }
    }

    /// The library's folder of a row of the hub's listing.
    pub(super) fn folder(repo: &str, row: &Value) -> String {
        DownloadFile::library_folder(repo, &Coerce::text(row.get(Namesakes::FIELD)), &Coerce::text(row.get("quant")))
    }

    /// The sha256 the hub's listing gives a file; none where it gives none.
    pub(super) fn hub_sha256(row: &Value) -> Option<String> {
        Some(Coerce::text(row.get("oid"))).filter(|oid| oid.len() == 64)
    }

    /// A row of the hub's listing at its place in the library, and what lies there now; none for a name that would leave its folder.
    pub(super) fn placed(&self, row: Value) -> Option<Placed> {
        let file = DownloadFile {
            source_url: None,
            path: Coerce::text(row.get("path")),
            name: Coerce::text(row.get("name")),
            dest_dir: Self::folder(&self.repo, &row),
            // absent-ok: a size the hub did not say is no promise; such a file is never a copy.
            size: Coerce::whole(row.get("size")),
            sum: None,
        };
        if !file.lands_inside() {
            return None;
        }
        let copy = self.copy(&row, &file);
        Some(Placed { row, file, copy })
    }

    /// The other file a running job writes to the place of `file`, as a refusal.
    pub(super) fn taken(&self, file: &DownloadFile) -> Option<PlaceTaken> {
        PlaceTaken::look(&self.jobs, &self.repo, file)
    }

    fn copy(&self, row: &Value, file: &DownloadFile) -> CopyState {
        let rel = file.dest_path();
        if self.taken(file).is_some() {
            // Another file is on its way there (#793). What its partial holds is not of this one, and a start is refused with that said.
            return CopyState::Missing { partial: 0 };
        }
        if let Some((id, job)) = Downloads::holding(&self.jobs, &rel) {
            // absent-ok: a job's figures are all set when it is made.
            let figure = |key: &str| Coerce::i64_or_zero(job.get(key));
            return CopyState::Downloading { job: id.clone(), done: figure("total_bytes_done"), total: figure("total_bytes") };
        }
        let place = self.app.models_dir().join(&rel);
        let Ok(meta) = std::fs::metadata(&place) else {
            let partial = place.with_file_name(format!("{}.part", file.name));
            // absent-ok: no partial holds no byte.
            let held = std::fs::metadata(partial).map_or(0, |meta| meta.size() as i64);
            return CopyState::Missing { partial: held.min(file.size) };
        };
        let size = meta.size() as i64;
        if !meta.is_file() || file.size <= 0 || size != file.size {
            return CopyState::Differs { size, sha256: None };
        }
        match (CopyProofs::of(self.app).read(&rel), Self::hub_sha256(row)) {
            (_, None) => CopyState::Unverified { provable: false },
            (Some(read), Some(hub)) if read == hub => CopyState::Present,
            (Some(read), Some(_)) => CopyState::Differs { size, sha256: Some(read) },
            (None, Some(_)) => {
                self.checking.clone().map_or(CopyState::Unverified { provable: true }, |job| CopyState::Checking { job })
            }
        }
    }
}
