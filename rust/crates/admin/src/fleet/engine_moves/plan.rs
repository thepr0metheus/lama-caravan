//! What putting the builds of an engine on one of its engine IDs does to each (#760): the build as the move leaves it, the settings it loses there and
//! those that begin to act, the build it would repeat, and why one cannot go. The preview and the write read this one plan; the write takes from it only
//! what the asker saw.

use super::BuildOn;
use super::record::{IdSeen, Kept, MovedBuild};
use crate::app::App;
use crate::domain::aliases::{AliasRecord, AliasRoles, Aliases, BuildValues, TurnedValue, ValueTurn};
use crate::domain::assembly::{Assembly, AssemblyFields};
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::{EngineIdRow, EngineIds, OwnLine};
use crate::domain::host::HostRecord;
use crate::domain::installed_engines::{InstalledEngines, Standing};
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::on_demand::silence::Silence;
use crate::fleet::server_cells::{BuildSave, ServerCells};
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// A build as its asker saw it before the move.
#[derive(Debug, Clone)]
pub(super) struct AskedMove {
    cell: String,
    /// The key of the row of the engine ID it was on.
    row_id: String,
    /// The aliases whose values it loses.
    lost: BTreeSet<String>,
    /// The aliases whose values begin to act there.
    woken: BTreeSet<String>,
    /// The cell whose build it repeats there.
    same: Option<String>,
}

impl AskedMove {
    /// The builds of `body`: some, and each once.
    pub(super) fn all(body: &Value) -> Result<Vec<Self>, AppError> {
        let asked = body.get("builds").and_then(Value::as_array).filter(|list| !list.is_empty());
        let asked = asked.ok_or_else(|| AppError::new("builds must name the builds to move"))?;
        let mut seen = BTreeSet::new();
        asked
            .iter()
            .map(|one| {
                let read =
                    Self::read(one).ok_or_else(|| AppError::new("a build to move says its cellId, rowId, lost and same"))?;
                if !seen.insert(read.cell.clone()) {
                    return Err(AppError::new(format!("{} is asked twice", read.cell)));
                }
                Ok(read)
            })
            .collect()
    }

    fn read(raw: &Value) -> Option<Self> {
        let word = |key: &str| raw.get(key).and_then(Value::as_str).map(str::to_string);
        let aliases = |said: &Value| said.as_array()?.iter().map(|id| id.as_str().map(str::to_string)).collect::<Option<_>>();
        // absent-ok: its asker saw none begin to act, and one that does refuses the move.
        let woken = raw.get("woken").map_or_else(|| Some(BTreeSet::new()), aliases)?;
        Some(Self { cell: word("cellId")?, row_id: word("rowId")?, lost: aliases(raw.get("lost")?)?, woken, same: word("same") })
    }
}

/// The build another one repeats on the engine ID they go to.
#[derive(Debug, Clone)]
struct Twin {
    cell: String,
    name: Option<String>,
    /// Whether it stands there already, and not only goes there by this same plan.
    stands: bool,
}

/// A build where it stands before the move.
#[derive(Debug, Clone)]
struct Before {
    cell: String,
    host: String,
    name: Option<String>,
    from: IdSeen,
    writes: bool,
    up: bool,
    health: Option<f64>,
    ready: Value,
    updated_at: Value,
}

impl Before {
    /// `None` for a build that names no engine ID, or whose engine ID names no version: it is moved from none.
    fn of(build: BuildOn<'_>) -> Option<Self> {
        let (number, row_id) = build.id?;
        let said = |field: Option<&Value>| field.cloned().unwrap_or(Value::Null);
        Some(Self {
            cell: build.cell.to_string(),
            name: EngineIds::assembly_name(build.slot),
            from: IdSeen { number, row_id, version: build.version? },
            writes: build.writes,
            up: build.up,
            health: build.slot.get("lastRun").and_then(|run| run.get("healthSeconds")).and_then(Value::as_f64),
            ready: said(build.slot.get("lastRun").and_then(|run| run.get("at"))),
            updated_at: said(build.slot.get("updatedAt")),
            host: build.host,
        })
    }
}

/// One build of the engine and what the move does to it.
#[derive(Debug, Clone)]
pub(super) struct PlannedMove {
    before: Before,
    turned: Vec<TurnedValue>,
    same: Option<Twin>,
    /// Where its on-demand group puts it at its next start, by the group's own rule (`OnDemandGroups::card_fit`); null for one of no group. What it takes
    /// of a card is unknown on a new version: the card that takes it has it alone at that start (`CellView::start_need`), and there may be none that does.
    fit: Value,
    /// Its machine by its name, where the machine is silent: what `running` says is of its last report, and nothing starts there till it answers (#772).
    silent: Option<String>,
    /// Whether the caravan stopped it for the version it stands on and it did not start there: the move starts it, as it restarts one that runs (#772).
    owed: bool,
    /// The build as the move leaves it, or why it cannot go.
    slot: Result<Value, AppError>,
}

