//! What follows a path that changed inside a store (issue #216): whatever named the old path names the new one. The saved cells name their
//! files by it (`ModelGc::rename_references`), a library's header memory keeps its readings by it (`LibraryMeta::follow`), the board lets go
//! of its memory of how the store looked so the next listing is a look (`StoreRegistry::forget`, issue #240), and every machine
//! keeps its copies of a model under it — the model cache and the SSD cache alike (`ModelCache::rename_copies`, by `rules::StorePath`). A
//! rename that left any of them would have a stopped cell start from a file that is not there, read a header again over the network, or copy
//! a model a machine already holds once more while its old copy lies orphaned on the fast disk.

use crate::app::App;
use crate::fleet::model_cache::ModelCache;
use crate::models::gc::ModelGc;
use crate::models::stores::{StoreRefused, StoreRegistry};
use serde_json::{Value, json};

/// The view.
pub struct MoveFollow<'app> {
    app: &'app App,
}

impl<'app> MoveFollow<'app> {
    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Why what lies at `from` does not go to `to` now, for the cells that name it — asked by the plan, and again by the mover just before the
    /// path changes. A rename waits for no cell that reads something there (`in-use`), and one that names it in a text, or finds it by the start
    /// line of its engine, would keep the old path (`own-words`, #758, #762; `files`: what a listing knows to lie there).
    pub fn held(&self, from: &str, to: &str, files: &[String]) -> Option<StoreRefused> {
        let gc = ModelGc::of(self.app);
        let reading = gc.holders_in(from);
        if !reading.is_empty() {
            return Some(StoreRefused::for_cells("a running cell reads it", "in-use", reading));
        }
        let named = gc.left_behind(from, to, files);
        (!named.is_empty()).then(|| {
            StoreRefused::for_cells(
                "a cell finds it by a text, its own or its engine's start line, and no rename writes into one",
                "own-words",
                named,
            )
        })
    }

    /// Everything that follows `from` becoming `to` in the store `store` of kind `kind`, as the job keeps it: `cells`, the saved cells that
    /// name the new path now, and `copies`, what each machine did with its copies.
    pub fn all(&self, store: &str, kind: &str, from: &str, to: &str) -> Value {
        let cells = ModelGc::of(self.app).rename_references(from, to);
        if kind == "library" {
            // A memory that does not follow is a header the library's next pass reads again; the files themselves have their new path.
            drop(self.app.library_meta.follow(store, from, to));
        }
        // The board's short memory of how this store looks goes with it (issue #240): it holds a listing for `StoreRegistry::TTL`, and the
        // names in it are the old ones. Left alone, a page that read the list in that time was told a folder that is no longer called that.
        StoreRegistry::of(self.app).forget(store);
        let copies = ModelCache::of(self.app).rename_copies(from, to);
        json!({"cells": cells, "copies": copies})
    }
}
