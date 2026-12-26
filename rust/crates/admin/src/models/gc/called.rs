//! What a page calls the assemblies that need a file (issue #772). An answer says each by its mark, «host:cell» (`ModelGc::owner_of`): a deletion takes
//! it back as it came, and no two are alike. A person knows no assembly by it.

use super::*;
use crate::fleet::machine_cells::SlotModel;
use rules::ModelName;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The saved assemblies in words, by their marks.
pub(crate) struct Called(BTreeMap<String, String>);

impl Called {
    /// Each as its machine's entry calls it (`rules::ModelName`), the name a client asks for it by, and its machine as the board calls it:
    /// «name (machine)». Of two that come out alike each says its cell too: a deletion that takes both names both.
    pub(crate) fn of(app: &App) -> Self {
        // Copied out: the registry of the runners has a lock of its own, and none is taken while the document is held.
        let saved: Vec<(String, Value, String)> = app.admin.read(|doc| {
            let slots = ModelGc::slots(doc);
            let machine = |slot: &Value| HostRecord::shown_name(doc, &ModelGc::machine_of(slot));
            slots.map(|(cell, slot)| (cell.clone(), Value::clone(&slot), machine(&slot))).collect()
        });
        let named = saved.into_iter().map(|(cell, slot, machine)| {
            let name = ModelName::of(slot.get("config"), &SlotModel::path(app, &slot), &cell);
            (ModelGc::owner_of(&cell, &slot), cell, name, machine)
        });
        let named: Vec<(String, String, String, String)> = named.collect();
        let mut alike: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for (_, _, name, machine) in &named {
            *alike.entry((name, machine)).or_default() += 1;
        }
        let words = |(mark, cell, name, machine): &(String, String, String, String)| {
            let one = alike.get(&(name.as_str(), machine.as_str())) == Some(&1);
            (mark.clone(), if one { format!("{name} ({machine})") } else { format!("{name} ({machine}, {cell})") })
        };
        Self(named.iter().map(words).collect())
    }

    /// The words of those the `referencedBy` of `rows` says. The controller's own launch config is no assembly and has none, nor has a mark whose
    /// assembly went meanwhile.
    pub(crate) fn among<'rows>(self, rows: impl Iterator<Item = &'rows Value>) -> Self {
        let marks = rows.filter_map(|row| row.get("referencedBy")?.as_array()).flatten().filter_map(Value::as_str);
        let marks: BTreeSet<&str> = marks.collect();
        Self(self.0.into_iter().filter(|(mark, _)| marks.contains(mark.as_str())).collect())
    }

    /// `marks` in words, for a sentence of a page; one that has none is said as it came.
    pub(crate) fn say<'mark>(&self, marks: impl IntoIterator<Item = &'mark String>) -> String {
        marks.into_iter().map(|mark| self.0.get(mark).unwrap_or(mark).as_str()).collect::<Vec<_>>().join(", ")
    }

    /// As an answer says them: mark → words.
    pub(crate) fn said(self) -> Value {
        json!(self.0)
    }
}
