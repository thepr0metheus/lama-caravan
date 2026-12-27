//! An import of a set of an engine's weights as it stands: each file's place looked at once, the store's room counted, and the start through the /hf
//! page's own download queue, signed with its author, every file held to its source's sum.

use super::super::super::downloads::{DownloadFile, Downloads, Landing, PlaceTaken};
use super::super::super::stores::ModelStore;
use super::super::{ModelRefusal, ModelShelf, Room};
use super::{SetFile, WeightsSet, WeightsTable};
use crate::app::App;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::os::unix::fs::MetadataExt;

/// What lies at one file's place now.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Lies {
    /// A running job of any author has it.
    Held { job: String, done: i64, total: i64 },
    /// Nothing yet; the bytes a partial already holds.
    Missing { partial: i64 },
    /// A file of its source's size: the job reads it against the sum before it counts.
    Unread,
    /// A file of another size: an import never writes over it.
    Differs { size: i64 },
}

impl Lies {
    fn said(&self) -> Value {
        match self {
            Self::Held { job, done, total } => {
                json!({"state": "downloading", "jobId": job, "bytesDone": done, "bytesTotal": total})
            }
            Self::Missing { partial } => json!({"state": "missing", "partialBytes": partial}),
            Self::Unread => json!({"state": "unverified", "provable": true,
                "reason": "a file of its source's size lies there: engine_weights_download reads it against its source's sum before it counts"}),
            Self::Differs { size } => json!({"state": "differs", "size": size,
                "reason": "a file of another size lies there, and an import never writes over it"}),
        }
    }

    /// The look at `file`'s place, with the running jobs `jobs`.
    fn at(app: &App, jobs: &Map<String, Value>, file: &DownloadFile) -> Self {
        let place = file.dest_path();
        if PlaceTaken::look(jobs, Downloads::DIRECT_SOURCE, file).is_some() {
            // Another file is on its way there. What its partial holds is not of this one, and a start is refused with that said.
            return Self::Missing { partial: 0 };
        }
        if let Some((job, row)) = Downloads::holding(jobs, &place) {
            // absent-ok: a job's figures are all set when it is made.
            let figure = |key: &str| Coerce::i64_or_zero(row.get(key));
            return Self::Held { job: job.clone(), done: figure("total_bytes_done"), total: figure("total_bytes") };
        }
        let at = app.models_dir().join(&place);
        match std::fs::metadata(&at) {
            Ok(meta) if meta.is_file() && meta.size() as i64 == file.size => Self::Unread,
            Ok(meta) => Self::Differs { size: meta.size() as i64 },
            Err(_) => {
                let partial = at.with_file_name(format!("{}.part", file.name));
                // absent-ok: no partial holds no byte.
                let held = std::fs::metadata(partial).map_or(0, |meta| meta.size() as i64);
                Self::Missing { partial: held.min(file.size) }
            }
        }
    }
}

/// The engine, the set, the store, its room, and every file of the set at its place.
pub struct WeightsPlan {
    engine: String,
    set: WeightsSet,
    store: ModelStore,
    room: Room,
    placed: Vec<(SetFile, Lies)>,
    landing: Landing,
}

impl WeightsPlan {
    /// The set's files in the store, by `table`, each looked at once with the jobs as they are now; refused where the store is not the
    /// one downloads write to, or the table does not give the set whole and checkable.
    pub fn look(app: &App, store: &str, set: &WeightsSet, table: &WeightsTable) -> Result<Self, ModelRefusal> {
        let store = ModelShelf::of(app).store(store)?;
        let files = table.files(set)?;
        let landing = Landing::of(files.iter().map(|set| set.file.clone()).collect()).map_err(|words| {
            ModelRefusal::new(
                409,
                "cannot_check",
                format!("{}: {words}; nothing of the set is fetched", set.words(table.engine())),
            )
        })?;
        let jobs = Downloads::of(app).all();
        let placed = files
            .into_iter()
            .map(|set| {
                let lies = Lies::at(app, &jobs, &set.file);
                (set, lies)
            })
            .collect();
        Ok(Self { engine: table.engine().to_string(), set: set.clone(), room: Room::of(app, &store), store, placed, landing })
    }

