//! The assemblies a request would find no card for (issue #754). A group says so to the request that asks for one, and its mark says only that
//! it is off the card (`Held`): who names the row of a pool that takes the next request asks here before it comes.

use super::course::Goes;
use super::switch::OnDemandSwitch;
use super::view::GroupView;
use std::collections::BTreeSet;

impl OnDemandSwitch<'_> {
    /// The outputs of the assemblies no card of their group takes (`goes`: `none`).
    pub fn nowhere(&self) -> BTreeSet<String> {
        let (swaps, now) = (self.app.on_demand.swaps().clone(), self.app.now());
        let mut found = BTreeSet::new();
        for view in GroupView::all(self.app) {
            let swap = swaps.get(&view.group.id).cloned().unwrap_or_default(); // absent-ok: a group no pass went over yet moves nobody.
            let lost = view.cells.iter().filter(|cell| Goes::of(&view, &swap, cell, now) == Goes::Nowhere);
            found.extend(lost.map(|cell| cell.output.clone()));
        }
        found
    }
}
