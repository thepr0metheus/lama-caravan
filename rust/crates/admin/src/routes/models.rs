//! The models page's routes.

use crate::app::App;
use crate::common::stale_copy::StaleCopy;
use crate::domain::engine_catalog::EngineCatalog;
use crate::fleet::model_cache::{MachineShelves, ModelCache, ShelfReader};
use crate::models::checkpoints::ModelCheckpoints;
use crate::models::folder::ModelFolder;
use crate::models::gc::ModelGc;
use crate::models::imports::ModelImport;
use crate::models::model_list::ModelList;
use crate::models::moves::runner::MoveRunner;
use crate::models::notes::{ModelEngines, ModelFields, ModelRatings};
use crate::models::staging::ModelStaging;
use crate::models::stores::{StoreRefused, StoreRegistry};
use crate::models::watch::ModelWatch;
use crate::store::topology::Topology;
use crate::web::{Exchange, Routes};
use os::Disk;
use rules::{AppError, Coerce, Flag, StorePath};
use serde_json::{Map, Value, json};

/// The routes.
pub struct ModelRoutes;

impl ModelRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/api/models", Self::list),
            ("/api/models/rows", Self::rows),
            ("/api/models/freshness", Self::freshness),
            ("/api/models/download", Self::download),
            ("/api/models/folder", Self::folder),
            ("/api/models/disk", Self::disk),
            ("/api/models/import/status", Self::import_status),
            ("/api/models/unused", Self::unused),
            ("/api/model-notes", Self::notes),
            ("/api/model-stores", Self::stores),
            ("/api/model-stores/moves", Self::moves),
            ("/api/model-stores/files", Self::store_files),
            ("/api/model-stores/copies", Self::store_copies),
            ("/api/model-places", Self::model_places),
        ],
        post: &[
            ("/api/model-notes", Self::set_note),
            ("/api/model-rating", Self::set_rating),
            ("/api/model-engines", Self::set_engines),
            ("/api/models/freshness/check", Self::check_now),
            ("/api/models/staged/download", Self::staged_download),
            ("/api/models/staged/revert", Self::staged_revert),
            ("/api/models/staged/drop-prev", Self::staged_drop_prev),
            ("/api/models/freshness/watch", Self::set_watch),
            ("/api/model-stores/add", Self::store_add),
            ("/api/model-stores/repath", Self::store_repath),
            ("/api/model-stores/remove", Self::store_remove),
            ("/api/model-stores/move", Self::store_move),
            ("/api/model-stores/moves/cancel", Self::store_move_cancel),
            ("/api/models/gc", Self::gc),
            ("/api/models/import/begin", Self::import_begin),
            ("/api/models/import/url", Self::import_url),
            ("/api/models/import/chunk", Self::import_chunk),
            ("/api/models/import/finish", Self::import_finish),
            ("/api/models/import/cancel", Self::import_cancel),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&ModelCheckpoints::of(app).gguf_models());
        Ok(())
    }

    fn import_begin(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&ModelImport::of(app).begin(&body)?);
        Ok(())
    }

    fn import_url(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&ModelImport::of(app).start_urls(&body)?);
        Ok(())
    }

    fn import_chunk(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&ModelImport::of(app).chunk(&body)?);
        Ok(())
    }

    fn import_status(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&ModelImport::of(app).status(&h.parsed.param_or("jobId", ""))?);
        Ok(())
    }

    fn import_finish(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&ModelImport::of(app).finish(body.get("jobId").and_then(Value::as_str).unwrap_or(""))?);
        Ok(())
    }

    fn import_cancel(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&ModelImport::of(app).cancel(body.get("jobId").and_then(Value::as_str).unwrap_or(""))?);
        Ok(())
    }

    fn rows(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let (rows, stamp) = ModelList::of(app).current();
        // Where else these files lie (issue #252): the machines' own reports answer this, read once for the whole answer and not once per row.
        // No machine says it keeps a cache — no row gains a word, and the list goes out exactly as the watch keeps it.
        let places = ShelfReader::of(app);
        if places.silent() {
            h.ok(&json!({"ok": true, "models": rows.as_slice(), "stamp": stamp}));
            return Ok(());
        }
        let with_places: Vec<Value> = rows
            .iter()
            .map(|row| {
                let mut row = row.clone();
                let words = places.words(&row);
                if let Some(fields) = row.as_object_mut() {
                    fields.extend(words);
                }
                row
            })
            .collect();
        h.ok(&json!({"ok": true, "models": with_places, "stamp": stamp}));
        Ok(())
    }

    fn freshness(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let watch = ModelWatch::of(app);
        let mut out = Map::new();
        out.insert("ok".to_string(), json!(true));
        out.extend(Coerce::fields(&watch.report()));
        out.insert("watch".to_string(), watch.settings());
        out.insert("prev".to_string(), ModelStaging::of(app).prev_overview());
        h.ok(&Value::Object(out));
        Ok(())
    }

    fn download(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        ModelCheckpoints::of(app).serve_file(h)
    }

    fn folder(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let rel = h.parsed.param_or("path", "");
        h.ok(&ModelFolder::new(&app.models_dir(), &rel).listing()?);
        Ok(())
    }

    /// Cheap disk headroom for the models folder: the /hf page's badge and the check before a download.
    fn disk(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let dir = app.models_dir();
        let gib = |bytes: u64| Coerce::rounded(bytes as f64 / 1_073_741_824.0, 1);
        match Disk::usage(&dir) {
            Some((total, free)) => h.ok(&json!({"ok": true, "path": dir.to_string_lossy(), "totalGb": gib(total), "freeGb": gib(free)})),
            None => h.ok(&json!({"ok": false, "path": dir.to_string_lossy(), "error": format!("[Errno 2] No such file or directory: '{}'", dir.display())})),
        }
        Ok(())
    }

    fn unused(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&ModelGc::of(app).list_unused());
        Ok(())
    }

    fn notes(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let answer = app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            let mut out = Map::new();
            out.insert("ok".to_string(), json!(true));
            out.extend(Coerce::fields(&ModelFields::answer(&mut topology)));
            out.insert("limit".to_string(), json!(1000));
            out.insert("root".to_string(), json!("(root)"));
            out.insert("ratings".to_string(), Value::Object(ModelRatings::new(topology.model_ratings()).all()));
            // The engine marks and the registry rows they are drawn with (issue #23): one reading gives every page the same set and the
            // same icons and names for it. The owner's engine note joins the rows by Permanent ID (issue #52), so every hover reads it
            // from the one place it is kept, the engine catalog.
            out.insert("engines".to_string(), Value::Object(ModelEngines::new(topology.model_engines(), &app.runners).all()));
            out.insert("runners".to_string(), EngineCatalog::mark_rows(doc, &app.runners)?);
            Ok::<_, AppError>(out)
        })?;
        h.ok(&Value::Object(answer));
        Ok(())
    }

    fn set_note(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let model = Coerce::stripped(body.get("model"));
        let field = body.get("field").cloned().unwrap_or_else(|| json!("note"));
        let text = Coerce::text(body.get("note"));
        let note = app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let mut notes = ModelFields::of(&mut topology, &Coerce::str_of(Some(&field)))?;
            notes.set(&model, &text)
        })?;
        h.ok(&json!({"ok": true, "model": model, "field": field, "note": note}));
        Ok(())
    }

    /// One press of a model's like or dislike (issue #180): the controller counts the presses, so a page that drew its
    /// buttons from a map a minute old cannot lose another page's press. The answer is the mark as kept — the presses,
    /// positive for the like and negative for the dislike — and every model's mark, so the page writes it into the map
    /// it read without a second trip.
    fn set_rating(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let model = Coerce::stripped(body.get("model"));
        let kind = Coerce::stripped(body.get("rating"));
        let (rating, all) = app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let mut ratings = ModelRatings::new(topology.model_ratings());
            let rating = ratings.press(&model, &kind)?;
            Ok::<_, AppError>((rating, ratings.all()))
        })?;
        h.ok(&json!({"ok": true, "model": model, "rating": rating, "ratings": all}));
        Ok(())
    }

    /// The engines a model is marked for (issue #23): the set kept, an empty one taking the mark away. The answer is the set as kept, so
    /// the page that pressed writes it into the map it read without a second trip.
    fn set_engines(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let model = Coerce::stripped(body.get("model"));
        let engines = app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let mut engines = ModelEngines::new(topology.model_engines(), &app.runners);
            engines.set(&model, body.get("engines"))
        })?;
        h.ok(&json!({"ok": true, "model": model, "engines": engines}));
        Ok(())
    }

    fn stores(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let force = h.parsed.flag("force", false);
        h.ok(&json!({"ok": true, "stores": StoreRegistry::of(app).statuses(force)}));
        Ok(())
    }

    fn moves(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&json!({"ok": true, "jobs": MoveRunner::of(app).summaries()}));
        Ok(())
    }

    fn store_files(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let force = h.parsed.flag("force", false);
        let mut libraries = StoreRegistry::of(app).library_files(force, true);
        ModelGc::of(app).name_libraries(&mut libraries);
        h.ok(&json!({"ok": true, "libraries": libraries}));
        Ok(())
    }

    /// Which machines say they keep a copy of a path inside a store (`?path=`, the store's own path): the question the rename's window asks
    /// before it sends (issue #240, found on #238). It asked `/api/topology`, and a read of the board's picture says a board is watched
    /// (`BoardWatch`): for the next half-minute the tick pulls every scout every five seconds, so a dialog three lines tall set the whole
    /// fleet to reporting. The record the reports fill answers the question by itself, and this route asks nothing of the fleet and says
    /// nothing to the board's watcher. `held` of each row is the machine's count of copies at or under the path, or `null` where the machine
    /// keeps a cache and does not say all it holds; a machine that keeps no cache is not in the list.
    fn store_copies(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let place = h
            .parsed
            .param("path")
            .and_then(|path| StorePath::clean(&path))
            .ok_or_else(|| AppError::new("path is required: a path inside the store"))?;
        h.ok(&json!({"ok": true, "path": place, "hosts": ModelCache::of(app).copies_at(&place)}));
        Ok(())
    }

    /// Where the machines keep the library's files (issue #252): the shelves of every machine that says it keeps a cache, with the copies each
    /// shelf names and what the cells made there. Read off the record the scouts fill — no machine is woken by a page asking where a model is.
    fn model_places(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&json!({"ok": true, "places": MachineShelves::read(app).places()}));
        Ok(())
    }

    fn check_now(app: &App, h: &mut Exchange<'_>, _body: Value) -> Result<(), AppError> {
        let watch = ModelWatch::of(app);
        let mut out = Map::new();
        out.insert("ok".to_string(), json!(true));
        out.extend(Coerce::fields(&watch.check_pass(true)));
        out.extend(Coerce::fields(&watch.report()));
        h.ok(&Value::Object(out));
        Ok(())
    }

    /// A refusal of these routes is an answer of 200 that says so.
    fn or_said(h: &mut Exchange<'_>, answer: Result<Value, AppError>) -> Result<(), AppError> {
        match answer {
            Ok(said) => h.ok(&said),
            Err(error) => h.ok(&json!({"ok": false, "error": error.message})),
        }
        Ok(())
    }

    fn staged_download(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::or_said(h, ModelStaging::of(app).start_update(&Coerce::text(body.get("file"))))
    }

    fn staged_revert(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let staging = ModelStaging::of(app);
        Self::or_said(
            h,
            staging.live_path_for(&Coerce::text(body.get("file"))).and_then(|live| ModelStaging::restore_prev(&live)),
        )
    }

    fn staged_drop_prev(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let staging = ModelStaging::of(app);
        Self::or_said(h, staging.live_path_for(&Coerce::text(body.get("file"))).and_then(|live| ModelStaging::drop_prev(&live)))
    }

    fn set_watch(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&json!({"ok": true, "watch": ModelWatch::of(app).set_settings(&body)}));
        Ok(())
    }

    fn or_refused(h: &mut Exchange<'_>, answer: Result<Value, StoreRefused>) -> Result<(), AppError> {
        match answer {
            Ok(said) => h.ok(&said),
            Err(refused) => {
                let mut said = json!({"ok": false, "error": refused.error.message, "code": refused.code});
                if !refused.cells.is_empty() {
                    Coerce::put(&mut said, "cells", json!(refused.cells));
                }
                h.ok(&said);
            }
        }
        Ok(())
    }

    fn with_ok(said: Value) -> Value {
        let mut out = Map::new();
        out.insert("ok".to_string(), json!(true));
        out.extend(Coerce::fields(&said));
        Value::Object(out)
    }

    fn store_add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = StoreRegistry::of(app).add(
            &Coerce::text(body.get("path")),
            &Coerce::text(body.get("name")),
            Flag::yes(body.get("force")),
        );
        Self::or_refused(h, answer.map(|store| json!({"ok": true, "store": store})))
    }

    fn store_repath(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = StoreRegistry::of(app).repath(&Coerce::text(body.get("id")), &Coerce::text(body.get("path")));
        Self::or_refused(h, answer.map(Self::with_ok))
    }

    fn store_remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::or_refused(h, StoreRegistry::of(app).remove(&Coerce::text(body.get("id"))).map(Self::with_ok))
    }

    fn store_move(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let files = body.get("files").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let (from, rename) = (Coerce::text(body.get("from")), Coerce::text(body.get("as")));
        let answer = MoveRunner::of(app).start(
            files,
            &Coerce::text(body.get("to")),
            (!from.is_empty()).then_some(from.as_str()),
            None,
            (!rename.is_empty()).then_some(rename.as_str()),
        );
        Self::or_refused(h, answer.map(|job| json!({"ok": true, "job": job})))
    }

    fn store_move_cancel(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = MoveRunner::of(app).cancel(&super::asked::Asked::said(&body, "id"));
        Self::or_refused(h, answer.map(|job| json!({"ok": true, "job": job})))
    }

    fn gc(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        match ModelGc::of(app).delete(&body) {
            // What the page asked about changed since: it reads its list again and asks anew.
            Err(refusal) if StaleCopy::is(&refusal) => h.send_json(&json!({"error": refusal.message, "stale": true}), 409),
            said => h.ok(&said?),
        }
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing,
        reason = "a helper of a test may stop where it found something wrong"
    )]

    use super::*;
    use crate::tests::{HandClock, OneAnswer, TestApp, TestFolder};

    /// Issue #238, the negative self-check of the answer itself: the libraries' listing says who names each of its files, as this disk's
    /// listing does — a saved cell that names a library's file is in that file's row, and a file no cell names says nobody, not nothing.
    #[test]
    fn the_libraries_listing_names_the_saved_cells_that_use_each_file() {
        let folder = TestFolder::new("routes-store-files");
        let app = TestApp::over(&folder.path, &[]);
        let lib = folder.path.join("lib");
        std::fs::create_dir_all(lib.join("M/a/Q4")).unwrap();
        std::fs::write(lib.join(".caravan-store.json"), json!({"id": "lib-a", "name": "NAS"}).to_string()).unwrap();
        std::fs::write(lib.join("M/a/Q4/x.gguf"), b"weights").unwrap();
        std::fs::write(lib.join("M/a/Q4/y.gguf"), b"weights").unwrap();
        let checkpoint = lib.join("faster-whisper-small/Systran/default");
        std::fs::create_dir_all(&checkpoint).unwrap();
        std::fs::write(checkpoint.join("model.bin"), b"weights").unwrap();
        assert!(StoreRegistry::of(&app).add(&lib.to_string_lossy(), "", false).is_ok());
        app.admin.saving(|doc| {
            let slot = json!({"id": "c3f9a02b1", "hostId": "box", "config": {"MODEL_FILE": "M/a/Q4/x.gguf"}});
            doc.insert("topology".to_string(), json!({"serverSlots": {"c3f9a02b1": slot}, "hosts": {}}));
        });
        let (_, handler) = ModelRoutes::ROUTES.get.iter().find(|(path, _)| *path == "/api/model-stores/files").unwrap();
        let (status, _, body) = OneAnswer::of("/api/model-stores/files", &[], |h| handler(&app, h).unwrap());
        let said: Value = serde_json::from_slice(&body).unwrap();
        let rows: Vec<(&Value, &Value)> =
            said["libraries"][0]["files"].as_array().unwrap().iter().map(|row| (&row["path"], &row["referencedBy"])).collect();
        assert_eq!(status, 200);
        assert_eq!(
            rows,
            [
                (&json!("M/a/Q4/x.gguf"), &json!(["box:c3f9a02b1"])),
                (&json!("M/a/Q4/y.gguf"), &json!([])),
                (&json!("faster-whisper-small/Systran/default"), &json!([])),
            ]
        );
        let files = &said["libraries"][0]["files"];
        assert!(files[0].get("runner").is_none());
        assert_eq!(files[2]["kind"], "table");
        assert_eq!(files[2]["runner"], "whisper");
    }

    /// Issue #758: a refusal for some cells' sake says which they are, apart from its sentence: the page names them in its own language. One
    /// that has nothing to do with a cell says nothing of cells.
    #[test]
    fn a_refusal_for_cells_says_them_to_the_page() {
        let said = |refused: StoreRefused| {
            let answer = |h: &mut Exchange<'_>| ModelRoutes::or_refused(h, Err(refused)).unwrap();
            serde_json::from_slice::<Value>(&OneAnswer::of("/api/model-stores/move", &[], answer).2).unwrap()
        };
        assert_eq!(
            said(StoreRefused::for_cells("a cell names it", "own-words", vec!["box:c1".to_string(), "box:c2".to_string()])),
            json!({"ok": false, "error": "a cell names it: box:c1, box:c2", "code": "own-words", "cells": ["box:c1", "box:c2"]})
        );
        assert_eq!(said(StoreRefused::refused("no", "busy", 409)), json!({"ok": false, "error": "no", "code": "busy"}));
    }

    /// Issue #240, found on #238: the rename's window read the board's whole picture to know which machines keep a copy of a path, and a read
    /// of the picture says a board is watched (`BoardWatch`) — half a minute of the tick pulling every scout every five seconds for a dialog
    /// three lines tall. The record the reports fill answers the same question by itself.
    #[test]
    fn the_copies_of_a_path_answer_from_the_record_and_leave_the_board_unwatched() {
        let folder = TestFolder::new("routes-store-copies");
        let clock = HandClock::at(8_640_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        app.admin.saving(|doc| {
            doc.insert(
                "topology".to_string(),
                json!({"hosts": {
                    "box": {"id": "box", "name": "Box", "lastSeen": 8_640_000,
                            "modelCache": {"keep": 1, "copies": {"files": ["M/a/Q4/x.gguf", "M/a/Q4_K_M/z.gguf"]}}},
                    "blind": {"id": "blind", "name": "Blind", "lastSeen": 8_640_000, "modelCache": {"keep": 1}},
                    "bare": {"id": "bare", "name": "Bare", "lastSeen": 8_640_000},
                }}),
            );
        });
        let (_, handler) = ModelRoutes::ROUTES.get.iter().find(|(path, _)| *path == "/api/model-stores/copies").unwrap();
        let answered = |target: &str| {
            OneAnswer::of(target, &[], |h| match handler(&app, h) {
                Ok(()) => {} // the handler answered it itself
                Err(error) => h.send_json(&error.answer(), error.status),
            })
        };
        let (status, _, body) = answered("/api/model-stores/copies?path=M%2Fa%2FQ4");
        let said: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status, 200);
        assert_eq!(said["path"], json!("M/a/Q4"), "the store's own path, as the query said it");
        assert_eq!(
            said["hosts"],
            json!([{"id": "blind", "name": "Blind", "online": true, "waiting": false, "held": Value::Null},
                   {"id": "box", "name": "Box", "online": true, "waiting": false, "held": 1}]),
            "the machines that keep a cache, with what they say of their copies: one under `Q4` and not the neighbour `Q4_K_M`, and `null` for              the one that does not say; the machine that keeps no cache is not there"
        );
        assert!(
            !app.board_watch.watched(app.now()),
            "negative: this read does not say a board is watched — no scout reports faster for a dialog"
        );

        // A path that is not a place inside a store — nothing said, or one that climbs out — is refused, not answered with an empty list the
        // page would say over as «ни одна машина не держит копии».
        for target in ["/api/model-stores/copies", "/api/model-stores/copies?path=", "/api/model-stores/copies?path=..%2F.."] {
            let (status, _, body) = answered(target);
            let words: String =
                serde_json::from_slice::<Value>(&body).ok().map(|said| Coerce::text(said.get("error"))).unwrap_or_default();
            assert_eq!(status, 400, "{target}: {words}");
            assert!(words.contains("path"), "{target}: {words}");
        }
    }

    /// #762: what the page asked about changed since it read its list. The door says so in a word the page knows by `stale`, and deletes
    /// nothing; every other refusal stays a refusal the page shows. The Hugging Face page's own door, which asked nobody, is gone.
    #[test]
    fn a_deletion_asked_about_from_an_older_list_is_answered_as_stale_and_the_second_door_is_gone() {
        let folder = TestFolder::new("routes-gc");
        let app = TestApp::over(&folder.path, &[]);
        let file = app.models_dir().join("M/a/Q4/x.gguf");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"weights").unwrap();
        app.admin.saving(|doc| {
            let slot = json!({"id": "c3f9a02b1", "hostId": "box", "config": {"MODEL_FILE": "M/a/Q4/x.gguf"}});
            doc.insert("topology".to_string(), json!({"serverSlots": {"c3f9a02b1": slot}, "hosts": {}}));
        });
        let (_, door) = ModelRoutes::ROUTES.post.iter().find(|(path, _)| *path == "/api/models/gc").unwrap();
        let body = |cells: Value| json!({"files": ["M/a/Q4/x.gguf"], "withCells": cells});
        let (status, _, said) = OneAnswer::of("/api/models/gc", &[], |h| door(&app, h, body(json!([]))).unwrap());
        let said: Value = serde_json::from_slice(&said).unwrap();
        assert_eq!((status, &said["stale"]), (409, &json!(true)), "{said}");
        assert!(Coerce::text(said.get("error")).contains("box:c3f9a02b1") && file.exists(), "{said}");
        let mut refused = None;
        OneAnswer::of("/api/models/gc", &[], |h| {
            refused = door(&app, h, body(json!(false))).err();
            h.ok(&json!({}));
        });
        let refused = refused.unwrap();
        assert_eq!((refused.status, file.exists()), (409, true), "a script that agreed to no assembly is refused as before");
        assert!(!StaleCopy::is(&refused), "and told nothing of a list it never read");
        assert_eq!(crate::routes::hf::HfRoutes::ROUTES.delete.len(), 0, "one door deletes a model's file");
    }
}
