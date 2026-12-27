//! The pass over the assemblies that wait for their group's machine (issue #763, `pending.rs`). It asks each machine again until it says whether it
//! keeps the files, and holds the rules of a join to the document as it stands at every ask: the group, the assembly, its settings and the cards may
//! all have changed since somebody pressed, and no door that changes them knows of a wait. On a thread of its own: a machine that is slow to answer
//! holds up no pass of the switch.

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use super::joining::By;
use super::pending::{Pending, Stands};
use super::shelf::{Ask, HeldCopies};
use super::silence::Silence;
use super::transfer::Admission;
use super::turns::Turn;
use crate::app::App;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::scout::ScoutCall;
use crate::store::base::Document;
use plumbing::log::Log;
use rules::{AppError, GroupCopies};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What the machine last said of an assembly that waits. It is the pass's own memory: after a restart the machine is asked again in a second.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Look {
    /// It finds room: the copy it compares, and how far — or no copy, between two of them.
    Checking(Value),
    /// It said nothing to go by, and why.
    Silent(String),
}

impl Look {
    /// What a machine that looks for room says of it.
    pub(super) fn of_answer(answer: &Value) -> Self {
        Self::Checking(answer[GroupCopies::CHECKING].clone())
    }
}

/// The last words of the machines, by the assembly.
#[derive(Default)]
pub(super) struct Looks {
    said: Mutex<BTreeMap<String, Look>>,
}

impl Looks {
    pub(super) fn heard(&self, cell: &str, look: Look) {
        self.last_words().insert(cell.to_string(), look);
    }

    /// A restart interrupts the comparison. Its progress is unknown until the machine answers again.
    fn interrupted(&self, cell: &str) {
        self.last_words().remove(cell);
    }

    /// Only the words about those that wait are kept.
    fn only(&self, rows: &[Pending]) {
        self.last_words().retain(|cell, _| rows.iter().any(|row| row.cell == *cell));
    }

    pub(super) fn of(&self, cell: &str) -> Option<Look> {
        self.last_words().get(cell).cloned()
    }

    fn last_words(&self) -> MutexGuard<'_, BTreeMap<String, Look>> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a look of the pass does about the row of an assembly.
enum Next {
    /// The machine of this group is asked for the files.
    Asks(OnDemandGroup),
    /// Nothing is waited for any more, or nobody is left to read of a refusal: the row goes.
    Over,
    /// Nothing: a refusal stands until somebody has read it.
    Rests,
}

impl OnDemandGroups<'_> {
    /// The pass on its thread, as often as the switch has its own (`OnDemandSwitch::watch`).
    pub fn watch_joins(app: &Arc<App>) {
        let every = Duration::from_secs_f64(app.paths.on_demand_tick);
        let app = Arc::clone(app);
        plumbing::Ticking::in_background("on-demand-joins", every, move || OnDemandGroups::of(&app).settle_joins());
    }

    /// One look at every assembly that waits. One whose machine is spoken with now, by an add or a cancel, is looked at by the next pass.
    pub fn settle_joins(&self) {
        let rows = self.app.admin.read(Pending::all);
        self.app.on_demand.looks.only(&rows);
        for row in rows {
            if let Some(turn) = self.app.on_demand.turns.try_take(&row.cell) {
                self.settle(&turn, &row.cell);
            }
        }
    }

