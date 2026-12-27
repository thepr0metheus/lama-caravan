//! What a cell of one launch config will hold of its machine's memory, and what ceiling that machine will hold it to: the answer
//! the cell form's RAM scale is drawn from (`POST /api/cell-ram-plan`), and the same figures a start carries to the scout. The asking
//! is the form's, the arithmetic is not: one copy of the rule, so the page cannot show a promise the start then sends differently.
//!
//! The promise (`ram`) is what the runner keeps of its weights, and `MemoryLedger` refuses other starts by it. The need (`need`) is
//! everything else the running cell will hold beside them, and the scope above the cell is sized by that sum (issue #189).
//!
//! The answer says a third thing: whether that need stands under the bound the machine draws around one more of its cells
//! (`needVsBound`, issue #203 step A3). The asking stays the form's and the arithmetic stays not — `rules::ScopeBound::weigh`
//! weighs it, the form reads the word it answers by, and neither the page nor this controller draws a bound of its own.

mod gate;
mod part_places;
pub(crate) mod peak;
mod planned;
mod start_memory;
pub(crate) mod train;
mod weighed;

pub use planned::PlannedCell;
pub(crate) use start_memory::StartMemory;

use super::machine_models::MachineModels;
use super::server_cells::ServerCells;
use super::start::ScoutCellConfig;
use crate::app::App;
use crate::config::builder::{CellCommand, FoundFiles};
use crate::domain::aliases::BuildRoles;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::RunnerRow;
use crate::models::model_list::ModelList;
use crate::paths::HostIds;
use crate::store::topology::Topology;
use rules::{BasaltPromise, Coerce, LlamaMemory, MemoryNeed, NeedFit, RoleWords, ScopeBound, ScopeCeiling};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What a cell of one launch config keeps resident in its machine's memory, for the cell form's RAM scale.
pub struct CellRamPlan;

impl CellRamPlan {
    const HEADROOM_MIB: i64 = rules::PromiseRoom::HEADROOM_MIB as i64;

    /// The runner, the promise, and the room left beside it; the parts (#504) and the card its start reserves (`vram`, #555). `host_id`:
    /// the machine the form plans on, "" where it names none — and then the promise is what the config and the model's own header say,
    /// and nothing the machine would answer (issue #166), with no ceiling to promise either. `cell`: the cell the form plans, whose
    /// running copy is no neighbour of it.
    pub fn of(app: &App, config: &Value, host_id: &str, cell: &PlannedCell) -> Value {
        Self::answer(app, config, host_id, cell, Some(part_places::WeightForm::Fields)).0
    }

    /// Old scalar requests may already name an engine ID without asking for a train preview.
    pub(crate) fn scalar(
        app: &App,
        config: &Value,
        host_id: &str,
        cell: &PlannedCell,
        id: &str,
    ) -> Result<Value, rules::AppError> {
        if id.is_empty() {
            return Ok(Self::of(app, config, host_id, cell));
        }
        if let Some(answer) = Self::custom_launch_by_id(app, id) {
            return Ok(answer);
        }
        let aliases = crate::fleet::build_line::BuildLine::of(app).aliases()?;
        let form = part_places::WeightForm::Scalar(id, &aliases.roles);
        Ok(Self::answer(app, config, host_id, cell, Some(form)).0)
    }

    /// The memory portion of an agent draft preview: its cards are its own `vram` (`DraftMemory`).
    pub(super) fn for_draft(app: &App, config: &Value, host_id: &str, twin: Option<String>) -> Value {
        Self::answer(app, config, host_id, &PlannedCell::Draft(twin), None).0
    }

    fn answer(
        app: &App,
        config: &Value,
        host_id: &str,
        cell: &PlannedCell,
        form: Option<part_places::WeightForm<'_>>,
    ) -> (Value, Option<MemoryNeed>) {
        Self::on_report(app, config, host_id, cell, form, Self::heard(app, host_id).as_ref())
    }

    fn on_report(
        app: &App,
        config: &Value,
        host_id: &str,
        cell: &PlannedCell,
        form: Option<part_places::WeightForm<'_>>,
        host: Option<&Value>,
    ) -> (Value, Option<MemoryNeed>) {
        let config_fields = BuildFields::of_value(config);
        if let Some(answer) = Self::custom_launch_for_config(app, &config_fields) {
            return (answer, None);
        }
        let models_dir = app.models_dir().to_string_lossy().into_owned();
        let located = ScoutCellConfig::new(Some(config), &models_dir).located("");
        let found = CellCommand::of(app).model_paths(&located, Some(&ModelList::locations(app, false)));
        // A machine that reported no card is a machine with no card: the model whole comes to memory, and the cards' free memory says nothing else.
        let gpus: Option<Vec<Value>> = host.map(|host| Coerce::list(host.get("gpus")));
        let header = Self::weight_header(app, &found, Some(&config_fields));
        let weighed = Self::weighed_config(app, &config_fields, &found, host);
        let sizes = found.sizes();
        let ram = Self::promise_with_header(app, &weighed, &sizes, gpus.as_deref(), &header);
        // The bound is drawn once for the whole answer: the need's engine-sized parts read the machine's spare from it
        // (`ScopeBound::spare_mib`), and the fit is weighed against it — one subtraction, so the two cannot part over it.
        let bound = Self::bound(app, host_id, host, &config_fields, cell);
        let effective = Self::cache_override(app, &config_fields);
        // absent-ok: without a trailing override, the field is the engine's last word.
        let settings = effective.as_ref().unwrap_or(&config_fields);
        let measured = Self::planned_need(app, settings, &found, ram.as_ref(), bound.spare_mib());
        let (need, ceiling, need_vs_bound) = match measured.as_ref() {
            None => (None, json!(null), Self::need_vs_bound(&bound, None)),
            Some(said) => {
                let partial = Self::partial_estimate(app.runners.for_config(settings).row(), said, &header);
                let fit = Self::advice_fit(&bound, said, partial);
                let named = ScopeCeiling::named_high_mib(config_fields.as_map());
                (Some(said.to_json()), Self::ceiling(said, host, named), fit)
            }
        };
        let parts = form.map(|editor| {
            let runner = app.runners.for_config(&weighed);
            let places = part_places::PartPlaces::new(gpus.as_deref(), &need_vs_bound, runner, &weighed, &header);
            let mut rows = Self::weight_parts(runner.row(), &found, &header, &places, Some(editor));
            rows.extend(places.companions(&sizes));
            rows
        });
        let mut answer = json!({
            "runner": app.runners.for_config(&config_fields).row().id,
            "ram": ram,
            "need": need,
            "headroomMiB": Self::HEADROOM_MIB,
            "ceiling": ceiling,
            // The form displays this verdict without recomputing the bound.
            "needVsBound": need_vs_bound,
        });
        Self::describe_roles(app, settings, &mut answer);
        if let Some(parts) = parts {
            Coerce::put(&mut answer, "parts", json!(parts));
            Coerce::put(&mut answer, "vram", Self::reserved_on_card(app, &config_fields, gpus.as_deref()));
        }
        (answer, measured)
    }

    /// What a start of `config` reserves on the card it pins, by the rule the start reserves by (`Runner::vram_reservation`, the figure
    /// the scout refuses a start by): a Qwen4 build's is Strata's estimate of its window, with its Loop file where it asks Loop (#555).
    /// Null where it reserves on no card: no machine named, no card of its report the start pins, a runner that weighs no card, or a
    /// config its line refuses.
    fn reserved_on_card(app: &App, config: &BuildFields, gpus: Option<&[Value]>) -> Value {
        // absent-ok: a machine nobody named has no card for a start to reserve on.
        json!(app.runners.for_config(config).vram_reservation(config, gpus.unwrap_or_default()))
    }

    /// The KV cache a start of `config` asks for, in MiB, as the need weighs it (`rules::LlamaMemory::kv_cache_mib`, held to
    /// `contract/llama_memory.json`): the whole cache of the window the start asks, wherever its layers lie. The preview of an agent's
    /// draft says it beside the weights on the cards (issue #349) — and needs it where the need is not built at all, a plan whose every
    /// layer fits the cards promising nothing. `None`: the runner is no `llama.cpp`, or the header or the window says nothing.
    pub(crate) fn kv_cache_mib(app: &App, config: &BuildFields) -> Option<f64> {
        if !app.runners.for_config(config).row().llama_config {
            return None;
        }
        let models_dir = app.models_dir().to_string_lossy().into_owned();
        let located = ScoutCellConfig::new(Some(&Value::Object(config.clone().into_map())), &models_dir).located("");
        let found = CellCommand::of(app).model_paths(&located, Some(&ModelList::locations(app, false)));
        let roles = BuildRoles::of(app.runners.for_config(config).row(), config).words();
        LlamaMemory::kv_cache_mib(&Self::weight_header(app, &found, None), &roles)
    }

    /// What the machine's last report said of itself; `None` where the form named no machine, or named one that never reported. A reading
    /// of a machine nobody heard from would be drawn as a figure of it.
    fn heard(app: &App, host_id: &str) -> Option<Value> {
        if host_id.is_empty() {
            return None;
        }
        app.admin.change(|doc| Topology::of(doc).hosts().get(host_id).cloned()).filter(|host| host.is_object())
    }

    /// How much of the machine's memory its assembly will be allowed to hold: the ceiling its own scope gets for this need, by
    /// `rules::ScopeCeiling` — the rule the scout of that machine sizes the scope by, so the form and the start say one number.
    /// `named_high_mib`: the soft ceiling the operator wrote for this cell, which is what the scope will be held to instead of the
    /// rule's figure (issue #192); `highSaid` says which of the two the page is showing. `null`: nothing to size by, and no
    /// operator's number either, or a machine whose memory was not reported while the rule sizes the ceiling (issue #183 step 3;
    /// #189 sized it by the need).
    fn ceiling(need: &MemoryNeed, host: Option<&Value>, named_high_mib: Option<f64>) -> Value {
        let total = Self::total_mib(host);
        // absent-ok: the share of a machine nobody reported is no figure to promise; a ceiling the operator named stands without one.
        if total.is_none() && named_high_mib.is_none() {
            return json!(null);
        }
        ScopeCeiling::of(need, total, named_high_mib).map_or(json!(null), |ceiling| {
            json!({
                "highMiB": ceiling.high_mib.trunc() as i64,
                "maxMiB": ceiling.top_mib.trunc() as i64,
                "totalMiB": total.map_or(Value::Null, |total| json!(total.trunc() as i64)),
                "highSaid": ceiling.high_said(),
                "raised": ceiling.raised,
                // What the ceiling was sized from, and how much room it left above it: 1 GiB over a need whose parts were all
                // weighed is not the same bargain as 2 GiB over a promise, and the form has to say which of the two it drew.
                // `needMiB` is none where nothing was weighed at all — a runner that promises nothing beside an operator's number.
                "needMiB": ceiling.need_mib.map_or(Value::Null, |need_mib| json!(need_mib.trunc() as i64)),
                "reserveMiB": ceiling.reserve_mib.trunc() as i64,
                "measured": ceiling.measured,
            })
        })
    }