impl PlannedMove {
    fn json(&self) -> Value {
        let said = |one: &TurnedValue| json!({"alias": one.alias, "name": one.name, "value": one.value});
        let lost = self.lost().map(|one| {
            let mut lost = said(one);
            Coerce::put(&mut lost, "known", json!(one.turn == ValueTurn::NotTaken));
            lost
        });
        let (lost, woken) = (lost.collect::<Vec<_>>(), self.woken().map(said).collect::<Vec<_>>());
        let Before { cell, host, name, from, up, .. } = &self.before;
        let mut plan = json!({
            "cellId": cell, "hostId": host, "name": name, "from": from.json(), "running": up, "silent": self.silent, "starts": self.owed, "cardFit": self.fit, "lost": lost, "woken": woken,
            "same": self.same.as_ref().map(|twin| json!({"cellId": twin.cell, "name": twin.name, "stands": twin.stands})),
            "refused": self.slot.as_ref().err().map(AppError::answer),
        });
        if let Some(seconds) = self.before.health.filter(|_| *up) {
            Coerce::put(&mut plan, "healthSeconds", json!(seconds));
        }
        plan
    }

    /// The values it loses there.
    fn lost(&self) -> impl Iterator<Item = &TurnedValue> {
        self.turned.iter().filter(|one| one.turn.leaves())
    }

    /// The values that begin to act there.
    fn woken(&self) -> impl Iterator<Item = &TurnedValue> {
        self.turned.iter().filter(|one| !one.turn.leaves())
    }

    /// Whether it is what its asker saw.
    fn seen_as(&self, asked: &AskedMove) -> bool {
        self.before.from.row_id == asked.row_id
            && self.lost().map(|one| &one.alias).eq(&asked.lost)
            && self.woken().map(|one| &one.alias).eq(&asked.woken)
            && self.same.as_ref().map(|twin| &twin.cell) == asked.same.as_ref()
    }

    /// The build as the move made `at` leaves it, and what is kept of it for its way back.
    pub(super) fn go(self, at: i64) -> Result<(Value, MovedBuild), AppError> {
        let dropped: Map<String, Value> = self.lost().map(|one| (one.alias.clone(), one.value.clone())).collect();
        let Before { cell, name, from, ready, updated_at, .. } = self.before;
        let slot = self.slot.map_err(|why| Self::changed(&cell, name.as_deref(), &why.message))?;
        Ok((slot, MovedBuild { cell, name, from, at, dropped, ready, updated_at }))
    }

    fn changed(cell: &str, name: Option<&str>, why: &str) -> AppError {
        let build = name.map_or_else(|| cell.to_string(), |name| format!("{name} ({cell})"));
        AppError::with_status(
            format!("{build} is not what it was as the window opened: {why}. Nothing was moved: open it again"),
            409,
        )
        .said("engineMoveChanged", [("build", build)])
    }
}

/// What a move of an engine's builds to one of its engine IDs does.
pub(super) struct MovePlan {
    to: IdSeen,
    /// Whether the start line of that engine ID writes settings at all (`BuildOn::line_writes`): where it writes none, that is why each build loses its own.
    takes: bool,
    moves: Vec<PlannedMove>,
}

