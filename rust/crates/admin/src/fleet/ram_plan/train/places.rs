//! Where one build can stand on its machine (`POST /api/cell-places`, #753): a row for each card and one for the machine's memory, each with what
//! the build takes there, what is left, and whether a start there would go. The figures are the train's own (`Train::preview`) and the word is
//! the start's own gate (`StartGate`): the step «Place», the wagons over it and the refusal of a start cannot tell three stories.
//!
//! Nothing is asked of the machine: the answer goes by its last report, and there is none for a machine that is silent. A build asked by its cell
//! is read from the record. Settings of the asker's own — a new build, or a kept one with a part of it moved — are read only of an account that
//! may ask the plan (`RouteAccess`): a guest hears of what is kept, and of nothing it made up.

mod now;
mod row;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

use super::super::gate::OwnCopy;
use super::super::peak::PeakWarning;
use super::*;
use crate::domain::aliases::Destination;
use crate::domain::host::HostRecord;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::scout::ScoutCall;
use crate::paths::HostIds;
use now::Now;
use row::{Fit, Row};
use rules::ScopeBound;

/// The build asked about, and the machine as it last reported itself.
pub(crate) struct BuildPlaces<'a> {
    app: &'a App,
    host_id: String,
    host: Value,
    cell: PlannedCell,
    /// Its `config`, `values` and `engineId`: the ones it is kept with, or the asker's own.
    build: Value,
    /// The slot a start of its cell goes by, on the card its group puts it on; none where settings of the asker's own are weighed.
    slot: Option<Value>,
    /// Its running copy.
    own: OwnCopy,
    /// Its on-demand group: `{id, cards, on}`, null for a build of none.
    group: Value,
    /// The runs that stop before it starts: at one place, where the asker named them, or wherever its group puts it.
    stops: Option<(Option<Destination>, Value)>,
}

impl<'a> BuildPlaces<'a> {
    /// The answer to `body`: `{hostId, cellId?, config?, values?, engineId?, placement?, evict?}`. `may_plan`: the asker may ask the plan of settings of
    /// its own.
    pub(crate) fn asked(app: &'a App, body: &Value, may_plan: bool) -> Result<Value, AppError> {
        Self::of(app, body, may_plan)?.answer()
    }

    fn of(app: &'a App, body: &Value, may_plan: bool) -> Result<Self, AppError> {
        let named = body.get("cellId").and_then(rules::CellId::read);
        let is_sent = may_plan && body.get("config").is_some_and(Value::is_object);
        let asked_host = HostIds::canonical(&Coerce::text(body.get("hostId")));
        let (host_id, slot) = match &named {
            Some(id) => {
                let (host_id, slot) = CellOps::of(app).placed_by_id(id)?;
                (host_id, Some(OnDemandGroups::of(app).slot_to_be(id, &slot)))
            }
            None if is_sent => (asked_host.clone(), None),
            None => return Err(Self::unread(may_plan)),
        };
        if named.is_some() && !asked_host.is_empty() && asked_host != HostIds::canonical(&host_id) {
            return Err(Train::changed());
        }
        let host = CellRamPlan::heard(app, &host_id)
            .filter(|host| HostRecord::liveness(host, app.now_whole(), app.paths.host_report_ttl).0 == "online")
            .ok_or_else(|| ScoutCall::silent(app, &host_id, "its last report is old"))?;
        let kept = |id: &String| app.admin.read(|doc| OnDemandGroups::restart_place(doc, id));
        let cell = named.clone().map_or_else(|| PlannedCell::asked(body), PlannedCell::Named);
        let own = OwnCopy::of(app, &host, &Coerce::list(host.get("gpus")), &cell);
        let mut places = Self {
            app,
            host_id,
            host,
            cell,
            build: Self::settings(slot.as_ref().filter(|_| !is_sent).unwrap_or(body)),
            slot: slot.filter(|_| !is_sent),
            own,
            group: named.as_ref().map_or(Value::Null, kept),
            stops: None,
        };
        places.stops = places.stops_of(named.as_deref(), body.get("placement").filter(|_| may_plan), body.get("evict"));
        Ok(places)
    }

    /// Why a question that names no build is not answered: a guest asks of kept builds alone.
    fn unread(may_plan: bool) -> AppError {
        if may_plan {
            return AppError::new("cellId or config is required");
        }
        AppError::with_status("read-only account", 403).said("accountOnlyReads", std::iter::empty::<(&str, &str)>())
    }

    /// The fields of `said` that make a build, and nothing else of it.
    fn settings(said: &Value) -> Value {
        let mut build = json!({});
        for key in ["config", "values", "engineId"] {
            if let Some(value) = said.get(key).filter(|value| !value.is_null()) {
                Coerce::put(&mut build, key, value.clone());
            }
        }
        build
    }

