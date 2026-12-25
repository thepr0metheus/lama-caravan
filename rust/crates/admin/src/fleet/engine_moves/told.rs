//! What the strip of /engines and its windows read of every engine's versions in one answer (`GET /api/engine-moves`, #760): each version's engine IDs,
//! folders and builds, how the last move went, what of the removal is done. The versions come in no order: the page compares them.

use super::named::FolderNames;
use super::record::{IdSeen, Kept, LastMove, MovedBuild, Removal};
use super::{BuildOn, EngineMoves};
use crate::domain::aliases::{AliasRecord, Aliases};
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::{EngineIdRow, EngineIds, LineRefusal};
use crate::domain::host::HostRecord;
use crate::fleet::server_cells::AssemblyRuns;
use crate::fleet::start_refusal::StartRefusal;
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// How a build does since the move that put it on another version.
#[derive(Debug, Clone, PartialEq)]
enum MovedState {
    /// Its slot is deleted.
    Gone,
    /// It was put on another engine ID since: it is no more this move's.
    Elsewhere,
    /// It got ready there.
    Started,
    /// Its last start there came to nothing, in these words.
    Failed(Value),
    /// It was not started there yet.
    Waits,
}

impl MovedState {
    fn word(&self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::Elsewhere => "elsewhere",
            Self::Started => "started",
            Self::Failed(_) => "failed",
            Self::Waits => "waits",
        }
    }
}

/// One reading of the document for the answer.
struct Told<'a> {
    moves: &'a EngineMoves<'a>,
    doc: &'a Document,
    pins: EnginePins<'a>,
    rows: &'a [EngineIdRow],
    builds: &'a [BuildOn<'a>],
    aliases: Vec<AliasRecord>,
    /// What the starts of all of them say, for whoever names a folder.
    names: FolderNames<'a, 'a>,
    /// The version of each engine that is being removed (`MovesMemory::now`).
    removing: &'a BTreeMap<String, String>,
    /// What the on-demand groups keep of the starts that failed (`OnDemandMemory::failures`).
    failures: &'a BTreeMap<String, (i64, String)>,
}

impl EngineMoves<'_> {
    /// `GET /api/engine-moves`: `{engines: [{engine, versions, last, removal, hidden, stamp}]}` of every engine with a version.
    pub fn state(&self) -> Result<Value, AppError> {
        let (removing, failures) = (self.app.engine_moves.now(), self.app.on_demand.failures());
        // Counted on a copy: the way back of each moved build is tried, and the document's lock does not wait for that.
        let (doc, runners) = (&self.app.admin.read(Document::clone), &self.app.runners);
        let (rows, builds) = (EngineIds::rows(doc, runners)?, BuildOn::all(doc, runners)?);
        let told = Told {
            moves: self,
            doc,
            pins: EnginePins::of(doc, runners)?,
            names: FolderNames::of(self.app, doc, &builds, &rows),
            rows: &rows,
            builds: &builds,
            aliases: Aliases::rows(doc, runners)?.0,
            removing: &removing,
            failures: &failures,
        };
        let engines = told.engines().into_iter().map(|engine| told.engine(&engine)).collect::<Result<Vec<_>, AppError>>()?;
        Ok(json!({"ok": true, "engines": engines}))
    }
}

