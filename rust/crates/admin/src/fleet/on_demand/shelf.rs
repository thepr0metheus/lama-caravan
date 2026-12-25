//! Whose copies the shelf of a group's machine holds (issue #303, epic #299).
//!
//! A group lives on one machine, and its cards are switched to it while its assemblies change: an assembly that joins the group must be
//! found on that machine's fast disk the moment a request is switched there, and not wait minutes for the copy its first start would make.
//! So the add asks the machine's shelf for the copies at the moment the assembly joins it — «копия начинается в момент добавления в
//! группу», the owner, 2026-12-01 — and the shelf answers for its own disk and its limit: it is the one that knows both. Its refusal comes
//! back in its own words, and the group is left exactly as it stood: an assembly the machine cannot hold does not join it, and the operator
//! hears that at the add, not at the first request that waited for a copy.
//!
//! An assembly taken out of a group loses the ask and nothing else: its files stay where they lie on the shelf, and from that moment they
//! are ordinary copies of it, which a trim that needs the place may give up («этот наряд их не удаляет. Совсем», and «убранная сборка
//! становится обычным файлом полки», the owner, 2026-12-01).
//!
//! The ask carries a start's own request, built by the code every start goes through and sent to no start: which files an assembly reads is
//! that request's answer, on the machine that would run it. A list of files kept beside the start is the second fact that would one day
//! disagree with the first.

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use super::joins::Look;
use super::pending::{Pending, Stands};
use super::turns::Turn;
use crate::app::App;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::model_cache::ModelCache;
use crate::fleet::scout::ScoutCall;
use crate::fleet::server_cells::BuildRead;
use crate::fleet::start::ScoutStart;
use crate::store::base::Document;
use rules::{AppError, GroupCopies};
use serde_json::{Value, json};

/// What one assembly's copies came to on the group's machine's shelf. Each is said in the operator's answer: none of them is a step taken
/// without saying, and one is not another.
enum Held {
    /// The shelf took the copies and they are on their way: its answer, with what it still had to bring.
    Taken(Value),
    /// The machine looks for the room, and is asked again (issue #763): its answer, with the copy it compares now and how far, or no copy.
    Checking(Value),
    /// The shelf has no place for them: its words and its status, and the group is left as it stood.
    Refused(AppError),
    /// Nothing was asked of the shelf, and why: a scout of before knows no such path, an assembly whose settings make no start names no files
    /// of a shelf. Its copies come at its first start, as they did before any of this existed.
    Skipped(String),
    /// The machine did not answer, or could not: it said nothing of its disk, and why.
    Silent(String),
    /// It was not asked: there is no folder for the files on it, or it refused another assembly of the same request. Where that turns out to hold no
    /// more, the pass asks it (`joins.rs`).
    Unasked,
}

/// How long the machine has for its answers: `within` how many seconds it is asked to give them, though it still looks for the room, and the limit
/// of one request.
pub(super) struct Ask {
    within: f64,
    limit: u64,
}

impl Ask {
    /// An ask at a press: who pressed waits this long for a machine that may take it at once. A scout of before knows nothing of these seconds, and
    /// answers when it has compared.
    pub(super) const PRESS: Self = Self { within: 3.0, limit: 120 };
    /// An ask of the pass over those that wait: the machine says at once how far it came.
    pub(super) const AGAIN: Self = Self { within: 0.0, limit: 15 };
}

/// What an answer comes to in the document it is written to: the machine took its time, and the document went on.
#[derive(Clone, Copy, PartialEq)]
enum Comes {
    /// The assembly joins the group.
    Joins,
    /// It waits for the machine's word.
    Waits,
    /// It waits for it too: this one was of the files of another build than the assembly is now. It takes nobody in and refuses nobody.
    Outdated,
    /// The machine has no place for its files.
    Refused,
}

/// The answer of a machine about the copies of one assembly.
struct Answered {
    cell: String,
    held: Held,
    /// The build whose files the machine was asked for; none of an assembly that has no place anywhere.
    build: Option<BuildRead>,
    comes: Comes,
}

