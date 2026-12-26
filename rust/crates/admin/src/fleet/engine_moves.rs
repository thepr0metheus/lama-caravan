//! The builds of an engine moved from its old versions to a new one, all at once (#760), taken back, and those versions taken away: the desk behind the
//! strip over the engine IDs of /engines.
//!
//! - A move is one write of the document: every build asked for, or none. A running build gets a durable restart in the same write (#767).
//! - What the asker saw goes with the request — each build's engine ID, what it loses, what begins to act, the build it repeats —, and a build that is
//!   another by then refuses the whole request.
//! - The last move of each engine is kept with what it took off each build (`record`), and takes them back.
//! - Which version is newer the controller does not know (`static/js/version-order.js` alone does): the page says which it meant.
//! - A version goes with its folders and its engine IDs in a thread of its own (`removal`).

mod beside;
mod builds;
mod named;
mod need;
mod phase;
mod plan;
mod priority;
mod record;
mod removal;
mod restart;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
mod told;
mod turn;

pub(crate) use builds::BuildOn;
pub(crate) use need::VersionNeed;
pub(crate) use priority::PersonsWord;

use crate::app::App;
use crate::domain::aliases::{AliasRecord, Aliases, BuildValue, BuildValues};
use crate::domain::engine_ids::EngineIds;
use crate::fleet::cell_ops::CellAutostart;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::ServerCells;
use crate::store::base::{CommitError, Document};
use crate::store::topology::Topology;
use plan::{AskedMove, MovePlan};
use plumbing::log::Log;
use record::{IdSeen, Kept, LastMove, MovedBuild};
use rules::{AppError, Coerce, EngineFolder};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, Weak};

/// Operations in flight. Durable jobs are kept separately in the document.
#[derive(Debug, Default)]
pub struct MovesMemory {
    running: Mutex<BTreeMap<String, String>>,
    cells: Mutex<BTreeMap<String, Weak<Mutex<()>>>>,
}

/// The moves of the engines' builds.
pub struct EngineMoves<'app> {
    app: &'app App,
}