impl Told<'_> {
    fn version_of<'row>(&'row self, row: &'row EngineIdRow) -> Option<(&'row str, &'row str)> {
        let engine = row.engine.as_deref()?;
        Some((engine, row.version.resolved(self.pins.pin(engine))?))
    }

    fn engines(&self) -> BTreeSet<String> {
        let named = self.rows.iter().filter_map(|row| self.version_of(row)).map(|(engine, _)| engine);
        let there = EngineMoves::folders(self.doc).map(|(engine, ..)| engine);
        named.chain(there).map(str::to_string).chain(Kept::engines(self.doc).cloned()).collect()
    }

    fn engine(&self, engine: &str) -> Result<Value, AppError> {
        let mut kept = Kept::of(self.doc, engine)?;
        kept.forget_resolved(self.doc, self.builds);
        let ids = self.rows.iter().filter_map(|row| self.version_of(row));
        let there = EngineMoves::folders(self.doc).map(|(engine, version, ..)| (engine, version));
        let versions: BTreeSet<&str> = ids.chain(there).filter(|(of, _)| *of == engine).map(|(_, version)| version).collect();
        let last = kept.last.as_ref().map(|last| self.last(engine, last)).transpose()?;
        // The builds the last move took off each version that did not get ready where it put them.
        let unproven: BTreeSet<(&str, &str)> =
            last.iter().flat_map(|(_, waiting)| waiting).map(|(v, cell)| (v.as_str(), cell.as_str())).collect();
        let versions: Vec<Value> = versions.into_iter().map(|version| self.version(engine, version, &unproven)).collect();
        let mut result = json!({
            "engine": engine,
            "versions": versions,
            "last": last.as_ref().map(|(said, _)| said),
            "removal": kept.removal.as_ref().map(|removal| self.removal(engine, removal)),
            "hidden": kept.hidden,
            "stamp": kept.stamp(),
        });
        if !kept.restarts.is_empty() {
            Coerce::put(&mut result, "restarts", kept.restarts_json());
        }
        Ok(result)
    }

    /// One version: `ids` and `folders`, `builds` that start on it, `runs` of another version's builds that go on from it, `named`: who names its folder in
    /// the words of a start and where (`FolderNames`), and `left`: the builds that went from it and did not get ready elsewhere yet — without it, one that
    /// does not start there has no way back. Three things say so, each kept by itself: its last run began here, the last move took it from here, and its
    /// last run that got ready was here. The third outlives a fall on the new version, a move forgotten («✕») and the next move.
    fn version(&self, engine: &str, version: &str, unproven: &BTreeSet<(&str, &str)>) -> Value {
        let ids = self.rows.iter().filter(|row| row.stands_for(&self.pins, engine, version));
        let ids: Vec<Value> = ids
            .map(|row| {
                let refusal = row.launch.as_ref().and_then(|launch| launch.refusal()).map(LineRefusal::word);
                json!({"number": row.number, "rowId": row.row_id(), "name": row.name, "offers": row.offers.commands_waiting(), "refusal": refusal})
            })
            .collect();
        let (now, ttl) = (self.moves.app.now_whole(), self.moves.app.paths.host_report_ttl);
        let folders: Vec<Value> = EngineMoves::folders(self.doc)
            .filter(|(of, named, ..)| (*of, *named) == (engine, version))
            .map(|(_, _, host, row)| {
                let record = Topology::hosts_in(self.doc).and_then(|hosts| hosts.get(host)).unwrap_or(&Value::Null);
                json!({"hostId": host, "name": HostRecord::shown_name(self.doc, host), "online": HostRecord::liveness(record, now, ttl).0 == "online",
                       "state": row.get("state"), "bytes": Coerce::i64_or_zero(row.get("sizeBytes"))})
            })
            .collect();
        let build = |build: &BuildOn<'_>| json!({"cellId": build.cell, "name": EngineIds::assembly_name(build.slot), "hostId": build.host, "running": build.up});
        let stand = self.builds.iter().filter(|build| build.stands_on(engine, version));
        let builds: Vec<Value> = stand
            .map(|one| {
                let mut said = build(one);
                Coerce::put(&mut said, "number", json!(one.id.as_ref().map(|(number, _)| number)));
                said
            })
            .collect();
        let gone: Vec<&BuildOn<'_>> = self.builds.iter().filter(|build| !build.stands_on(engine, version)).collect();
        let runs = gone.iter().filter(|build| build.up && build.began_on(engine, version));
        let left = gone.iter().filter(|one| {
            let began = one.began_on(engine, version);
            let was = began || unproven.contains(&(version, one.cell)) || one.proved_on(engine, version);
            one.engine == engine && !(began && one.up) && was
        });
        let named = self.names.of_version(&self.pins, engine, version);
        let named = named.iter().map(|one| {
            let builds: Vec<Value> = one
                .builds
                .iter()
                .map(|one| {
                    let mut said = build(one);
                    Coerce::put(&mut said, "engine", json!(one.engine));
                    said
                })
                .collect();
            let places: Vec<Value> = one.places.iter().map(|place| place.json()).collect();
            json!({"number": one.row.map(|row| &row.number), "builds": builds, "places": places})
        });
        json!({
            "version": version, "ids": ids, "folders": folders, "builds": builds,
            "runs": runs.map(|one| build(one)).collect::<Vec<_>>(), "named": named.collect::<Vec<_>>(),
            "left": left.map(|one| build(one)).collect::<Vec<_>>(),
        })
    }

    /// The last move as the strip says it, and the builds of it that did not get ready there: the version each came from, and its cell.
    fn last(&self, engine: &str, last: &LastMove) -> Result<(Value, Vec<(String, String)>), AppError> {
        let mut unproven = Vec::new();
        let mut builds = Vec::new();
        // A way back is what takes a build back, tried on a copy: what the strip promises by a rule of its own, the caravan could refuse.
        let mut copy = self.doc.clone();
        for moved in &last.builds {
            // Where it goes back to, by the version that row names now: one that goes by its package may name another by then.
            let now = moved.from.among(self.rows, &self.pins, engine).map(|(_, version)| version.to_string());
            let from = IdSeen { version: now.unwrap_or_else(|| moved.from.version.clone()), ..moved.from.clone() };
            let slot = Topology::slots_in(self.doc).and_then(|slots| slots.get(&moved.cell)).filter(|slot| slot.is_object());
            let state = match slot {
                None => MovedState::Gone,
                Some(slot) if self.moves.stands_there(self.doc, engine, last, slot)? => self.moved(slot, last, moved),
                Some(_) => MovedState::Elsewhere,
            };
            if matches!(state, MovedState::Failed(_) | MovedState::Waits) {
                unproven.push((from.version.clone(), moved.cell.clone()));
            }
            let why = if let MovedState::Failed(why) = &state { why.clone() } else { Value::Null };
            let stays = matches!(state, MovedState::Gone | MovedState::Elsewhere);
            // Why it cannot go back, where it cannot: null for one that can.
            let held = if stays { None } else { self.moves.returned(&mut copy, &self.aliases, engine, last, moved).err() };
            builds.push(json!({
                "cellId": moved.cell,
                "name": slot.map_or_else(|| moved.name.clone(), EngineIds::assembly_name),
                "from": from.json(),
                "state": state.word(),
                "why": why,
                "back": !stays && held.is_none(),
                "held": held.map(|why| why.answer()),
            }));
        }
        let said = json!({"at": last.at, "to": last.to.json(), "newest": last.newest, "builds": builds});
        Ok((said, unproven))
    }

    /// How build `slot` does since `last` put it where it still is. Ready there once is started, whatever came after. The moment it got ready is its machine's
    /// clock, and is only told from the one before; what this controller stamped is held to the moment it was moved. A group says a start that failed once it
    /// waited for it, so one it said in that very second is of before.
    fn moved(&self, slot: &Value, last: &LastMove, moved: &MovedBuild) -> MovedState {
        let row_id = &last.to.row_id;
        if last.to.ready_since(slot, &moved.ready) {
            return MovedState::Started;
        }
        if let Some((_, words)) = self.failures.get(&moved.cell).filter(|(at, _)| *at > moved.at) {
            return MovedState::Failed(json!({"error": words}));
        }
        let build = self.builds.iter().find(|build| build.cell == moved.cell);
        let began = build.and_then(|build| build.ran.as_ref()).filter(|run| run.at >= moved.at);
        let there = began.and_then(|run| run.id.as_ref()).is_some_and(|(_, key)| key == row_id);
        if let Some(words) = build.filter(|_| there).and_then(|build| self.fell(build)) {
            return MovedState::Failed(json!({"error": words}));
        }
        let refusal = StartRefusal::kept(Some(slot));
        if refusal.get("at").and_then(Value::as_i64).is_some_and(|at| at >= moved.at) {
            return MovedState::Failed(refusal);
        }
        MovedState::Waits
    }

    /// The words of the fall of `build`'s last run, by its machine's report; none for a run that goes on or ended by itself.
    fn fell(&self, build: &BuildOn<'_>) -> Option<String> {
        let hosts = Topology::hosts_in(self.doc)?;
        let record = hosts.iter().find(|(host, _)| HostIds::canonical(host) == build.host).map(|(_, record)| record)?;
        let nodes = AssemblyRuns::nodes(record);
        let (_, node) = nodes.into_iter().find(|(cell, node)| cell == build.cell && AssemblyRuns::failed(node))?;
        Some(Coerce::text(node.get("lastError")))
    }

    /// The removal of versions: those that are gone, with what they held, and how each of the others does — `now`, `waits` for its turn, `refused`
    /// (`why`), or `stopped`: the program ended before its turn came.
    fn removal(&self, engine: &str, removal: &Removal) -> Value {
        let now = self.removing.get(engine);
        let left: Vec<Value> = removal
            .left
            .iter()
            .map(|one| {
                let state = match now {
                    Some(version) if *version == one.version => "now",
                    _ if !one.why.is_null() => "refused",
                    Some(_) => "waits",
                    None => "stopped",
                };
                json!({"version": one.version, "bytes": one.bytes, "state": state, "why": one.why})
            })
            .collect();
        let done: Vec<Value> = removal.done.iter().map(|(version, bytes)| json!({"version": version, "bytes": bytes})).collect();
        json!({"at": removal.at, "done": done, "left": left})
    }
}
