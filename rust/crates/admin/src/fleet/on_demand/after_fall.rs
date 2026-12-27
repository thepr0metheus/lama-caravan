//! What a machine's watchdog is told as it would bring a fallen assembly of a group back (issue #755). Ten seconds after a fall it started the
//! assembly again and knew nothing of the group: the card could be another's by then, and the two took each other's memory, three times in a
//! row. The rule is the one of a request, and no other: were a request of it to come this moment, would the group start it now, on a card
//! nobody leaves for it? Then its machine may, the first time and the third: a try nobody pays for costs nothing. Else it stays down, and the
//! machine owes it no start more: a request brings it back in its turn, as any.

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::beside::MachineStarts;
use super::by_hand::StartByHand;
use super::demand::{Demand, ProxyDemand};
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::GroupView;
use crate::app::App;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::reports::FleetReads;
use crate::store::topology::Topology;
use crate::topology::RouterOutputs;
use plumbing::log::Log;
use rules::AppError;

impl<'app> OnDemandGroups<'app> {
    /// Lets machine `host` start its fallen `cell` again, on the card its group would start it on now, or refuses it. What it answers is the mark
    /// of that start: until a report names the run the card is its, and is given to nobody. None for one of no group switched on, whose start is
    /// not the groups' to refuse here.
    pub fn lets_back(&self, host: &str, cell: &str) -> Result<Option<StartByHand<'app>>, AppError> {
        let app: &'app App = self.app;
        let mine = |view: &GroupView| view.group.on && view.group.host == host && view.cell(cell).is_some();
        let Some(group) = GroupView::all(app).into_iter().find(mine).map(|view| view.group) else {
            return Ok(None);
        };
        let id = group.id.clone();
        // The report of before the fall names it up, and not who came since. Asked with no lock held: the machine may take two seconds.
        if !Self::awaits(&app.on_demand.swap_of(&id), cell) {
            FleetReads::of(app).pull_after(host, "a fall");
        }
        // No pass gives the card to another between the answer and the mark.
        let _membership = app.on_demand.membership();
        let on = OnDemandSwitch::asked(app).card_for(&id, cell).filter(|card| match self.place(cell, *card) {
            Ok(()) => true,
            Err(words) => {
                Log::line(&format!("[on-demand] {id}: {cell} is not put on GPU {card}: {words}"));
                false
            }
        });
        let Some(card) = on else {
            let named = app.admin.read(|doc| {
                let rules = GroupRules::of(app, doc);
                rules.kept.slot(cell).map(|slot| rules.name(cell, slot))
            });
            // The machine writes the words behind the reason of the fall, and a page shows them as they came (#787).
            let (name, cards) = (named.unwrap_or_else(|| cell.to_string()), OnDemandGroup::words_of(group.cards()));
            let words = format!(
                "the on-demand group {cards} has no place for {name} now: it does not start again by itself, and a request starts it in its turn"
            );
            return Err(AppError::with_status(words, 409).said("onDemandStartAfterFall", [("cell", name), ("group", cards)]));
        };
        let record = app.admin.change(|doc| Topology::of(doc).hosts().get(host).cloned());
        // absent-ok: a machine of no record named no run.
        Ok(Some(app.on_demand.starts_by_hand(host, cell, &record.unwrap_or_default()).onto(card)))
    }

    /// Whether the group waits for this very start: its machine took it, and it fell once.
    fn awaits(swap: &GroupSwap, cell: &str) -> bool {
        swap.lanes.values().any(|lane| matches!(&lane.phase, SwapPhase::Starting { to, asked: true, .. } if to == cell))
    }
}

impl OnDemandSwitch<'_> {
    /// The card group `id` would have `cell`, which fell, started on this moment: the one it waits for it on, else the one a request that came now
    /// would take it to with nobody leaving. None where there is none, or where the proxy does not say who waits: the group decides nothing then.
    fn card_for(&self, id: &str, cell: &str) -> Option<u32> {
        let views = GroupView::all(self.app);
        let view = views.iter().find(|view| view.group.id == id)?;
        let swap = self.app.on_demand.swap_of(id);
        if OnDemandGroups::awaits(&swap, cell) {
            return swap.lane_of(cell).map(|(card, _)| card);
        }
        let demand = ProxyDemand::of(self.app).read()?;
        let beside = MachineStarts::of(&views, view, &self.app.on_demand.swaps());
        self.would_start(view, demand, swap, &beside, cell)
    }

    /// The pass itself, on copies, with one request of `cell` more.
    fn would_start(
        &self,
        view: &GroupView,
        mut demand: Demand,
        mut swap: GroupSwap,
        beside: &MachineStarts,
        cell: &str,
    ) -> Option<u32> {
        let now = self.app.now();
        let mut view = view.clone();
        // Its machine says that it fell: by a report of before it runs.
        view.cells.iter_mut().filter(|one| one.cell == cell).for_each(super::view::CellView::fell);
        swap.keep_to(&view, now, RouterOutputs::stand(self.app));
        // That the group gave up on it a moment ago is no reason (the coordinator's word).
        swap.failed.remove(cell);
        demand.asks(cell, now);
        self.plan(&view, &demand, &mut swap, beside, now);
        let (card, lane) = swap.lane_of(cell)?;
        let starts = matches!(&lane.phase, SwapPhase::Starting { to, .. } if to == cell);
        (starts && self.short_of_ram(&view, &swap, card, beside).is_none()).then_some(card)
    }
}
