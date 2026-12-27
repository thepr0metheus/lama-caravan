//! An assembly taken into an on-demand group (issue #301): held to the rules of a join before its machine is asked for its copies, and once more as
//! it is written, for the machine takes its time and the groups go on meanwhile (issue #763). A machine that still looks for room for the files does
//! not keep who pressed waiting: the assembly waits in the document (`pending.rs`), and joins by the pass (`joins.rs`).

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::pending::Pending;
use super::shelf::{Ask, HeldCopies};
use super::turns::Turn;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::server_cells::ServerCells;
use crate::store::base::Document;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::Value;

/// Who lets an assembly into its group.
#[derive(Clone, Copy)]
pub(super) enum By<'a> {
    /// A press; it asks for the group to be switched on with the assembly while this says so. Whoever pressed hears a rule that refuses it, and the
    /// wait the assembly may stand in goes on.
    Press(&'a dyn Fn() -> bool),
    /// The pass over those that wait. Any refusal ends the wait, and is read in the group's list.
    Pass,
}

impl By<'_> {
    /// Whether the group `group` is to be switched on with `cell` for a reason of its own, beside the wish of a wait; the refusal where the pass lets
    /// in one that waits no more.
    fn switches_on(self, doc: &Document, cell: &str, group: &str) -> Result<bool, AppError> {
        match self {
            Self::Press(switch_on) => Ok(switch_on()),
            Self::Pass if Pending::of(doc, cell).is_some_and(|row| row.joins(group)) => Ok(false),
            Self::Pass => Err(AppError::with_status(format!("{cell} waits for the group {group} no more"), 409)),
        }
    }
}

impl OnDemandGroups<'_> {
    /// The assembly `cellId` added to the group `groupId`, held to every rule of an assembly of a group (`GroupRules::admit_for`): `{groupId,
    /// cellId, switchOn?}`. With `switchOn` true the group is switched on in the same change (issue #454, «взять в группу и включить»,
    /// `GroupRules::join`): the assembly that held the group's card, taken in, keeps running there as the group's own — two requests would
    /// let the group, still off, stop it between them. Its copies are asked of the group's machine's shelf before the group is written
    /// (issue #303): the copy of an assembly of a group begins when it joins it, so that the first change of assemblies does not wait on
    /// it, and a shelf that has no place for them answers in its own words with the group left exactly as it stood.
    ///
    /// The answer says which of the three came of it: the assembly is among the group's `cells`; or it waits among `joining` while its machine
    /// compares old copies to find the room, and joins by itself; or the refusal.
    pub fn add(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let cell = ServerCells::asked_id(body)?;
        let switch_on = Self::switch_on(body)?;
        // Read before anything is waited for: a press of the group's switch from here on is the later word.
        let presses = &self.app.on_demand.presses;
        let pressed = presses.of(&id);
        let switch_on = || switch_on && presses.of(&id) == pressed;
        self.read_pairs(None);
        let turn = self.app.on_demand.turns.take(std::slice::from_ref(&cell));
        drop(self.accept_restarts(Some(&id), [cell.as_str()])?);
        let asked = self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            rules.join(rules.kept.group(&id)?, &cell, switch_on())
        })?;
        let mut held = self.hold_copies(&turn, &asked, std::slice::from_ref(&cell), &Ask::PRESS);
        let group = self.let_in(&turn, &asked, &cell, &mut held, By::Press(&switch_on));
        let group = group.inspect_err(|_| self.forgo(&turn, &held))?;
        let mut answer = self.answer(&group)?;
        Coerce::put(&mut answer, "copies", held.json());
        Ok(answer)
    }

    /// The assembly `cell` written into the group whose machine was `asked` for its files, by the rules as they stand now and by what the machine's
    /// answer `held` comes to: it joins, or its wait for the machine's word is written, the group left as it stands, or it is refused
    /// (`HeldCopies::waits`). Whether the group is switched on with it is the wish of whoever lets it in, or of the wait it stands in: a press again adds
    /// to that wait and takes nothing from it. The group's own switch is what takes the wish back (`Pending::switched`).
    ///
    /// All of it is decided in the write, a refusal too: a row that says one was compared with the very document it stands in.
    pub(super) fn let_in(
        &self,
        turn: &Turn<'_>,
        asked: &OnDemandGroup,
        cell: &str,
        held: &mut HeldCopies,
        by: By<'_>,
    ) -> Result<OnDemandGroup, AppError> {
        let id = &asked.id;
        let (mut waits, mut switched, mut turned_down) = (false, false, None);
        let written = self.write_group(id, [cell], |doc| {
            let rules = GroupRules::of(self.app, &*doc);
            let before = rules.kept.still_there(asked)?;
            let wishes = by.switches_on(doc, cell, id)?;
            let switch_on = wishes || Pending::switches_on(doc, cell, id);
            let joined = rules.folder(&before).and_then(|()| held.waits(self.app, doc)).and_then(|waiting| {
                waits = !waiting.is_empty();
                // While it waits, a press that does not ask for the switch is not refused for it.
                rules.join(before.clone(), cell, if waits { wishes } else { switch_on })
            });
            let joined = match joined {
                Ok(joined) => joined,
                Err(why) => {
                    // Whoever pressed first, and waits, reads the machine's word to a press again.
                    if matches!(by, By::Pass) || held.refusal().is_some() {
                        turned_down = Pending::turned_down(doc, cell, id, &why);
                    }
                    return Err(why);
                }
            };
            if waits {
                Pending::waits(cell, id, switch_on).put(doc);
                return Ok(before);
            }
            switched = joined.on && !before.on;
            Pending::take(doc, cell);
            Ok(joined)
        });
        if let Some(line) = turned_down {
            Log::line(&line);
        }
        let group = written?;
        if waits {
            Log::line(&format!("[on-demand] the group {id}{}", self.waiting(turn, held)));
            return Ok(group);
        }
        let now = self.app.now_whole();
        self.app.on_demand.joined(id, cell, now);
        if switched {
            self.app.on_demand.reset_failures(id, now);
            super::switch::OnDemandSwitch::of(self.app).publish();
            Log::line(&format!("[on-demand] {cell} taken into the group {id}, and the group switched on"));
        }
        Ok(group)
    }
}
