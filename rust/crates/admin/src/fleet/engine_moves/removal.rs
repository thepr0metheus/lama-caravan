//! Versions of an engine taken away (#760): each with its folders on every machine and with every engine ID that names it. It takes minutes — thousands of
//! files of a venv —, so it goes on in a thread of its own, one of an engine at a time, and holds neither the document nor the page's connection. What
//! is done and what is left is written after each version (`record::Removal`): an end of the program between them leaves a version that is still
//! asked to go, and asking again takes away what of it stands.

use super::record::{LeftVersion, Removal};
use super::{EngineMoves, VersionNeed};
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::fleet::engine_installs::EngineInstalls;
use crate::routes::weight_endings::WeightEndingRoutes;
use crate::store::base::Document;
use crate::store::journal::{Journal, Said};
use crate::web::journal::Journalled;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The removals under way: the version each engine loses now, "" before its first.
#[derive(Debug, Default)]
pub struct RemovalsMemory {
    running: Mutex<BTreeMap<String, String>>,
}

impl RemovalsMemory {
    fn running(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Each engine that loses versions, and the one that goes now.
    pub(super) fn now(&self) -> BTreeMap<String, String> {
        self.running().clone()
    }

    /// Refuses while versions of `engine` are taken away: what a move would put builds on, or take them back to, may be gone the next second.
    pub(super) fn none_runs(&self, engine: &str) -> Result<(), AppError> {
        if self.running().contains_key(engine) { Err(Self::runs(engine)) } else { Ok(()) }
    }

    fn runs(engine: &str) -> AppError {
        AppError::with_status(format!("versions of {engine} are being removed: wait for the end"), 409)
            .said("engineRemovalRuns", [("engine", engine)])
    }
}

/// The turn of one engine's removal, let go when it ends, however it does.
struct RemovalTurn {
    app: Arc<App>,
    engine: String,
    /// The account that asked for it.
    user: String,
}

impl RemovalTurn {
    fn take(app: &Arc<App>, engine: &str, user: &str) -> Result<Self, AppError> {
        let mut running = app.engine_moves.running();
        if running.contains_key(engine) {
            return Err(RemovalsMemory::runs(engine));
        }
        running.insert(engine.to_string(), String::new());
        Ok(Self { app: Arc::clone(app), engine: engine.to_string(), user: user.to_string() })
    }

    fn goes_on_to(&self, version: &str) {
        self.app.engine_moves.running().insert(self.engine.clone(), version.to_string());
    }
}

impl Drop for RemovalTurn {
    fn drop(&mut self) {
        self.app.engine_moves.running().remove(&self.engine);
    }
}

/// A version somebody asked to go, with the engine IDs they saw go with it, by the keys of their rows.
struct AskedVersion {
    version: String,
    row_ids: BTreeSet<String>,
}

impl AskedVersion {
    /// The versions of `body`: some, and each once.
    fn all(body: &Value) -> Result<Vec<Self>, AppError> {
        let asked = body.get("versions").and_then(Value::as_array).filter(|list| !list.is_empty());
        let asked = asked.ok_or_else(|| AppError::new("versions must name the versions to remove"))?;
        let mut seen = BTreeSet::new();
        let read = asked.iter().map(|one| {
            let read = Self::read(one).ok_or_else(|| AppError::new("a version to remove says its version and its rowIds"))?;
            if !seen.insert(read.version.clone()) {
                return Err(AppError::new(format!("{} is asked twice", read.version)));
            }
            Ok(read)
        });
        read.collect()
    }

    fn read(raw: &Value) -> Option<Self> {
        let ids = raw.get("rowIds")?.as_array()?.iter().map(|id| id.as_str().map(str::to_string)).collect::<Option<_>>()?;
        Some(Self { version: EngineMoves::version(raw, "version").ok()?, row_ids: ids })
    }
}

impl EngineMoves<'_> {
    /// `{engine, versions: [{version, rowIds}]}`, asked by account `user`: those versions begin to go, one after another. Refused before anything goes: a
    /// version somebody needs (`VersionNeed`), one that is nowhere, one whose engine IDs are others than its asker saw. Answers as `state`, which says how
    /// it goes on.
    pub fn remove(&self, body: &Value, user: &str) -> Result<Value, AppError> {
        let (engine, asked) = (Self::engine(body)?, AskedVersion::all(body)?);
        let app = self.app.shared().ok_or_else(|| AppError::with_status("the caravan is stopping", 503))?;
        let turn = RemovalTurn::take(&app, &engine, user)?;
        let at = self.app.now_whole();
        self.write(&engine, |doc, kept| {
            // absent-ok: no removal before this one took anything, nor left anything.
            let before = kept.removal.take().unwrap_or_default();
            let mut left = Vec::new();
            for one in &asked {
                VersionNeed::of(self.app, doc, &engine, &one.version)?.none_needs(&engine, &one.version)?;
                let ids = Self::ids_of(self.app, doc, &engine, &one.version)?;
                let folders = Self::folders_of(doc, &engine, &one.version);
                if ids.is_empty() && folders.is_empty() {
                    return Err(Self::changed(&engine, &one.version, "it is nowhere"));
                }
                if ids.iter().map(EngineIdRow::row_id).collect::<BTreeSet<_>>() != one.row_ids {
                    return Err(Self::changed(&engine, &one.version, "its engine IDs are others"));
                }
                // What the removal before this one said it held: a folder of it may be gone since, or not weighed yet in this run of the program (`HostFigures`).
                // absent-ok: that removal said nothing of a version it was not asked for.
                let said = before.left.iter().find(|left| left.version == one.version).map_or(0, |left| left.bytes);
                let bytes = folders.iter().map(|(_, bytes)| bytes).sum::<i64>().max(said);
                left.push(LeftVersion { version: one.version.clone(), bytes, why: Value::Null });
            }
            kept.removal = Some(Removal { at, done: before.done, left });
            Ok(())
        })?;
        let versions: Vec<String> = asked.into_iter().map(|one| one.version).collect();
        let job = std::thread::Builder::new().name("engine-removal".to_string());
        job.spawn(move || EngineMoves::of(&turn.app).run_removal(&turn, &versions))
            .map_err(|why| AppError::with_status(format!("the removal did not begin: {why}"), 500))?;
        self.state()
    }

