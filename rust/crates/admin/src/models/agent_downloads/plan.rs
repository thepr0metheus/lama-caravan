//! A download an agent may start, and its start: what is missing goes to the /hf page's own download, what lies there unproven goes to
//! the /hf page's own check of content, and what is proven or already under way is named, not started again. A plan is made with no lock
//! held and starts under the agents' rights, where nobody asks for `admin.json` (#765): it carries what the start needs of the settings.

use super::super::downloads::{DownloadFile, Downloads, Landing};
use super::super::hf::HubBrowser;
use super::super::stores::ModelStore;
use super::super::verify::ModelVerify;
use super::Room;
use super::copy::{CopyState, Placed};
use crate::app::App;
use rules::AppError;
use serde_json::{Map, Value, json};

/// The store, its room, every file the agent named, placed, those files as one download, the hub's token, and the repository's files that lie in the
/// library, as a check of content takes them: none unless one of the named files is to be checked.
pub struct Plan {
    repo: String,
    store: ModelStore,
    room: Room,
    placed: Vec<Placed>,
    landing: Landing,
    token: String,
    lying: Value,
}

impl Plan {
    /// The plan of `placed`, whose files are `landing`, made with no lock held.
    pub(super) fn of(app: &App, repo: &str, store: ModelStore, room: Room, (placed, landing): (Vec<Placed>, Landing)) -> Self {
        let mut plan = Self { repo: repo.to_string(), store, room, placed, landing, token: app.hf_token(), lying: json!({}) };
        if !plan.unproven().is_empty() {
            let local = HubBrowser::of(app).local_check(repo);
            // absent-ok: a folder with no weight file holds none to check; the start then says so and the files stay unverified.
            plan.lying = local.get("localFiles").cloned().unwrap_or_else(|| json!({}));
        }
        plan
    }

    fn rows_in(&self, wanted: impl Fn(&CopyState) -> bool) -> Vec<Value> {
        self.placed.iter().filter(|placed| wanted(&placed.copy)).map(|placed| placed.row.clone()).collect()
    }

    /// The files that lie there unproven and can be checked.
    fn unproven(&self) -> Vec<Value> {
        self.rows_in(|copy| *copy == CopyState::Unverified { provable: true })
    }

    /// The check of the files that lie there unproven, as the /hf page starts it; its ID, or none where it could not start.
    fn check(&self, app: &App) -> Option<String> {
        let rows = self.unproven();
        if rows.is_empty() {
            return None;
        }
        let places: Vec<String> = self.placed.iter().map(|placed| placed.file.dest_path()).collect();
        ModelVerify::of(app).start_landed(&self.repo, &rows, &self.lying, &places).ok()
    }

    /// Starts what is needed, signed with `author`, and answers what each file is now: a missing file goes to the /hf page's download (a
    /// file a running job of any author fetches stays that job's), a file of the hub's size no check has read goes to the /hf page's
    /// check, and a proven copy starts nothing. A repeat of the same files names the job, the check or the copy. A place where a running job writes another file
    /// is a refusal, and nothing starts (#793).
    pub fn start(self, app: &App, author: Value) -> Result<Value, AppError> {
        let is_missing = |placed: &Placed| matches!(placed.copy, CopyState::Missing { .. });
        let wanted = |file: &DownloadFile| self.placed.iter().any(|placed| placed.file == *file && is_missing(placed));
        let missing = self.landing.clone().only(wanted);
        let mut signed = Map::new();
        signed.insert("author".to_string(), author);
        signed.insert("storeId".to_string(), json!(self.store.id));
        signed.insert("verifyFiles".to_string(), json!(self.rows_in(|copy| matches!(copy, CopyState::Missing { .. }))));
        let claim = Downloads::of(app).claim(&self.repo, missing, &self.store.path, &self.token, signed)?;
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
        Ok(json!({"ok": true, "status": CopyState::status(rank), "started": claim.started.is_some(), "jobId": claim.started,
            "checkId": check, "repo": self.repo, "storeId": self.store.id, "files": files, "room": self.room.said()}))
    }
}