    /// A pending join names its group. A transferred member already belongs to one.
    fn pending_membership(&self, cell: &str) -> Result<MutexGuard<'_, ()>, AppError> {
        let group = self.app.admin.read(|doc| {
            let row = Pending::of(doc, cell)?;
            row.group().map(str::to_string).or_else(|| Kept::of(doc).group_of(cell).map(|group| group.id))
        });
        self.accept_restarts(group.as_deref(), [cell]).inspect_err(|_| self.app.on_demand.looks.interrupted(cell))
    }

    /// The assembly `cell` one step on: its machine asked, and what it said done.
    fn settle(&self, turn: &Turn<'_>, cell: &str) {
        if self.pending_membership(cell).is_err() {
            return;
        }
        let asked = match self.app.admin.read(|doc| self.next(doc, cell)) {
            Ok(Next::Asks(group)) => group,
            Ok(Next::Rests) => return,
            Ok(Next::Over) | Err(_) => return self.ends(turn, cell, |doc| self.next(doc, cell)),
        };
        if self.unheard(&asked.host) {
            return self.app.on_demand.looks.heard(cell, Look::Silent(format!("{} does not report", asked.host)));
        }
        let mut held = self.hold_copies(turn, &asked, &[cell.to_string()], &Ask::AGAIN);
        // A wait that goes on is no change of the document: whatever else came of the ask is decided in the write that does it.
        if self.app.admin.read(|doc| held.waits(self.app, doc)).is_ok_and(|waits| !waits.is_empty()) {
            // Even without a write, an answer for outdated settings would let the machine release the files.
            if self.pending_membership(cell).is_err() {
                return;
            }
            drop(self.waiting(turn, &held));
        } else if asked.cells.iter().any(|one| one == cell) {
            self.told(turn, &asked, cell, held);
        } else {
            match self.let_in(turn, &asked, cell, &mut held, By::Pass) {
                Ok(group) if group.cells.iter().any(|one| one == cell) => {
                    Log::line(&format!("[on-demand] {cell} joined the group {}: its machine keeps its files", asked.id));
                }
                Ok(_) => {}
                // A restart won during the ask. The pending row still owns its files and retries next pass.
                Err(why) if why.said.as_ref().is_some_and(|said| said.key == "engineRestartBusy") => {
                    self.app.on_demand.looks.interrupted(cell);
                }
                Err(_) => drop(self.take_back(turn, &asked.host, cell)),
            }
        }
    }

    /// What is to be done about the row of `cell` by the rules as they stand in `doc`; the refusal where the assembly may not join the group it waits
    /// for now. What runs on the cards is weighed when it joins, not before.
    fn next(&self, doc: &Document, cell: &str) -> Result<Next, AppError> {
        let Some(row) = Pending::of(doc, cell) else {
            return Ok(Next::Rests);
        };
        let rules = GroupRules::of(self.app, doc);
        let gone = |id: &String| rules.kept.section(Self::SECTION).is_none_or(|groups| !groups.contains_key(id));
        let holder = rules.kept.group_of(cell);
        match &row.stands {
            // Files with nowhere to lie come at its first start, as those with no room do (`told`).
            Stands::Moved => Ok(holder.filter(|group| rules.folder(group).is_ok()).map_or(Next::Over, Next::Asks)),
            Stands::Refused { group, .. } => Ok(if gone(group) || holder.is_some() { Next::Over } else { Next::Rests }),
            Stands::Waits { group, .. } if gone(group) || holder.as_ref().is_some_and(|holder| holder.id == *group) => {
                Ok(Next::Over)
            }
            Stands::Waits { group, .. } => {
                let group = rules.kept.group(group)?;
                rules.belongs(&group, cell, &Admission::Add)?;
                rules.folder(&group)?;
                Ok(Next::Asks(group))
            }
        }
    }

    /// The machine that was `asked` gave its word on the files of `cell`, which is the group's already and stays there whatever that word is: files with
    /// no room come at its first start. The row goes with the word, but not where the group has left that machine, nor with a word on files of before.
    fn told(&self, turn: &Turn<'_>, asked: &OnDemandGroup, cell: &str, mut held: HeldCopies) {
        let mut refusal = None;
        self.ends(turn, cell, |doc| {
            if Kept::of(doc).still_there(asked).is_err() {
                return Ok(Next::Rests);
            }
            match held.waits(self.app, doc) {
                Ok(waits) if !waits.is_empty() => return Ok(Next::Rests),
                Ok(_) => {}
                Err(why) => refusal = Some(why),
            }
            Ok(Next::Over)
        });
        drop(self.waiting(turn, &held));
        if let Some(why) = refusal.filter(|why| !ScoutCall::wrong_machine(why)) {
            Log::line(&format!("[on-demand] {cell} stays in the group {}, though {}", asked.id, why.message));
        }
    }

    /// The row of `cell` ends as `decides` by the document of this very write: somebody may have changed it since any look before. It is over, and the
    /// row goes; or a refusal stands in the group's list until somebody has read it. The machine keeps the files only where a group holds the assembly.
    fn ends(&self, turn: &Turn<'_>, cell: &str, decides: impl FnOnce(&Document) -> Result<Next, AppError>) {
        let Ok(membership) = self.pending_membership(cell) else { return };
        let mut turned_down = None;
        let host = self.app.admin.saving(|doc| match (decides(doc), Pending::of(doc, cell)?.stands) {
            (Ok(Next::Over), _) => {
                Pending::take(doc, cell);
                Kept::of(&*doc).slot(cell)?.get("hostId")?.as_str().map(str::to_string)
            }
            (Err(why), Stands::Waits { group, .. }) => {
                turned_down = Pending::turned_down(doc, cell, &group, &why);
                Kept::of(&*doc).group(&group).ok().map(|group| group.host)
            }
            _ => None,
        });
        drop(membership);
        if let Some(line) = turned_down {
            Log::line(&line);
        }
        if let Some(host) = host {
            drop(self.take_back(turn, &host, cell));
        }
    }

    /// Whether the machine `host` does not report (`Silence`): it is not asked, and the wait goes on.
    fn unheard(&self, host: &str) -> bool {
        let seen = self.app.admin.read(|doc| Kept::of(doc).section("hosts")?.get(host)?.get("lastSeen")?.as_f64());
        Silence::since(self.app, seen, self.app.now()).is_some()
    }
}

impl GroupRules<'_, '_> {
    /// The rows of those that wait to join `group` and of those it did not take, in the order they were asked into it: `{cellId, name, state,
    /// switchOn, checking, why, refused}`. `state` — `looking` for room there, `checking` a copy (`checking`: which one, and how far), `coming`: the
    /// files of the assembly's former settings are still on their way, and those of now come after them, `silent` (`why`), or `refused`, the refusal as
    /// an answer says it. `switchOn` — the group comes on with the assembly.
    pub(super) fn joining(&self, group: &OnDemandGroup) -> Vec<Value> {
        let rows = Pending::all(self.kept.doc()).into_iter().filter(|row| row.group() == Some(&group.id));
        rows.map(|row| {
            let slot = self.kept.slot(&row.cell);
            let look = self.app.on_demand.looks.of(&row.cell);
            let switch_on = matches!(row.stands, Stands::Waits { switch_on: true, .. });
            let (mut checking, mut why, mut refused) = (Value::Null, Value::Null, Value::Null);
            let state = match (row.stands, look) {
                (Stands::Refused { why, .. }, _) => {
                    refused = why;
                    "refused"
                }
                (_, Some(Look::Checking(how_far))) if how_far.get("file").is_some() => {
                    checking = how_far;
                    "checking"
                }
                (_, Some(Look::Checking(how_far))) if how_far.get(GroupCopies::COMING).is_some() => "coming",
                (_, Some(Look::Silent(words))) => {
                    why = json!(words);
                    "silent"
                }
                _ => "looking",
            };
            json!({"cellId": row.cell, "name": slot.map(|slot| self.name(&row.cell, slot)), "state": state, "switchOn": switch_on,
                "checking": checking, "why": why, "refused": refused})
        })
        .collect()
    }
}
