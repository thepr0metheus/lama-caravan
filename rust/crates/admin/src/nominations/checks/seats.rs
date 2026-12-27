//! A check asks the existing switch for a seat only while the group's real queues are empty.
use super::{App, Book, Checks, GroupView, Variant};
use crate::fleet::on_demand::demand::ProxyDemand;
use crate::fleet::reports::FleetReads;
use serde_json::{Value, json};
use std::time::Duration;

pub(super) struct Seats<'a> {
    app: &'a App,
    variant: Variant<'a>,
    current: Option<(String, Option<String>)>,
}

impl<'a> Seats<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app, variant: Variant::of(app), current: None }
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
            Some((_, Some(n))) => self.variant.start(cell, n)?,
            Some((_, None)) => self.variant.start_saved(cell)?,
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
        !view.silent()
            && view.reported_at.is_some()
            && view.held_by.is_empty()
            && ProxyDemand::of(self.app).read().is_some_and(|demand| {
                view.cells.iter().all(|cell| {
                    let n = demand.of_cell(cell);
                    n.waiting == 0 && n.running == 0
                })
            })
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

    pub fn await_turn(&self, id: &str, go: &dyn Fn() -> bool) -> Result<(), &'static str> {
        let mut since = self.app.clock.monotonic();
        while !self.variant.ready(id)? {
            if !go() {
                return Err("yield");
            }
            let busy = !self.free(&self.view(id)?);
            self.waiting(busy)?;
            let now = self.app.clock.monotonic();
            if busy {
                since = now;
            } else if now - since > 600.0 {
                return Err("load");
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        self.waiting(false)
    }

    pub fn ready(&self, id: &str) -> bool {
        self.variant.ready(id) == Ok(true)
    }

    // The regular heartbeat can be a minute away. A failed HTTP request alone does not prove a crash.
    pub fn fell(&self, id: &str, refresh: bool) -> Result<bool, &'static str> {
        if refresh {
            let host = self.view(id)?.group.host;
            FleetReads::of(self.app).pull_after(&host, "a failed check question");
        }
        let view = self.view(id)?;
        Ok(view.cell(id).is_some_and(|c| !c.up && c.check_fell()))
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
    pub fn reported(app: &App) -> Option<Vec<GroupView>> {
        let cards = Checks::status(app, |run| run["cards"].clone());
        let views = GroupView::all(app);
        ProxyDemand::of(app).read()?;
        let heard = cards.as_object().into_iter().flatten().all(|(group, _)| {
            views.iter().find(|v| v.group.id == *group).is_none_or(|v| !v.group.on || v.silent() || v.reported_at.is_some())
        });
        heard.then_some(views)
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
