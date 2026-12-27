//! What a check of the nominations asks of its group beside the passes (#787). First, how long it still waits before its model may be asked, for the page to count
//! the time left: the rule is the one a pass goes by (`unwanted`, `release_for_pair`, `Line`), asked for its moment. The pass itself is not asked: it closes the wishes
//! it finds over. Second, whose run stands there by the last word of the machine.

use super::super::beside::MachineStarts;
use super::super::demand::{OutputDemand, ProxyDemand};
use super::super::view::GroupView;
use super::super::waits::Line;
use super::Wished;
use crate::app::App;

impl GroupView {
    /// In how many seconds at the least the model of build `cell` may be asked by the check that wants it: at once where it stands as the check asked for it, else once
    /// those who hold the card may leave it and it has loaded. None where no check asks for it now.
    pub(crate) fn check_begins_in(app: &App, cell: &str) -> Option<f64> {
        let wish = app.on_demand.wishes.of_cell(cell)?;
        let views = Self::all(app);
        let mut view = views.iter().find(|view| view.cell(cell).is_some())?.clone();
        let model = view.cells.iter_mut().find(|one| one.cell == cell)?;
        if model.up && !model.loading && model.stands_as(&wish) {
            return Some(0.0);
        }
        model.wished = Some(Wished { wish, starts: true });
        // absent-ok: a start nobody has measured is not counted, here as in the offers of the page.
        let start = model.start_seconds().unwrap_or_default();
        // absent-ok: what nobody can say is not counted either. The wait is no shorter than the answer.
        let rest = view.opens_to_check(app, &views, cell).map_or(0.0, |at| (at - app.now()).max(0.0));
        Some(rest + start)
    }

    /// Whether build `cell` runs as its check asked for it, by the last word of its machine. A pass can give the model its place by the word before that one: it gives
    /// it at its end, and that waits for whatever it asks of the machines.
    pub(crate) fn stands_for_check(app: &App, cell: &str) -> bool {
        let Some(wish) = app.on_demand.wishes.of_cell(cell) else { return false };
        Self::all(app).iter().any(|view| view.cell(cell).is_some_and(|one| one.stands_as(&wish)))
    }

    /// The first moment those who hold the card may leave it for the check of `cell`, by what is known now. None where nobody has to, and where nobody can say: the
    /// machine or the proxy is silent, or a change of models is under way.
    fn opens_to_check(&self, app: &App, views: &[Self], cell: &str) -> Option<f64> {
        let (cell, now) = (self.cell(cell)?, app.now());
        let swaps = app.on_demand.swaps().clone();
        let swap = swaps.get(&self.group.id)?;
        let mut demand = ProxyDemand::of(app).read()?;
        let paired = |id: &str| self.cell(id).is_some_and(|one| one.mover.pair.is_some());
        // The model itself with other passes, and the cards of a pair, wait for the pause of each and weigh no memory.
        let one_by_one = swap.lanes.values().flat_map(|lane| &lane.holders).filter(|(id, _)| {
            let itself = *id == cell.cell;
            if cell.up { itself } else { cell.mover.pair.is_some() || paired(id) }
        });
        let pauses = one_by_one.filter_map(|(id, since)| {
            let last_done = demand.live(self.cell(id)?).last_done;
            Some(self.patience().quiet_at(last_done, swap.place_since(id, *since)))
        });
        if let Some(last) = pauses.max_by(f64::total_cmp) {
            return Some(last);
        }
        demand.checks.insert(cell.cell.clone(), OutputDemand { waiting: 1, waiting_since: Some(now), ..OutputDemand::default() });
        let beside = MachineStarts::of(views, self, &swaps);
        let heard = Self::current_report(app, self.reported_at, now);
        Line { view: self, swap, demand: Some(&demand), beside: &beside, heard, now }.promised(cell)?.1.at()
    }
}