impl<'app> EngineMoves<'app> {
    /// The moves of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn engine(body: &Value) -> Result<String, AppError> {
        let engine = Coerce::stripped(body.get("engine"));
        if engine.is_empty() { Err(AppError::new("engine is required")) } else { Ok(engine) }
    }

    fn version(body: &Value, key: &str) -> Result<String, AppError> {
        let version = body.get(key).and_then(Value::as_str).filter(|version| EngineFolder::holds(version));
        version.map(str::to_string).ok_or_else(|| AppError::new(format!("{key} must name a version")))
    }

    /// The builds a request names: some, each by its cell. Anything else is refused and not read as «all».
    fn cells(raw: &Value) -> Result<Vec<String>, AppError> {
        let named = raw.as_array().filter(|list| !list.is_empty());
        let named = named.and_then(|list| list.iter().map(|cell| cell.as_str().map(str::to_string)).collect::<Option<_>>());
        named.ok_or_else(|| AppError::new("cells must name the builds to put back"))
    }

    /// Each folder a machine names of a version of an engine, whole or not: the engine, the version, the machine and what it says of the folder.
    fn folders(doc: &Document) -> impl Iterator<Item = (&str, &str, &String, &Value)> {
        Topology::hosts_in(doc).into_iter().flatten().flat_map(|(host, record)| {
            let rows = record.get("installedEngines").and_then(Value::as_array).into_iter().flatten();
            rows.filter_map(move |row| Some((row.get("engine")?.as_str()?, row.get("version")?.as_str()?, host, row)))
        })
    }

    fn target(body: &Value) -> Result<IdSeen, AppError> {
        IdSeen::read(body.get("to"))
            .ok_or_else(|| AppError::new("to must say the number, the rowId and the version of an engine ID"))
    }

    /// `{engine, to}`: what the move of each build of the engine to engine ID `to` does (`MovePlan`). Writes nothing.
    pub fn preview(&self, body: &Value) -> Result<Value, AppError> {
        let (engine, to) = (Self::engine(body)?, Self::target(body)?);
        let mut doc = self.app.admin.read(Document::clone);
        Ok(MovePlan::of(self.app, &mut doc, &engine, &to)?.json(&engine))
    }

    /// `{engine, to, newest, builds: [{cellId, rowId, lost, woken, same}]}`: the builds put on engine ID `to` in one write, and that kept as the engine's
    /// last move, together with those the move before it put on the same one: one build tried first and the rest after it go back as one. Answers as
    /// `state`.
    pub fn go(&self, body: &Value) -> Result<Value, AppError> {
        if let Some(cell) = body.get("restart").and_then(Value::as_str) {
            return self.restart(body, cell);
        }
        let (engine, to, newest) = (Self::engine(body)?, Self::target(body)?, Self::version(body, "newest")?);
        let asked = AskedMove::all(body)?;
        let at = self.app.now_whole();
        self.app.engine_moves.none_runs(&engine)?;
        let moved = {
            let _membership = self.app.on_demand.membership();
            let changing = self.app.on_demand.changing();
            self.write(&engine, |doc, kept| {
                kept.forget_resolved(doc, &BuildOn::all(doc, &self.app.runners)?);
                let chosen = MovePlan::of(self.app, doc, &engine, &to)?.chosen(doc, &asked)?;
                let before = kept.last.take().filter(|last| last.to == to);
                let mut builds = before.map_or_else(Vec::new, |last| last.builds);
                let mut cells = Vec::new();
                for (slot, build) in chosen.into_iter().map(|one| one.go(at)).collect::<Result<Vec<_>, _>>()? {
                    Topology::of(doc).put_slot(&build.cell, slot);
                    cells.push(build.cell.clone());
                    builds.retain(|before| before.cell != build.cell);
                    builds.push(build);
                }
                self.enqueue(doc, kept, &engine, &cells, false, &changing)?;
                kept.last = Some(LastMove { at, to: to.clone(), newest: newest.clone(), builds });
                kept.removal = None;
                Ok(cells)
            })?
        };
        self.renew(&moved);
        self.state()
    }

    /// `{engine, at, cells}`: the builds of the move last made `at` — all of them where it says no `cells` — put back on the engine IDs they stood on, with
    /// what the move took off them. One that cannot go back stays as it is, and `skipped` names it with why. Answers as `state`.
    pub fn back(&self, body: &Value) -> Result<Value, AppError> {
        let engine = Self::engine(body)?;
        let at = body.get("at").and_then(Value::as_i64).ok_or_else(|| AppError::new("at must say which move goes back"))?;
        let cells = body.get("cells").map(Self::cells).transpose()?;
        self.app.engine_moves.none_runs(&engine)?;
        let (returned, skipped) = {
            let _membership = self.app.on_demand.membership();
            let changing = self.app.on_demand.changing();
            self.write(&engine, |doc, kept| {
                kept.forget_resolved(doc, &BuildOn::all(doc, &self.app.runners)?);
                let last = kept.last.take().filter(|last| last.at == at).ok_or_else(|| {
                    AppError::with_status(
                        format!("another move of {engine} was made, or this one is closed: read the strip again"),
                        409,
                    )
                    .said("engineMoveOver", [("engine", &engine)])
                })?;
                let aliases = Aliases::rows(doc, &self.app.runners)?.0;
                let (mut returned, mut skipped, mut stay) = (Vec::new(), Vec::new(), Vec::new());
                for build in &last.builds {
                    if cells.as_ref().is_some_and(|cells| !cells.contains(&build.cell)) {
                        stay.push(build.clone());
                        continue;
                    }
                    match self.returned(doc, &aliases, &engine, &last, build) {
                        Ok(slot) => {
                            Topology::of(doc).put_slot(&build.cell, slot);
                            returned.push(build.cell.clone());
                        }
                        Err(why) => {
                            skipped.push(json!({"cellId": build.cell, "name": build.name, "why": why.answer()}));
                            stay.push(build.clone());
                        }
                    }
                }
                self.enqueue(doc, kept, &engine, &returned, true, &changing)?;
                kept.last = (!stay.is_empty()).then(|| LastMove { builds: stay, ..last });
                Ok((returned, skipped))
            })?
        };
        self.renew(&returned);
        let mut answer = self.state()?;
        Coerce::put(&mut answer, "returned", json!(returned));
        Coerce::put(&mut answer, "skipped", json!(skipped));
        Ok(answer)
    }

    /// Build `moved` of `last` as it goes back: on the engine ID it stood on, by its row and not by its number, and with each value the move took off it
    /// that nobody gave it since. Whatever else was changed after the move stays. Where nothing was, it is the build it was, to the byte.
    fn returned(
        &self,
        doc: &mut Document,
        aliases: &[AliasRecord],
        engine: &str,
        last: &LastMove,
        moved: &MovedBuild,
    ) -> Result<Value, AppError> {
        let slot = self.where_it_went(doc, engine, last, moved)?;
        let (row, version) = self.way_back(doc, engine, &slot, moved)?;
        let mut values = MovePlan::values(self.app, &row, &slot)?;
        for (alias, value) in &moved.dropped {
            if values.get(alias).is_none()
                && let Some(value) = BuildValue::read(value)?
            {
                values.put(alias, value);
            }
        }
        Self::taken_back(aliases, &row.number, &version, &values)?;
        let mut back = MovePlan::put_on(self.app, doc, &moved.cell, &slot, &row, &values)?;
        if slot.get("updatedAt").and_then(Value::as_i64) == Some(moved.at) {
            if moved.updated_at.is_null() {
                Coerce::take(&mut back, "updatedAt");
            } else {
                Coerce::put(&mut back, "updatedAt", moved.updated_at.clone());
            }
        }
        Ok(back)
    }

    /// Refuses `values` of a build that engine ID `number` of `version`, which it stood on, takes no more: the setting was deleted since, or its command
    /// changed.
    fn taken_back(aliases: &[AliasRecord], number: &str, version: &str, values: &BuildValues) -> Result<(), AppError> {
        let Some(lost) = values.taken_from(aliases, Some(number), Some(number)).1.into_iter().next() else { return Ok(()) };
        let value = lost.text();
        if !aliases.iter().any(|alias| alias.id == lost.alias) {
            let words = format!("the setting {} is deleted, its value was {value:?}", lost.alias);
            return Err(AppError::with_status(words, 409).said("engineMoveValueGone", [("value", value)]));
        }
        let words = format!("the setting {:?} of {version} does not take {value:?}", lost.name);
        Err(AppError::with_status(words, 409)
            .said("engineMoveNotTaken", [("version", version.to_string()), ("name", lost.name), ("value", value)]))
    }

    /// The slot of build `moved`, while it stands where move `last` put it.
    fn where_it_went(&self, doc: &Document, engine: &str, last: &LastMove, moved: &MovedBuild) -> Result<Value, AppError> {
        let slot = Topology::slots_in(doc).and_then(|slots| slots.get(&moved.cell)).filter(|slot| slot.is_object());
        let slot = slot.ok_or_else(|| {
            AppError::with_status(format!("{} is deleted", moved.cell), 404).said("engineMoveBuildGone", [("cell", &moved.cell)])
        })?;
        if !self.stands_there(doc, engine, last, slot)? {
            return Err(AppError::with_status(format!("{} was put on another engine ID since", moved.cell), 409)
                .said("engineMoveBuildElsewhere", [("cell", &moved.cell)]));
        }
        Ok(slot.clone())
    }

    /// Whether build `slot` stands where move `last` put it: on that number, while the number is the same row's (`IdSeen::among`).
    fn stands_there(&self, doc: &Document, engine: &str, last: &LastMove, slot: &Value) -> Result<bool, AppError> {
        let there = slot.get("engineId").and_then(Value::as_str) == Some(last.to.number.as_str());
        Ok(there && MovePlan::row(self.app, doc, engine, &last.to)?.is_some())
    }

    /// The engine ID build `moved` goes back to and the version it names: its row stands (`IdSeen::among`), and the machine of `slot` has that version.
    fn way_back(
        &self,
        doc: &Document,
        engine: &str,
        slot: &Value,
        moved: &MovedBuild,
    ) -> Result<(crate::domain::engine_ids::EngineIdRow, String), AppError> {
        let (row, version) = MovePlan::row(self.app, doc, engine, &moved.from)?.ok_or_else(|| {
            let version = moved.from.version.as_str();
            AppError::with_status(format!("the engine ID of {engine} {version} is gone"), 409)
                .said("engineMoveIdGone", [("engine", engine), ("version", version)])
        })?;
        MovePlan::stands(doc, &Coerce::stripped(slot.get("hostId")), engine, &version)?;
        Ok((row, version))
    }

    /// `{engine, hide}`: the offer for the engine is hidden until a version newer than `hide` comes. `{hide: null}`: every hidden offer is shown again.
    /// `{engine, close}`: the result with that stamp is put away, the move it speaks of with it. Answers as `state`.
    pub fn strip(&self, body: &Value) -> Result<Value, AppError> {
        if body.get("hide").is_some_and(Value::is_null) {
            self.commit(|doc| {
                for engine in Kept::engines(doc).cloned().collect::<Vec<_>>() {
                    let mut kept = Kept::of(doc, &engine)?;
                    kept.hidden = None;
                    kept.put(doc, &engine);
                }
                Ok(())
            })?;
            return self.state();
        }
        let engine = Self::engine(body)?;
        self.app.engine_moves.none_runs(&engine)?;
        if let Some(stamp) = body.get("close") {
            self.write(&engine, |doc, kept| {
                if json!(kept.stamp()) != *stamp {
                    let words = format!("the strip of {engine} says another thing now: read it again");
                    return Err(AppError::with_status(words, 409).said("engineMoveOver", [("engine", &engine)]));
                }
                // The move a restart belongs to is what takes its build back: it is not put away under it (#772).
                let builds = BuildOn::all(doc, &self.app.runners)?;
                if let Some(job) = kept.restarts.iter().find(|job| job.pending() && job.at_work(doc, &builds).is_some()) {
                    return Err(job.busy());
                }
                kept.restarts.retain(restart::Restart::pending);
                (kept.last, kept.removal) = (None, None);
                Ok(())
            })?;
        } else {
            let hidden = Self::version(body, "hide")?;
            self.write(&engine, |doc, kept| {
                let named = EngineIds::rows(doc, &self.app.runners)?.iter().any(|row| row.engine.as_ref() == Some(&engine));
                if !named && !Self::folders(doc).any(|(of, ..)| of == engine) {
                    return Err(AppError::new(format!("{engine} has no version here: nothing of it is offered")));
                }
                (kept.hidden, kept.removal) = (Some(hidden), None);
                Ok(())
            })?;
        }
        self.state()
    }

    /// One write of what is kept of `engine`, and of whatever else `edit` changes with it.
    fn write<R>(&self, engine: &str, edit: impl FnOnce(&mut Document, &mut Kept) -> Result<R, AppError>) -> Result<R, AppError> {
        self.commit(|doc| {
            let mut kept = Kept::of(doc, engine)?;
            let done = edit(doc, &mut kept)?;
            kept.put(doc, engine);
            Ok(done)
        })
    }

    /// One write of the document, in its file before it is the document: a refusal, and a file that could not be written, leave nothing changed.
    fn commit<R>(&self, edit: impl FnOnce(&mut Document) -> Result<R, AppError>) -> Result<R, AppError> {
        self.app.admin.commit(edit, |_| ()).map_err(|failed| match failed {
            CommitError::Rejected(why) => why,
            CommitError::Write(why) => {
                Log::line(&format!("[engine-moves] not saved: {why}"));
                AppError::with_status("The caravan could not write its file. Nothing was changed.", 500)
                    .said("engineMoveUnwritten", std::iter::empty::<(&str, &str)>())
            }
        })
    }

    /// The starts that machines keep of `cells` for their boot, made anew from what each build is now. A machine that does not answer keeps the one
    /// before: it asks the controller first when it boots, and a version it names does not go before it is renewed (`VersionNeed`).
    fn renew(&self, cells: &[String]) {
        let autostart = CellAutostart::of(self.app);
        let mut kept: BTreeMap<String, Vec<&String>> = BTreeMap::new();
        for cell in cells {
            let host = ServerCells::of(self.app).host_of(cell);
            if autostart.kept(&host, cell) {
                kept.entry(host).or_default().push(cell);
            }
        }
        for (host, cells) in kept {
            if let Err(why) = FleetReads::of(self.app).pull(&host) {
                Log::line(&format!(
                    "[engine-moves] {host} keeps for its boot the starts of before of {} builds: {why}",
                    cells.len()
                ));
                continue;
            }
            for cell in cells {
                let said = autostart.set(cell, true);
                if said.get("ok") != Some(&json!(true)) {
                    let why = Coerce::text(said.get("error"));
                    Log::line(&format!("[engine-moves] {host} keeps for its boot the start of before of {cell}: {why}"));
                }
            }
        }
    }
}
