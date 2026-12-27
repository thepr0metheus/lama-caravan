//! An assembly that leaves its group: taken out of it by its operator, with the group deleted, with itself deleted, or gone to another machine with
//! all of its machine's. The group is written at once and its machine is told after, in the assembly's turn (`turns.rs`, issue #763): the other
//! groups wait for no machine.
//!
//! What a removal does to the machine (issue #354): an assembly on the group's machine stops (issue #333, the owner: «и её остановка»). One the
//! group keeps but that is gone from its machine — deleted, or moved to another machine — is taken out of the list and nothing else: its row says
//! «this assembly is no longer on the machine», and the operator who clears it asked for no stop. A stop sent there would reach the machine it was
//! moved to, where it may serve.
//!
//! Decided under the lock the removal takes it out under, from the slot read there: the stop goes to the machine that reading named,
//! and a move a moment after the lock never redirects it.

use super::OnDemandGroups;
use super::admission::{Gone, Here, Kept};
use super::departure::Departure;
use super::hands::ScoutHands;
use super::pending::{Pending, Stands};
use crate::app::App;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::engine_moves::{EngineMoves, PersonsWord};
use crate::fleet::server_cells::ServerCells;
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl OnDemandGroups<'_> {
    /// The group named `groupId` deleted: its assemblies are no group's any more, and stay what they are — running ones keep running,
    /// as the group's window promises before the delete («сборки останутся там, где работают»). Unlike an assembly taken out of a group
    /// (`remove`), which stops: the owner's decision of 2026-11-30 names that one, and the delete is not decided yet.
    pub fn delete(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let gone = self.drop_group(&id)?.ok_or_else(|| AppError::with_status(format!("no on-demand group {id}"), 404))?;
        let (record, waited) = gone;
        // The machine's shelf is told to stop holding the copies of a group that is no more, and it deletes nothing: the files its
        // assemblies left there stay, and are ordinary copies of the shelf from this moment (issue #303). A record that does not read as a
        // group — one of three cards — names its machine and its assemblies all the same (`named`).
        let copies = match OnDemandGroup::named(&record) {
            Ok((host, mut cells)) => {
                for cell in &cells {
                    self.app.on_demand.stops.forget(cell);
                }
                cells.extend(waited);
                self.released(&host, &cells)
            }
            // A record that names neither machine nor assembly has no word to take back, and that is said here, not left out.
            Err(why) => json!({"asked": false, "why": format!("the record of the group {id} did not read: {why}")}),
        };
        Log::line(&format!("[on-demand] group {id} deleted"));
        Ok(json!({"ok": true, "groupId": id, "copies": copies}))
    }

    /// The record of the group `id` out of the document, and its swap out of the switch's memory, between two of its passes. Those that waited to
    /// join it wait for nobody any more: they come with the record. Whoever would read of a refusal reads that there is no group.
    fn drop_group(&self, id: &str) -> Result<Option<(Value, Vec<String>)>, AppError> {
        let _membership = self.accept_leaving(id, None)?;
        // Pending members are not in the group yet. Deleting it would release their files too.
        for row in self.app.admin.read(Pending::all).into_iter().filter(|row| row.joins(id)) {
            EngineMoves::of(self.app).lets_go(id, Some(&row.cell))?;
        }
        let gone = self.app.admin.saving(|doc| {
            let groups = doc.get_mut("topology").and_then(|topology| topology.get_mut(Self::SECTION));
            let record = groups.and_then(Value::as_object_mut).and_then(|groups| groups.shift_remove(id))?;
            // A record that names no assembly says it in the answer (`delete`).
            if let Ok((_, cells)) = OnDemandGroup::named(&record) {
                EngineMoves::heard(doc, &cells, PersonsWord::DeleteGroup);
            }
            Some((record, Pending::take_all(doc, id)))
        });
        if gone.is_some() {
            self.app.on_demand.swaps().remove(id);
        }
        Ok(gone)
    }

    /// The assembly `cellId` taken out of the group `groupId`: one on the group's machine stops (issue #333, the owner: «и её
    /// остановка»), whether it was on the cards or not, and keeps what its last run took. One gone from that machine — deleted, or moved
    /// to another — only leaves the list: no stop is sent anywhere (issue #354, `Leaving`). What was done is `stopped`; the group is no
    /// less without it where the stop failed. One that waits to join the group waits no more, and one that was refused leaves the list: nothing
    /// is stopped (issue #763). With `waiting` true only these two are meant, and one that joined meanwhile is refused.
    pub fn remove(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let cell = ServerCells::asked_id(body)?;
        let waiting = Coerce::truthy(body.get("waiting"));
        // The group's turn too: until the stop ends, the switch starts nobody on the card this one still holds.
        let mut turn = self.app.on_demand.turns.take(&[cell.clone(), id.clone()]);
        let (group, leaving) = self.leave(&id, &cell, waiting)?;
        Log::line(&leaving.line(&cell, &id));
        let stopped = leaving.act(self.app, &cell);
        if leaving == Leaving::Draining {
            super::switch::OnDemandSwitch::of(self.app).publish();
        }
        turn.give_back(&id);
        let mut answer = self.answer(&group)?;
        Coerce::put(&mut answer, "stopped", stopped);
        // The shelf of the group's machine stops holding the copies of an assembly that left the group, and deletes nothing: its files stay
        // where they lie, and a trim that needs the place may give them up from now on (issue #303, the owner: «этот наряд их не удаляет»).
        let told = (leaving != Leaving::Read).then(|| self.take_back(&turn, &group.host, &cell));
        Coerce::put(&mut answer, "copies", json!({"machine": group.host, "copies": told.into_iter().collect::<Vec<Value>>()}));
        Ok(answer)
    }

    /// The assembly `cell` out of the record of the group `id`, or out of those that wait to join it, between two passes of the switch: the group
    /// without it, and what that does to its machine. Only one that waits, or was refused, where `waiting` says so.
    fn leave(&self, id: &str, cell: &str, waiting: bool) -> Result<(OnDemandGroup, Leaving), AppError> {
        let _membership = self.accept_leaving(id, Some(cell))?;
        let run = Departure::before_removal(self.app, id, cell);
        let mut left = self.app.admin.saving(|doc| {
            let kept = Kept::of(&*doc);
            let mut group = kept.group(id)?;
            if !group.cells.iter().any(|other| other == cell) {
                let row = Pending::of(doc, cell).filter(|row| row.group() == Some(id));
                let row = row.ok_or_else(|| AppError::with_status(format!("{cell} is no assembly of the group {id}"), 404))?;
                Pending::take(doc, cell);
                return Ok((group, if row.joins(id) { Leaving::Waited } else { Leaving::Read }));
            }
            if waiting {
                let words = format!("{cell} joined the group {id} meanwhile: it is no longer waiting, and nothing was stopped");
                return Err(AppError::with_status(words, 409).said("onDemandJoinedMeanwhile", [("cell", cell)]));
            }
            let leaving = Leaving::of(kept.standing(&group, cell));
            group.cells.retain(|other| other != cell);
            Self::put(doc, &group);
            Pending::take(doc, cell);
            EngineMoves::heard(doc, &[cell.to_string()], PersonsWord::PutOff);
            // The card its group put it on is the group's word: out of the group, it starts as its settings say (issue #317).
            if let Some(slot) = Topology::of(doc).find_slot(cell) {
                Coerce::take(slot, Self::PLACED);
            }
            Ok((group, leaving))
        })?;
        self.app.on_demand.left(id, cell);
        if matches!(left.1, Leaving::Stops { .. })
            && let Some(run) = run
        {
            run.wait(self.app, id, cell);
            left.1 = Leaving::Draining;
        }
        Ok(left)
    }

    /// The assembly `cell` taken out of every group: its slot is deleted (`ServerCells::delete_slot`), and a group would say it gone for
    /// ever. The groups it left, as they are without it, and the one it waited to join: their machines keep its copies until they are told
    /// (`released`).
    pub fn let_go(doc: &mut Document, cell: &str) -> Vec<OnDemandGroup> {
        let mut left = Self::each(doc, |group| {
            let before = group.cells.len();
            group.cells.retain(|other| other != cell);
            group.cells.len() != before
        });
        if let Some(Stands::Waits { group, .. }) = Pending::take(doc, cell).map(|row| row.stands) {
            left.extend(Kept::of(&*doc).group(&group));
        }
        left
    }

    /// The groups of machine `from` go to machine `to` with its assemblies (`ServerCells::move_host_cells`): a group lives where its
    /// assemblies are. The assemblies of the groups that went, and those that wait to join them: what the machine `from` keeps copies of until
    /// it is told (`released`). The machine `to` is told by the pass what it keeps now (`joins.rs`, issue #763).
    pub fn follow_move(doc: &mut Document, from: &str, to: &str) -> Vec<String> {
        let went = Self::each(doc, |group| {
            let moves = group.host == from;
            if moves {
                group.host = to.to_string();
            }
            moves
        });
        let mut told = Vec::new();
        for group in went {
            for cell in &group.cells {
                Pending { cell: cell.clone(), stands: Stands::Moved }.put(doc);
            }
            let waits = Pending::all(doc).into_iter().filter(|row| row.joins(&group.id)).map(|row| row.cell);
            told.extend(group.cells.into_iter().chain(waits));
        }
        told
    }

    /// `change` over each group that reads, kept where it says it changed the group; those groups, as they are now.
    fn each(doc: &mut Document, mut change: impl FnMut(&mut OnDemandGroup) -> bool) -> Vec<OnDemandGroup> {
        let groups = Kept::of(&*doc).groups().into_iter().filter_map(|(_, read)| read.ok());
        let mut changed = Vec::new();
        for mut group in groups {
            if change(&mut group) {
                Self::put(doc, &group);
                changed.push(group);
            }
        }
        changed
    }
}

