//! The assemblies whose files their group's machine has yet to say it keeps (issue #763). To find room for them the machine may have to compare old
//! copies with the library, minutes of it. Nobody waits that long at a press, and the page may be closed by then: the wait is a row of the document,
//! `topology.onDemandJoins`, by the assembly's id, and a pass asks the machine until it answers (`joins.rs`).
//!
//! The section stands apart from the groups' records: a controller of before reads the groups as it always did, and keeps a section it does not
//! know. One assembly waits for one group.

use super::OnDemandGroups;
use crate::fleet::scout::ScoutCall;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The row of one assembly.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pending {
    pub(super) cell: String,
    pub(super) stands: Stands,
}

/// What the machine's answer is waited for.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Stands {
    /// The assembly joins the group once its machine keeps the files; the group is switched on in the same change where `switch_on` says so.
    Waits { group: String, switch_on: bool },
    /// It did not join the group, and `why` is the refusal as an answer says it. Nothing is waited for: the row stays until somebody has read it.
    Refused { group: String, why: Value },
    /// It is a group's already, which went to this machine with all of its machine's assemblies: the machine is told to keep the files.
    Moved,
}

impl Pending {
    /// The row of `cell` that joins `group`.
    pub(super) fn waits(cell: &str, group: &str, switch_on: bool) -> Self {
        Self { cell: cell.to_string(), stands: Stands::Waits { group: group.to_string(), switch_on } }
    }

    /// The refusal `why` in place of whatever the row of `cell` said, where one stands in the list of `group`: the journal's line of it.
    pub(super) fn turned_down(doc: &mut Document, cell: &str, group: &str, why: &AppError) -> Option<String> {
        Self::of(doc, cell).filter(|row| row.group() == Some(group))?;
        Self { cell: cell.to_string(), stands: Stands::Refused { group: group.to_string(), why: why.answer() } }.put(doc);
        if ScoutCall::wrong_machine(why) {
            return None;
        }
        Some(format!("[on-demand] {cell} did not join the group {group}: {}", why.message))
    }

    /// The group in whose list the row stands; none of an assembly that is a group's already.
    pub(super) fn group(&self) -> Option<&str> {
        match &self.stands {
            Stands::Waits { group, .. } | Stands::Refused { group, .. } => Some(group),
            Stands::Moved => None,
        }
    }

    /// Whether it waits to join `group`.
    pub(super) fn joins(&self, group: &str) -> bool {
        matches!(&self.stands, Stands::Waits { group: one, .. } if one == group)
    }

    /// Whether `cell` waits to join `group`, and the group is to be switched on with it.
    pub(super) fn switches_on(doc: &Document, cell: &str, group: &str) -> bool {
        Self::of(doc, cell)
            .is_some_and(|row| matches!(&row.stands, Stands::Waits { group: one, switch_on: true } if one == group))
    }

    /// Every row of `doc`, in the order they came. One that does not read is passed over: a controller that writes such rows knows what they say.
    pub(super) fn all(doc: &Document) -> Vec<Self> {
        Self::section(doc).into_iter().flatten().filter_map(|(cell, raw)| Self::read(cell, raw)).collect()
    }

    /// The row of `cell`, where it has one.
    pub(super) fn of(doc: &Document, cell: &str) -> Option<Self> {
        Self::read(cell, Self::section(doc)?.get(cell)?)
    }

    /// The row written, in place of the one its assembly had.
    pub(super) fn put(&self, doc: &mut Document) {
        let row = match &self.stands {
            Stands::Waits { group, switch_on } => json!({"groupId": group, "switchOn": switch_on}),
            Stands::Refused { group, why } => json!({"groupId": group, "refused": why}),
            Stands::Moved => json!({"moved": true}),
        };
        Topology::of(doc).named(OnDemandGroups::JOINS).insert(self.cell.clone(), row);
    }

    /// The row of `cell` taken away, and the section with the last one.
    pub(super) fn take(doc: &mut Document, cell: &str) -> Option<Self> {
        let row = Self::of(doc, cell);
        if Self::section(doc).is_some_and(|rows| rows.contains_key(cell)) {
            let mut topology = Topology::of(doc);
            let rows = topology.named(OnDemandGroups::JOINS);
            rows.shift_remove(cell);
            if rows.is_empty() {
                topology.drop_section(OnDemandGroups::JOINS);
            }
        }
        row
    }

    /// The rows of the group `group` taken away with it: the assemblies that waited for it.
    pub(super) fn take_all(doc: &mut Document, group: &str) -> Vec<String> {
        let rows: Vec<Self> = Self::all(doc).into_iter().filter(|row| row.group() == Some(group)).collect();
        for row in &rows {
            Self::take(doc, &row.cell);
        }
        rows.into_iter().filter(|row| row.joins(group)).map(|row| row.cell).collect()
    }

    /// The operator pressed the switch of the group `group`: that is a later word than «switch it on with the assembly that joins it».
    pub(super) fn switched(doc: &mut Document, group: &str) {
        for row in Self::all(doc) {
            if matches!(&row.stands, Stands::Waits { group: one, switch_on: true } if one == group) {
                Self::waits(&row.cell, group, false).put(doc);
            }
        }
    }

    fn section(doc: &Document) -> Option<&Document> {
        doc.get("topology")?.get(OnDemandGroups::JOINS)?.as_object()
    }

    fn read(cell: &str, raw: &Value) -> Option<Self> {
        let stands = if raw.get("moved") == Some(&Value::Bool(true)) {
            Stands::Moved
        } else {
            let group = raw.get("groupId")?.as_str()?.to_string();
            match raw.get("refused") {
                Some(why) => Stands::Refused { group, why: why.clone() },
                None => Stands::Waits { group, switch_on: Coerce::truthy(raw.get("switchOn")) },
            }
        };
        Some(Self { cell: cell.to_string(), stands })
    }
}