impl MovePlan {
    /// The plan of each build of `engine` that stands on another version than `to`, by `doc`, of which nothing is written. A build that names no engine
    /// ID is on none, and is not moved.
    pub(super) fn of(app: &App, doc: &mut Document, engine: &str, to: &IdSeen) -> Result<Self, AppError> {
        let target = Self::target(app, doc, engine, to)?;
        let aliases = Aliases::rows(doc, &app.runners)?.0;
        let fields = AssemblyFields::read(&app.runners)?.placed_by(&AliasRoles::of(doc, &app.runners)?);
        let assembly = |slot: &Value| fields.assembly(&AssemblyFields::of_slot(slot)).on(Some(&target.number));
        let builds = BuildOn::all(doc, &app.runners)?.into_iter().filter(|build| build.engine == engine);
        let (stand, others): (Vec<_>, Vec<_>) =
            builds.partition(|build| build.id.as_ref().is_some_and(|(number, _)| *number == target.number));
        let mut there: Vec<(Twin, String, Assembly)> = stand
            .iter()
            .map(|build| {
                let twin = Twin { cell: build.cell.to_string(), name: EngineIds::assembly_name(build.slot), stands: true };
                (twin, build.host.clone(), assembly(build.slot))
            })
            .collect();
        let others = others.into_iter().filter(|build| build.version.as_deref() != Some(to.version.as_str()));
        let others: Vec<Before> = others.filter_map(Before::of).collect();
        let owed = Self::owed(app, doc, engine)?;
        let mut moves = Vec::new();
        for before in others {
            let silent = Silence::holds(app, doc, &before.host).then(|| HostRecord::shown_name(doc, &before.host));
            let owed = owed.contains(&before.cell);
            moves.push(match Self::moved(app, doc, &aliases, &target, to, &before) {
                Ok((slot, turned)) => {
                    let mine = assembly(&slot);
                    let twin = there.iter().find(|(_, host, other)| *host == before.host && mine.same_as(other));
                    let same = twin.map(|(twin, ..)| twin.clone());
                    let goes = Twin { cell: before.cell.clone(), name: before.name.clone(), stands: false };
                    there.push((goes, before.host.clone(), mine));
                    let fit = OnDemandGroups::card_fit(app, doc, &fields, &before.cell, &slot);
                    PlannedMove { before, turned, same, fit, silent, owed, slot: Ok(slot) }
                }
                Err(why) => {
                    PlannedMove { before, turned: Vec::new(), same: None, fit: Value::Null, silent, owed, slot: Err(why) }
                }
            });
        }
        Ok(Self { to: to.clone(), takes: BuildOn::line_writes(Some(&target), app.runners.get(engine)), moves })
    }

    /// The builds of `engine` the caravan owes a start (`Restart::is_due`): those it stopped for a version they did not start on, till they get ready or a person says a
    /// word of them.
    fn owed(app: &App, doc: &Document, engine: &str) -> Result<BTreeSet<String>, AppError> {
        let mut kept = Kept::of(doc, engine)?;
        kept.forget_resolved(doc, &BuildOn::all(doc, &app.runners)?);
        Ok(kept.restarts.into_iter().filter(|job| job.is_due()).map(|job| job.cell).collect())
    }

    /// The row builds go to: the one the asker saw, of the version they saw, ready to start them.
    fn target(app: &App, doc: &Document, engine: &str, to: &IdSeen) -> Result<EngineIdRow, AppError> {
        let said = || [("engine", engine.to_string()), ("version", to.version.clone()), ("number", to.number.clone())];
        let row = Self::row(app, doc, engine, to)?.filter(|(_, version)| *version == to.version);
        let (row, _) = row.ok_or_else(|| {
            AppError::with_status(
                format!("engine ID {} is no more {} {}: open the window again", to.number, engine, to.version),
                409,
            )
            .said("engineMoveTargetGone", said())
        })?;
        if row.offers.commands_waiting() > 0 {
            let words = format!("{} has commands an agent offered: take or decline them first", row.number);
            return Err(AppError::with_status(words, 409).said("engineMoveOffersWait", said()));
        }
        match row.launch.as_ref().and_then(|launch| launch.refusal()) {
            Some(refusal) => Err(refusal.error(&row.number)),
            None => Ok(row),
        }
    }

    /// The row of `engine` that `seen` is, and the version it names now (`IdSeen::among`).
    pub(super) fn row(app: &App, doc: &Document, engine: &str, seen: &IdSeen) -> Result<Option<(EngineIdRow, String)>, AppError> {
        let (rows, pins) = (EngineIds::rows(doc, &app.runners)?, EnginePins::of(doc, &app.runners)?);
        Ok(seen.among(&rows, &pins, engine).map(|(row, version)| (row.clone(), version.to_string())))
    }

    /// The build of `before` on engine ID `target`, and its values that turn there.
    fn moved(
        app: &App,
        doc: &mut Document,
        aliases: &[AliasRecord],
        target: &EngineIdRow,
        to: &IdSeen,
        before: &Before,
    ) -> Result<(Value, Vec<TurnedValue>), AppError> {
        // absent-ok: the engine of a row that `target` found.
        let engine = target.engine.as_deref().unwrap_or_default();
        let slot = Topology::slots_in(doc).and_then(|slots| slots.get(&before.cell)).cloned().unwrap_or(Value::Null);
        let from = before.writes.then_some(before.from.number.as_str());
        let there = BuildOn::line_writes(Some(target), app.runners.get(engine)).then_some(target.number.as_str());
        let (taken, turned) = Self::values(app, target, &slot)?.taken_from(aliases, from, there);
        Self::stands(doc, &before.host, engine, &to.version)?;
        Ok((Self::put_on(app, doc, &before.cell, &slot, target, &taken)?, turned))
    }