    fn changed(engine: &str, version: &str, why: &str) -> AppError {
        AppError::with_status(format!("{engine} {version} is not what it was as the window opened: {why}. Open it again"), 409)
            .said("engineVersionChanged", [("engine", engine), ("version", version)])
    }

    /// The engine IDs that name `version` of `engine` now: the package's among them, while the package pins it.
    pub(super) fn ids_of(app: &App, doc: &Document, engine: &str, version: &str) -> Result<Vec<EngineIdRow>, AppError> {
        let pins = EnginePins::of(doc, &app.runners)?;
        let rows = EngineIds::rows(doc, &app.runners)?;
        Ok(rows.into_iter().filter(|row| row.stands_for(&pins, engine, version)).collect())
    }

    /// The machines whose list names a folder of `version` of `engine`, each with the bytes it says.
    fn folders_of(doc: &Document, engine: &str, version: &str) -> Vec<(String, i64)> {
        let named = Self::folders(doc).filter(|(of, named, ..)| (*of, *named) == (engine, version));
        named.map(|(_, _, host, row)| (host.clone(), Coerce::i64_or_zero(row.get("sizeBytes")))).collect()
    }

    fn run_removal(&self, turn: &RemovalTurn, versions: &[String]) {
        for version in versions {
            turn.goes_on_to(version);
            let ended = self.remove_version(&turn.engine, version);
            self.journal_ended(turn, version, ended.as_ref().err());
            let Err(why) = ended else {
                Log::line(&format!("[engine-moves] {} {version} is removed", turn.engine));
                continue;
            };
            Log::line(&format!("[engine-moves] {} {version} is not removed: {}", turn.engine, why.message));
            let kept = self.write(&turn.engine, |_, kept| {
                let left = kept.removal.iter_mut().flat_map(|removal| &mut removal.left);
                left.filter(|one| one.version == *version).for_each(|one| one.why = why.answer());
                Ok(())
            });
            if let Err(error) = kept {
                Log::line(&format!("[engine-moves] {} {version}: why it stays was not kept: {}", turn.engine, error.message));
            }
        }
    }

    /// The trail's record of how `version` ended, beside the one its request made before the first folder went.
    fn journal_ended(&self, turn: &RemovalTurn, version: &str, why: Option<&AppError>) {
        let at = self.app.now_whole();
        let target = json!({"engine": turn.engine, "version": version});
        let mut outcome = json!({"ok": why.is_none(), "status": why.map_or(200, |why| why.status)});
        if why.is_some() {
            Coerce::put(&mut outcome, "error", Journalled::refusal(&target));
        }
        Journal::of(self.app).record(&Said {
            at,
            kind: Journal::ROUTE,
            route: Some(Journalled::REMOVAL),
            author: Author::Operator(&turn.user).at(json!(at)),
            target,
            outcome,
        });
    }

    /// Takes `version` of `engine` away. Every machine that names it is asked before the first folder goes, so that one that is silent or needs it keeps
    /// it on all of them. Then the folders, one machine after another: one that does not let its own go now keeps it, those before it are gone, and asking
    /// again ends it. Then, in one write, its engine IDs. A build put on it meanwhile keeps the engine ID.
    fn remove_version(&self, engine: &str, version: &str) -> Result<(), AppError> {
        let folders = || self.app.admin.read(|doc| Self::folders_of(doc, engine, version));
        for (host, _) in folders() {
            VersionNeed::let_go(self.app, &host, engine, version)?;
        }
        // As the machines said it just now: a folder that is gone already is not asked for again.
        let there = folders();
        for (host, _) in &there {
            EngineInstalls::of(self.app).uninstall(&json!({"hostId": host, "engine": engine, "version": version}))?;
        }
        self.write(engine, |doc, kept| {
            VersionNeed::of(self.app, doc, engine, version)?.held_by_none(engine, version).map_err(|why| {
                let words = format!("{}. Its folder is removed already", why.message);
                AppError { message: words, ..why }
            })?;
            for row in Self::ids_of(self.app, doc, engine, version)? {
                EngineIds::remove(doc, &self.app.runners, &json!({"number": row.number}))?;
            }
            if let Some(removal) = &mut kept.removal {
                let (gone, left) = std::mem::take(&mut removal.left).into_iter().partition(|one| one.version == version);
                removal.left = left;
                removal.done.extend(Vec::into_iter(gone).map(|one| (one.version, one.bytes)));
            }
            Ok(())
        })?;
        WeightEndingRoutes::look_again(self.app);
        Ok(())
    }
}
