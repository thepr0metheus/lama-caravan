//! Where a kept build stands: the cards its settings put it on, or the ones its run holds, with what it takes there as it is saved. A start of it
//! as it stands is weighed by the very request the start would send (`CellOps::would_start`).

use super::super::super::gate::{Lack, StartGate};
use super::*;

/// The place of a kept build.
pub(super) struct Now {
    /// Its cards, none on the processor; `None` where its settings do not say.
    cards: Option<Vec<u32>>,
    running: bool,
    /// Whether the calculation knows the layout it is kept with. A model over two cards of an engine with no confirmed pair has no figures here.
    confirmed: bool,
    /// What it takes at each of its places.
    rows: Vec<Row>,
    /// Whether its start would go as it is saved, and why not: `{starts, refusal}`.
    start: Value,
}

impl Now {
    pub(super) fn runs(&self) -> bool {
        self.running
    }

    /// The one place it stands at whole; none of a build over several cards.
    pub(super) fn place(&self) -> Option<Destination> {
        match self.cards.as_deref()? {
            [] => Some(Destination::Ram),
            [card] => Some(Destination::Card(*card)),
            _ => None,
        }
    }

    /// Its row at `at`: where it stands alone, and at each place its run holds. A build over several cards is weighed whole on each as any other.
    pub(super) fn row(&self, at: Destination) -> Option<&Row> {
        self.rows.iter().find(|row| row.at == at && (self.running || self.place() == Some(at)))
    }

    /// What of it lies in the machine's memory beside its cards.
    pub(super) fn in_ram(&self) -> Option<f64> {
        let parts = self.rows.iter().filter(|row| row.at != Destination::Ram).flat_map(|row| [row.spills, row.ram]);
        parts.flatten().reduce(|one, other| one + other)
    }

    pub(super) fn json(&self) -> Value {
        let sum = |of: fn(&Row) -> Option<f64>| {
            // absent-ok: one part of no figure leaves the sum unknown.
            let all: Option<Vec<f64>> = self.rows.iter().map(of).collect();
            all.filter(|parts| !parts.is_empty()).map(|parts| parts.iter().sum::<f64>().round() as i64)
        };
        let part =
            |of: fn(&Row) -> Option<f64>| self.rows.iter().filter_map(of).reduce(|a, b| a + b).map(|mib| mib.round() as i64);
        json!({"cards": self.cards, "running": self.running, "confirmed": self.confirmed, "starts": self.start.get("starts"), "refusal": self.start.get("refusal"),
            "sizeMiB": sum(Row::size), "takesMiB": sum(|row| row.takes), "spillsMiB": part(|row| row.spills), "ramMiB": part(|row| row.ram)})
    }
}

impl BuildPlaces<'_> {
    /// Where the kept build stands; none of a build nobody keeps.
    pub(super) fn now(&self) -> Result<Option<Now>, AppError> {
        let PlannedCell::Named(id) = &self.cell else { return Ok(None) };
        if self.own.runs() {
            return Ok(Some(self.running(id)));
        }
        let real = self.slot.as_ref().map(|slot| self.real_start(id, slot));
        // The gate of the real request stands for the figures too, unless the start is refused before its machine would be asked, or the group stops
        // another of its own first: the figures count that stop, and a start by hand does not.
        let gate = real.as_ref().filter(|start| !self.has_turn() && start.get("refusal").is_some_and(Value::is_null));
        // What was never placed by hand may miss a word of the placement: its cards are then named out loud, as a press would name them.
        let as_kept = self.train(&self.question(None))?.or_else(|why| self.named_out_loud().ok_or(why));
        let confirmed = as_kept.is_ok();
        let (cards, rows) = match as_kept {
            Ok(train) => {
                let cards = train.model_cards();
                let stands: Vec<Destination> =
                    if cards.is_empty() { vec![Destination::Ram] } else { cards.iter().map(|n| Destination::Card(*n)).collect() };
                let row = |at: &Destination| self.weighed(&train, *at, gate).unwrap_or_else(|why| Row::never(*at, &why));
                let mut rows: Vec<Row> = stands.iter().map(row).collect();
                // What it keeps in the machine's memory is one, over however many cards it lies.
                rows.iter_mut().skip(1).for_each(|row| row.ram = None);
                (Some(cards), rows)
            }
            Err(_) => (self.settled_cards(), Vec::new()),
        };
        // absent-ok: settings of the asker's own are no start of the cell's, and nothing refuses them.
        let start = real.unwrap_or_else(|| json!({"starts": true, "refusal": null}));
        Ok(Some(Now { cards, running: false, confirmed, rows, start }))
    }

    /// The word of the start the cell would really make now by its `slot`.
    fn real_start(&self, id: &str, slot: &Value) -> Value {
        let gate = StartGate { app: self.app, host_id: &self.host_id, host: &self.host, cell: &self.cell };
        let request = CellOps::of(self.app).would_start((&self.host_id, &self.host), id, slot);
        request.map_or_else(|why| Lack::refused(&why), |request| gate.lack_of(&request).json())
    }

    /// The cards the settings say, by the board's numbers.
    fn settled_cards(&self) -> Option<Vec<u32>> {
        let fields = BuildFields::of_value(self.build.get("config")?);
        let runner = self.app.runners.for_config(&fields);
        if runner.row().llama_config && rules::CudaCards::of(fields.as_map()).is_cpu() {
            return Some(Vec::new());
        }
        let gpus = Coerce::list(self.host.get("gpus"));
        let machine: Vec<u32> = gpus.iter().filter_map(|gpu| Coerce::str_of(gpu.get("index")).parse().ok()).collect();
        runner.cards(&fields).on(&machine)
    }

    fn named_out_loud(&self) -> Option<Train<'_>> {
        let cards = self.settled_cards()?;
        let mut body = self.question(None);
        let placement =
            if cards.is_empty() { json!({"kind": "model", "place": "ram"}) } else { json!({"kind": "model", "cards": cards}) };
        Coerce::put(&mut body, "placement", placement);
        self.train(&body).ok()?.ok()
    }

    /// A run holds what its machine measured of it. Where the machine does not say, it is on the cards of its settings, with no figure.
    fn running(&self, id: &str) -> Now {
        let charge = CellRamPlan::own_charge_mib(Some(&self.host), &Some(id.to_string()));
        let mut held: Vec<(u32, Option<f64>)> = match &self.own {
            OwnCopy::Holds(cards) => cards.iter().filter(|(_, mib)| **mib > 0.).map(|(card, mib)| (*card, Some(*mib))).collect(),
            // absent-ok: a build whose settings name no card is drawn at none.
            _ => self.settled_cards().unwrap_or_default().into_iter().map(|card| (card, None)).collect(),
        };
        held.sort_by_key(|(card, _)| *card);
        let runs = |at| Row::bare(at, Fit::Runs, true);
        let mut rows: Vec<Row> =
            held.iter().map(|(card, takes)| Row { takes: *takes, ..runs(Destination::Card(*card)) }).collect();
        match rows.first_mut() {
            Some(first) => first.ram = charge,
            None => rows.push(Row { takes: charge, ..runs(Destination::Ram) }),
        }
        let cards = Some(held.iter().map(|(card, _)| *card).collect());
        Now { cards, running: true, confirmed: true, rows, start: json!({"starts": true, "refusal": null}) }
    }
}