    fn stops_of(
        &self,
        cell: Option<&str>,
        placement: Option<&Value>,
        evict: Option<&Value>,
    ) -> Option<(Option<Destination>, Value)> {
        if let (Some(at), Some(evict)) = (placement.and_then(|at| Destination::read(at).ok()), evict) {
            return Some((Some(at), evict.clone()));
        }
        // One of a group's gives the card up before another starts there: the group's own turn.
        let others = OnDemandGroups::of(self.app).others_of(cell?);
        let nodes = self.host.get("llamaNodes").and_then(Value::as_array).into_iter().flatten();
        let up = nodes.filter(|node| CellRamPlan::node_up(node)).filter_map(|node| {
            let id = crate::fleet::server_cells::ServerCells::node_cell(node).filter(|id| others.contains(id))?;
            Some(json!({"cellId": id, "pid": node.get("pid")?.as_i64()?}))
        });
        Some(up.collect::<Vec<_>>()).filter(|stops| !stops.is_empty()).map(|stops| (None, json!(stops)))
    }

    /// Whether the asker agreed to stop other runs for a start at `at`.
    fn is_cleared(&self, at: Destination) -> bool {
        matches!(self.stops, Some((Some(place), _)) if place == at)
    }

    /// Whether its on-demand group stops another of its own before it starts.
    fn has_turn(&self) -> bool {
        matches!(self.stops, Some((None, _)))
    }

    /// Whether `row` counts other runs as stopped.
    fn is_freed(&self, row: &Row) -> bool {
        (self.has_turn() || self.is_cleared(row.at)) && !matches!(row.fit, Fit::Never | Fit::Runs)
    }

    /// The build as the train reads it, laid at `at` where a place is named.
    fn question(&self, at: Option<Destination>) -> Value {
        let mut body = self.build.clone();
        Coerce::extend(&mut body, &json!({"hostId": self.host_id, "train": true}));
        if let Some(at) = at {
            let mut placement = at.json();
            Coerce::put(&mut placement, "kind", json!("model"));
            Coerce::put(&mut body, "placement", placement);
        }
        if let Some((for_place, stops)) = &self.stops
            && for_place.is_none_or(|place| Some(place) == at)
        {
            Coerce::put(&mut body, "evict", stops.clone());
        }
        body
    }