    /// The cell's need weighed against its machine's bound (`ScopeBound::weigh` — the one place in `rules`, which sizes the scope
    /// above the running cell by too, so the form cannot promise a fit the scout then refuses). The answer is a word of the four
    /// that rule names: `above` and `fits` are the facts, `machineUnsaid` and `needUnweighed` are the two absences each named by
    /// itself — never a zero drawn for what nobody measured, never silence (issue #203 step A3). The figures ride with the fact
    /// so the form can name them honestly: the bound is the report's own figure, GiB rounded to 0.1 there, and the sentence the
    /// page says with it says as much — the scout answers an `above` start with the same weighing and the same words at the
    /// request itself, before its port is leased (step A3b), and the form promises no refusal the machine would not keep.
    fn need_vs_bound(bound: &ScopeBound, need: Option<&MemoryNeed>) -> Value {
        // absent-ok: a cell whose need was never weighed is named before the machine is asked anything — no figure of a machine
        // answers that absence, and asking the machine's neighbours to weigh nothing is arithmetic for nobody.
        let Some(need) = need.filter(|need| !need.is_empty()) else {
            return json!({"said": NeedFit::NeedUnweighed.word()});
        };
        let fit = bound.weigh(need);
        let mib = |said: f64| said.trunc() as i64;
        match fit {
            NeedFit::Above { need_mib, room_mib, bound_mib } | NeedFit::Fits { need_mib, room_mib, bound_mib } => json!({
                "said": fit.word(),
                "needMiB": mib(need_mib),
                "roomMiB": mib(room_mib),
                "boundMiB": mib(bound_mib),
            }),
            // absent-ok: each absence answers in its word and figures none — a figure drawn for an absence is the very defect
            // this fact was written to stop.
            absent => json!({"said": absent.word()}),
        }
    }

    /// The bound this machine draws around one more of its cells, from what the controller already holds of it and nothing else:
    /// the memory in its report, the same report's word of what stands in it already, the promises of the cells kept on it, and
    /// the memory the planned cell's own running twin holds in it. The report is the controller's only word of a machine's
    /// memory — its GiB rounded to 0.1 there — and a figure the report does not say stays absent on the bound: the fact names
    /// that absence instead of drawing it as a number.
    fn bound(app: &App, host_id: &str, host: Option<&Value>, config: &BuildFields, cell: &PlannedCell) -> ScopeBound {
        // absent-ok: the form names a cell of no promise unweighed and draws no free room for it (issue #316).
        ScopeBound { coming_mib: None, ..Self::start_bound(app, host_id, host, config, cell) }
    }

    /// The same bound with the neighbours still on their way up counted, as the scout counts them at the start itself (`StartGate`, #753).
    fn start_bound(app: &App, host_id: &str, host: Option<&Value>, config: &BuildFields, cell: &PlannedCell) -> ScopeBound {
        // absent-ok: a machine that never reported what lives in it has no residents for the bound: `of_bound` lets such a machine
        // keep itself as the bound it had before, and `weigh` says `machineUnsaid` where a claim would be a guess.
        let residents_mib = host
            .and_then(|host| Coerce::float(host.get("cpu")?.get("ram")?.get("usedGb")?))
            .filter(|gib| *gib >= 0.0)
            .map(|gib| gib * 1024.0);
        // The planned cell on this machine, its twin in the report, read once for both figures that set it aside: it is no
        // neighbour of itself (step A1.1), and if the report says it runs, what its scope holds is its own footprint, not a resident.
        let twin = cell.id(app, host_id, config);
        let (promised_mib, coming_mib) = Self::neighbours_mib(app, host_id, host, &twin);
        ScopeBound {
            total_mib: Self::total_mib(host),
            residents_mib,
            promised_mib,
            own_scope_mib: Self::own_charge_mib(host, &twin),
            coming_mib: Some(coming_mib),
        }
    }

    /// What the planned cell itself holds of the machine's memory while a run of it stands: the machine's report of the
    /// planned cell's running node, the bytes its scope accounts there. A restart's form plans over a cell that has
    /// not let go yet — the scout takes that footprint off the residents at the start (`ScopeBound::own_scope_mib`, step
    /// A1.1), and the form reads the same fact off the same report, or the two would say one cell two numbers: the live read
    /// of the note of 2026-11-20 drew a bound of 2.4 GiB for a cell the scout starts, all 45.5 GiB of it bounded against
    /// itself. `None`: the report says no running node of that cell, or says it up without the memory figure — a first
    /// start, or a scout too old to report its scopes — which is an absence, not a zero: the bound keeps the report's
    /// residents whole, the narrow way towards a warning the start then answers by.
    fn own_charge_mib(host: Option<&Value>, twin: &Option<String>) -> Option<f64> {
        let twin = twin.as_deref()?;
        let charge_bytes = Coerce::list(host?.get("llamaNodes"))
            .iter()
            .filter(|node| Self::node_up(node))
            .filter(|node| ServerCells::node_cell(node).as_deref() == Some(twin))
            .find_map(|node| Coerce::float(node.get("memory")?.get("chargeBytes")?))?;
        (charge_bytes > 0.0).then_some(charge_bytes / Self::MIB)
    }

    /// What the other cells of this machine have promised of its memory — the promises the controller holds, which are the cells
    /// whose slot it keeps on this machine and whose machine's report says stand up or are still on their way up, save the
    /// planned cell: a cell is no neighbour of itself (step A1.1 — the scout's ledger refuses a restart without the
    /// restarting cell's own promise, and a bound narrowed by it would be the landmine of the note of 2026-11-20 drawn on the
    /// form). `twin`, read once in `bound`, is that cell's id (`PlannedCell`), set aside here and taken off the
    /// residents there. Every promise is the controller's own one rule, the figure the start sends, so what is weighed cannot
    /// drift from what was promised. A cell the report does not say is up holds no promise: a stopped cell keeps nothing
    /// resident and has promised nothing to stand in a new cell's way. All of it, and the part of the cells still on their way up, which the
    /// machine's figures do not hold yet (issue #316).
    fn neighbours_mib(app: &App, host_id: &str, host: Option<&Value>, twin: &Option<String>) -> (f64, f64) {
        let Some(host) = host else {
            // The machine said nothing of itself and the fact is its absence, named by `weigh`; no promise of nobody's answers it.
            return (0.0, 0.0);
        };
        let up: BTreeMap<String, bool> = Coerce::list(host.get("llamaNodes"))
            .iter()
            .filter(|node| Self::node_up(node))
            .filter_map(|node| Some((ServerCells::node_cell(node)?, Self::node_coming(node))))
            .collect();
        let machine = HostIds::canonical(host_id);
        let models_dir = app.models_dir().to_string_lossy().into_owned();
        let locations = ModelList::locations(app, false);
        let gpus = Coerce::list(host.get("gpus"));
        let cards = Some(gpus.as_slice());
        let slots = app.admin.change(|doc| Topology::of(doc).slots().clone());
        slots
            .iter()
            .filter(|(id, slot)| {
                twin.as_deref() != Some(id.as_str()) && HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == machine
            })
            .filter(|(_, slot)| slot.get("config").is_some_and(Value::is_object))
            .filter_map(|(id, slot)| up.get(id.as_str()).map(|is_coming| (*is_coming, slot)))
            .fold((0.0, 0.0), |(all, coming), (is_coming, slot)| {
                let saved = app.admin.read(|doc| crate::domain::engine_ids::EngineIds::slot_config(doc, &app.runners, slot));
                let located = ScoutCellConfig::new(Some(&json!(saved)), &models_dir).located("");
                let found = CellCommand::of(app).model_paths(&located, Some(&locations));
                let mib = Self::promised_mib(Self::promise(app, &saved, &found, Some(host), cards).as_ref());
                (all + mib, if is_coming { coming + mib } else { coming })
            })
    }

    /// The phases a machine's report gives a cell between the request and its first byte: it holds its promise through all of
    /// them, and the scout's ledger counts the same cells as neighbours by the same reading (issue #203: a cell still loading
    /// has its model on its way and its promise standing).
    const UP_PHASES: [&'static str; 3] = ["resolving", "downloading", "loading"];

    /// Whether this node of the machine's report says the cell stands up or is on its way up.
    fn node_up(node: &Value) -> bool {
        Coerce::truthy(node.get("running"))
            || node.get("phase").and_then(Value::as_str).is_some_and(|phase| Self::UP_PHASES.contains(&phase))
    }

    /// Whether a node that is up does not hold what it promised yet, by the scout's own reading (`CellTable::coming`): its files are still
    /// coming, or its run has not answered its health.
    fn node_coming(node: &Value) -> bool {
        node.get(MachineModels::LOADING) == Some(&Value::Bool(true))
            || node.get("phase").and_then(Value::as_str).is_some_and(|phase| Self::UP_PHASES.contains(&phase))
    }

    /// What the runner's own promise weighs, in MiB; `None` where the runner promises nothing.
    fn promised_mib(ram: Option<&Value>) -> f64 {
        // absent-ok: a promise with no figure in it weighs nothing: the need then carries the weights of a cell that keeps none.
        ram.and_then(|ram| Coerce::float(ram.get("reserveMiB")?)).filter(|mib| *mib > 0.0).unwrap_or(0.0)
    }

    /// The machine's memory in MiB, as its scout reported it in GiB; `None` where the report says nothing of it.
    fn total_mib(host: Option<&Value>) -> Option<f64> {
        Coerce::float(host?.get("cpu")?.get("ram")?.get("totalGb")?).filter(|gib| *gib > 0.0).map(|gib| gib * 1024.0)
    }

    /// Whether a start of the engine of `row` is weighed by Basalt's own rule (`BasaltPromise`): for `need`, and for the roles it
    /// weighs (`unheld_roles`).
    pub(super) fn basalt_weighs(row: &RunnerRow) -> bool {
        row.id == "basalt"
    }

    /// What this start will hold of its machine's memory while it works: the weights its runner promises, and the parts
    /// its engine holds beside them — weighed only by a rule that is that engine's own (issue #189 — the promise alone
    /// sized the scope of a cell that went on to hold 15 GiB more than it promised, and the kernel took the pages
    /// back). `spare_mib`: the RAM the machine can spare for this cell (`ScopeBound::spare_mib`), which an engine that
    /// sizes its own tiers from the free RAM at the start is weighed by (issue #203 step A2.1); `None` where the machine
    /// said nothing, and those parts stay absent. Sent in the start, so the scout sizes the scope by the figures the
    /// operator saw on the form.
    fn need(app: &App, config: &BuildFields, found: &FoundFiles, weights_mib: f64, spare_mib: Option<f64>) -> MemoryNeed {
        let header = Self::weight_header(app, found, None);
        let row = app.runners.for_config(config).row();
        let roles: RoleWords = BuildRoles::of(row, config).words();
        if Self::basalt_weighs(row) {
            // The runner's promise read again by its one rule (`BasaltPromise`): the dense side is the need's weights, the conversation
            // cache a part of its own (#618). A pack read with no promise now changed since the runner's reading: its promise stands.
            return match BasaltPromise::of(header.get("sections"), &roles) {
                Some(promise) => MemoryNeed::of_basalt(promise, &header, &roles, spare_mib),
                None => MemoryNeed::promised(weights_mib),
            };
        }
        // Linked forks also opt into the llama.cpp memory contract through cell.llama_config (#322).
        if row.llama_config {
            return MemoryNeed::of_llama(weights_mib, &header, &roles, &Self::draft(app, config, found));
        }
        // Both Strata packages carry the conversation cache, without the llama.cpp or Basalt sizing above.
        if row.weighs_conversation_cache() {
            return MemoryNeed::of_strata(weights_mib, &roles);
        }
        // Other engines keep their promise alone: no llama.cpp rule weighs their parts (#203).
        MemoryNeed::promised(weights_mib)
    }

    /// The bytes of a MiB, to weigh a file the library names in bytes.
    const MIB: f64 = 1024.0 * 1024.0;
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]
    use crate::domain::build_fields::BuildFields;

    use super::{CellRamPlan, PlannedCell};
    use crate::store::topology::Topology;
    use crate::tests::{HandClock, TestApp, TestFolder, gguf_of};
    use rules::RoleWords;
    use serde_json::{Value, json};
    use std::io::Write;