/// What leaving the group does to the assembly's machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Leaving {
    /// It stops on `host`, the group's machine as its slot named it.
    Stops { host: String },
    /// The switch owns this stop until the last answer ends.
    Draining,
    /// No stop is sent anywhere: it is gone from the group's machine, as said.
    Kept(Gone),
    /// It was no assembly of the group yet, and waits to be one no more: nothing of it ran for the group.
    Waited,
    /// It was refused, and whoever takes it out of the list has read why: there is nothing to tell its machine.
    Read,
}

impl Leaving {
    /// What leaving does to an assembly that stands as `standing` to its group.
    pub(super) fn of(standing: Result<Here<'_>, Gone>) -> Self {
        match standing {
            Ok(here) => Self::Stops { host: here.host },
            Err(gone) => Self::Kept(gone),
        }
    }

    /// The journal's line of `cell` taken out of the group `group`: where it stops, or that nothing was stopped and why.
    pub(super) fn line(&self, cell: &str, group: &str) -> String {
        match self {
            Self::Stops { host } => format!("[on-demand] {cell} taken out of the group {group}: it stops on {host}"),
            Self::Draining => format!("[on-demand] {cell} taken out of {group}: stopping after its last answer"),
            Self::Kept(gone) => format!("[on-demand] {cell} taken out of the group {group}: {}", Self::why(cell, gone)),
            Self::Waited => format!("[on-demand] {cell} waits to join the group {group} no more: cancelled"),
            Self::Read => format!("[on-demand] {cell} did not join the group {group}: its refusal was read"),
        }
    }

    /// The stop of `cell` done, as the answer says it (`stopped`): `{sent: true, hostId, ok}` with the machine's words where it did not
    /// stop, or `{sent: false, why}` where none was sent.
    pub(super) fn act(&self, app: &App, cell: &str) -> Value {
        let host = match self {
            Self::Stops { host } => host,
            Self::Draining => return json!({"sent":false,"why":format!("{cell} will stop after its last answer")}),
            Self::Kept(gone) => return json!({"sent": false, "why": Self::why(cell, gone)}),
            Self::Waited | Self::Read => {
                return json!({"sent": false, "why": format!("{cell} was no assembly of the group: nothing was stopped")});
            }
        };
        let mut answer = json!({"sent": true, "hostId": host});
        match (ScoutHands { app }).stop_on(host, cell) {
            Ok(()) => Coerce::put(&mut answer, "ok", json!(true)),
            Err(error) => Coerce::extend(&mut answer, &json!({"ok": false, "error": error.message})),
        }
        answer
    }

    fn why(cell: &str, gone: &Gone) -> String {
        format!("{cell}: {} — only its record left the group, nothing was stopped", gone.words())
    }
}