    /// The build laid as `body` asks, once the runs it names are gone. A list of stops that is no longer true is an error of the whole question,
    /// and what the build cannot be laid as is the refusal of one place.
    fn train(&self, body: &Value) -> Result<Result<Train<'a>, AppError>, AppError> {
        match Train::prepare(self.app, body, &self.host_id) {
            Ok(train) => train.after_stops(body).map(Ok),
            Err(why) => Ok(Err(why)),
        }
    }

    fn row(&self, at: Destination) -> Result<Row, AppError> {
        if let Some(why) = self.held_by_its_group(at) {
            return Ok(Row::never(at, &why));
        }
        let train = match self.train(&self.question(Some(at)))? {
            Ok(train) => train,
            Err(why) => return Ok(Row::never(at, &why)),
        };
        if self.group.is_null() {
            let mut slot = train.candidate(&json!({"hostId": self.host_id}));
            Coerce::take(&mut slot, "train");
            let cell = match &self.cell {
                PlannedCell::Named(id) => id.as_str(),
                _ => "this build",
            };
            if let Some(why) = OnDemandGroups::of(self.app).would_refuse(cell, &slot) {
                return Ok(Row::never(at, &why));
            }
        }
        Ok(self.weighed(&train, at, None).unwrap_or_else(|why| Row::never(at, &why)))
    }

    /// The row of `at` for `train`. `start`: the word of the gate for the very request its start sends; none: of the memory alone, as the train says it.
    fn weighed(&self, train: &Train<'_>, at: Destination, start: Option<&Value>) -> Result<Row, AppError> {
        let mut plan = train.preview(&self.host_id, &self.cell)?;
        let start = start.cloned().unwrap_or_else(|| train.room_word(&self.host_id, &self.cell));
        Coerce::put(&mut plan, "start", start);
        let host = train.host.as_ref().unwrap_or(&self.host);
        let card = if let Destination::Card(card) = at { Some(card) } else { None };
        let free = card.and_then(|card| Some(self.free_at(at, host)? + self.own.frees(card)?));
        // The peak is the kept build's: with another card in its settings it would be the peak of another build.
        let peak = PeakWarning::start(self.app, &self.build, &self.host_id, &self.cell, card.map(i64::from));
        let row = train.row(at, &plan, free, peak.as_ref());
        Ok(Row { free: self.free_at(at, host), ..row })
    }

    /// Why the build does not go to `at`: its on-demand group picks its place, and among its own cards alone.
    fn held_by_its_group(&self, at: Destination) -> Option<AppError> {
        let cards: Vec<u32> = serde_json::from_value(self.group.get("cards")?.clone()).ok()?;
        if matches!(at, Destination::Card(card) if cards.contains(&card)) {
            return None;
        }
        let cards = cards.iter().map(|card| format!("GPU {card}")).collect::<Vec<_>>().join(", ");
        Some(
            AppError::with_status(format!("its on-demand group puts it on {cards}"), 409)
                .said("onDemandPicksPlace", [("cards", cards)]),
        )
    }

    /// MiB free at `at` as `host` reports it: on a card, what the card says; in the memory, what one more cell of the machine may take.
    fn free_at(&self, at: Destination, host: &Value) -> Option<f64> {
        let Destination::Card(card) = at else {
            let config = BuildFields::of_value(self.build.get("config")?);
            let bound = CellRamPlan::bound(self.app, &self.host_id, Some(host), &config, &self.cell);
            return ScopeBound { own_scope_mib: None, ..bound }.highest_mib();
        };
        let gpus = host.get("gpus").and_then(Value::as_array)?;
        gpus.iter().find(|gpu| Coerce::str_of(gpu.get("index")).parse() == Ok(card))?.get("memoryFreeMiB").and_then(Coerce::float)
    }

    fn answer(&self) -> Result<Value, AppError> {
        let now = self.now()?;
        let cards = self.host.get("gpus").and_then(Value::as_array).into_iter().flatten();
        let cards = cards.filter_map(|gpu| Coerce::str_of(gpu.get("index")).parse().ok()).map(Destination::Card);
        let mut rows = Vec::new();
        for at in cards.chain([Destination::Ram]) {
            // A run stands where it stands. A start goes where its group lets it, whatever the settings say, and after the stops agreed for its place.
            let is_kept = |now: &&Now| now.runs() || (!self.is_cleared(at) && self.held_by_its_group(at).is_none());
            let stands = now.as_ref().filter(is_kept);
            rows.push(match stands.and_then(|now| now.row(at)) {
                Some(row) => row.clone(),
                None => self.row(at)?,
            });
        }
        let here = now.as_ref().and_then(Now::place);
        let places: Vec<Value> = rows.iter().map(|row| self.place(row, here, now.as_ref())).collect();
        let cell = if let PlannedCell::Named(id) = &self.cell { Some(id) } else { None };
        Ok(json!({"hostId": self.host_id, "cellId": cell, "running": self.own.runs(), "group": self.group,
            "now": now.as_ref().map(Now::json), "places": places, "best": self.best(&rows, here).map(Destination::json)}))
    }

    /// One place of the answer: its row, and the memory of the place itself.
    fn place(&self, row: &Row, here: Option<Destination>, now: Option<&Now>) -> Value {
        let mut said = row.json();
        Coerce::extend(&mut said, &row.at.json());
        let mib = |said: Option<f64>| said.map(|mib| mib.round() as i64);
        let free = row.free.or_else(|| self.free_at(row.at, &self.host));
        let memory = if let Destination::Card(card) = row.at {
            let gpus = Coerce::list(self.host.get("gpus"));
            let gpu = gpus.iter().find(|gpu| Coerce::str_of(gpu.get("index")).parse() == Ok(card));
            let total = gpu.and_then(|gpu| gpu.get("memoryTotalMiB")).and_then(Coerce::float);
            json!({"name": gpu.and_then(|gpu| gpu.get("name")), "totalMiB": mib(total), "freeMiB": mib(free)})
        } else {
            let total = CellRamPlan::total_mib(Some(&self.host));
            let used = self.host.pointer("/cpu/ram/usedGb").and_then(Coerce::float).map(|gib| gib * 1024.);
            let left = total.zip(used).map(|(total, used)| (total - used).max(0.));
            json!({"totalMiB": mib(total), "freeMiB": mib(left), "roomMiB": mib(free), "partMiB": now.and_then(|now| mib(now.in_ram()))})
        };
        Coerce::extend(&mut said, &memory);
        Coerce::put(&mut said, "here", json!(here == Some(row.at)));
        Coerce::put(&mut said, "freed", json!(self.is_freed(row)));
        said
    }

    /// The place to advise: a card that holds the build whole, with the most to spare; else the one that sends the least of it to the machine's
    /// memory. None for a build that runs or whose group picks its place, and none where the one it stands on is as good.
    fn best(&self, rows: &[Row], here: Option<Destination>) -> Option<Destination> {
        if self.own.runs() || !self.group.is_null() {
            return None;
        }
        // From the last card to the first: of two alike the first is taken.
        let of = |fit: Fit| {
            rows.iter().rev().filter(move |row| row.fit == fit && row.starts && matches!(row.at, Destination::Card(_)))
        };
        let whole = of(Fit::Whole).any(|row| here == Some(row.at));
        let roomy = of(Fit::Whole).max_by(|one, other| one.spare.total_cmp(&other.spare));
        let spilt = |row: &Row| row.spills.unwrap_or(f64::INFINITY); // absent-ok: a part of no figure is no small part.
        let least = || of(Fit::Spills).max_by(|one, other| spilt(other).total_cmp(&spilt(one)));
        roomy.filter(|_| !whole).or_else(least).map(|row| row.at).filter(|at| here != Some(*at) && !whole)
    }
}