    /// #650 step 2: a build on values whose window no alias holds is weighed as a build on fields with an empty window field — the
    /// window the model was trained for — and the plan names the role it weighed so (`rolesUnheld`). Without values the plan names all unheld roles.
    #[test]
    fn a_role_no_alias_holds_is_weighed_as_an_empty_field_and_named() {
        let folder = TestFolder::new("ram-plan-unheld");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let whole = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        whole.set_len(48 * 1024 * 1024 * 1024).unwrap();
        let host = json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 64.0}}});
        app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), host));
        let fields =
            json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "PARALLEL": "1", "CACHE_RAM": "0"});
        let mut values = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"});
        // Every role the need reads is held but the window: held and unset is `null`, as the view travels (`RoleWords::json`).
        values[RoleWords::KEY] = json!({"parallel": "1", "cache-ram": "0", "kv-cache": null, "batch": null, "ubatch": null,
            "swa-full": null, "unified-cache": null, "all-experts-in-ram": null, "expert-layers-in-ram": null, "load-mode": null});
        let on_fields = form(&app, &fields, "h", &PlannedCell::Unnamed);
        let on_values = CellRamPlan::of(&app, &values, "h", &PlannedCell::Unnamed);
        assert_eq!(on_values["rolesUnheld"], json!(["context"]), "the plan names the role it weighed without a holder");
        let raw = CellRamPlan::of(&app, &fields, "h", &PlannedCell::Unnamed);
        assert!(raw["rolesUnheld"].as_array().unwrap().contains(&json!("parallel")), "a raw field supplies no role");
        assert_eq!(on_values["need"], on_fields["need"], "weighed all the same, as an empty field: {}", on_values["need"]);
        assert_eq!(on_values["ram"]["reserveMiB"], on_fields["ram"]["reserveMiB"]);
        assert_eq!(on_values["ceiling"], on_fields["ceiling"]);
    }

    /// The old form fixtures describe their roles by field. Give the plan an explicit view, as the editor does.
    pub(super) fn form(app: &crate::app::App, config: &Value, host: &str, cell: &PlannedCell) -> Value {
        let fields = rules::Coerce::fields(config);
        let row = app.runners.for_config(&BuildFields::of_map(fields.clone())).row();
        let view = crate::domain::aliases::BuildRoles::before(row, &BuildFields::of_map(fields.clone()));
        CellRamPlan::of(app, &Value::Object(view.into_map()), host, cell)
    }

    /// Issue #181 with step 3 of #183: the form asks the two questions a start answers — what the assembly will take of the machine's
    /// memory, and what ceiling its scope will then be held to. The Basalt cell of #183 ran for an evening above the ceiling of its own
    /// scope, twenty times slower, and its form had never said that ceiling existed. #189 is the same cell a year on: the ceiling had been
    /// sized by its weights, and the cache of its 262144-token window had nowhere to go.
    #[test]
    fn the_form_asks_what_a_machine_will_let_the_assembly_hold() {
        let folder = TestFolder::new("ram-plan-ceiling");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let whole = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        whole.set_len(48 * 1024 * 1024 * 1024).unwrap();
        let config = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM":"0"});
        let asked = |host: Value| {
            app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), host));
            form(&app, &config, "h", &PlannedCell::Unnamed)
        };
        // A 64 GiB machine with a card of 2 GiB of room: 46 GiB of weights come to memory, the soft ceiling goes above that,
        // and the hard one no lower than its own share of the machine. The file is zeros, so its cache and its buffers cannot be
        // weighed: the ceiling is the promise with the margin it has always carried, and says so.
        let said =
            asked(json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 64.0}}}));
        assert_eq!(said["ram"]["reserveMiB"], 47104, "what no card here can hold");
        assert_eq!(
            said["need"],
            json!({"weightsMiB": 47104, "kvMiB": null, "buffersMiB": null, "draftMiB": 0, "cacheMiB": 0, "totalMiB": null})
        );
        assert_eq!(
            said["ceiling"],
            json!({"highMiB": 49152, "maxMiB": 52428, "totalMiB": 65536, "highSaid": "rule", "raised": true,
                   "needMiB": 47104, "reserveMiB": 2048, "measured": false})
        );
        // The same cell on a roomier machine sits under its share: the ceiling is that share, and the need lifted nothing.
        let said =
            asked(json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 96.0}}}));
        assert_eq!(
            said["ceiling"],
            json!({"highMiB": 68812, "maxMiB": 78643, "totalMiB": 98304, "highSaid": "rule", "raised": false,
                   "needMiB": 47104, "reserveMiB": 2048, "measured": false})
        );
        // A machine whose report says nothing of its memory has no ceiling to promise, and a machine nobody named is not a machine.
        let said = asked(json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}]}));
        assert_eq!(said["ceiling"], Value::Null, "negative: the share of an unreported memory would be a guess");
        assert_eq!(form(&app, &config, "nope", &PlannedCell::Unnamed)["ceiling"], Value::Null, "negative: no such machine");
        // No machine named: the config's own reading, and no ceiling either — the machine is what says both what the cards hold and what memory allows.
        let said = form(&app, &config, "", &PlannedCell::Unnamed);
        assert_eq!(said["ram"], Value::Null, "negative: what stays off the cards is the machine's answer");
        assert_eq!(said["ceiling"], Value::Null);
    }

    /// Issue #192, the end-to-end shape of the field: the operator writes 46 into `MEMORY_CEILING_GB` and the form answers 46, not
    /// its own near miss. Red on `main`, where the field is read by nobody and the answer is the rule's figure with no word saying
    /// whose figure it is.
    #[test]
    fn the_ceiling_the_operator_named_stands_on_the_form() {
        let folder = TestFolder::new("ram-plan-named-ceiling");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let whole = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        whole.set_len(48 * 1024 * 1024 * 1024).unwrap();
        let asked = |ceiling: &str| {
            let config = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM":"0", "MEMORY_CEILING_GB": ceiling});
            app.admin.saving(|doc| {
                Topology::of(doc).hosts().insert(
                    "h".to_string(),
                    json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 64.0}}}),
                )
            });
            form(&app, &config, "h", &PlannedCell::Unnamed)
        };
        let said = asked("46")["ceiling"].clone();
        assert_eq!(said["highMiB"], 47_104, "46 GiB of theirs, not the rule's 48,0 GiB beside their model");
        assert_eq!(said["highSaid"], "operator", "and said as the author's own figure, which is what the page has to show");
        // The hard ceiling keeps the machine's own hard share, exactly where the rule would have held the cell, and the need is
        // still said beside the number: naming the soft ceiling hides nothing of what the cell will hold.
        assert_eq!(said["maxMiB"], 52_428, "the machine's hard share, above their number, unmoved by it");
        assert_eq!(said["needMiB"], 47_104);
        assert!(!said["raised"].as_bool().unwrap(), "negative: nothing was lifted — the figure is where they wrote it");
        // The same cell with the box left empty: the rule's own figure, and the page may say so.
        let said = asked("")["ceiling"].clone();
        assert_eq!(said["highSaid"], "rule", "negative: an empty box is no number of theirs");
        assert_eq!(said["highMiB"], 49_152, "and the rule's arithmetic stands back in its place");
    }

    /// Issue #203 step A3: the answer says whether the need stands under the bound of the machine the form plans on — by that
    /// machine's last report and the promises the controller holds beside it. Where it cannot say, it names which absence stands
    /// there in a word of its own, and a zero is never drawn for what nobody measured.
    #[test]
    fn the_answer_says_whether_the_need_fits_under_the_machines_bound() {
        let folder = TestFolder::new("ram-plan-bound");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let whole = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        whole.set_len(48 * 1024 * 1024 * 1024).unwrap();
        let config = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM":"0"});
        let asked = |record: Value| {
            app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), record));
            let id = super::ServerCells::of(&app).same_assembly("h", &BuildFields::of_value(&config), None, None).unwrap();
            form(&app, &config, "h", &PlannedCell::Draft(id))
        };
        let roomy = |nodes: Vec<Value>| {
            asked(
                json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 100.0, "usedGb": 40.0}}, "llamaNodes": nodes}),
            )
        };
        // 64 GiB whole, 56 of them said resident: the bound is 6 GiB and the 46.0 GiB promise with its 2 does not stand under it.
        // The answer carries both figures and its word, so the form can say which two numbers do not meet.
        let said = asked(
            json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 64.0, "usedGb": 56.0}}}),
        );
        assert_eq!(
            said["need"],
            json!({"weightsMiB": 47104, "kvMiB": null, "buffersMiB": null, "draftMiB": 0, "cacheMiB": 0, "totalMiB": null})
        );
        assert_eq!(
            said["needVsBound"],
            json!({"said": "above", "needMiB": 47104, "roomMiB": 2048, "boundMiB": 6144}),
            "the promise with the room a promise carries, past the bound the machine's report draws"
        );
        // The same cell on a machine that reports 40 of its 100 GiB held: the bound stands under the need, and the fit is a
        // fact the answer states — it is not only the warning that gets a word.
        assert_eq!(roomy(vec![])["needVsBound"], json!({"said": "fits", "needMiB": 47104, "roomMiB": 2048, "boundMiB": 59392}));
        // What the other cells of this machine have promised, the controller counts against the bound: these are the promises
        // it holds, and the machine's report says the one that made them stands up.
        app.admin.saving(|doc| {
            crate::tests::OwnerAliases::put(doc,&app.runners);
            Topology::of(doc).put_slot(
                "c22030",
                json!({"hostId": "h", "values":{"cpu-offload":"6","tensor-parallel":"2"}, "config": {"RUNNER": "vllm", "VLLM_MODEL": "x/y", "CPU_OFFLOAD_GB": "1", "TENSOR_PARALLEL": "1"}}),
            );
        });
        assert_eq!(
            roomy(vec![json!({"id": "c22030", "running": true})])["needVsBound"],
            json!({"said": "above", "needMiB": 47104, "roomMiB": 2048, "boundMiB": 47104}),
            "the neighbour's 12 GiB promise pulls the bound under the need"
        );
        // A cell the report does not say is up keeps no promise to stand in a new cell's way: stopped, it is neither resident
        // nor loading, and its slot alone does not narrow the bound.
        assert_eq!(roomy(vec![json!({"id": "c22030", "running": false})])["needVsBound"]["said"], "fits");
        // A cell is no neighbour of itself (step A1.1): the machine keeps a running cell of this very assembly — its slot's
        // saved config is the config asked of — and its promise is set aside, not counted twice against the restart.
        app.admin.saving(|doc| {
            Topology::of(doc).drop_slot("c22030");
            Topology::of(doc).put_slot("c22031", json!({"hostId": "h", "config": config.clone()}));
        });
        assert_eq!(
            roomy(vec![json!({"id": "c22031", "running": true})])["needVsBound"]["said"],
            "fits",
            "a running cell of this very assembly is no neighbour of its restart"
        );
        // And where the report says what that running cell's scope holds, its memory comes off the residents too — the same
        // fact the scout takes off at the start (step A1.1), read off the same report. The landmine of the note of 2026-11-20
        // drawn small: 64 GiB whole, 60 said resident, the cell's own scope holding 47.5. Without the report's word of the
        // restarting cell the bound is 2 GiB and the form would cry above where the scout of the machine starts the cell;
        // with the cell's charge off the residents the bound is 49.5 GiB and the form and the scout say one word.
        let mine = |memory: Value| {
            asked(
                json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 64.0, "usedGb": 60.0}}, "llamaNodes": [{"id": "c22031", "running": true, "memory": memory}]}),
            )
        };
        assert_eq!(
            mine(json!({"chargeBytes": 51_002_736_640_i64}))["needVsBound"],
            json!({"said": "fits", "needMiB": 47104, "roomMiB": 2048, "boundMiB": 50688}),
            "the restarting cell's own memory comes off the residents, the way the scout takes it off"
        );
        // The same machine's report without the scope figure — an older scout, a first start: the absence stays an absence, the
        // bound keeps the report's residents whole, and the form warns the narrow way where the start itself will say the last word.
        assert_eq!(
            mine(Value::Null)["needVsBound"],
            json!({"said": "above", "needMiB": 47104, "roomMiB": 2048, "boundMiB": 2048}),
            "negative: no figure drawn for a memory the report did not say — the bound narrows, and the word says it"
        );
        // A machine that says its whole memory but not who lives in it: the bound cannot be drawn, and the answer says why in
        // its word — `of_bound` may keep such a machine as its ceiling's bound, a claim of fit drawn from half a report would
        // be a guess drawn as a figure.
        let said =
            asked(json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 100.0}}}));
        assert_eq!(said["needVsBound"], json!({"said": "machineUnsaid"}));
        assert_eq!(
            said["ceiling"]["totalMiB"], 102_400,
            "negative: the share is still the machine's own rule — the absence is the bound's, and it is named"
        );
        // A machine that never spoke of its memory at all, and a machine the form never named: the same absence, the same word —
        // of a runner that keeps its whole model in memory, the need is weighed wherever it is asked, so only the machine is missing.
        let strata = json!({"RUNNER": "strata", "MODEL_FILE": "m/q.gguf"});
        let said = asked(json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}]}));
        assert_eq!(said["needVsBound"], json!({"said": "machineUnsaid"}));
        assert_eq!(form(&app, &strata, "", &PlannedCell::Unnamed)["needVsBound"]["said"], "machineUnsaid");
        assert_eq!(
            form(&app, &config, "nope", &PlannedCell::Unnamed)["needVsBound"]["said"],
            "needUnweighed",
            "a llama.cpp cell on a machine that answered nothing has no need either — what stays off its cards is the machine's answer; the need's absence is named first"
        );
        // A runner that weighs nothing of itself has no need to weigh against any bound — named apart from the machine's absence,
        // and named first where both absences stand at once.
        let said = form(&app, &json!({"RUNNER": "voice-clone"}), "h", &PlannedCell::Unnamed);
        assert_eq!(said["needVsBound"], json!({"said": "needUnweighed"}));
    }

    /// Issue #760: the room of a machine is counted of its builds alone. A machine's record of before may still say the trial of a version
    /// (`engineTrial`): the plan is the same with that word and without it, and a build that runs narrows the room by its promise, as before.
    #[test]
    fn the_word_of_a_trial_in_a_machine_s_record_takes_nothing_of_its_room() {
        let folder = TestFolder::new("ram-plan-old-trial");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap().set_len(48 * 1024 * 1024 * 1024).unwrap();
        app.admin.saving(|doc| {
            crate::tests::OwnerAliases::put(doc, &app.runners);
            Topology::of(doc).put_slot(
                "c22030",
                json!({"hostId": "h", "values": {"cpu-offload": "6", "tensor-parallel": "2"}, "config": {"RUNNER": "vllm", "VLLM_MODEL": "x/y"}}),
            );
        });
        let config = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM": "0"});
        let plan = |running: bool, trial: Option<Value>| {
            let mut record = json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}],
                "cpu": {"ram": {"totalGb": 100.0, "usedGb": 40.0}}, "llamaNodes": [{"id": "c22030", "running": running}]});
            if let Some(trial) = trial {
                record["engineTrial"] = trial;
            }
            app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), record));
            form(&app, &config, "h", &PlannedCell::Unnamed)
        };
        for (running, bound) in [(false, 59_392), (true, 47_104)] {
            let without = plan(running, None);
            assert_eq!(without["needVsBound"]["boundMiB"], bound, "a build that runs ({running}) takes the 12 GiB it promised");
            let tried = json!({"running": true, "tag": "vllm@0.30.0", "on": {"card": 0}});
            assert_eq!(plan(running, Some(tried)), without, "the word of a trial, a build running: {running}");
        }
    }

    /// The Basalt cell of issue #376 as its machine reported it on 2026-12-01: the cell held 44 GiB in its scope, and its machine's
    /// report said 7.8 of 62.6 GiB stood free. A case, not a source.
    struct LiveBasalt;

    impl LiveBasalt {
        const CELL: &'static str = "cbb38981c";

        /// The live pack's table, as the Basalt test above reads it, laid down under `app`'s models. The live metadata entry is
        /// 8.2 MiB and this one is a few hundred bytes, so the dense section carries those 8.2 MiB: the dense side is the live
        /// cell's 2114 MiB promise.
        fn pack(app: &crate::app::App) {
            std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
            let kv = json!({"general.architecture": "qwen4exp",
                "qwen4exp.block_count": 48, "qwen4exp.context_length": 262144, "qwen4exp.embedding_length": 2560,
                "qwen4exp.attention.head_count_kv": 2, "qwen4exp.attention.key_length": 256,
                "qwen4exp.attention.value_length": 256, "qwen4exp.full_attention_interval": 4, "qwen4exp.expert_count": 512});
            crate::tests::basalt_pack_at(
                &app.models_dir().join("m/pack.basalt"),
                &kv,
                &[
                    ("dense", 1_485_688_320 + 8_598_323),
                    ("dense.index", 93_449),
                    ("experts", 50_292_326_400),
                    ("experts.layout", 1_449),
                    ("gguf", 58_924_268_544),
                    ("mtp/dense", 116_099_072),
                    ("mtp/experts", 707_788_800),
                    ("mtp/draft_vocab", 425_196),
                    ("vision/mmproj", 907_543_008),
                    ("vision/text_vocab", 10_946_560),
                    ("hc8", 712_920_832),
                    ("tokenizer/merged", 9_500_000),
                ],
            );
        }

        /// The cell's saved config, `edits` written over it.
        fn config(edits: Value) -> Value {
            let mut config = json!({"RUNNER": "basalt", "MODEL_FILE": "m/pack.basalt", "CTX_SIZE": "262144", "PARALLEL": "1"});
            for (field, value) in edits.as_object().into_iter().flatten() {
                config[field] = value.clone();
            }
            config
        }

        /// The machine's report, `used_gib` of its 62.6 GiB held, the cell running in a scope that holds 44 GiB of them.
        fn report(used_gib: f64) -> Value {
            json!({"name": "box", "cpu": {"ram": {"totalGb": 62.6, "usedGb": used_gib}}, "modelCache": {"work": {"chosen": true}},
                   "llamaNodes": [{"id": Self::CELL, "running": true, "memory": {"chargeBytes": 45_056_i64 * 1024 * 1024}}]})
        }
    }

    #[test]
    fn basalt_move_counts_no_release_on_another_card_only_with_a_measured_owner() {
        let folder = TestFolder::new("basalt-move");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        LiveBasalt::pack(&app);
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let ask = json!({"hostId":"box","cellId":LiveBasalt::CELL,"train":true,
            "values":{"context":"262144","parallel":"1","experts-in-ram-gib":"30","cache-ram":"3072"},
            "config":LiveBasalt::config(json!({"ENV":"CUDA_VISIBLE_DEVICES=1"})),
            "placement":{"kind":"model","cards":[0]}});
        let mut record = LiveBasalt::report(54.8);
        record["gpus"] = json!([{"index":0,"uuid":"A","name":"RTX 5090","memoryFreeMiB":142,"memoryUsedMiB":32062,"memoryTotalMiB":32607},
            {"index":1,"uuid":"B","name":"RTX 5090","memoryFreeMiB":142,"memoryUsedMiB":32062,"memoryTotalMiB":32607}]);
        record["llamaNodes"][0]["pid"] = json!(21);
        record["llamaNodes"][0]["pids"] = json!([21, 21]);
        record["computeApps"] = json!([{"pid":99,"gpuUuid":"A","usedMiB":29500},
            {"pid":21,"gpuUuid":"B","usedMiB":2400},{"pid":21,"gpuUuid":"B","usedMiB":2400}]);
        let preview = |report: &Value| {
            app.admin.saving(|doc| {
                Topology::of(doc).hosts().insert("box".into(), crate::tests::PinsHeld::in_record(&app.runners, report.clone()))
            });
            let answer =
                super::train::Train::prepare(&app, &ask, "box").unwrap().preview("box", &PlannedCell::asked(&ask)).unwrap();
            answer["train"]["memory"]["cards"].clone()
        };
        let moved = preview(&record);
        assert_eq!(moved[0]["releaseMiB"], 0.);
        assert_eq!(moved[1]["releaseMiB"], 2400.);
        assert_eq!(moved[0]["freeMiB"], 142.);
        let lower = moved[0]["lowerBytes"].as_f64().unwrap();
        assert_eq!(moved[0]["shortGiB"], (lower / CellRamPlan::MIB - 142.) / 1024.);
        let mut both = record.clone();
        both["computeApps"][2] = json!({"pid":21,"gpuUuid":"A","usedMiB":100});
        assert_eq!(preview(&both)[0]["releaseMiB"], 100.);
        for bad in [
            json!({"pid":21,"gpuUuid":"X","usedMiB":17}),
            json!({"pid":21,"gpuUuid":"A","usedMiB":0}),
            json!({"pid":21,"gpuUuid":"B","usedMiB":42}),
            json!({"pid":21,"usedMiB":42}),
        ] {
            let mut incomplete = record.clone();
            incomplete["computeApps"][2] = bad;
            assert_eq!(preview(&incomplete)[0]["releaseMiB"], Value::Null);
        }
        let mut twin = record.clone();
        twin["llamaNodes"].as_array_mut().unwrap().push(json!({"id":LiveBasalt::CELL,"running":true,"pid":22}));
        assert_eq!(preview(&twin)[0]["releaseMiB"], Value::Null);
        twin["llamaNodes"][1] = json!({"id":"c22101","running":true,"pid":21});
        assert_eq!(preview(&twin)[0]["releaseMiB"], Value::Null);
        let mut twin = record.clone();
        twin["gpus"][0]["uuid"] = json!("B");
        assert_eq!(preview(&twin)[0]["releaseMiB"], Value::Null);
        let mut twin = record.clone();
        twin["gpus"][1]["memoryUsedMiB"] = json!(2399);
        assert_eq!(preview(&twin)[0]["releaseMiB"], Value::Null);
        record["computeApps"] = json!([{"pid":99,"gpuUuid":"A","usedMiB":29500}]);
        assert_eq!(preview(&record)[0]["releaseMiB"], Value::Null);
    }

    /// Issue #376: an edited setting of a running cell does not make the cell its own neighbour. The form of the live cell asked of
    /// the same cell with one setting changed — the window, then the experts' budget. An edited setting makes another assembly,
    /// never another cell: the form names the cell (`cellId`), and the plan sets the cell's running copy aside by that id — its
    /// promise out of the neighbours', its footprint off the residents — as the scout of the machine does at a restart. Red on
    /// `main`, where nobody reads the `cellId` and the cell is looked for by its assembly, which the edit changed: the bound fell
    /// from 50995 to 3825 MiB, and to 3927 a report later, and the form said "above" of a cell its machine would start.
    #[test]
    fn an_edited_setting_does_not_make_a_running_cell_its_own_neighbour() {
        use crate::routes::AllRoutes;
        use crate::web::server::ServedOnce;
        let folder = TestFolder::new("ram-plan-own-cell");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let routes = AllRoutes::table().unwrap();
        app.auth.create_user("owner", "a-long-password", "admin", 1).unwrap();
        let account = app.auth.verify_login("owner", "a-long-password", "127.0.0.1", app.now()).unwrap();
        let session = app.auth.open_session(&account, "127.0.0.1", "test", app.now_whole()).unwrap();
        LiveBasalt::pack(&app);
        let reported = |used_gib: f64| {
            app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), LiveBasalt::report(used_gib)))
        };
        app.admin.saving(|doc| {
            Topology::of(doc).put_slot(LiveBasalt::CELL, json!({"hostId": "h", "config": LiveBasalt::config(json!({}))}))
        });
        reported(54.8);
        // The form's question as the board asks it: the whole server, the session and the route.
        let asked = |edits: Value, cell: Option<&str>| {
            let mut body = json!({"config": LiveBasalt::config(edits), "hostId": "h"});
            if let Some(cell) = cell {
                body["cellId"] = json!(cell);
            }
            let body = body.to_string();
            let raw = format!(
                "POST /api/cell-ram-plan HTTP/1.1\r\nHost: board\r\nCookie: caravan_session={session}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let answer = ServedOnce::answer(&app, &routes, &raw).unwrap();
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
            let said: Value = serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap();
            let fit = &said["needVsBound"];
            (fit["said"].as_str().unwrap_or_default().to_string(), fit["boundMiB"].as_i64())
        };
        let cell = Some(LiveBasalt::CELL);
        // The cell's own config, unedited: found by its assembly as before, and the bound is the live one.
        assert_eq!(asked(json!({}), None), ("fits".to_string(), Some(50995)));
        // The window edited, the cell named: the running copy is the cell itself, and the bound stays the machine's.
        assert_eq!(
            asked(json!({"CTX_SIZE": "131072"}), cell),
            ("fits".to_string(), Some(50995)),
            "an edited window is the same cell: its promise is no neighbour's, its 44 GiB come off the residents"
        );
        // The experts' budget edited a report later, 0.1 GiB more of the machine free: the same cell, the bound moved with the report.
        reported(54.7);
        assert_eq!(
            asked(json!({"BASALT_RESIDENT_GIB": "30"}), cell),
            ("fits".to_string(), Some(51097)),
            "an edited budget is the same cell too"
        );
        // A form that names no cell — a new cell's, with the same model and another setting — plans another cell beside the running
        // one: that one is its neighbour, by its promise and by what it holds. These are the live answers of the defect.
        assert_eq!(
            asked(json!({"BASALT_RESIDENT_GIB": "30"}), None),
            ("above".to_string(), Some(3927)),
            "negative: a cell nobody named is not the running one"
        );
        reported(54.8);
        assert_eq!(
            asked(json!({"CTX_SIZE": "131072"}), None),
            ("above".to_string(), Some(3825)),
            "negative: the same for the edited window"
        );
    }

    /// Issue #376, the start's half: a start names its cell, and the plan it carries sets that cell aside by its id, as the form
    /// does — not by its assembly, which a copy kept beside it shares (issue #110: a copy saved before a start ran the saved one).
    /// The restart of the live cell with such a copy kept under an id read before its own: found by its assembly, the restarting
    /// cell was its own neighbour, the spare the engine's experts are sized by shrank to 5.7 GiB, and Basalt was told none.
    #[test]
    fn a_start_sets_its_own_cell_aside_by_its_id() {
        let folder = TestFolder::new("ram-plan-start-own-cell");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        LiveBasalt::pack(&app);
        app.admin.saving(|doc| {
            let saved = json!({"hostId": "h", "config": LiveBasalt::config(json!({}))});
            Topology::of(doc).put_slot("c0a0a0a0a", saved.clone());
            Topology::of(doc).put_slot(LiveBasalt::CELL, saved);
            // The machine holds Basalt as its package installs it: a start runs only on a version of it (#424).
            let record = crate::tests::PinsHeld::in_record(&app.runners, LiveBasalt::report(54.8));
            Topology::of(doc).hosts().insert("h".to_string(), record);
        });
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let start = crate::fleet::start::ScoutStart::of(&app);
        let told = |cell: &str| {
            let body = json!({"values":{"context":"262144","parallel":"1"}, "hostId": "h", "cellId": cell, "modelPath": "m/pack.basalt", "config": LiveBasalt::config(json!({}))});
            start.payload(&body).unwrap()["env"]["CARAVAN_RESIDENT_EXPERTS_MIB"].as_str().map(str::to_string)
        };
        assert_eq!(
            told(LiveBasalt::CELL).as_deref(),
            Some("37310"),
            "the restart is told the experts the machine's spare holds beside the cell's own 44 GiB"
        );
        // The copy started instead, beside the running cell: that one is its neighbour, and the copy is told no experts at all.
        assert_eq!(told("c0a0a0a0a"), None, "negative: a copy of the assembly is another cell");
    }

    /// Issue #618: the live assembly of the GPU machine with its 30 GiB of experts (the owner's figure, #328), given the 6 GiB of
    /// conversation cache the owner chose for it (`CACHE_RAM` 6144). The engine fills the cache as it parks conversations, up to the
    /// budget: the promise keeps it from the neighbours, the need says it as a part of its own, and the sum the ceiling is sized by
    /// grows by it. The weights stay the weights, and the experts the start tells the engine stay the budget.
    #[test]
    fn a_conversation_cache_grows_the_promise_the_need_and_the_ceiling_of_the_live_assembly() {
        let folder = TestFolder::new("ram-plan-conversation-cache");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        LiveBasalt::pack(&app);
        let edits = |cache: &str| json!({"BASALT_RESIDENT_GIB": "30", "CACHE_RAM": cache});
        app.admin.saving(|doc| {
            Topology::of(doc).put_slot(LiveBasalt::CELL, json!({"hostId": "h", "config": LiveBasalt::config(edits(""))}));
            let record = crate::tests::PinsHeld::in_record(&app.runners, LiveBasalt::report(54.8));
            Topology::of(doc).hosts().insert("h".to_string(), record);
        });
        let asked =
            |cache: &str| form(&app, &LiveBasalt::config(edits(cache)), "h", &PlannedCell::Named(LiveBasalt::CELL.to_string()));
        let (before, after) = (asked(""), asked("6144"));
        assert_eq!(asked("0"), before, "a budget of nought is no cache: the plan of before");
        assert_eq!(before["ram"]["reserveMiB"], 2114, "the dense side alone, as before");
        assert_eq!(after["ram"]["reserveMiB"], 2114 + 6144, "the dense side and the whole budget");
        assert_eq!(before["need"]["cacheMiB"], 0, "no cache asked: a known nought, not an absence");
        assert_eq!(after["need"]["cacheMiB"], 6144, "the cache is a part of the need, said apart");
        // The dense side 2114, the experts' 30 720, the window's tail 6144, the buffers 1331.2 and the MTP draft 786.1.
        assert_eq!(before["need"]["totalMiB"], 41095);
        assert_eq!(after["need"]["totalMiB"], 41095 + 6144, "the sum grows by the budget");
        assert_eq!(after["need"]["weightsMiB"], before["need"]["weightsMiB"], "the cache is no weight");
        // The machine's 62.6 GiB: its plain soft share 44 871 MiB stood over the need and its GiB of room, and the need with the cache
        // lifts the soft ceiling over the share — to itself and its GiB. The hard ceiling stays the plain 80 %, over both.
        assert_eq!(before["ceiling"]["raised"], false);
        assert_eq!(before["ceiling"]["highMiB"], 44871);
        assert_eq!(after["ceiling"]["raised"], true, "the cache lifts the ceiling over the machine's plain share");
        assert_eq!(after["ceiling"]["highMiB"], 41095 + 6144 + 1024);
        assert_eq!(after["ceiling"]["needMiB"], 41095 + 6144);
        assert_eq!(after["ceiling"]["maxMiB"], before["ceiling"]["maxMiB"]);
        assert_eq!(after["needVsBound"]["said"], "fits", "the restart of the live cell stands under its machine's bound");
        // The start carries the same promise and need to the scout, and tells the engine the budget, not the budget less the cache.
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let start = crate::fleet::start::ScoutStart::of(&app);
        let started = |cache: &str| {
            let body = json!({"values":{"context":"262144","parallel":"1","experts-in-ram-gib":"30","cache-ram":cache}, "hostId": "h", "cellId": LiveBasalt::CELL, "modelPath": "m/pack.basalt",
                              "config": LiveBasalt::config(edits(cache))});
            start.payload(&body).unwrap()
        };
        let payload = started("6144");
        assert_eq!(payload["ram"]["reserveMiB"], 2114 + 6144);
        assert_eq!(payload["ram"]["need"]["cacheMiB"], 6144);
        assert_eq!(payload["env"]["CARAVAN_RESIDENT_EXPERTS_MIB"], "30720", "the cache is no expert");
        assert_eq!(started("")["env"]["CARAVAN_RESIDENT_EXPERTS_MIB"], "30720");
    }

    /// Issue #189: the weights are one part of what a running cell holds. Where the model's own header speaks — of its layers, its
    /// heads, the window it was trained for — the need weighs the cache of the window the cell asks for and the buffers of its
    /// batches, and the ceiling is sized by the sum with the smaller room a measurement is safe under.
    #[test]
    fn the_ceiling_is_sized_by_what_the_model_will_hold_beyond_its_weights() {
        let folder = TestFolder::new("ram-plan-need");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        // A dense 70B-like header over a 48 GiB file: 80 blocks of 8 key-value heads of 128, trained for 128 thousand tokens.
        let header = gguf_of(&[
            ("general.architecture", json!("llama")),
            ("llama.block_count", json!(80)),
            ("llama.embedding_length", json!(8192)),
            ("llama.context_length", json!(131072)),
            ("llama.attention.head_count", json!(64)),
            ("llama.attention.head_count_kv", json!(8)),
            ("llama.attention.key_length", json!(128)),
            ("llama.attention.value_length", json!(128)),
        ]);
        let mut file = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        file.write_all(&header).unwrap();
        file.set_len(48 * 1024 * 1024 * 1024).unwrap();
        app.admin.saving(|doc| {
            Topology::of(doc).hosts().insert(
                "h".to_string(),
                json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 2048}], "cpu": {"ram": {"totalGb": 64.0}}}),
            );
        });
        let asked = |config: Value| form(&app, &config, "h", &PlannedCell::Unnamed);
        // The cell as the rule had it: the batches are left to the engine, so its buffers cannot be weighed, and a need with a part
        // unwweighed is no sum — the promise and the old margin, which is what let a 15 GiB cache through.
        let plain = asked(json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM":"0"}));
        assert_eq!(plain["need"]["kvMiB"], 40960, "the window the model was trained for, its cell asking none of its own");
        assert_eq!(plain["need"]["buffersMiB"], Value::Null, "the batches left to the engine: nothing to size the buffers by");
        assert_eq!(plain["need"]["totalMiB"], Value::Null, "and a need with a part unwweighed says no sum");
        assert_eq!(plain["ceiling"]["measured"], false);
        // The same weights, the same machine, and the cell asks for what the Basalt cell of the issue asked for: a 32768-token
        // window and batches of 2048. The cache is 10 GiB of it, the buffers 1.7, and both are figures the operator sees.
        let wide = asked(json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM":"0",
                                "CTX_SIZE": "32768", "BATCH_SIZE": "2048", "UBATCH_SIZE": "512"}));
        assert_eq!(
            wide["need"],
            json!({"weightsMiB": 47104, "kvMiB": 10240, "buffersMiB": 1728, "draftMiB": 0, "cacheMiB": 0, "totalMiB": 59072}),
            "the parts the chips of the form are drawn from, and their sum"
        );
        let ceiling = &wide["ceiling"];
        assert_eq!(ceiling["needMiB"], 59072, "the ceiling is sized by the sum, not by the weights");
        assert_eq!(ceiling["reserveMiB"], 1024, "and left the small room a measurement is safe under");
        assert_eq!(ceiling["measured"], true);
        assert_eq!(ceiling["highMiB"], 60096, "the soft ceiling stands a GiB over what the cell will hold");
        assert_eq!(ceiling["raised"], true);
        assert!(
            plain["ceiling"]["highMiB"].as_i64().is_some_and(|old| old < 59072),
            "defect-history (#189): the old ceiling of {} stood under what the cell went on to hold",
            plain["ceiling"]["highMiB"]
        );
    }

    /// Issue #363: llama.cpp's arithmetic weighs the runners whose package says their cell's config is llama.cpp's (`cell.llama_config`),
    /// read off the registry's row — not a list of ids the program kept beside the packages. PrismML's fork is one such runner, Strata
    /// is none: its cache is its own engine's, and no `llama.cpp` rule speaks of it.
    #[test]
    fn the_llama_arithmetic_weighs_the_runners_whose_package_says_a_llama_config() {
        let folder = TestFolder::new("ram-plan-llama-config");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let header = gguf_of(&[
            ("general.architecture", json!("llama")),
            ("llama.block_count", json!(80)),
            ("llama.embedding_length", json!(8192)),
            ("llama.context_length", json!(131072)),
            ("llama.attention.head_count", json!(64)),
            ("llama.attention.head_count_kv", json!(8)),
            ("llama.attention.key_length", json!(128)),
            ("llama.attention.value_length", json!(128)),
        ]);
        let mut file = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        file.write_all(&header).unwrap();
        file.set_len(48 * 1024 * 1024 * 1024).unwrap();
        let config = |runner: &str| {
            let mut config = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "CACHE_RAM":"0"});
            if !runner.is_empty() {
                config["RUNNER"] = json!(runner);
            }
            config.as_object().cloned().unwrap()
        };
        for runner in ["", "llama-server", "prism"] {
            for (field, cache) in [("", json!(8192)), ("0", json!(0)), ("-1", Value::Null), ("6144", json!(6144))] {
                let mut fields = config(runner);
                fields.insert("CACHE_RAM".into(), json!(field));
                fields.insert("N_GPU_LAYERS".into(), json!("0"));
                let plan = form(&app, &Value::Object(fields), "", &PlannedCell::Unnamed);
                assert_eq!(plan["need"]["cacheMiB"], cache, "{runner}: {field}");
                assert_eq!(plan["need"]["kvMiB"], 40960);
                assert_eq!(plan["cacheUnlimited"] == true, field == "-1");
            }
            assert!(
                app.runners.for_config(&BuildFields::of_map(config(runner))).row().llama_config,
                "{runner:?}: the package says so"
            );
            assert_eq!(
                CellRamPlan::kv_cache_mib(&app, &BuildFields::of_map(config(runner))),
                Some(40960.0),
                "{runner:?}: llama.cpp's cache of the trained window"
            );
        }
        assert!(!app.runners.for_config(&BuildFields::of_map(config("strata"))).row().llama_config);
        assert_eq!(
            CellRamPlan::kv_cache_mib(&app, &BuildFields::of_map(config("strata"))),
            None,
            "negative: no llama.cpp rule speaks of Strata's cache"
        );
    }

    /// Issue #203 steps A2 and A2.1: a Basalt cell's need comes out of the pack's own section table and the engine's
    /// placement rule — the dense side, the experts the engine keeps in RAM over the machine's spare, the KV tail of the
    /// asked window, the serve buffers of the engine's version, and the MTP draft the pack carries — not from the file
    /// name, the quant, or the engine's printed appetite. The figures are the live pack of the issue
    /// (`Qwen3.8-FN-UD-IQ3_XXS-q8ple.basalt`, its table read on 2026-11-20): a case, not a source. The machine here reports
    /// 64 GiB whole and 8 held: the spare is 57 344 MiB, and the resident copy is what stands above the launcher's reserve
    /// and the file cache's least floor after the dense side, the tail and the buffers. A machine that said nothing of its
    /// residents leaves the experts absent and the need unmeasured — the promise's room, as before this step.
    #[test]
    fn a_basalt_need_is_weighed_by_the_pack_table_and_the_placement_rule() {
        let folder = TestFolder::new("ram-plan-basalt");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let kv = json!({"general.architecture": "qwen4exp",
            "qwen4exp.block_count": 48, "qwen4exp.context_length": 262144, "qwen4exp.embedding_length": 2560,
            "qwen4exp.attention.head_count_kv": 2, "qwen4exp.attention.key_length": 256, "qwen4exp.attention.value_length": 256,
            "qwen4exp.full_attention_interval": 4, "qwen4exp.expert_count": 512});
        crate::tests::basalt_pack_at(
            &app.models_dir().join("m/pack.basalt"),
            &kv,
            &[
                ("dense", 1_485_688_320),
                ("dense.index", 93_449),
                ("experts", 50_292_326_400),
                ("experts.layout", 1_449),
                ("gguf", 58_924_268_544),
                ("mtp/dense", 116_099_072),
                ("mtp/experts", 707_788_800),
                ("mtp/draft_vocab", 425_196),
                ("vision/mmproj", 907_543_008),
                ("vision/text_vocab", 10_946_560),
                ("hc8", 712_920_832),
                ("tokenizer/merged", 9_500_000),
            ],
        );
        let asked = |ram: Value| {
            app.admin
                .saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), json!({"name": "box", "cpu": {"ram": ram}})));
            form(
                &app,
                &json!({"RUNNER": "basalt", "MODEL_FILE": "m/pack.basalt", "CTX_SIZE": "262144", "PARALLEL": "1"}),
                "h",
                &PlannedCell::Unnamed,
            )
        };
        let said = asked(json!({"totalGb": 64.0, "usedGb": 8.0}));
        assert_eq!(said["runner"], "basalt");
        // The test pack's `meta` entry carries its metadata and says its own length; the dense side is weighed
        // from what this pack's table states — on the pack of the live cell that entry is 8.2 MiB, not a few hundred bytes of JSON.
        let meta_bytes = serde_json::to_vec(&json!({"gguf_kv": kv})).unwrap().len() as u64;
        let dense_mib =
            ((1_485_688_320 + 93_449 + 1_449 + 712_920_832 + 9_500_000 + meta_bytes) as f64 / (1024. * 1024.)).trunc() as i64;
        assert_eq!(
            said["ram"]["reserveMiB"], dense_mib,
            "the promise stays the dense side — the experts are the need's, not the ledger's"
        );
        // The spare: 65 536 − 8192 = 57 344 MiB; the copy: the spare less the launcher's 2048 reserve, the file cache's
        // least 4096 floor, the dense side, the 6144 tail and the 1331.2 buffers — under the pack's 47 962 MiB of experts.
        let experts = 57_344. - 2048. - 4096. - dense_mib as f64 - 6144. - 1331.2;
        let draft = (116_099_072 + 707_788_800 + 425_196) as f64 / (1024. * 1024.);
        let weights = (dense_mib as f64 + experts).trunc() as i64;
        let total = (dense_mib as f64 + experts + 6144. + 1331.2 + draft).trunc() as i64;
        assert_eq!(
            said["need"],
            json!({"weightsMiB": weights, "kvMiB": 6144, "buffersMiB": 1331, "draftMiB": 786, "cacheMiB": 0, "totalMiB": total}),
            "the dense side and the resident experts inside the weights, the tail, the buffers, the MTP draft — and their sum"
        );
        let ceiling = &said["ceiling"];
        assert_eq!(ceiling["measured"], true, "every part is weighed: the ceiling is sized by the sum");
        assert_eq!(ceiling["reserveMiB"], 1024, "the small room a measured need is safe under");
        assert_eq!(ceiling["needMiB"], total);
        assert_eq!(ceiling["raised"], true, "the sum lifts the ceiling over the machine's plain share");
        assert_eq!(said["needVsBound"]["said"], "fits", "the need and its room stand under the bound of this machine");
        // A machine that reported its memory but not who lives in it: the spare is unknown, the experts stay absent,
        // and the need says no sum — the promise and the room it has always carried, never a sum without the experts.
        let silent = asked(json!({"totalGb": 64.0}));
        assert_eq!(
            silent["need"],
            json!({"weightsMiB": dense_mib, "kvMiB": 6144, "buffersMiB": 1331, "draftMiB": 786, "cacheMiB": 0, "totalMiB": null}),
            "the experts absent, the parts that were weighed still said"
        );
        assert_eq!(silent["ceiling"]["measured"], false);
        assert_eq!(silent["ceiling"]["reserveMiB"], 2048, "the room for what nobody weighed");
        assert_eq!(silent["ceiling"]["raised"], false);
        std::fs::write(app.models_dir().join("m/junk.basalt"), b"not a BASALTMF pack at all").unwrap();
        let junk = form(
            &app,
            &json!({"RUNNER": "basalt", "MODEL_FILE": "m/junk.basalt", "CTX_SIZE": "262144"}),
            "h",
            &PlannedCell::Unnamed,
        );
        assert_eq!(junk["ram"], Value::Null, "negative: a pack whose table was never read promises nothing");
        assert_eq!(junk["need"], Value::Null, "and no need is drawn for it either — absence, not a figure");
    }

    /// Issue #203: a runner outside the `llama.cpp` rule keeps its parts absent. A Strata engine does not serve its
    /// GGUF through `llama.cpp`, a vLLM's safetensors carry no header a cache formula could read, and Strata always
    /// loads its MTP draft — so a `draftMiB` of 0 was a nought drawn where nothing had weighed the part (the frozen
    /// answers of these very cells said the same nought until this step).
    #[test]
    fn a_runner_outside_the_llama_rule_names_its_parts_absent_and_not_nought() {
        let folder = TestFolder::new("ram-plan-unweighed");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        let mut part = std::fs::File::create(app.models_dir().join("m/Model-Q8_0.gguf")).unwrap();
        part.write_all(&gguf_of(&[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48))])).unwrap();
        part.set_len(1 << 20).unwrap();
        let strata = form(
            &app,
            &json!({"RUNNER": "strata", "MODEL_FILE": "m/Model-Q8_0.gguf", "CTX_SIZE": "262144"}),
            "",
            &PlannedCell::Unnamed,
        );
        assert!(strata["ram"].is_object(), "Strata's promise stands as it was");
        assert_eq!(
            strata["need"],
            json!({"weightsMiB": 1025, "kvMiB": null, "buffersMiB": null, "draftMiB": null, "cacheMiB": 8192, "totalMiB": null}),
            "a GGUF header the engine does not serve through llama.cpp is not that engine's window; its MTP draft is no nought"
        );
        let vllm = form(
            &app,
            &json!({"RUNNER": "vllm", "VLLM_MODEL": "x/y", "CPU_OFFLOAD_GB": "2", "TENSOR_PARALLEL": "2"}),
            "",
            &PlannedCell::Unnamed,
        );
        assert_eq!(vllm["ram"]["reserveMiB"], 4096, "vLLM's promise stands as it was");
        assert_eq!(vllm["need"]["draftMiB"], Value::Null, "and so its parts: null, and the ceiling keeps the room for them");
        assert_eq!(vllm["need"]["totalMiB"], Value::Null);
    }

    const GIB: u64 = 1024 * 1024 * 1024;

    /// A model in two parts in the controller's models: the first `first` GiB with its header and its experts, the second `second`
    /// GiB — for the GPU machine's Qwen4 (`qwen4exp`, 20.5 + 11.5 GB, #501) the table of n-grams, one tensor alone in its own part, which is
    /// the part a rule that reads only the first never saw.
    pub(super) fn two_parts(app: &crate::app::App, arch: &str, first: u64, second: u64, table: bool) {
        let folder = app.models_dir().join(arch);
        let head = [
            ("general.architecture", json!(arch)),
            (&*format!("{arch}.block_count"), json!(40)),
            (&*format!("{arch}.expert_count"), json!(128)),
        ];
        crate::tests::gguf_file(
            &folder.join("Q-00001-of-00002.gguf"),
            &head,
            &[("token_embd.weight", 0), ("blk.0.ffn_up_exps.weight", GIB), ("output.weight", (first - 1) * GIB)],
            first * GIB,
        );
        let second_name = if table { "per_layer_token_embd.weight" } else { "blk.39.ffn_down_exps.weight" };
        crate::tests::gguf_file(&folder.join("Q-00002-of-00002.gguf"), &[], &[(second_name, 0)], second * GIB);
    }

    pub(super) fn on(app: &crate::app::App, host: Value, config: &Value) -> Value {
        app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), host));
        form(app, config, "h", &PlannedCell::Unnamed)
    }

    /// A part's facts — what it is, its file, its size, where it lies —, without where a drop may lay it and where the caravan advises it
    /// (`part_places`, #504, pinned by its own tests).
    fn facts(part: &Value) -> Value {
        let mut part = part.clone();
        if let Some(fields) = part.as_object_mut() {
            fields.remove("places");
            fields.remove("recommend");
        }
        part
    }

    /// The facts of every part of a plan's answer.
    fn facts_of(parts: &Value) -> Value {
        Value::Array(parts.as_array().unwrap().iter().map(facts).collect())
    }

    /// The defect this issue found on its way (#502, the analysis of #501): the weight of a model in parts was the weight of its first
    /// part — `FoundFiles::sizes` takes one file a field, and the header the rule reads is the first part's — so a model of 20 + 12
    /// GiB at `-ngl 0` promised 20 GiB of the machine's memory and loaded 32. Its start fitted on a machine with room for 20, and the
    /// kernel found the other 12. Every part is weighed now, and the start that does not fit is refused in words before it runs.
    #[test]
    fn a_model_in_parts_weighs_all_of_its_parts_and_one_that_does_not_fit_is_refused_in_words() {
        let folder = TestFolder::new("ram-plan-parts");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        two_parts(&app, "llama", 20, 12, false);
        let config = json!({"MODEL_FILE": "llama/Q-00001-of-00002.gguf", "N_GPU_LAYERS": "0", "CACHE_RAM": "0"});
        // 64 GiB, 36 of them said in use: room for 26 GiB beside the 2 the machine keeps.
        let said = on(&app, json!({"name": "box", "gpus": [], "cpu": {"ram": {"totalGb": 64.0, "usedGb": 36.0}}}), &config);
        assert_eq!(said["ram"]["reserveMiB"], 32_768, "both parts, not the first one's 20 GiB: {}", said["ram"]);
        assert_eq!(said["ram"]["why"], "the model whole, its config names no card");
        assert_eq!(said["needVsBound"], json!({"said": "above", "needMiB": 32_768, "roomMiB": 2048, "boundMiB": 26_624}));
        // The words the scout refuses such a start in, at the request and before a port is leased: the same weighing of the same
        // figures (`ScopeSizing::refusal`). Before #502 this start fitted — 20 GiB and its 2 under 26 — and ran into the kernel.
        let refused =
            rules::NeedFit::Above { need_mib: 32_768.0, room_mib: 2048.0, bound_mib: 26_624.0 }.refusal_words().unwrap();
        assert!(refused.contains("this start is refused"), "{refused}");
        assert!(refused.contains("34.0 GiB") && refused.contains("26.0 GiB"), "{refused}");
        // On a machine with room for all of it, it fits.
        let roomy = on(&app, json!({"name": "box", "gpus": [], "cpu": {"ram": {"totalGb": 64.0, "usedGb": 4.0}}}), &config);
        assert_eq!(roomy["needVsBound"]["said"], "fits");
        // The experts of every part are its experts: `--cpu-moe` keeps them all here, whatever part they lie in.
        let moe = on(
            &app,
            json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 200_000}], "cpu": {"ram": {"totalGb": 64.0, "usedGb": 4.0}}}),
            &json!({"MODEL_FILE": "llama/Q-00001-of-00002.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "99", "CPU_MOE": "1"}),
        );
        assert_eq!(moe["ram"]["reserveMiB"], (18 + 12) * 1024, "18 GiB of experts in the first part and 12 in the second");
    }

    /// A Qwen4-35B-A3B build in the controller's models, as the table Strata's runner carries names it (#529): its `.strata` file at the
    /// size the hub gives it and its PLE table, each sparse. The path its cell's model field names.
    fn qwen4_build(app: &crate::app::App, build: &str, strata_bytes: u64) -> String {
        let folder = format!("Qwen4-35B-A3B-Strata/strata-engine/{}", build.to_lowercase());
        let place = app.models_dir().join(&folder);
        std::fs::create_dir_all(&place).unwrap();
        let file = format!("Qwen4-35B-A3B-{build}.strata");
        std::fs::File::create(place.join(&file)).unwrap().set_len(strata_bytes).unwrap();
        std::fs::File::create(place.join("Qwen4-35B-A3B-PLE-Q4.gguf")).unwrap().set_len(11_520_226_288).unwrap();
        format!("{folder}/{file}")
    }

    /// Issue #546, the fourth check of epic #527: a Qwen4 build beside Basalt is refused by the RAM accounting before it starts. The
    /// machine Basalt runs on, on 2026-12-06 at 23:45: 60 GiB and no swap, 40 of them Basalt's, 12 free — and Basalt (`oom_score_adj`
    /// 1000) is the cell the kernel kills first when a start holds more than it promised. A build keeps its PLE table in the machine's
    /// memory and its weights
    /// on its card (`qwen4_fit.py:9`): 11 520 226 288 bytes, 10 987 MiB, and the 1024 Strata takes beside them — 12 011 MiB, which the
    /// 10 GiB the machine can still lend do not hold. The rule of before weighed the `.strata` file instead: Compact's 10 957 MiB by
    /// chance near, Balanced's 21 587 twice too much, refused on a machine with room for it.
    #[test]
    fn a_qwen4_build_beside_basalt_is_refused_by_the_memory_its_ple_table_holds() {
        let folder = TestFolder::new("ram-plan-qwen4");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let compact = qwen4_build(&app, "Compact", 11_489_329_152);
        let balanced = qwen4_build(&app, "Balanced", 22_636_199_936);
        let sierra = |used_gb: f64| json!({"name": "sierra", "gpus": [{"index": 0, "memoryTotalMiB": 24_576, "memoryFreeMiB": 24_000}], "cpu": {"ram": {"totalGb": 60.0, "usedGb": used_gb}}});
        let config = |model: &str| json!({"RUNNER": "strata", "MODEL_FILE": model});
        let beside_basalt = on(&app, sierra(48.0), &config(&compact));
        assert_eq!(beside_basalt["ram"]["reserveMiB"], 12_011, "its PLE table and Strata's own: {}", beside_basalt["ram"]);
        assert!(
            beside_basalt["ram"]["why"].as_str().unwrap().starts_with("its PLE table stays in memory"),
            "{}",
            beside_basalt["ram"]["why"]
        );
        assert_eq!(
            beside_basalt["needVsBound"],
            json!({"said": "above", "needMiB": 20_203, "roomMiB": 2048, "boundMiB": 10_240}),
            "60 GiB, 48 of them held, 2 the machine keeps: 10 GiB to lend, and the build asks 11.7 plus 8 for the cache, before its margin"
        );
        let lends_18 = on(&app, sierra(40.0), &config(&balanced));
        assert_eq!(lends_18["ram"]["reserveMiB"], 12_011, "Balanced keeps the same table: its weights are on the card too");
        assert_eq!(lends_18["needVsBound"]["said"], "above", "the default cache no longer fits");
        let no_cache = json!({"RUNNER":"strata", "MODEL_FILE":balanced, "CACHE_RAM":"0"});
        assert_eq!(on(&app, sierra(40.0), &no_cache)["needVsBound"]["said"], "fits", "the table without the cache fits");
        assert_eq!(on(&app, sierra(8.0), &config(&compact))["needVsBound"]["said"], "fits", "without Basalt, Compact fits");
    }

    /// Issue #502: the GPU machine's Qwen4 cell, as the controller weighs it. Its second part is the table of n-grams, which llama.cpp reads from
    /// the disk row by row and keeps out of memory (`--lazy-mode`, `auto`: a tensor over 4 GiB of the architectures that mark it lazy).
    /// Weighing every part must not put that table in the machine's memory: on a card with room for the rest, nothing is promised, as
    /// before, and the cell's memory scope stays the machine's free memory (#316) — it was `None` before as well, for the other reason
    /// that the second part was never weighed. The table counts where the model is not mapped: `--load-mode none` reads it whole.
    #[test]
    fn a_table_llama_cpp_reads_from_the_disk_is_no_part_of_what_it_holds_in_memory() {
        let folder = TestFolder::new("ram-plan-lazy");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        two_parts(&app, "qwen4exp", 20, 12, true);
        let host = json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": 23_552}], "cpu": {"ram": {"totalGb": 64.0, "usedGb": 40.0}}});
        let config = |pairs: &[(&str, &str)]| {
            let mut config = json!({"MODEL_FILE": "qwen4exp/Q-00001-of-00002.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"});
            for (key, value) in pairs {
                config[*key] = json!(value);
            }
            config
        };
        let overridden = config(&[("EXTRA_ARGS", "--cache-ram 0 -cram=4096")]);
        assert_eq!(on(&app, host.clone(), &overridden)["need"]["cacheMiB"], 4096, "the last flag wins");
        let said = on(&app, host.clone(), &config(&[]));
        assert_eq!(
            said["ram"],
            Value::Null,
            "20 GiB on a card of 23 free, and the 12 GiB table read from the disk: {}",
            said["ram"]
        );
        assert_eq!(said["need"]["cacheMiB"], 8192, "a cache in RAM even when every layer fits the card");
        assert!(on(&app, host.clone(), &config(&[("CACHE_RAM", "0")]))["need"].is_null());
        assert_eq!(on(&app, host.clone(), &config(&[("LOAD_MODE", "mmap")]))["ram"], Value::Null, "mapped, as the live cell is");
        // Negative: not mapped, the table is read whole into memory — 32 GiB against a card of 23.
        let whole = on(&app, host.clone(), &config(&[("LOAD_MODE", "none")]));
        assert_eq!(whole["ram"]["reserveMiB"], 9216, "{}", whole["ram"]);
        // At `-ngl 0` the model is the machine's, but for its table.
        let cpu = on(&app, host.clone(), &config(&[("N_GPU_LAYERS", "0")]));
        assert_eq!(cpu["ram"]["reserveMiB"], 20_480, "{}", cpu["ram"]);
        assert_eq!(
            cpu["ram"]["why"],
            "the model whole, its config names no card, but for the 12.0 GiB llama.cpp reads from the disk"
        );
        // Negative: an architecture llama.cpp does not read lazily keeps its table in memory like any tensor.
        two_parts(&app, "gemma3n", 20, 12, true);
        let gemma = json!({"MODEL_FILE": "gemma3n/Q-00001-of-00002.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "0"});
        assert_eq!(on(&app, host.clone(), &gemma)["ram"]["reserveMiB"], 32_768);
        // Negative: a cell that turns lazy reading off in its own arguments holds the table, and one that turns it on leaves it
        // on the disk whatever its size.
        let off = on(&app, host.clone(), &config(&[("N_GPU_LAYERS", "0"), ("EXTRA_ARGS", "--lazy-mode off")]));
        assert_eq!(off["ram"]["reserveMiB"], 32_768, "{}", off["ram"]);
        let on_word = on(&app, host, &config(&[("N_GPU_LAYERS", "0"), ("EXTRA_ARGS", "-lzm=on --jinja")]));
        assert_eq!(on_word["ram"]["reserveMiB"], 20_480, "{}", on_word["ram"]);
    }

    #[test]
    fn part_placement_exposes_the_same_ngram_bytes_the_ram_rule_uses() {
        let folder = TestFolder::new("ram-plan-part-placement");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        two_parts(&app, "qwen4exp", 20, 12, true);
        let config = |lazy: &str| json!({"MODEL_FILE": "qwen4exp/Q-00001-of-00002.gguf", "N_GPU_LAYERS": "0", "LAZY_MODE": lazy});
        let disk = form(&app, &config("on"), "", &PlannedCell::Unnamed);
        let ram = form(&app, &config("off"), "", &PlannedCell::Unnamed);
        let draft = CellRamPlan::for_draft(&app, &config("on"), "", None);
        assert_eq!(draft["ram"], disk["ram"]);
        assert!(draft.get("parts").is_none());
        let off = ram["ram"]["reserveMiB"].as_u64().unwrap();
        let on = disk["ram"]["reserveMiB"].as_u64().unwrap();
        assert_eq!(
            facts(&disk["parts"][0]),
            json!({
                "kind": "ple", "role":"lazy-mode", "fileField": "MODEL_FILE", "bytes": (off - on) * 1024 * 1024,
                "now": {"place": "disk", "by": "rule", "field": "LAZY_MODE"},
            })
        );
        assert_eq!(ram["parts"][0]["now"], json!({"place": "ram", "by": "rule", "field": "LAZY_MODE"}));
        // The experts of a start that keeps every layer in the machine's memory lie there with them (#514): `N_GPU_LAYERS=0` says so.
        assert_eq!(
            facts(&disk["parts"][1]),
            json!({
                "kind": "experts", "role":"expert-layers-in-ram", "fileField": "MODEL_FILE", "bytes": 18 * GIB,
                "now": {"place": "ram", "by": "rule", "field": "N_GPU_LAYERS"},
            })
        );
        let mut override_config = config("off");
        override_config["EXTRA_ARGS"] = json!("-lzm=on");
        let override_plan = form(&app, &override_config, "", &PlannedCell::Unnamed);
        assert_eq!(override_plan["parts"][0]["now"], json!({"place": "disk", "by": "rule", "field": "EXTRA_ARGS"}));
        override_config["RUNNER"] = json!("prism");
        let fork = form(&app, &override_config, "", &PlannedCell::Unnamed);
        assert_eq!(fork["parts"][0]["bytes"], disk["parts"][0]["bytes"]);
        assert_eq!(fork["parts"][0]["now"], Value::Null, "the pinned Prism package has no lazy-mode rule");

        let rows = crate::models::model_list::ModelList::of(&app).rows();
        let row = rows.iter().find(|row| row["path"] == config("on")["MODEL_FILE"]).unwrap();
        assert_eq!(row["ggufMeta"]["partSizes"]["lazy-mode"], disk["parts"][0]["bytes"]);
        assert_eq!(row["splitParts"][1]["partSizes"]["lazy-mode"], disk["parts"][0]["bytes"]);

        std::fs::remove_file(app.models_dir().join("qwen4exp/Q-00002-of-00002.gguf")).unwrap();
        let incomplete = form(&app, &config("on"), "", &PlannedCell::Unnamed);
        assert_eq!(incomplete["parts"], json!([]));
        let other = form(&app, &json!({"RUNNER": "voice-clone"}), "", &PlannedCell::Unnamed);
        assert_eq!(other["parts"], json!([]));
    }

    #[test]
    fn an_unsplit_model_has_the_same_ngram_part_shape() {
        let folder = TestFolder::new("ram-plan-one-file-part");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        crate::tests::gguf_file(
            &app.models_dir().join("one.gguf"),
            &[("general.architecture", json!("qwen4exp"))],
            &[("per_layer_token_embd.weight", 0)],
            64,
        );
        let config = json!({"MODEL_FILE": "one.gguf", "LAZY_MODE": "on", "N_GPU_LAYERS": "0"});
        let plan = form(&app, &config, "", &PlannedCell::Unnamed);
        assert_eq!(
            facts_of(&plan["parts"]),
            json!([
                {"kind": "ple", "role":"lazy-mode", "fileField": "MODEL_FILE", "bytes": 64, "now": {"place": "disk", "by": "rule", "field": "LAZY_MODE"}},
            ])
        );
    }

    #[test]
    fn part_placement_names_stratas_disk_rule_for_the_engram_and_the_meta_file() {
        let folder = TestFolder::new("ram-plan-strata-part-placement");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir()).unwrap();
        std::fs::write(app.models_dir().join("engram.gguf"), b"table").unwrap();
        let config = json!({"RUNNER": "strata-ds", "STRATA_ENGRAM_FILE": "engram.gguf", "STRATA_META_FILE": "meta.gguf"});
        let plan = form(&app, &config, "", &PlannedCell::Unnamed);
        assert_eq!(
            facts_of(&plan["parts"]),
            json!([
                {"kind": "engram", "fileField": "STRATA_ENGRAM_FILE", "bytes": 5, "now": {"place": "disk", "by": "rule", "field": null}},
                {"kind": "meta", "fileField": "STRATA_META_FILE", "bytes": null, "now": {"place": "disk", "by": "rule", "field": null}},
            ]),
            "the meta file lies on the disk by Strata's rule, as the Engram does (#515)"
        );
    }

    /// The projector of a vision model is a part of its own (#517): its file, its own size beside the model's, and where llama.cpp keeps
    /// it by the switch of its start line. So for every engine that starts llama.cpp's line and whose package names the file: its own server
    /// and Prism's fork, which an empty `OFFLOAD_MMPROJ` keeps in the machine's memory (`--no-mmproj-offload`, the caravan's own default),
    /// and a fork added by link, which it leaves to its server: on a card (#758). Without a projector there is no such part, nor for a fork
    /// whose package names no projector file; and Strata · DeepSeek, which reads one into the pack it makes, names none: where the projector
    /// lies there is its pack's rule.
    #[test]
    fn part_placement_names_the_projector_of_a_vision_model_by_its_own_file() {
        let folder = TestFolder::new("ram-plan-projector-part");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let (model, projector) = (app.models_dir().join("vision/model.gguf"), app.models_dir().join("vision/mmproj.gguf"));
        let head = [("general.architecture", json!("gemma3")), ("gemma3.block_count", json!(40))];
        crate::tests::gguf_file(&model, &head, &[("token_embd.weight", 0)], 4 * GIB);
        crate::tests::gguf_file(&projector, &[("general.architecture", json!("clip"))], &[("v.patch_embd.weight", 0)], 800 << 20);
        let bytes = std::fs::metadata(&projector).unwrap().len();
        let config = json!({"MODEL_FILE": "vision/model.gguf", "MMPROJ_FILE": "vision/mmproj.gguf", "DEVICE": "CUDA0"});
        for runner in ["llama-server", "prism"] {
            let mut config = config.clone();
            config["RUNNER"] = json!(runner);
            let plan = form(&app, &config, "", &PlannedCell::Unnamed);
            assert_eq!(
                facts_of(&plan["parts"]),
                json!([
                    {"kind": "mmproj", "fileField": "MMPROJ_FILE", "bytes": bytes, "now": {"place": "ram", "by": "rule", "field": "OFFLOAD_MMPROJ"}},
                ]),
                "{runner}: the projector, its own file, kept in the machine's memory by the caravan's own default"
            );
            assert_ne!(
                plan["parts"][0]["bytes"],
                json!(std::fs::metadata(&model).unwrap().len()),
                "its bytes are its file's, not the model's"
            );
        }
        let mut text = config.clone();
        text.as_object_mut().unwrap().remove("MMPROJ_FILE");
        assert_eq!(form(&app, &text, "", &PlannedCell::Unnamed)["parts"], json!([]), "negative: no projector, no such part");
        text["MMPROJ_FILE"] = json!(" ");
        assert_eq!(form(&app, &text, "", &PlannedCell::Unnamed)["parts"], json!([]), "negative: an empty field names none");

        let seeing = crate::domain::runner::seeing_fork().replace("sierra-fork", "tango-fork");
        assert_ne!(
            seeing,
            crate::domain::runner::LINKED_FORK.replace("sierra-fork", "tango-fork"),
            "the fork names its projector"
        );
        // The two forks added by link, as the controller's data holds them: every change of the data reads its packages again (#735).
        let link =
            json!({"url": "https://example.org/fork.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
        let entry =
            |package: &str| json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
        let added = json!({"sierra-fork": entry(crate::domain::runner::LINKED_FORK), "tango-fork": entry(&seeing)});
        app.admin.change(|doc| {
            doc.insert("addedEngines".to_string(), added);
        });
        let mut fork = config.clone();
        fork["RUNNER"] = json!("tango-fork");
        let on_card = json!({"place": "card", "card": 0, "by": "rule", "field": "OFFLOAD_MMPROJ"});
        for (field, word, now) in [
            ("OFFLOAD_MMPROJ", "", on_card.clone()),
            ("OFFLOAD_MMPROJ", "1", on_card),
            ("OFFLOAD_MMPROJ", "0", json!({"place": "ram", "by": "rule", "field": "OFFLOAD_MMPROJ"})),
            ("N_GPU_LAYERS", "0", json!({"place": "ram", "by": "rule", "field": "N_GPU_LAYERS"})),
        ] {
            let mut fork = fork.clone();
            fork[field] = json!(word);
            assert_eq!(
                facts_of(&form(&app, &fork, "", &PlannedCell::Unnamed)["parts"]),
                json!([{"kind": "mmproj", "fileField": "MMPROJ_FILE", "bytes": bytes, "now": now}]),
                "a fork by link, {field}={word:?}: on a card unless a field says otherwise, as its server lays it (#758)"
            );
        }
        fork["RUNNER"] = json!("sierra-fork");
        assert_eq!(
            form(&app, &fork, "", &PlannedCell::Unnamed)["parts"],
            json!([]),
            "negative: a fork whose package names no projector file"
        );
        let mut strata = config.clone();
        strata["RUNNER"] = json!("strata-ds");
        assert_eq!(
            form(&app, &strata, "", &PlannedCell::Unnamed)["parts"],
            json!([]),
            "negative: Strata · DeepSeek reads the projector into its pack, by no switch of llama.cpp's"
        );
    }

    /// Issue #724: the cell a new build's plan sets aside — its running copy no neighbour of it — is the kept cell of its very assembly
    /// on the engine ID the form names. A build on another ID of the same engine is another assembly: no kept cell is it, and the kept
    /// cell's running copy stays a neighbour of it. A form that names no ID plans on the first ID of its engine, which its save keeps.
    #[test]
    fn a_new_build_planned_on_another_engine_id_sets_aside_no_kept_cell() {
        let folder = TestFolder::new("ram-plan-engine-id-twin");
        let app = TestApp::over(&folder.path, &[]);
        let (first, next) = app.admin.saving(|doc| {
            let first =
                crate::domain::engine_ids::EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap();
            let body = json!({"name": "next", "engine": "llama-server", "version": {"kind": "exact", "value": "b12854"}});
            let next = crate::domain::engine_ids::EngineIds::put(doc, &app.runners, &body).unwrap();
            (first.number, next["engineId"]["number"].as_str().unwrap().to_string())
        });
        let config = json!({"MODEL_FILE": "a/b.gguf", "CTX_SIZE": "4096"});
        let saved = json!({"hostId": "h", "values": {}, "config": config, "engineId": first});
        let kept =
            crate::fleet::cell_ops::CellOps::of(&app).save_config(&saved, "").unwrap()["cellId"].as_str().unwrap().to_string();
        let fields = BuildFields::of_value(&config);
        let twin = |body: Value| PlannedCell::asked(&body).id(&app, "h", &fields);
        assert_eq!(
            twin(json!({"engineId": first})),
            Some(kept.clone()),
            "the kept cell of the assembly on the ID the form names"
        );
        assert_eq!(twin(json!({})), Some(kept.clone()), "a form that names no ID plans on the first ID of its engine");
        assert_eq!(
            twin(json!({"engineId": next})),
            None,
            "negative: on another ID no kept cell is its assembly, none is set aside"
        );
        assert_eq!(twin(json!({"cellId": kept, "engineId": next})), Some(kept), "a form that names its cell plans that cell");
    }
}