impl Answered {
    /// What it comes to in `doc`.
    fn comes_to(&self, app: &App, doc: &Document) -> Comes {
        let outdated = |build: &BuildRead| build.outdated(app, doc, Kept::of(doc).slot(&self.cell));
        match &self.held {
            // No word on any files. Who waits already waits on; the files of any other come at its first start, as they always did.
            Held::Silent(_) => match Pending::of(doc, &self.cell).map(|row| row.stands) {
                Some(Stands::Waits { .. } | Stands::Moved) => Comes::Waits,
                Some(Stands::Refused { .. }) | None => Comes::Joins,
            },
            _ if self.build.as_ref().is_some_and(outdated) => Comes::Outdated,
            Held::Checking(_) | Held::Unasked => Comes::Waits,
            Held::Refused(_) => Comes::Refused,
            Held::Taken(_) | Held::Skipped(_) => Comes::Joins,
        }
    }

    fn waits(&self) -> bool {
        matches!(self.comes, Comes::Waits | Comes::Outdated)
    }

    /// What the group's list says of an assembly that waits on.
    fn look(&self) -> Look {
        match &self.held {
            Held::Silent(why) => Look::Silent(why.clone()),
            Held::Checking(answer) if self.comes != Comes::Outdated => Look::of_answer(answer),
            _ => Look::Checking(Value::Null),
        }
    }

    /// Its line of a `copies` answer.
    fn json(&self) -> Value {
        let why = match &self.held {
            _ if self.comes == Comes::Outdated => {
                format!(
                    "the settings of {} changed while its machine was asked: it is asked again, for the files of now",
                    self.cell
                )
            }
            Held::Taken(shelf) | Held::Checking(shelf) => return OnDemandGroups::row(&self.cell, Some(shelf.clone()), None),
            Held::Refused(words) => words.message.clone(),
            Held::Skipped(why) | Held::Silent(why) => why.clone(),
            Held::Unasked => format!("the machine was not asked for the files of {} yet: the next look at it asks", self.cell),
        };
        OnDemandGroups::row(&self.cell, None, Some(why))
    }
}

/// What the shelf of a machine said of the copies of several assemblies.
pub(super) struct HeldCopies {
    machine: String,
    said: Vec<Answered>,
}

impl HeldCopies {
    /// What the answers come to in `doc`: the assemblies that wait on, or the machine's refusal. Whoever changes the document by it compares them in
    /// that very write: somebody may have saved other settings since any look before.
    pub(super) fn waits(&mut self, app: &App, doc: &Document) -> Result<Vec<String>, AppError> {
        for said in &mut self.said {
            said.comes = said.comes_to(app, doc);
        }
        match self.refusal() {
            Some(words) => Err(words.clone()),
            None => Ok(self.said.iter().filter(|said| said.waits()).map(|said| said.cell.clone()).collect()),
        }
    }

    /// The machine's refusal, where one stands in the document its answers were compared with last (`waits`).
    pub(super) fn refusal(&self) -> Option<&AppError> {
        self.said.iter().find_map(|said| match &said.held {
            Held::Refused(words) if said.comes == Comes::Refused => Some(words),
            _ => None,
        })
    }

    pub(super) fn json(&self) -> Value {
        json!({"machine": self.machine, "copies": self.said.iter().map(Answered::json).collect::<Vec<Value>>()})
    }
}

