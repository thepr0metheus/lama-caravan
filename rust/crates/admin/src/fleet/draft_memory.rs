//! What an agent's draft will hold of its machine's memory and of its cards (issue #288), by the plan a start of it carries: the RAM
//! as `/api/cell-ram-plan` answers the cell form (`CellRamPlan`, the promise, the need, the ceiling and the fit), and the cards as the
//! caravan weighs them — and says what it does not weigh (issue #349).
//!
//! The cards fit or not only by a whole figure: the runner's own reservation on a card where it makes one (`Runner::vram_reservation`,
//! the figure the scout refuses a start by), or else what a run of this very draft held of each card when it got ready, measured by the
//! scout and kept with the assembly (`RunMeasure`, the figure an on-demand group places by). Nothing else is whole. For `llama.cpp` the
//! caravan weighs two parts — the model's file less what the plan promises to RAM, and the KV cache of the window by the need's own rule
//! (`CellRamPlan::kv_cache_mib`) — and neither is a bound of the cards: the engine keeps its token embedding off them and its fit may move
//! layers and their cache off as well, and it allocates its compute buffers and its CUDA context there, which no rule of the caravan
//! weighs. So the parts are said, and the fit is `unweighed` with the missing parts named: the defect of #349 was a `fits` drawn from
//! the weights alone, of a draft whose cache then asked the card for twice its memory. Nothing here is a second arithmetic of any of
//! these rules.

use super::ram_plan::CellRamPlan;
use super::server_cells::{PeakKeep, RunMeasure, ServerCells};
use crate::app::App;
use crate::config::draft_file::Speculation;
use crate::domain::agent_assembly::DraftPlan;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::store::topology::Topology;
use rules::{Coerce, RoleWords};
use serde_json::{Value, json};

/// The memory of one planned draft.
pub struct DraftMemory;

/// A part of what a draft puts on its cards that the caravan does not weigh: the closed list `memory.vram.unweighed` names, each by the
/// rule it lacks.
#[derive(Clone, Copy)]
enum Unweighed {
    /// The runner has no rule for its cards at all, and no run of the draft was measured.
    All,
    /// The model's file: the library does not weigh it.
    Weights,
    /// The KV cache: the model's header or the asked window says nothing the need's rule weighs it by.
    KvCache,
    /// What the engine itself allocates on the cards beside the model and its cache: its compute buffers and its CUDA context. No
    /// rule of the caravan weighs them on a card; `memory.ram.need.buffersMiB` weighs the machine's memory, not a card's.
    EngineBuffers,
    /// The draft model a speculating start loads: its share of the cards is weighed by no rule.
    DraftModel,
}

impl Unweighed {
    fn word(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Weights => "weights",
            Self::KvCache => "kvCache",
            Self::EngineBuffers => "engineBuffers",
            Self::DraftModel => "draftModel",
        }
    }
}

/// A whole figure of the cards: what it is (`reservation`, `lastRun`) and the MiB it puts on each card by the card's index.
struct Whole {
    from: &'static str,
    held: Vec<(i64, i64)>,
}

impl Whole {
    /// The runner's own reservation on its device, where it says its figure.
    fn reserved(said: &Value) -> Option<Self> {
        Some(Self { from: "reservation", held: vec![(said["device"].as_i64()?, said["reserveMiB"].as_i64()?)] })
    }

    /// A run of the draft as it stands, measured on each card it held; none for a run measured stale, or never.
    fn measured(last_run: &Value) -> Option<Self> {
        if last_run["state"] != "measured" {
            return None;
        }
        let cards = last_run["vramMiB"].as_array()?;
        let held = cards.iter().map(|card| Some((card["card"].as_i64()?, card["mib"].as_i64()?))).collect::<Option<Vec<_>>>()?;
        Some(Self { from: "lastRun", held })
    }

    /// The need, the room of the cards it names, and the fit: `cardsUnsaid` where a card it names is not chosen or its free memory
    /// unsaid, `above` where any card holds more than it has free.
    fn weigh(&self, cards: &[Value]) -> (i64, Option<i64>, &'static str) {
        let need = self.held.iter().map(|(_, mib)| mib).sum();
        let free_of = |index: i64| cards.iter().find(|card| card["index"].as_i64() == Some(index))?["memoryFreeMiB"].as_i64();
        let rooms: Option<Vec<(i64, i64)>> = self.held.iter().map(|(card, mib)| Some((*mib, free_of(*card)?))).collect();
        let Some(rooms) = rooms else {
            return (need, None, "cardsUnsaid");
        };
        let fit = if rooms.iter().all(|(mib, free)| mib <= free) { "fits" } else { "above" };
        (need, Some(rooms.iter().map(|(_, free)| free).sum()), fit)
    }
}

