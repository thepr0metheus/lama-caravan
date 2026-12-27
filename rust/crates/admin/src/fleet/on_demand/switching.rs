//! The switch of an on-demand group (issue #333, the owner's decisions of 2026-11-30), apart from the desk's making and changing: a group
//! switched on or off — by itself, with the assembly an add takes in (`switchOn`, issue #454), or with the one outside it that holds its
//! card stopped first (`stopCellId`, issue #459, `clearing.rs`) —, the groups kept before the switch switched by what holds their cards,
//! and the start an assembly of no group is refused on the cards of a group switched on, and kept with the assembly as its last refusal
//! (issue #346). What the switch then does on the cards is `switch.rs`; who holds them is `holders.rs`.

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use super::pending::Pending;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::engine_moves::{EngineMoves, PersonsWord};
use crate::fleet::start_refusal::StartRefusal;
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::AppError;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// How often the switch of each group was pressed since this controller came up. Who asked for a group to be switched on and has waited since finds here
/// whether the operator pressed its switch meanwhile (issue #763).
#[derive(Default)]
pub(super) struct Presses(Mutex<BTreeMap<String, u64>>);

impl Presses {
    /// The presses of the group `id` so far.
    pub(super) fn of(&self, id: &str) -> u64 {
        // absent-ok: a group whose switch nobody pressed yet.
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(id).copied().unwrap_or_default()
    }

    fn one_more(&self, id: &str) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner).entry(id.to_string()).or_default() += 1;
    }
}

