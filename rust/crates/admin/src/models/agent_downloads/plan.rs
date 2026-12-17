//! A download an agent may start, and its start: what is missing goes to the /hf page's own download, what lies there unproven goes to
//! the /hf page's own check of content, and what is proven or already under way is named, not started again.

use super::super::downloads::{DownloadFile, Downloads};
use super::super::hf::HubBrowser;
use super::super::stores::ModelStore;
use super::super::verify::ModelVerify;
use super::Room;
use super::copy::{CopyState, Placed};
use crate::app::App;
use serde_json::{Map, Value, json};

/// The store, its room, and every file the agent named, placed.
pub struct Plan {
    pub(super) repo: String,
    pub(super) store: ModelStore,
    pub(super) room: Room,
    pub(super) placed: Vec<Placed>,
}

impl Plan {
    fn rows_in(&self, wanted: impl Fn(&CopyState) -> bool) -> Vec<Value> {
        self.placed.iter().filter(|placed| wanted(&placed.copy)).map(|placed| placed.row.clone()).collect()
    }

    /// The check of the files that lie there unproven, as the /hf page starts it; its ID, or none where it could not start.
    fn check(&self, app: &App) -> Option<String> {
        let rows = self.rows_in(|copy| *copy == CopyState::Unverified { provable: true });
        if rows.is_empty() {
            return None;
        }
        let local = HubBrowser::of(app).local_check(&self.repo);
        let none = json!({});
        // absent-ok: a folder with no weight file holds none to check; the start then says so and the files stay unverified.
        let found = local.get("localFiles").unwrap_or(&none);
        ModelVerify::of(app).start(&self.repo, &rows, found, Vec::new()).ok()
    }

    /// Starts what is needed, signed with `author`, and answers what each file is now: a missing file goes to the /hf page's download (a
    /// file a running job of any author fetches stays that job's), a file of the hub's size no check has read goes to the /hf page's
    /// check, and a proven copy starts nothing. A repeat of the same files names the job, the check or the copy.
    pub fn start(self, app: &App, author: Value) -> Value {
        let missing: Vec<DownloadFile> = self
            .placed
            .iter()
            .filter(|placed| matches!(placed.copy, CopyState::Missing { .. }))
            .map(|placed| placed.file.clone())
            .collect();
        let mut signed = Map::new();
        signed.insert("author".to_string(), author);
        signed.insert("storeId".to_string(), json!(self.store.id));
        signed.insert("verifyFiles".to_string(), json!(self.rows_in(|copy| matches!(copy, CopyState::Missing { .. }))));
        let models_dir = app.models_dir().to_string_lossy().into_owned();
        let claim = Downloads::of(app).claim(&self.repo, missing, &models_dir, &app.hf_token(), signed);
        let check = self.check(app);
        let now: Vec<Placed> = self
            .placed
            .into_iter()
            .map(|placed| {
                let place = placed.file.dest_path();
                let copy = match (&placed.copy, &claim.started, &check) {
                    (CopyState::Missing { .. }, started, _) => {
                        let held = claim.held.iter().find(|(path, _)| *path == place).map(|(_, job)| job.clone());
                        // absent-ok: a missing file no other job holds is in the job this request made.
                        let job = held.or_else(|| started.clone()).unwrap_or_default();
                        // absent-ok: a job gone did nothing more.
                        let figure = |key: &str| Downloads::of(app).job(&job).and_then(|row| row.get(key)?.as_i64()).unwrap_or(0);
                        CopyState::Downloading { done: figure("total_bytes_done"), total: figure("total_bytes"), job }
                    }
                    (CopyState::Unverified { provable: true }, _, Some(check)) => CopyState::Checking { job: check.clone() },
                    (copy, _, _) => copy.clone(),
                };
                Placed { copy, ..placed }
            })
            .collect();
        // absent-ok: a request names one file at least, so the least advanced of them is always there.
        let rank = now.iter().map(|placed| placed.copy.rank()).min().unwrap_or(3);
        let files: Vec<Value> = now.iter().map(Placed::said).collect();
        json!({"ok": true, "status": CopyState::status(rank), "started": claim.started.is_some(), "jobId": claim.started,
            "checkId": check, "repo": self.repo, "storeId": self.store.id, "files": files, "room": self.room.said()})
    }
}