    /// How many files the set has.
    pub fn count(&self) -> usize {
        self.placed.len()
    }

    fn rows(&self) -> Vec<Value> {
        self.placed
            .iter()
            .map(|(set, lies)| {
                let file = &set.file;
                let check = file.sum.as_ref().map(|sum| sum.check.said());
                json!({"dest": file.dest_path(), "url": file.source_url, "size": file.size, "checksum": check, "source": set.source,
                    "copy": lies.said()})
            })
            .collect()
    }

    /// The set's files as engine_weights_files answers them.
    pub fn said(&self) -> Value {
        let bytes: i64 = self.placed.iter().map(|(set, _)| set.file.size).sum();
        json!({"ok": true, "storeId": self.store.id, "set": self.set.said(&self.engine), "files": self.rows(), "bytes": bytes,
            "room": self.room.said()})
    }

    /// What stops a start: a file of another size at its place, or too little room for the bytes still missing.
    pub fn check(&self) -> Result<(), ModelRefusal> {
        let differs: Vec<String> = self
            .placed
            .iter()
            .filter(|(_, lies)| matches!(lies, Lies::Differs { .. }))
            .map(|(set, _)| set.file.dest_path())
            .collect();
        if !differs.is_empty() {
            let words = format!(
                "{}: a file of another size lies at {}, and an import never writes over a file: the operator replaces it on /models",
                self.set.words(&self.engine),
                differs.join(", ")
            );
            return Err(ModelRefusal::new(409, "copy_differs", words).with("files", json!(differs)));
        }
        let need: i64 = self
            .placed
            .iter()
            .filter_map(|(set, lies)| match lies {
                Lies::Missing { partial } => Some(set.file.size - partial),
                _ => None,
            })
            .sum();
        self.room.fits(need)
    }

    /// Starts the set's job, signed with `author`: every file no running job has goes to it, a missing one to be fetched and one that
    /// lies there to be read against its sum. The answer says each file now. Under the agents' rights, so nothing here asks for the settings
    /// (#765): the folder is the store's, read with the plan.
    pub fn start(self, app: &App, author: Value) -> Result<Value, AppError> {
        let held =
            |file: &DownloadFile| self.placed.iter().any(|(set, lies)| set.file == *file && matches!(lies, Lies::Held { .. }));
        let free = self.landing.clone().only(|file| !held(file));
        let mut signed = Map::new();
        signed.insert("author".to_string(), author);
        signed.insert("storeId".to_string(), json!(self.store.id));
        signed.insert("title".to_string(), json!(self.set.words(&self.engine)));
        signed.insert("set".to_string(), self.set.said(&self.engine));
        let claim = Downloads::of(app).claim(Downloads::DIRECT_SOURCE, free, &self.store.path, "", signed)?;
        let placed: Vec<(SetFile, Lies)> = self
            .placed
            .into_iter()
            .map(|(set, lies)| {
                let place = set.file.dest_path();
                let held = claim.held.iter().find(|(path, _)| *path == place).map(|(_, job)| job.clone());
                let lies = match (lies, held.or_else(|| claim.started.clone())) {
                    (Lies::Held { job, done, total }, _) => Lies::Held { job, done, total },
                    (_, Some(job)) => Lies::Held { job, done: 0, total: set.file.size },
                    (lies, None) => lies,
                };
                (set, lies)
            })
            .collect();
        let now = Self { placed, ..self };
        Ok(json!({"ok": true, "status": "downloading", "started": claim.started.is_some(), "jobId": claim.started,
            "storeId": now.store.id, "set": now.set.said(&now.engine), "files": now.rows(), "room": now.room.said()}))
    }
}