    /// Whether a build on engine ID `row` keeps its values, by the rule of every save (`OwnLine::values_kept`).
    fn kept_on(app: &App, row: &EngineIdRow) -> bool {
        // absent-ok: a row that names no engine starts by no runner's line.
        OwnLine::values_kept(Some(row), app.runners.get(row.engine.as_deref().unwrap_or_default()))
    }

    /// The values build `slot` brings to engine ID `row`. One that has none yet starts on no engine ID that keeps them.
    pub(super) fn values(app: &App, row: &EngineIdRow, slot: &Value) -> Result<BuildValues, AppError> {
        if Self::kept_on(app, row) { BuildValues::for_start(slot) } else { BuildValues::of_slot(slot) }
    }

    /// Build `slot` of cell `cell` put on engine ID `row` with `values`. Where the engine ID keeps none they lie in the build, silent, as the record of a start
    /// leaves them (`BuildSave::started`): any other save would let them go unnamed.
    pub(super) fn put_on(
        app: &App,
        doc: &mut Document,
        cell: &str,
        slot: &Value,
        row: &EngineIdRow,
        values: &BuildValues,
    ) -> Result<Value, AppError> {
        let (kept, number, said) = (Self::kept_on(app, row), json!(row.number), values.json());
        let (sent, lying) = if kept { (Some(&said), None) } else { (None, Some(slot)) };
        let save = BuildSave { engine_id: Some(&number), values: sent, started: lying, kept: true, ..BuildSave::default() };
        let host = Coerce::stripped(slot.get("hostId"));
        let mut put = ServerCells::of(app).saved_slot(doc, &host, cell, &save, None)?;
        if !kept && (put.get(BuildValues::KEY).is_some() || !values.is_empty()) {
            Coerce::put(&mut put, BuildValues::KEY, said);
        }
        Ok(put)
    }

    /// Refuses a version machine `host` does not have whole: a build put on it would not start.
    pub(super) fn stands(doc: &Document, host: &str, engine: &str, version: &str) -> Result<(), AppError> {
        let record = Topology::hosts_in(doc).and_then(|hosts| hosts.get(host));
        match InstalledEngines::standing(record.and_then(|record| record.get("installedEngines")), engine, version) {
            Standing::Installed(_) => Ok(()),
            Standing::Said(_) | Standing::Absent | Standing::Unknown => {
                let name = HostRecord::shown_name(doc, host);
                Err(AppError::with_status(format!("{name} has no whole {version} of {engine}"), 409)
                    .said("engineVersionNotThere", [("version", version), ("host", &name)]))
            }
        }
    }

    /// `{engine, to, takesSettings, builds}`: what the window shows.
    pub(super) fn json(&self, engine: &str) -> Value {
        let builds: Vec<Value> = self.moves.iter().map(PlannedMove::json).collect();
        json!({"ok": true, "engine": engine, "to": self.to.json(), "takesSettings": self.takes, "builds": builds})
    }

    /// The moves of `asked`, each as its asker saw it: one that is not refuses them all.
    pub(super) fn chosen(mut self, doc: &Document, asked: &[AskedMove]) -> Result<Vec<PlannedMove>, AppError> {
        asked
            .iter()
            .map(|one| {
                let at = self.moves.iter().position(|planned| planned.before.cell == one.cell);
                match at.map(|at| self.moves.swap_remove(at)) {
                    Some(planned) if planned.seen_as(one) => Ok(planned),
                    Some(planned) => Err(PlannedMove::changed(
                        &one.cell,
                        planned.before.name.as_deref(),
                        "its engine ID or its settings changed",
                    )),
                    None => {
                        let slot = Topology::slots_in(doc).and_then(|slots| slots.get(&one.cell));
                        let name = slot.and_then(EngineIds::assembly_name);
                        let why = if slot.is_some() { "it is on another version now" } else { "it is deleted" };
                        Err(PlannedMove::changed(&one.cell, name.as_deref(), why))
                    }
                }
            })
            .collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test stops where it found something wrong")]

    use super::*;

    #[test]
    fn a_request_names_each_build_once_with_what_its_asker_saw() {
        let build = |cell: &str| json!({"cellId": cell, "rowId": "r-1", "lost": ["a"], "same": null});
        assert_eq!(AskedMove::all(&json!({"builds": [build("c1"), build("c2")]})).unwrap().len(), 2);
        let (mut unsaid, mut unread) = (build("c1"), build("c1"));
        Coerce::take(&mut unsaid, "lost");
        Coerce::put(&mut unread, "woken", json!("a"));
        for refused in [
            json!({}),
            json!({"builds": []}),
            json!({"builds": [build("c1"), build("c1")]}),
            json!({"builds": [unsaid]}),
            json!({"builds": [unread]}),
        ] {
            assert_eq!(AskedMove::all(&refused).unwrap_err().status, 400, "{refused}");
        }
    }
}
