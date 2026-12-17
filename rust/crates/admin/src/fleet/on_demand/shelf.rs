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

use super::{Kept, OnDemandGroups};
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::model_cache::{ModelCache, ShelfNeed};
use crate::fleet::start::ScoutStart;
use rules::AppError;
use serde_json::{Value, json};

/// What one assembly's copies came to on the group's machine's shelf. Three answers, each said in the operator's answer: none of them is a
/// step taken without saying, and the last is not the second.
enum Held {
    /// The shelf took the copies and they are on their way: its answer, with what it still had to bring.
    Taken(Value),
    /// The shelf has no place for them: its words and its status, and the group is left as it stood.
    Refused(AppError),
    /// Nothing was asked of the shelf, and why: a scout of before knows no such path, a machine that does not answer says nothing of its
    /// disk, an assembly whose settings make no start names no files of a shelf. Its copies come at its first start, as they did before
    /// any of this existed.
    Skipped(String),
}

impl OnDemandGroups<'_> {
    /// The machine the on-demand group of the assembly `cell` lives on, with that group's id: `Some` when `cell` is one of a group's
    /// assemblies, `None` when it belongs to no group. Said here because the group is what puts its assemblies' files on its machine's
    /// fast disk and asks its start for them (issue #303).
    pub fn held_on(&self, cell: &str) -> Option<(String, String)> {
        self.app.admin.read(|doc| Kept::of(doc).group_of(cell).map(|group| (group.host, group.id)))
    }

    /// Asks the shelf of `group`'s machine to hold the copies of `cells` and bring them now, before any start of them: the answer says,
    /// assembly by assembly, what came of the ask. A shelf that cannot take them answers in its own words — the ones it answers a refused
    /// copy with — and nothing of the change is written: the group keeps the assemblies it had. What this very call already got the shelf
    /// to promise is taken back first, so that a half-made list leaves no half-held copies behind.
    pub fn hold_copies(&self, group: &OnDemandGroup, cells: &[String]) -> Result<Value, AppError> {
        if cells.is_empty() {
            // Nothing to bring: a group made with no assembly yet asks nothing of a disk, and a machine whose scout knows no such path is
            // no reason to refuse the shell of a group. The ask comes with the first assembly put in it.
            return Ok(json!({"machine": group.host, "copies": []}));
        }
        let Some(machine) = self.machine_record(&group.host) else {
            return Err(AppError::with_status(
                format!(
                    "the machine {} of the group has never reported to this controller: an assembly of a group keeps its files on its machine's disk, and nobody knows where that disk lies",
                    group.host
                ),
                409,
            ));
        };
        // The same refusal the start of one of these assemblies would hear on a machine where no fast disk was chosen for them: asked
        // before the operator is told anything of the group, because an assembly with nowhere to lie is no assembly of this group.
        ModelCache::refuse_without_work(&machine, &ShelfNeed::Group(&group.id))?;
        let mut asked: Vec<String> = Vec::new();
        let mut copies = Vec::new();
        for cell in cells {
            let said = match self.ask_one(group, cell) {
                Held::Taken(answer) => {
                    asked.push(cell.clone());
                    Self::row(cell, Some(answer), None)
                }
                Held::Refused(words) => {
                    for gone in &asked {
                        drop(self.release_copies(&group.host, gone));
                    }
                    return Err(words);
                }
                Held::Skipped(why) => Self::row(cell, None, Some(why)),
            };
            copies.push(said);
        }
        Ok(json!({"machine": group.host, "copies": copies}))
    }

    /// The assemblies of the groups the document keeps on the machine `host`: what the shelf of `host` may have been told to hold, and is
    /// told to stop holding when the machine stops being theirs (issue #303).
    pub fn assemblies_of_machine(&self, host: &str) -> Vec<String> {
        self.app.admin.read(|doc| {
            Kept::of(doc)
                .groups()
                .into_iter()
                .filter_map(|(_, read)| read.ok())
                .filter(|group| group.host == host)
                .flat_map(|group| group.cells)
                .collect()
        })
    }

    /// Takes the word back from the shelf of `host` about each of `cells`, and says what the machine answered to each of them: the same shape
    /// the ask answers in, so that an operator who sees `copies` in an answer reads the same thing there and here (issue #303).
    pub fn released(&self, host: &str, cells: &[String]) -> Value {
        json!({
            "machine": host,
            "copies": cells
                .iter()
                .map(|cell| {
                    let said = self.release_copies(host, cell);
                    // The shelf answers a word taken back with `{held}`; whatever else comes back is a machine that was not there to be told.
                    Self::row(cell, said.get("held").is_some().then_some(said), None)
                })
                .collect::<Vec<Value>>()
        })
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
    /// and from this moment a trim that needs the place may take them (issue #303). What the machine answered is the caller's to say; a
    /// machine that did not answer says so in the answer, and is no failure of the change that let the assembly go.
    pub fn release_copies(&self, host: &str, cell: &str) -> Value {
        ModelCache::of(self.app).let_work_go(host, cell)
    }

    /// Asks the shelf of the group's machine for one assembly's copies. The request is the one that would start this assembly there, built
    /// by the code every start goes through — the card its group puts it on, its files and their weights — because which files an assembly
    /// reads is its start's answer, said once, and not a list kept beside it. It is built as a start of an assembly of `group`, which the
    /// document does not say yet: the shelf is asked before the add is written, and the machine's scout tells the shelves apart by what the
    /// request itself says (issue #303).
    fn ask_one(&self, group: &OnDemandGroup, cell: &str) -> Held {
        let slot = self.app.admin.read(|doc| Kept::of(doc).slot(cell).cloned());
        let Some(slot) = slot else {
            return Held::Skipped(format!("{cell} has no place on any machine: nothing to copy there"));
        };
        let slot = self.placed_slot(cell, &slot);
        let request = match CellOps::of(self.app)
            .scout_start_body(&group.host, cell, &slot, false)
            .and_then(|body| ScoutStart::of_group(self.app, &group.id).payload(&body))
        {
            Ok(request) => request,
            Err(why) => return Held::Skipped(why.message),
        };
        match ModelCache::of(self.app).hold_work(&group.host, &request) {
            Ok(answer) => Held::Taken(answer),
            // The shelf's own 409: its disk and its limit answered for themselves. Whatever else came is a machine that said nothing of
            // its disk — and the copies of an assembly nobody could ask about come at its first start, as they always did.
            Err(words) if words.status == 409 => Held::Refused(words),
            Err(why) => Held::Skipped(why.message),
        }
    }

    /// The machine's record as its scout last left it: `None` when this controller never heard of the machine at all.
    fn machine_record(&self, host: &str) -> Option<Value> {
        self.app
            .admin
            .read(|doc| doc.get("topology").and_then(|topology| topology.get("hosts")).and_then(|hosts| hosts.get(host)).cloned())
    }
}