impl DraftMemory {
    /// `{ram, vram}` of `config` on machine `host_id`: `cards` are the chosen cards as the catalog says them (`memoryFreeMiB`), `gpus` the
    /// machine's cards as its report gives them, `model_mib` the model's file as the library weighs it (none where it does not).
    pub fn of(app: &App, plan: &DraftPlan) -> Value {
        let Some(config) = &plan.weighed else {
            return Value::Null;
        };
        let DraftPlan { host_id, cards, gpus, model_mib, .. } = plan;
        let original = plan.config.as_ref().unwrap_or(config);
        let values = plan.build.get("values");
        let twin = ServerCells::of(app).same_assembly(host_id, original, values, plan.build.get("engineId")).ok().flatten();
        let ram = CellRamPlan::for_draft(app, &Value::Object(config.clone().into_map()), host_id, twin.clone());
        let runner = app.runners.for_config(config);
        let llama = runner.row().llama_config;
        let reservation = runner.vram_reservation(config, gpus).filter(|said| Coerce::truthy(Some(said)));
        let last_run = Self::last_run(app, original, host_id, &plan.build, twin);
        let promised = ram.get("ram").and_then(|promise| promise.get("reserveMiB")).and_then(Value::as_f64).unwrap_or(0.0); // absent-ok: llama.cpp promises nothing of a plan whose every layer fits the cards
        let on_cards =
            (llama && !cards.is_empty()).then(|| model_mib.map(|weights| (weights - promised).max(0.0).trunc() as i64)).flatten();
        let kv_cache =
            (llama && !cards.is_empty()).then(|| CellRamPlan::kv_cache_mib(app, config)).flatten().map(|mib| mib.trunc() as i64);
        let whole = reservation.as_ref().and_then(Whole::reserved).or_else(|| Whole::measured(&last_run));
        let free: Option<i64> = cards.iter().map(|card| card["memoryFreeMiB"].as_i64()).sum();
        let (from, need, room, fit, unweighed) = match (cards.is_empty(), &whole) {
            (true, _) => (Value::Null, None, None, "processor", Vec::new()),
            (false, Some(whole)) => {
                let (need, room, fit) = whole.weigh(cards);
                (json!(whole.from), Some(need), room, fit, Vec::new())
            }
            (false, None) => {
                let missing = if llama { Self::parts_unweighed(config, on_cards, kv_cache) } else { vec![Unweighed::All] };
                (json!("parts"), None, free, "unweighed", missing)
            }
        };
        let unweighed: Vec<&str> = unweighed.into_iter().map(Unweighed::word).collect();
        json!({"ram": ram, "vram": {"cards": cards, "reservation": reservation, "lastRun": last_run, "weightsOnCardsMiB": on_cards,
            "kvCacheMiB": kv_cache, "needFrom": from, "needMiB": need, "freeMiB": room, "unweighed": unweighed, "fit": fit}})
    }

    /// What of a `llama.cpp` draft's cards no rule weighs, measured by no run: the engine's own buffers always, and the parts its
    /// weighing found nothing for.
    fn parts_unweighed(config: &BuildFields, on_cards: Option<i64>, kv_cache: Option<i64>) -> Vec<Unweighed> {
        let mut missing = Vec::new();
        if on_cards.is_none() {
            missing.push(Unweighed::Weights);
        }
        if kv_cache.is_none() {
            missing.push(Unweighed::KvCache);
        }
        missing.push(Unweighed::EngineBuffers);
        let roles = RoleWords::laid(config.as_map()).unwrap_or_default(); // absent-ok: no values means no known roles
        if Speculation::of(&roles, config).loads_a_draft() {
            missing.push(Unweighed::DraftModel);
        }
        missing
    }

    /// The word on the last measured run of the assembly the machine keeps that this draft is (`ServerCells::same_assembly`, the rule
    /// a start refuses a second copy by), weighed against the draft's own settings (`RunMeasure::against`) on the engine ID that kept
    /// cell is on — the draft's, as the rule found it (#724); `null` where the machine keeps no such assembly, or the assembly fields do
    /// not read.
    fn last_run(app: &App, config: &BuildFields, host_id: &str, build: &Value, twin: Option<String>) -> Value {
        let Ok(fields) = AssemblyFields::read(&app.runners) else {
            return Value::Null; // absent-ok: no assembly is known without its fields, and the fit says the cards unweighed
        };
        let Some(cell) = twin else {
            return Value::Null; // absent-ok: no assembly of the draft is kept on the machine — nothing was ever run of it there
        };
        app.admin.change(|doc| {
            let slot = Topology::of(doc).slot(&cell);
            let reading = RunMeasure::against(&fields, host_id, config, build.get("values"), &PeakKeep::engine_of(&slot), &slot);
            RunMeasure::for_target(app, doc, &slot, reading)
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn cards() -> Vec<Value> {
        vec![json!({"index": 0, "memoryFreeMiB": 20_000}), json!({"index": 1, "memoryFreeMiB": 4_096})]
    }

    #[test]
    fn a_whole_figure_fits_each_card_it_names_or_is_above_one_of_them() {
        let reserved = Whole::reserved(&json!({"device": 1, "reserveMiB": 4_000})).unwrap();
        assert_eq!(reserved.weigh(&cards()), (4_000, Some(4_096), "fits"));
        let wide = Whole::reserved(&json!({"device": 1, "reserveMiB": 5_000})).unwrap();
        assert_eq!(wide.weigh(&cards()), (5_000, Some(4_096), "above"), "the small card's own room, not the two cards' sum");
        let elsewhere = Whole::reserved(&json!({"device": 2, "reserveMiB": 1})).unwrap();
        assert_eq!(elsewhere.weigh(&cards()), (1, None, "cardsUnsaid"), "negative: a card not chosen is no room");
        assert!(Whole::reserved(&json!({"device": 0})).is_none(), "negative: a reservation of no figure is no whole figure");

        let run = |state: &str, cards: Value| Whole::measured(&json!({"state": state, "vramMiB": cards}));
        let split = run("measured", json!([{"card": 0, "mib": 15_000}, {"card": 1, "mib": 4_000}])).unwrap();
        assert_eq!((split.from, split.weigh(&cards())), ("lastRun", (19_000, Some(24_096), "fits")));
        let over = run("measured", json!([{"card": 0, "mib": 1_000}, {"card": 1, "mib": 5_000}])).unwrap();
        assert_eq!(over.weigh(&cards()).2, "above", "one card over its room is above, whatever the other leaves");
        assert!(run("stale", json!([{"card": 0, "mib": 1}])).is_none(), "negative: the run of other settings decides nothing");
        assert!(run("measured", Value::Null).is_none(), "negative: cards the scout could not read are no figure");
    }
}
