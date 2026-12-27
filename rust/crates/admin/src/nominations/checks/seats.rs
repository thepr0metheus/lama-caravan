//! A check asks the existing switch for a seat only while the group's real queues are empty.
use super::{App, Book, Checks, GroupView, Variant};
use crate::fleet::on_demand::OnDemandSwitch;
use crate::fleet::on_demand::demand::ProxyDemand;
use crate::fleet::reports::FleetReads;
use plumbing::log::Log;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;

/// The build a check asks for, and the participant it is asked for; none for a resident on its way back.
pub(super) type Seat = (String, Option<String>);

pub(super) struct Seats<'a> {
    app: &'a App,
    variant: Variant<'a>,
    current: Option<Seat>,
    /// Since when nothing but the starts of others keeps a group from this check, by the group.
    behind: RefCell<BTreeMap<String, f64>>,
}

impl<'a> Seats<'a> {
    pub fn new(app: &'a App) -> Self {
        Self::holding(app, None)
    }

    /// With the wish of `current` placed already.
    pub fn holding(app: &'a App, current: Option<Seat>) -> Self {
        Self { app, variant: Variant::of(app), current, behind: RefCell::default() }
    }

    /// Asks anew for the model that the check of the program before this one had on a card, or was bringing there. The wish went with that program, and a pass of
    /// the switch that hears the machine before it is placed again lets go of the model. The same asked again is the same wish.
    pub fn again(app: &App) -> Option<Seat> {
        let (item, cards) = Checks::status(app, |run| (Checks::current(run).cloned(), run["cards"].clone()));
        let item = item?;
        let (person, cell) = (item[0].as_str()?, item[2].as_str()?);
        cards.as_object()?.values().find(|card| card["checked"] == cell)?;
        let passes = Checks::passes(app, person, cell).ok()?;
        Self::wish(&Variant::of(app), cell, passes).ok()?;
        Some((cell.to_owned(), Some(person.to_owned())))
    }

    fn wish(variant: &Variant<'_>, cell: &str, passes: Option<u64>) -> Result<(), &'static str> {
        match passes {
            Some(n) => variant.start(cell, n),
            None => variant.start_saved(cell),
        }
    }

    pub fn asked(&self, cell: &str, person: &str) -> bool {
        self.current.as_ref().is_some_and(|(id, p)| id == cell && p.as_deref() == Some(person))
    }

    fn end(&mut self) {
        if let Some((cell, _)) = self.current.take() {
            self.variant.end(&cell);
        }
    }

    // Arrange the next wish before releasing the last one, unless both runs use the same slot.
    fn ask(&mut self, cell: &str, participant: Option<(&str, Option<u64>)>) -> Result<(), &'static str> {
        if self.current.as_ref().is_some_and(|(id, _)| id == cell) {
            self.end();
        }
        match participant {
            Some((_, passes)) => Self::wish(&self.variant, cell, passes)?,
            None => self.variant.restore(cell)?,
        }
        self.end();
        self.current = Some((cell.to_owned(), participant.map(|(id, _)| id.to_owned())));
        Ok(())
    }