impl OnDemandGroups<'_> {
    /// The group `groupId` switched on or off: `{groupId, on, stopCellId?}` (issue #333). On only while no assembly of no group holds its
    /// cards — the refusal says which cards and which assembly, and the operator stops it; the caravan never stops one for a group that is
    /// off. The operator's stop of it and the switch go as one request where `stopCellId` names it (issue #459, `stop_and_switch_on`).
    /// Switched on, the group takes its cards with no request waiting; switched off, it gives them up, its assembly stopping once its
    /// answers end (`OnDemandSwitch`).
    pub fn switch(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let Some(on) = body.get("on").and_then(Value::as_bool) else {
            return Err(AppError::new("on must be true or false"));
        };
        if let Some(cell) = Self::stop_first(body, on)? {
            return self.stop_and_switch_on(&id, &cell);
        }
        let membership = self.app.on_demand.membership();
        let restarts = EngineMoves::of(self.app);
        if on {
            restarts.reserved(&id)?
        } else {
            restarts.lets_go(&id, None)?
        }
        let (group, switched) = self.app.admin.saving(|doc| {
            let rules = GroupRules::of(self.app, &*doc);
            let mut group = rules.kept.group(&id)?;
            if on && !group.on {
                rules.cards_clear(&group)?;
            }
            let switched = group.on != on;
            group.on = on;
            Self::put(doc, &group);
            if !on {
                EngineMoves::heard(doc, &group.cells, PersonsWord::PutOff);
            }
            self.pressed(doc, &id);
            Ok::<_, AppError>((group, switched))
        })?;
        if switched {
            self.app.on_demand.reset_failures(&id, self.app.now_whole());
        }
        drop(membership);
        if switched {
            super::switch::OnDemandSwitch::of(self.app).publish();
        }
        Log::line(&format!("[on-demand] group {id} switched {}", if on { "on" } else { "off" }));
        self.answer(&group)
    }

    /// The operator pressed the switch of the group `id`: a later word than «switch it on with the assembly that joins it», of those that wait for their
    /// machine (`Pending::switched`) and of an add whose machine has yet to answer (`Presses`).
    pub(super) fn pressed(&self, doc: &mut Document, id: &str) {
        Pending::switched(doc, id);
        self.app.on_demand.presses.one_more(id);
    }

    /// Whether an add switches the group on with the assembly it takes in (`switchOn`, issue #454, `OnDemandGroups::add`): false where
    /// the request says none.
    pub(super) fn switch_on(body: &Value) -> Result<bool, AppError> {
        match body.get("switchOn") {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(on)) => Ok(*on),
            Some(_) => Err(AppError::new("switchOn must be true or false")),
        }
    }

    /// The groups kept before issue #333, which say no switch, switched by what holds their cards, as #333 made a group: on where nothing
    /// does, off where an assembly of no group does. Not off as a group made since issue #460 is: one kept
    /// from before worked as a group switched on, and read off it would stop its own assembly on its card — the Basalt of the first group.
    /// Read on where its cards are held, it would refuse the start of an assembly of no group on cards it never held against it. Once, at
    /// the switch's first pass after an update. The ids it switched on, and those it switched off.
    pub fn settle_unswitched(&self) -> (Vec<String>, Vec<String>) {
        let unswitched = |doc: &Document| {
            Kept::of(doc).section(Self::SECTION).is_some_and(|groups| groups.values().any(OnDemandGroup::unswitched))
        };
        // The document is written only where a group needs it: a pass every second does not write it every second.
        if !self.app.admin.read(|doc| unswitched(doc)) {
            return (Vec::new(), Vec::new());
        }
        let (mut on, mut off, mut why) = (Vec::new(), Vec::new(), Vec::new());
        self.app.admin.saving(|doc| {
            let rules = GroupRules::of(self.app, &*doc);
            let kept = rules.kept.section(Self::SECTION).into_iter().flatten();
            let unswitched: Vec<String> =
                kept.filter(|(_, record)| OnDemandGroup::unswitched(record)).map(|(id, _)| id.clone()).collect();
            let mut settled = Vec::new();
            for id in unswitched {
                // A record that does not read stays as it is: the list says it, with why.
                let Ok(mut group) = rules.kept.group(&id) else {
                    continue;
                };
                let clear = rules.cards_clear(&group);
                group.on = clear.is_ok();
                match clear {
                    Ok(()) => on.push(id),
                    Err(held) => {
                        why.push(held.message);
                        off.push(id);
                    }
                }
                settled.push(group);
            }
            for group in &settled {
                Self::put(doc, group);
            }
        });
        if let Some(line) = Self::settled_line(&on, &off, &why) {
            Log::line(&line);
        }
        (on, off)
    }

    /// The journal's line of the groups kept before their switch and switched now: those `on`, those `off`, and for each of these what
    /// holds its cards, in the words of its refusal (`why`, in the order of `off`). None where none was switched.
    pub(super) fn settled_line(on: &[String], off: &[String], why: &[String]) -> Option<String> {
        if on.is_empty() && off.is_empty() {
            return None;
        }
        let held = if why.is_empty() { String::new() } else { format!(" — {}", why.join("; ")) };
        Some(format!("[on-demand] groups kept before their switch: on {on:?}, off {off:?}{held}"))
    }

    /// Whether the assembly `cell` of `slot` may start now: the rules of the groups switched on and off (`GroupRules::lets_start`). A
    /// refusal is said in the journal too: a start no person asked for is refused where nobody reads its answer.
    pub fn lets_start(&self, cell: &str, slot: &Value) -> Result<(), AppError> {
        let said = self.app.admin.read(|doc| GroupRules::of(self.app, doc).lets_start(cell, slot));
        if let Err(error) = &said {
            Log::line(&format!("[on-demand] the start of {cell} is refused: {}", error.message));
            // Every start the controller asks passes here — the board's, an agent's, the group's own — so the record is
            // kept in this one place: the assembly's row says it after the popup line is gone (issue #346).
            let now = self.app.now_whole();
            self.app.admin.saving(|doc| {
                if let Some(slot) = Topology::of(doc).find_slot(cell) {
                    StartRefusal::keep(slot, error, now);
                }
            });
        }
        said
    }

    /// The same asked by a page before anybody presses: no start was refused, so nothing is written (#753).
    pub(crate) fn would_refuse(&self, cell: &str, slot: &Value) -> Option<AppError> {
        self.app.admin.read(|doc| GroupRules::of(self.app, doc).lets_start(cell, slot)).err()
    }

    /// The other assemblies of the group `cell` is in; none of a cell of no group.
    pub(crate) fn others_of(&self, cell: &str) -> Vec<String> {
        let group = self.app.admin.read(|doc| GroupRules::of(self.app, doc).kept.group_of(cell));
        group.into_iter().flat_map(|group| group.cells).filter(|other| other != cell).collect()
    }

    /// The starts of `cells` — a machine's cells by id, each with its slot as saved — refused now, by id: the words of `lets_start`, as a
    /// start of each would hear them, on the card its group put it on (`placed_slot`). What a machine's scout keeps from its answer to a
    /// heartbeat as the controller's last word (issue #355): while this controller does not answer, a start it refused here is not made
    /// there. Read under the document's lock once, and said in no journal: a machine reports every minute, and refused is no event.
    pub fn refused_starts(&self, cells: &[(&String, &Value)]) -> BTreeMap<String, String> {
        self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let refused = cells.iter().filter_map(|(cell, slot)| {
                let placed = rules.placed_slot(cell, slot);
                Some(((*cell).clone(), rules.lets_start(cell, &placed).err()?.message))
            });
            refused.collect()
        })
    }
}