impl OnDemandGroups<'_> {
    /// The machine the on-demand group of the assembly `cell` lives on, with that group's id: `Some` when `cell` is one of a group's
    /// assemblies, `None` when it belongs to no group. Said here because the group is what puts its assemblies' files on its machine's
    /// fast disk and asks its start for them (issue #303).
    pub fn held_on(&self, cell: &str) -> Option<(String, String)> {
        self.app.admin.read(|doc| Kept::of(doc).group_of(cell).map(|group| (group.host, group.id)))
    }

    /// Asks the shelf of `group`'s machine to hold the copies of `cells` and bring them now, before any start of them: the answer says,
    /// assembly by assembly, what came of the ask. It decides nothing: whether they join, wait or are refused is settled in the write of the
    /// document (`HeldCopies::waits`). After a refusal the rest are not asked for, and nobody is on a machine with no folder for the files: that
    /// refusal is the rules' own (`GroupRules::folder`). All of them together share the seconds of `ask`.
    pub(super) fn hold_copies(&self, turn: &Turn<'_>, group: &OnDemandGroup, cells: &[String], ask: &Ask) -> HeldCopies {
        let mut asks = self.app.admin.read(|doc| GroupRules::of(self.app, doc).folder(group).is_ok());
        let until = self.app.clock.monotonic() + ask.within;
        let mut said = Vec::new();
        for cell in cells {
            let left = (until - self.app.clock.monotonic()).max(0.0);
            let answered = if asks {
                self.ask_one(turn, group, cell, &Ask { within: left, limit: ask.limit })
            } else {
                Answered { cell: cell.clone(), held: Held::Unasked, build: None, comes: Comes::Waits }
            };
            asks &= !matches!(answered.held, Held::Refused(_));
            said.push(answered);
        }
        HeldCopies { machine: group.host.clone(), said }
    }

    /// A rule or the machine refused what was asked for: the word is taken back about all the machine may keep by this ask, so that a half-made list
    /// leaves no half-held copies behind. The files that came, if any did, become ordinary copies of the shelf at once.
    pub(super) fn forgo(&self, turn: &Turn<'_>, held: &HeldCopies) {
        for said in held.said.iter().filter(|said| !matches!(said.held, Held::Refused(_) | Held::Unasked)) {
            drop(self.take_back(turn, &held.machine, &said.cell));
        }
    }

    /// What the machine said of the assemblies that wait on (`HeldCopies::waits`), kept for the group's list (`GroupRules::joining`). It lets go of the
    /// files of a build that is no more: `take_back` would leave them to an assembly that waits. The journal's words of those that wait; none where
    /// nobody does.
    pub(super) fn waiting(&self, _turn: &Turn<'_>, held: &HeldCopies) -> String {
        let waits: Vec<&Answered> = held.said.iter().filter(|said| said.waits()).collect();
        for said in &waits {
            self.app.on_demand.looks.heard(&said.cell, said.look());
            if said.comes == Comes::Outdated {
                drop(ModelCache::of(self.app).let_work_go(&held.machine, &said.cell));
            }
        }
        let names: Vec<&String> = waits.iter().map(|said| &said.cell).collect();
        if names.is_empty() {
            String::new()
        } else {
            format!(", {names:?} waiting to join it as its machine finds room for their files")
        }
    }

    /// Takes the word back from the shelf of `host` about each of `cells`, each in its turn, and says what the machine answered to each of them:
    /// the same shape the ask answers in, so that an operator who sees `copies` in an answer reads the same thing there and here (issue #303).
    pub fn released(&self, host: &str, cells: &[String]) -> Value {
        let turns = &self.app.on_demand.turns;
        let told = |cell: &String| self.take_back(&turns.take(std::slice::from_ref(cell)), host, cell);
        json!({"machine": host, "copies": cells.iter().map(told).collect::<Vec<Value>>()})
    }

    /// One assembly's line of a `copies` answer: whether the shelf was reached at all, and either its answer or the reason it was never
    /// asked. The same line in an ask and in a taking-back, so that `copies` means one thing wherever the operator meets it (issue #303).
    fn row(cell: &str, shelf: Option<Value>, why: Option<String>) -> Value {
        match (shelf, why) {
            (Some(shelf), _) => json!({"cellId": cell, "asked": true, "shelf": shelf}),
            (None, Some(why)) => json!({"cellId": cell, "asked": false, "why": why}),
            (None, None) => json!({"cellId": cell, "asked": false}),
        }
    }

    /// Takes the word back from the shelf of `host` about the assembly `cell`, and deletes nothing: the files an assembly left there stay,
    /// and from this moment a trim that needs the place may take them (issue #303). A machine that did not answer says so in the line, and is no
    /// failure of the change that let the assembly go. Not a word where a group of that machine holds the assembly now, or it waits to join one
    /// there: it was taken in again since, and the last word its machine hears is what the groups say (issue #763).
    pub(super) fn take_back(&self, _turn: &Turn<'_>, host: &str, cell: &str) -> Value {
        let holder = self.app.admin.read(|doc| {
            let kept = Kept::of(doc);
            let waits = match Pending::of(doc, cell).map(|row| row.stands) {
                Some(Stands::Waits { group, .. }) => kept.group(&group).ok(),
                _ => None,
            };
            [kept.group_of(cell), waits].into_iter().flatten().find(|group| group.host == host)
        });
        if let Some(group) = holder {
            return Self::row(cell, None, Some(format!("the on-demand group {} of {host} holds it", group.id)));
        }
        let said = ModelCache::of(self.app).let_work_go(host, cell);
        if said.get("key").is_some() {
            let mut row = Self::row(cell, None, None);
            rules::Coerce::extend(&mut row, &said);
            return row;
        }
        // The shelf answers a word taken back with `{held}`; whatever else comes back is a machine that was not there to be told.
        Self::row(cell, said.get("held").is_some().then_some(said), None)
    }

    /// Asks the shelf of the group's machine for one assembly's copies. The request is the one that would start this assembly there, built
    /// by the code every start goes through — the card its group puts it on, its files and their weights — because which files an assembly
    /// reads is its start's answer, said once, and not a list kept beside it. It is built as a start of an assembly of `group`, which the
    /// document does not say yet: the shelf is asked before the add is written, and the machine's scout tells the shelves apart by what the
    /// request itself says (issue #303).
    fn ask_one(&self, turn: &Turn<'_>, group: &OnDemandGroup, cell: &str, ask: &Ask) -> Answered {
        let build = self.app.admin.read(|doc| Kept::of(doc).slot(cell).map(|slot| BuildRead::of(self.app, doc, slot)));
        let held = match &build {
            Some(build) => self.ask_for(turn, group, cell, build.slot(), ask),
            None => Held::Skipped(format!("{cell} has no place on any machine: nothing to copy there")),
        };
        Answered { cell: cell.to_string(), held, build, comes: Comes::Joins }
    }

    /// The same of the assembly as its `slot` was read.
    fn ask_for(&self, _turn: &Turn<'_>, group: &OnDemandGroup, cell: &str, slot: &Value, ask: &Ask) -> Held {
        let slot = self.placed_slot(cell, slot);
        let request = match CellOps::of(self.app)
            .scout_start_body(&group.host, cell, &slot, false)
            .and_then(|body| ScoutStart::of_group(self.app, &group.id).payload(&body))
        {
            Ok(request) => request,
            Err(why) => return Held::Skipped(why.message),
        };
        match ModelCache::of(self.app).hold_work(&group.host, request, ask.within, ask.limit) {
            Ok(answer) if answer.get(GroupCopies::CHECKING).is_some() => Held::Checking(answer),
            Ok(answer) => Held::Taken(answer),
            // A different machine refused the order. It cannot vouch for the shelf or take the assembly.
            Err(words) if ScoutCall::wrong_machine(&words) => Held::Refused(words),
            // The shelf's own 409: its disk and its limit answered for themselves. Whatever else came is a machine that said nothing of
            // its disk — and the copies of an assembly nobody could ask about come at its first start, as they always did.
            Err(words) if words.status == 409 => Held::Refused(words),
            Err(why) if why.status >= 500 => Held::Silent(why.message),
            Err(why) => Held::Skipped(why.message),
        }
    }
}