    fn view(&self, id: &str) -> Result<GroupView, &'static str> {
        let v = GroupView::all(self.app).into_iter().find(|v| v.cell(id).is_some()).ok_or("group")?;
        if !v.group.on {
            return Err("off");
        }
        Ok(v)
    }

    fn free(&self, view: &GroupView) -> bool {
        !view.silent() && view.reported_at.is_some() && view.held_by.is_empty() && self.in_use(view) == Some(false)
    }

    /// Whether a request to a model of the group waits or is being answered; none while the proxy does not say.
    fn in_use(&self, view: &GroupView) -> Option<bool> {
        let demand = ProxyDemand::of(self.app).read()?;
        Some(view.cells.iter().any(|cell| {
            let n = demand.of_cell(cell);
            n.waiting > 0 || n.running > 0
        }))
    }

    fn waiting(&self, value: bool) -> Result<(), &'static str> {
        if Checks::status(self.app, |run| (run["waiting"] == true) != value) {
            Book::edit(&self.app.nominations, |book| {
                book["check"]["waiting"] = json!(value);
                Ok(Value::Null)
            })
            .map_err(|_| "book")?;
        }
        Ok(())
    }

    pub fn start(&mut self, id: &str, person: &str, passes: Option<u64>) -> Result<(), &'static str> {
        let first = self.view(id)?;
        if first.reported_at.is_none() || first.silent() || !first.held_by.is_empty() {
            self.waiting(true)?;
            std::thread::sleep(Duration::from_millis(250));
            return Err("retry");
        }
        // The switch can act on the wish at once. Commit both ends of the move first.
        Book::edit(&self.app.nominations, |book| {
            let card = &mut book["check"]["cards"][&first.group.id];
            if card.is_null() {
                let before: Vec<_> = first.cells.iter().filter(|c| c.up).map(|c| &c.cell).collect();
                card["before"] = json!(before);
            }
            card["checked"] = json!(id);
            Ok(Value::Null)
        })
        .map_err(|_| "book")?;
        self.ask(id, Some((person, passes)))
    }

    /// For so long, in seconds, a check waits for a model that nobody brings.
    const STILL: f64 = 600.0;

    /// Comes back once build `id` may be asked. A model on its way is waited for as long as the switch waits for it: the pause of who holds the card is the group's to choose,
    /// and a load takes what it takes (#793). So is a start of others that keeps its own from beginning, while it `may_last`.
    pub fn await_turn(&self, id: &str, go: &dyn Fn() -> bool) -> Result<(), &'static str> {
        let mut since = self.app.clock.monotonic();
        while !self.variant.ready(id)? {
            if !go() {
                return Err("yield");
            }
            let view = self.view(id)?;
            let busy = !self.free(&view);
            self.waiting(busy)?;
            let now = self.app.clock.monotonic();
            let comes = GroupView::comes_to_check(self.app, id);
            // A machine or a proxy that says nothing for a moment is nobody at work: a start that hangs goes on hanging meanwhile.
            if comes || self.in_use(&view) == Some(true) {
                self.behind.borrow_mut().remove(&view.group.id);
            }
            if busy || comes || GroupView::behind_a_start(self.app, id) && self.may_last(&view.group.id, now) {
                since = now;
            } else if now - since > Self::STILL {
                return Err("load");
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        self.waiting(false)
    }

    /// Whether the starts of others that keep `group` may still come to their end at `now`: all of them together have as long as one start. Not each has a limit of its own, and
    /// the check waits so once for one that hangs, not anew for every participant.
    fn may_last(&self, group: &str, now: f64) -> bool {
        let first = *self.behind.borrow_mut().entry(group.to_owned()).or_insert(now);
        now - first <= OnDemandSwitch::START_LIMIT
    }

    pub fn ready(&self, id: &str) -> bool {
        self.variant.ready(id) == Ok(true)
    }

    /// Whether the model of build `id` fell under the question that came to `end`, none for an answer, or its machine went away with it: the question is asked
    /// once more then. A failed HTTP request alone does not prove a crash, and a machine that rebooted has the build up by its saved line while its last report,
    /// which can be a minute old, still names the run of before. So the machine is asked for its word first; an answer by that very line is as good from either.
    pub fn fell(&self, id: &str, end: Option<&str>, go: &dyn Fn() -> bool) -> Result<bool, &'static str> {
        let temporary = self.app.on_demand.wishes.is_temporary(id);
        let failed = matches!(end, Some("model" | "machine"));
        let gave_way = end == Some("yield");
        if (failed || (temporary && !gave_way)) && !self.hears(id, go)? && failed {
            return Ok(true);
        }
        Ok((failed || gave_way) && self.view(id)?.cell(id).is_some_and(|cell| !cell.up && cell.check_fell(temporary)))
    }

    /// Comes back once the machine of build `id` has said what runs there now, and says whether it did so at once.
    fn hears(&self, id: &str, go: &dyn Fn() -> bool) -> Result<bool, &'static str> {
        let mut at_once = true;
        // A build that left its group has no machine to wait for, and is asked nothing more.
        while let Ok(view) = self.view(id) {
            let Err(why) = FleetReads::of(self.app).pull(&view.group.host) else { break };
            if !go() {
                return Err("yield");
            }
            if at_once {
                Log::line(&format!("[nominations] {}: not read after a question of a check: {why}", view.group.host));
            }
            at_once = false;
            self.waiting(true)?;
            std::thread::sleep(Duration::from_secs(1));
        }
        Ok(at_once)
    }

    pub fn retry_after_fall(&mut self, id: &str) {
        if self.variant.ready(id).is_err() {
            self.end();
        }
    }

    fn return_to(&mut self, view: &GroupView, card: &Value) -> Result<(), &'static str> {
        let checked = card["checked"].as_str().ok_or("book")?;
        if !view.group.on {
            return Ok(());
        }
        let before = card["before"].as_array().ok_or("book")?;
        let free = |seats: &Self| {
            GroupView::all(seats.app).iter().any(|v| {
                v.group.id == view.group.id
                    && v.group.on
                    && seats.free(v)
                    && v.cells
                        .iter()
                        .filter(|c| c.up || c.coming)
                        .all(|c| c.cell == checked || before.iter().any(|id| id == &c.cell))
            })
        };
        for id in before.iter().filter_map(Value::as_str) {
            if !free(self) {
                return Ok(());
            }
            // A person may have removed or moved this neighbour while the check held the card.
            let Ok(current) = self.view(id) else { continue };
            if current.group.id != view.group.id {
                continue;
            }
            let Some(cell) = current.cell(id) else { continue };
            // The machine still lists a resident while stopping it. Ask for it back in that case.
            let moves = self.app.on_demand.swap_of(&view.group.id).moves(id);
            if cell.up && !cell.not_its_own() && !moves {
                continue;
            }
            self.ask(id, None)?;
            let result = self.await_turn(id, &|| free(self));
            self.end();
            match result {
                Err("yield") => break,
                other => other?,
            }
        }
        Ok(())
    }

    // Allow each machine its first report. A silent machine must not hold up the others.
    fn known(view: &GroupView) -> bool {
        !view.group.on || view.silent() || view.reported_at.is_some()
    }

    /// The groups, once the machines of the check are known: of those whose cards it took, and of the build it asks next.
    pub fn reported(app: &App) -> Option<Vec<GroupView>> {
        let (cards, next) = Checks::status(app, |run| (run["cards"].clone(), Checks::current(run).map(|item| item[2].clone())));
        let views = GroupView::all(app);
        ProxyDemand::of(app).read()?;
        let its = |view: &GroupView| {
            let asked = next.as_ref().and_then(Value::as_str);
            cards.get(&view.group.id).is_some() || asked.is_some_and(|cell| view.cell(cell).is_some())
        };
        views.iter().filter(|view| its(view)).all(Self::known).then_some(views)
    }

    /// Whether the first word of no machine is still on its way.
    pub fn all_known(app: &App) -> bool {
        GroupView::all(app).iter().all(Self::known)
    }

    pub fn restore(&mut self, views: &[GroupView]) -> Result<(), &'static str> {
        let cards = Checks::status(self.app, |run| run["cards"].clone());
        let mut result = Ok(());
        for (group, card) in cards.as_object().into_iter().flatten() {
            if let Some(view) = views.iter().find(|v| v.group.id == *group)
                && let Err(error) = self.return_to(view, card)
            {
                result = Err(error);
            }
        }
        self.end();
        result
    }
}
impl Drop for Seats<'_> {
    fn drop(&mut self) {
        self.end();
    }
}
