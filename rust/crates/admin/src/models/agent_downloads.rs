//! An agent's downloads of models into the library (issue #291, docs/agent-access.md «Загрузки моделей»). The agent names a store, a
//! repository and its files; the controller reads the files off the hub's listing, places each by the /hf page's rule
//! (`DownloadFile::library_folder`), hands what is missing to the /hf page's own download (`Downloads::claim`) and what lies there
//! unproven to the /hf page's own check of content. Nothing here guesses: a copy is `present` only by a record of a check that read the
//! hub's sha256 in the file as it is now, a disk that does not answer is no free room, and a job with no author is no agent's.

mod ask;
mod copy;
mod plan;
mod room;
mod view;
mod weights;

pub use ask::{ModelAsk, ModelRefusal};
pub use plan::Plan;
pub use room::Room;
pub use view::DownloadView;
pub use weights::{SetFile, WeightsAsk, WeightsPlan, WeightsSet, WeightsTable};

use super::downloads::{Downloads, Landing};
use super::hf::HubBrowser;
use super::stores::{ModelStore, StoreRegistry};
use crate::app::App;
use copy::{CopyLook, CopyState, Placed};
use rules::Coerce;
use serde_json::{Value, json};

/// The library as an agent's downloads see it.
pub struct ModelShelf<'app> {
    app: &'app App,
}

impl<'app> ModelShelf<'app> {
    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The store a download goes to: one the controller knows, and one the /hf page's download writes to — the controller's models folder,
    /// which on a caravan with a shared library is that library.
    pub fn store(&self, id: &str) -> Result<ModelStore, ModelRefusal> {
        let store = StoreRegistry::of(self.app).stores().into_iter().find(|store| store.id == id).ok_or_else(|| {
            ModelRefusal::new(
                404,
                "not_found",
                format!("the controller has no model store «{id}»: GET /api/model-stores lists them"),
            )
        })?;
        if store.id != StoreRegistry::LOCAL_ID {
            return Err(ModelRefusal::new(
                409,
                "store_not_writable",
                format!(
                    "store «{id}» is a library the controller reads, not one its download writes to: downloads land in store «{}», the controller's models folder",
                    StoreRegistry::LOCAL_ID
                ),
            ));
        }
        Ok(store)
    }

    /// The repository's weight files, as the /hf page lists them, and whether it also holds a checkpoint this download does not take.
    fn weights(&self, repo: &str) -> Result<(Vec<Value>, bool), ModelRefusal> {
        if !HubBrowser::is_repo_id(repo) {
            return Err(ModelRefusal::new(400, "invalid_parameter", "repo must be a repository ID: author/name"));
        }
        let listing = HubBrowser::of(self.app).list_files(repo);
        if !Coerce::truthy(listing.get("ok")) {
            let said = Coerce::text(listing.get("error"));
            return Err(ModelRefusal::new(502, "hub_unavailable", format!("the hub did not list {repo}: {said}")));
        }
        // absent-ok: a repository of no weight file lists none.
        let rows = listing.get("files").and_then(Value::as_array).cloned().unwrap_or_default();
        Ok((rows, listing.get("safetensors").is_some()))
    }

    fn look(&self, repo: &str) -> CopyLook<'app> {
        CopyLook::of(self.app, repo, Downloads::of(self.app).all())
    }

    /// The repository's files for the agent: sizes, the hub's sha256, where each lands, what lies there, and the store's room.
    pub fn files(&self, store_id: &str, repo: &str) -> Result<Value, ModelRefusal> {
        let store = self.store(store_id)?;
        let (rows, checkpoint) = self.weights(repo)?;
        let look = self.look(repo);
        let files: Vec<Value> = rows.into_iter().filter_map(|row| look.placed(row)).map(|placed| placed.said()).collect();
        let room = Room::of(self.app, &store);
        let not_offered = if checkpoint {
            json!([{"what": "checkpoint", "why": "a safetensors checkpoint downloads from the /hf page; an agent's download takes GGUF and Basalt files"}])
        } else {
            json!([])
        };
        Ok(json!({"ok": true, "repo": repo, "store": {"id": store.id, "name": store.name}, "room": room.said(), "files": files,
            "notOffered": not_offered}))
    }

    /// What a download of `ask` would do, refused with its reason where it cannot: a file the listing does not offer, two files of one place, a
    /// place a running job writes another file to, a copy of another size or content, or too little room for what is still missing.
    pub fn plan(&self, ask: &ModelAsk) -> Result<Plan, ModelRefusal> {
        let store = self.store(&ask.store)?;
        let (rows, _) = self.weights(&ask.repo)?;
        let unknown: Vec<&str> = ask
            .paths
            .iter()
            .filter(|path| !rows.iter().any(|row| row["path"].as_str() == Some(path.as_str())))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            let words = format!(
                "{} offers no such model file: {}; model_files lists the files a download takes",
                ask.repo,
                unknown.join(", ")
            );
            return Err(ModelRefusal::new(400, "invalid_parameter", words));
        }
        let look = self.look(&ask.repo);
        let placed: Vec<Placed> = rows
            .into_iter()
            .filter(|row| ask.paths.iter().any(|path| row["path"].as_str() == Some(path.as_str())))
            .filter_map(|row| look.placed(row))
            .collect();
        let landing = Landing::of(placed.iter().map(|placed| placed.file.clone()).collect())
            .map_err(|words| ModelRefusal::new(400, "invalid_parameter", words))?;
        if let Some(taken) = placed.iter().find_map(|placed| look.taken(&placed.file)) {
            return Err(ModelRefusal::new(409, "place_taken", taken.words()));
        }
        let differs: Vec<String> = placed
            .iter()
            .filter(|placed| matches!(placed.copy, CopyState::Differs { .. }))
            .map(|placed| placed.file.dest_path())
            .collect();
        if !differs.is_empty() {
            let words = format!(
                "a file of another size or content already lies at {}: an agent does not write over a copy; the operator replaces it on the /hf page",
                differs.join(", ")
            );
            return Err(ModelRefusal::new(409, "copy_differs", words).with("files", json!(differs)));
        }
        let need: i64 = placed
            .iter()
            .map(|placed| match placed.copy {
                CopyState::Missing { partial } => placed.file.size - partial,
                _ => 0,
            })
            .sum();
        let room = Room::of(self.app, &store);
        room.fits(need)?;
        Ok(Plan::of(self.app, &ask.repo, store, room, (placed, landing)))
    }

    /// The hub's repositories for a query, as the /hf page searches them.
    pub fn search(&self, query: &str, limit: i64) -> Result<Value, ModelRefusal> {
        let found = HubBrowser::of(self.app).search(query, limit);
        if Coerce::truthy(found.get("ok")) {
            return Ok(found);
        }
        let said = Coerce::text(found.get("error"));
        Err(ModelRefusal::new(502, "hub_unavailable", format!("the hub did not search: {said}")))
    }
}
