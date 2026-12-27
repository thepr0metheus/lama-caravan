//! The most a run of an assembly held, against what its machine has free (issue #712): the warning a window and a start carry, never a
//! refusal. The scout watches the runs and says their peak (`rules::RunPeak`), the slot keeps it (`PeakKeep`), and here it is weighed:
//! the peak with its margin — 5 %, not under 1 GiB (the owner, 19.12.2026) — against the machine's memory as its last report drew the
//! bound (`ScopeBound::weigh_peak`, the one comparison the need is weighed by too) and against the free memory of each card it held.
//!
//! The owner, 19.12.2026: «пусть не запрещает а просто предупреждает. Не надо запрещать запускать если просто по нашим прикидкам
//! памяти может не хватить». So `warn` is a fact for the page to word and nothing else: no start is refused by it, and the scout is
//! told nothing of it — the check lives in this controller, from the machine's last report.
//!
//! Only an engine with no rule of its own for its memory is weighed by its peak: where a rule says what the engine takes (llama.cpp's
//! file and window, Basalt's experts, a fixed figure), the rule keeps its word and the peak is only shown. A peak that is `stale` — its
//! settings or its machine changed since — is shown, and decides nothing; an assembly whose engine is weighed by its peak and that never
//! ran is `unmeasured`, said as «consumption unknown», never as 0, and its first start goes.
//!
//! The block, `peak`: `{state, checked, ram: {mib, at, needMiB?, boundMiB?, fit?} | null, cards: [{card, mib, at, needMiB?, freeMiB?,
//! fit?}] | null, warn}`. The keys in `?` are there only where the peak decides (`checked` and `measured`). `fit`: `fits`, `above`, and
//! of the memory `machineUnsaid`, of a card `cardsUnsaid` — the words the need and the draft's cards are weighed in already.

pub(crate) mod calc;

use super::*;
use crate::domain::aliases::AliasRoles;
use crate::domain::assembly::AssemblyFields;
use crate::fleet::server_cells::PeakKeep;
use rules::{CardPeak, RunPeak};
use std::collections::BTreeMap;

/// What a block is asked of: the machine and the build, and whether the peak is weighed against the memory (a start) or only shown (a
/// row of a page).
#[derive(Clone, Copy)]
struct PeakAsk<'ask> {
    host_id: &'ask str,
    config: &'ask BuildFields,
    values: Option<&'ask Value>,
    /// The engine ID the form says (`Some("")` — it says none); none where the ask does not say one: the saved build's own.
    engine_id: Option<&'ask str>,
    cell: &'ask PlannedCell,
    twin: Option<&'ask str>,
    weigh: bool,
    destination: Option<i64>,
}

/// What a peak weighs against.
pub(crate) struct PeakWarning;

impl PeakWarning {
    /// The margin over a peak: a share of it.
    const SHARE: f64 = 0.05;
    /// And the least of it: a peak of a small engine still gets this much room.
    const LEAST_MIB: i64 = 1024;

    /// What a start is weighed by where the run before held `mib`: the figure and its margin, 5 % but not under 1 GiB.
    pub(crate) fn needed(mib: i64) -> i64 {
        mib + ((mib as f64 * Self::SHARE).ceil() as i64).max(Self::LEAST_MIB)
    }

    /// The block for the cell form asked by `body` (`config`, `values`, `engineId`) on machine `host_id`; none where the engine is weighed
    /// by a rule of its own and no run of the assembly was seen to hold anything.
    pub(crate) fn of_form(app: &App, body: &Value, host_id: &str, cell: &PlannedCell) -> Option<Value> {
        Self::start(app, body, host_id, cell, None)
    }

    /// The same for a start on card `destination`, where the build is moved by a pin and not by its settings: a peak of another card stands for it.
    pub(super) fn start(app: &App, body: &Value, host_id: &str, cell: &PlannedCell, destination: Option<i64>) -> Option<Value> {
        let mut config = BuildFields::of_value(body.get("config").filter(|config| config.is_object())?);
        // The window lays the role words of its values over its fields, to read the build by them (`roleWords`, a view that is never saved):
        // the print a peak is kept by is of what a build saves — its fields and its values — and a view in it is a build no peak was measured on.
        AliasRoles::unlay(config.as_map_mut());
        let values = body.get("values").filter(|values| !values.is_null());
        let engine_id = body.get("engineId").filter(|id| Coerce::truthy(Some(*id)));
        let twin = match cell {
            PlannedCell::Named(id) => Some(id.clone()),
            PlannedCell::Draft(twin) => twin.clone(),
            // absent-ok: a controller that cannot read the assembly fields keeps no assembly to find; the peak is then none.
            PlannedCell::Unnamed | PlannedCell::UnnamedOn(_) => {
                ServerCells::of(app).same_assembly(host_id, &config, values, engine_id).ok().flatten()
            }
        };
        let engine = body.get("engineId").map(|said| Coerce::text(Some(said)));
        let ask = PeakAsk {
            host_id,
            config: &config,
            values,
            engine_id: engine.as_deref(),
            cell,
            twin: twin.as_deref(),
            weigh: true,
            destination,
        };
        Self::block(app, &ask)
    }

    /// The block for a start of the saved build `slot` of cell `cell_id`.
    pub(crate) fn of_slot(app: &App, host_id: &str, cell_id: &str, slot: &Value) -> Option<Value> {
        use crate::fleet::on_demand::OnDemandGroups;
        let cell = PlannedCell::Named(cell_id.to_string());
        // A group's placement changes the launch, not the build whose peak was measured. Check the exact launch
        // so a concurrent edit, or a card left behind by a former group, cannot make another build's peak count.
        if let Some(card) = slot.get(OnDemandGroups::PLACED).and_then(Value::as_i64) {
            let saved = app.admin.change(|doc| Topology::of(doc).slot(cell_id));
            if saved != *slot && OnDemandGroups::of(app).placed_slot(cell_id, &saved) == *slot {
                return Self::start(app, &Self::slot_body(&saved)?, host_id, &cell, Some(card));
            }
        }
        Self::of_form(app, &Self::slot_body(slot)?, host_id, &cell)
    }

    /// What a row of the machine's page says of the build `slot` of cell `cell_id`: the peak as it is kept, with no weighing against the
    /// memory — a row is no start, and the page that shows it has nothing to refuse or warn of.
    pub(crate) fn shown(app: &App, host_id: &str, cell_id: &str, slot: &Value) -> Option<Value> {
        let body = Self::slot_body(slot)?;
        let config = BuildFields::of_value(body.get("config")?);
        let engine = PeakKeep::engine_of(slot);
        let cell = PlannedCell::Named(cell_id.to_string());
        let ask = PeakAsk {
            host_id,
            config: &config,
            values: body.get("values").filter(|values| !values.is_null()),
            engine_id: Some(&engine),
            cell: &cell,
            twin: Some(cell_id),
            weigh: false,
            destination: None,
        };
        Self::block(app, &ask)
    }

    /// Each row of `server_obj` with the peak its cell's build kept (`peak`, #712), for the page of its machine to show: a row of a cell the
    /// board keeps no build of has none, and neither has a row of an engine that has a rule of its own and never ran.
    pub(crate) fn mark_rows(app: &App, server_obj: &mut Value) {
        let slots = app.admin.change(|doc| Topology::of(doc).slots().clone());
        for row in server_obj.get_mut("llamaServers").and_then(Value::as_array_mut).into_iter().flatten() {
            let cell = Coerce::text(row.get("cellId"));
            let Some(slot) = slots.get(&cell) else { continue };
            if let Some(block) = Self::shown(app, &Coerce::text(slot.get("hostId")), &cell, slot) {
                Coerce::put(row, "peak", block);
            }
        }
    }

    /// The form a slot's build is asked of by: its `config`, and its `values` and `engineId` where it keeps them.
    fn slot_body(slot: &Value) -> Option<Value> {
        let mut body = json!({"config": slot.get("config")?});
        for key in ["values", "engineId"] {
            if let Some(said) = slot.get(key) {
                Coerce::put(&mut body, key, said.clone());
            }
        }
        Some(body)
    }

    /// `answer` with the block beside it, where there is one.
    pub(crate) fn beside(mut answer: Value, block: Option<Value>) -> Value {
        if let Some(block) = block {
            Coerce::put(&mut answer, "peak", block);
        }
        answer
    }

    /// Whether the engine of `config` is weighed by its peak: it has no rule of its own for its memory, and it is an engine — a command
    /// somebody typed (`custom`) and a cell that is a client of another engine's server say nothing of an engine's memory.
    fn checked(app: &App, config: &BuildFields, engine_id: &str) -> bool {
        let by_id = !engine_id.is_empty() && CellRamPlan::custom_launch_by_id(app, engine_id).is_some();
        if by_id || CellRamPlan::custom_launch_for_config(app, config).is_some() {
            return true;
        }
        let row = app.runners.for_config(config).row();
        row.memory.rule().is_none() && !row.free_form_command && !row.engine_cell
    }

    fn block(app: &App, ask: &PeakAsk) -> Option<Value> {
        let PeakAsk { host_id, config, values, engine_id, cell, twin, weigh, destination } = *ask;
        let fields = AssemblyFields::read(&app.runners).ok()?;
        let slot = twin.map(|id| app.admin.change(|doc| Topology::of(doc).slot(id)));
        // The engine ID the form says, else the one the saved build keeps: a window that does not say one asks of the build as it is saved.
        // absent-ok: no saved build and no ID said is a build with no engine ID.
        let engine_id = engine_id.map_or_else(|| slot.as_ref().map(PeakKeep::engine_of).unwrap_or_default(), str::to_string);
        let engine_id = engine_id.as_str();
        let checked = Self::checked(app, config, engine_id);
        let said = slot.as_ref().map(|slot| PeakKeep::against(&fields, host_id, config, values, engine_id, slot));
        let state = said.as_ref().and_then(|said| said.get("state")).and_then(Value::as_str).unwrap_or("unmeasured");
        let peak = said.as_ref().and_then(RunPeak::read).filter(RunPeak::is_read);
        let Some(mut peak) = peak else {
            return checked.then(|| json!({"state": "unmeasured", "checked": true, "ram": null, "cards": null, "warn": false}));
        };
        let weighed = weigh && checked && state == "measured";
        if weighed
            && let Some(card) = destination
            && let Some([one]) = peak.cards.as_deref_mut()
        {
            one.card = card;
        }
        let host = CellRamPlan::heard(app, host_id);
        let mut warn = false;
        // What the plan of the saved build says of the memory, for the row of a page to mark a peak above it (I3): the figure of the cell
        // window, kept by the build's print — only for a peak that stands, and only where a row is asked, not a start.
        let calc =
            (!weigh && state == "measured").then(|| Self::calculated(app, &fields, host_id, twin, slot.as_ref())).flatten();
        let ram = peak.ram.map(|figure| {
            let mut row = json!({"mib": figure.mib, "at": figure.at});
            if let Some(calc) = calc {
                Coerce::put(&mut row, "calcMiB", json!(calc));
            }
            if weighed {
                let bound = CellRamPlan::bound(app, host_id, host.as_ref(), config, cell);
                let need = Self::needed(figure.mib);
                let fit = bound.weigh_peak(need as f64);
                let above = matches!(fit, NeedFit::Above { .. });
                warn |= above;
                Coerce::extend(&mut row, &json!({"needMiB": need, "fit": fit.word()}));
                if let NeedFit::Above { bound_mib, .. } | NeedFit::Fits { bound_mib, .. } = fit {
                    Coerce::put(&mut row, "boundMiB", json!(bound_mib.trunc() as i64));
                }
            }
            row
        });
        let own = Self::own_cards(host.as_ref(), twin);
        let cards = peak.cards.as_ref().map(|cards| {
            let rows = cards.iter().map(|card| Self::card_row(card, weighed.then_some((host.as_ref(), &own))));
            rows.map(|(row, above)| {
                warn |= above;
                row
            })
            .collect::<Vec<Value>>()
        });
        Some(json!({"state": state, "checked": checked, "ram": ram, "cards": cards, "warn": warn}))
    }

    /// The memory the plan of the saved build `slot` of cell `twin` calculates, in MiB, as the cell window says it; none where the plan says
    /// none, or the build is not on a machine that reports (`PeakCalcMemory`).
    fn calculated(app: &App, fields: &AssemblyFields, host_id: &str, twin: Option<&str>, slot: Option<&Value>) -> Option<i64> {
        let (cell, slot) = (twin?, slot?);
        // The machine has reported since this controller began: its record carries the moment (`lastSeen`); one read from the file does not.
        // absent-ok: a machine that has not reported has no live figure to plan by, and the row says no figure, keeping none.
        CellRamPlan::heard(app, host_id)?.get("lastSeen").and_then(Value::as_f64)?;
        let key = format!("{host_id}|{}|{}", PeakKeep::engine_of(slot), PeakKeep::print_of(fields, slot));
        app.slot_sizes.calc.of(cell, key, app.now(), || {
            let body = Self::slot_body(slot).map(|mut body| {
                Coerce::put(&mut body, "hostId", json!(host_id));
                Coerce::put(&mut body, "cellId", json!(cell));
                body
            })?;
            let plan = CellRamPlan::asked(app, &body, host_id, &PlannedCell::Named(cell.to_string())).ok()?;
            CellRamPlan::calculated_mib(&plan)
        })
    }

    /// The row of one card's peak, and whether it is above the card's free memory; weighed only where `weighed` names the machine's report
    /// and what the planned cell's own copy holds on each card.
    fn card_row(card: &CardPeak, weighed: Option<(Option<&Value>, &BTreeMap<i64, i64>)>) -> (Value, bool) {
        let mut row = json!({"card": card.card, "mib": card.figure.mib, "at": card.figure.at});
        let Some((host, own)) = weighed else { return (row, false) };
        let need = Self::needed(card.figure.mib);
        // absent-ok: a card the planned cell's own copy holds nothing on is no memory to give back: 0.
        let held = own.get(&card.card).copied().unwrap_or(0);
        let free = Self::free_mib(host, card.card).map(|free| free + held);
        let fit = match free {
            Some(free) if need > free => "above",
            Some(_) => "fits",
            None => "cardsUnsaid",
        };
        Coerce::extend(&mut row, &json!({"needMiB": need, "freeMiB": free, "fit": fit}));
        (row, fit == "above")
    }

    /// What the machine's last report says is free on card `card`; none where it names no such card or says no figure.
    fn free_mib(host: Option<&Value>, card: i64) -> Option<i64> {
        let cards = host?.get("gpus")?.as_array()?;
        cards
            .iter()
            .find(|gpu| gpu.get("index").and_then(Value::as_i64) == Some(card))?
            .get("memoryFreeMiB")
            .and_then(Value::as_i64)
    }

    /// What the planned cell's own running copy holds on each card by the report (its `pid` and `pids` among `computeApps`, by the
    /// card's uuid): a restart frees it, so it is no memory taken from the cell that starts again. Empty where none runs.
    fn own_cards(host: Option<&Value>, twin: Option<&str>) -> BTreeMap<i64, i64> {
        let (Some(host), Some(twin)) = (host, twin) else {
            return BTreeMap::new();
        };
        let pids: Vec<i64> = Coerce::list(host.get("llamaNodes"))
            .iter()
            .filter(|node| CellRamPlan::node_up(node) && ServerCells::node_cell(node).as_deref() == Some(twin))
            .flat_map(|node| node.get("pids").and_then(Value::as_array).into_iter().flatten().chain(node.get("pid")))
            .filter_map(Value::as_i64)
            .collect();
        let card_of = |uuid: &str| {
            let gpus = host.get("gpus")?.as_array()?;
            gpus.iter()
                .find(|gpu| Coerce::truthy(gpu.get("uuid")) && Coerce::text(gpu.get("uuid")) == uuid)?
                .get("index")?
                .as_i64()
        };
        let mut held: BTreeMap<i64, i64> = BTreeMap::new();
        let mut counted: Vec<(i64, i64)> = Vec::new();
        for app in Coerce::list(host.get("computeApps")) {
            let (Some(pid), Some(mib)) = (app.get("pid").and_then(Value::as_i64), app.get("usedMiB").and_then(Value::as_i64))
            else {
                continue;
            };
            let Some(card) = card_of(&Coerce::text(app.get("gpuUuid"))) else { continue };
            // A report that lists one process twice on one card counts it once.
            if pids.contains(&pid) && !counted.contains(&(pid, card)) {
                *held.entry(card).or_default() += mib;
                counted.push((pid, card));
            }
        }
        held
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, TestApp, TestFolder};

    const CELL: &str = "c22199";

    /// A machine of 62.6 GiB with 10 GiB held, a card of 24 GiB with `free` MiB of it free, and the cell `CELL` not running.
    fn machine(free: i64) -> Value {
        json!({"name": "Box", "scoutVersion": "2.78.0", "cpu": {"ram": {"totalGb": 62.6, "usedGb": 10.0}},
            "gpus": [{"index": 0, "uuid": "A", "name": "RTX 3090", "memoryFreeMiB": free, "memoryTotalMiB": 24_576}],
            "computeApps": [], "llamaNodes": []})
    }

    /// The app, the machine reported, and the cell `CELL` of `config` kept on it, `engine_id` its engine ID.
    fn rig(folder: &TestFolder, config: &Value, engine_id: Option<&str>) -> std::sync::Arc<App> {
        rig_on(folder, config, engine_id, HandClock::at(5_000))
    }

    /// The same, on a clock the test moves.
    fn rig_on(
        folder: &TestFolder,
        config: &Value,
        engine_id: Option<&str>,
        clock: std::sync::Arc<HandClock>,
    ) -> std::sync::Arc<App> {
        let app = TestApp::with_clock(&folder.path, &[], clock);
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.hosts().insert("box".to_string(), machine(20_000));
            let mut slot = json!({"id": CELL, "hostId": "box", "config": config});
            if let Some(engine_id) = engine_id {
                Coerce::put(&mut slot, "engineId", json!(engine_id));
            }
            topology.put_slot(CELL, slot);
        });
        app
    }

    /// The machine reports, with `free` MiB free on its card: its record as a heard one, with the moment (`lastSeen`). A record a controller
    /// read from its file has none until the machine's first report.
    fn report(app: &App, free: i64) {
        app.admin.saving(|doc| {
            let mut host = machine(free);
            host["lastSeen"] = json!(app.now());
            Topology::of(doc).hosts().insert("box".to_string(), host);
        });
    }

    /// A run of `pid` of the cell that held at most `ram` MiB and `card` MiB on the card 0, heard now.
    fn heard(app: &App, pid: i64, ram: i64, card: i64) {
        let fields = AssemblyFields::read(&app.runners).unwrap();
        let report = json!({"host": {"id": "box"}, "llamaNodes": [{"id": CELL, "pid": pid, "running": true, "peak": {
            "ramMiB": ram, "ramAt": 4_000, "vramMiB": [{"card": 0, "mib": card, "at": 4_000}]}}]});
        app.admin.saving(|doc| PeakKeep::follow(&mut Topology::of(doc), &fields, "box", &report));
    }

    fn ask(app: &App, config: &Value, engine_id: Option<&str>) -> Option<Value> {
        let mut body = json!({"hostId": "box", "cellId": CELL, "config": config});
        if let Some(engine_id) = engine_id {
            Coerce::put(&mut body, "engineId", json!(engine_id));
        }
        PeakWarning::of_form(app, &body, "box", &PlannedCell::Named(CELL.to_string()))
    }

    /// A custom-launch engine ID (PolyStrata, #719): the engine the caravan has no rule of the memory for.
    fn poly(app: &App) -> String {
        app.admin.saving(|doc| {
            let out = crate::domain::engine_ids::EngineIds::put(
                doc,
                &app.runners,
                &json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1.0"},
                    "launch": {"command": "{adapter}/run.sh --port {port}", "health": "/readyz"}}),
            )
            .unwrap();
            out["engineId"]["number"].as_str().unwrap().to_string()
        })
    }

    /// The build `CELL` is of engine ID `id`: its runs are measured under it.
    fn adopt(app: &App, id: &str) {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            Coerce::put(topology.find_slot(CELL).unwrap(), "engineId", json!(id));
        });
    }

    #[test]
    fn the_margin_is_five_percent_and_not_under_a_gibibyte() {
        assert_eq!(PeakWarning::needed(40_000), 42_000, "5 % of 40000 is 2000");
        assert_eq!(PeakWarning::needed(5_000), 6_024, "5 % of 5000 is 250: not under 1024");
        assert_eq!(PeakWarning::needed(20_480), 20_480 + 1_024, "the least, where the share is 1024 exactly");
        assert_eq!(PeakWarning::needed(20_481), 20_481 + 1_025, "a MiB over the least, the share is a MiB over it (rounded up)");
    }

    #[test]
    fn an_engine_with_no_rule_that_never_ran_is_unknown_and_goes() {
        let folder = TestFolder::new("peak-warn-unknown");
        let config = json!({"RUNNER": "polystrata"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        let draft = json!({"config":config,"engineId":id,"train":true,"values":{}});
        let preview = CellRamPlan::asked(&app, &draft, "box", &PlannedCell::asked(&draft)).unwrap();
        assert_eq!(preview["trainUnsupported"], id);
        assert_eq!(preview["needVsBound"]["said"], "needUnweighed");
        adopt(&app, &id);
        let kept = json!({"cellId": CELL, "config":config, "engineId":id, "train":true});
        let saved = CellRamPlan::asked(&app, &kept, "box", &PlannedCell::asked(&kept)).unwrap();
        assert_eq!(saved["trainUnsupported"], id);
        assert!(saved.get("train").is_none());
        let said = ask(&app, &config, Some(&id)).unwrap();
        assert_eq!(
            said,
            json!({"state": "unmeasured", "checked": true, "ram": null, "cards": null, "warn": false}),
            "no run seen: its consumption is unknown, said so, and nothing warns"
        );
        // A rule that says what the engine takes keeps its word, and a peak never read of it is nothing to say.
        let llama = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"});
        let app = rig(&TestFolder::new("peak-warn-llama"), &llama, None);
        assert_eq!(ask(&app, &llama, None), None, "negative: llama.cpp has its rule, and no run was seen");
    }

    #[test]
    fn a_peak_that_fits_says_so_and_one_that_does_not_only_warns() {
        let folder = TestFolder::new("peak-warn-weigh");
        let config = json!({"RUNNER": "polystrata"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        adopt(&app, &id);
        // Peak 20000 MiB of RAM and 10000 on the card; the machine has 64102 - 10240 - 2048 = 51814 MiB of bound, the card 20000 free.
        heard(&app, 4242, 20_000, 10_000);
        let said = ask(&app, &config, Some(&id)).unwrap();
        assert_eq!(
            (said["state"].clone(), said["checked"].clone(), said["warn"].clone()),
            (json!("measured"), json!(true), json!(false))
        );
        assert_eq!(said["ram"], json!({"mib": 20_000, "at": 4_000, "needMiB": 21_024, "fit": "fits", "boundMiB": 51_814}));
        assert_eq!(
            said["cards"][0],
            json!({"card": 0, "mib": 10_000, "at": 4_000, "needMiB": 11_024, "freeMiB": 20_000, "fit": "fits"})
        );
        // The memory is above the bound by its margin: a warning, the figures to word it by, and nothing that refuses.
        heard(&app, 4242, 51_000, 10_000);
        let said = ask(&app, &config, Some(&id)).unwrap();
        assert_eq!(
            (said["ram"]["fit"].clone(), said["ram"]["needMiB"].clone(), said["warn"].clone()),
            (json!("above"), json!(53_550), json!(true))
        );
        assert_eq!(said["cards"][0]["fit"], "fits", "the card is on its own");
        // The card is above its free memory.
        heard(&app, 4243, 20_000, 19_500);
        let said = ask(&app, &config, Some(&id)).unwrap();
        assert_eq!(
            (said["cards"][0]["fit"].clone(), said["cards"][0]["needMiB"].clone(), said["warn"].clone()),
            (json!("above"), json!(20_524), json!(true))
        );
        // The cell's own running copy holds the card now, 500 MiB free beside its 19500: a restart frees them, so what is free for the
        // restart is the two together — and a stranger's 100 MiB on the card is no part of it.
        let running = |own: bool| {
            app.admin.saving(|doc| {
                let mut host = machine(500);
                if own {
                    host["llamaNodes"] = json!([{"id": CELL, "running": true, "pid": 4243, "pids": [4243]}]);
                }
                host["computeApps"] =
                    json!([{"pid": 4243, "gpuUuid": "A", "usedMiB": 19_500}, {"pid": 99, "gpuUuid": "A", "usedMiB": 100}]);
                Topology::of(doc).hosts().insert("box".to_string(), host);
            });
            ask(&app, &config, Some(&id)).unwrap()["cards"][0]["freeMiB"].clone()
        };
        assert_eq!(running(true), json!(20_000));
        assert_eq!(running(false), json!(500), "negative: a copy the report does not say runs frees nothing");
    }

    #[test]
    fn a_group_move_checks_the_destination_card_on_restart() {
        let folder = TestFolder::new("peak-moved");
        let config = json!({"RUNNER":"llama-server","MODEL_FILE":"m.gguf","DEVICE":"CUDA0"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        adopt(&app, &id);
        heard(&app, 4242, 1000, 10_000);
        let slot = app.admin.change(|doc| {
            doc["topology"]["hosts"]["box"]["gpus"].as_array_mut().unwrap().push(json!({"index":1,"memoryFreeMiB":11023}));
            doc["topology"]["onDemandGroups"]["g"] = json!({"id":"g","hostId":"box","sliceMinutes":1,"waitSeconds":10,"createdAt":100,"cards":[1],"cellIds":[CELL],"on":true});
            doc["topology"]["serverSlots"][CELL]["onDemandCard"] = json!(1);
            doc["topology"]["serverSlots"][CELL].clone()
        });
        let start = crate::fleet::on_demand::OnDemandGroups::of(&app).placed_slot(CELL, &slot);
        assert_eq!(start["config"]["DEVICE"], "CUDA1");
        let block = PeakWarning::of_slot(&app, "box", CELL, &start).unwrap();
        assert_eq!(block["warn"], true, "{block}");
        assert_eq!(block["cards"][0], json!({"card":1,"mib":10000,"at":4000,"needMiB":11024,"freeMiB":11023,"fit":"above"}));
        assert_eq!(ask(&app, &config, Some(&id)).unwrap()["cards"][0]["card"], 0);
    }

    #[test]
    fn a_peak_of_other_settings_is_shown_and_decides_nothing() {
        let folder = TestFolder::new("peak-warn-stale");
        let config = json!({"RUNNER": "polystrata", "CTX_SIZE": "4096"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        adopt(&app, &id);
        heard(&app, 4242, 60_000, 30_000);
        let wider = json!({"RUNNER": "polystrata", "CTX_SIZE": "8192"});
        let said = ask(&app, &wider, Some(&id)).unwrap();
        assert_eq!(said["state"], "stale");
        assert_eq!(said["ram"], json!({"mib": 60_000, "at": 4_000}), "the figure is shown, and not weighed");
        assert_eq!(
            (said["warn"].clone(), said["cards"][0].get("fit").cloned()),
            (json!(false), None),
            "negative: nothing warns by it"
        );
    }

    #[test]
    fn a_peak_of_an_engine_with_a_rule_of_its_own_is_only_shown() {
        let folder = TestFolder::new("peak-warn-ruled");
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"});
        let app = rig(&folder, &config, None);
        heard(&app, 4242, 60_000, 30_000);
        let said = ask(&app, &config, None).unwrap();
        assert_eq!(
            (said["state"].clone(), said["checked"].clone(), said["warn"].clone()),
            (json!("measured"), json!(false), json!(false))
        );
        assert_eq!(
            said["ram"],
            json!({"mib": 60_000, "at": 4_000}),
            "negative: no word of fitting, a peak of 60000 on a machine of 51814"
        );
        let custom = json!({"RUNNER": "custom", "COMMAND": "echo 1"});
        let app = rig(&TestFolder::new("peak-warn-custom"), &custom, None);
        heard(&app, 4242, 60_000, 30_000);
        assert_eq!(ask(&app, &custom, None).unwrap()["checked"], false, "negative: a typed command is no engine with no rule");
    }

    #[test]
    fn the_engines_with_no_rule_are_the_ones_the_owner_named() {
        let folder = TestFolder::new("peak-warn-rows");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
        let checked = |runner: &str| PeakWarning::checked(&app, &BuildFields::of_value(&json!({"RUNNER": runner})), "");
        for runner in ["llama-server", "prism", "basalt", "strata", "vllm", "custom"] {
            assert!(!checked(runner), "negative: {runner} has a rule of its own or is no engine");
        }
        for runner in ["voice-clone", "whisper", "moonshine", "seamless", "transcribe", "translate"] {
            assert!(checked(runner), "{runner} has no rule of its own for its memory");
        }
    }

    #[test]
    fn the_row_of_a_machine_shows_the_peak_and_weighs_nothing() {
        let folder = TestFolder::new("peak-shown");
        let config = json!({"RUNNER": "polystrata"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        app.admin.saving(|doc| {
            Topology::of(doc).put_slot(CELL, json!({"id": CELL, "hostId": "box", "config": config, "engineId": id}));
        });
        let slot = |app: &App| app.admin.change(|doc| Topology::of(doc).slot(CELL));
        let slot_before = slot(&app);
        assert_eq!(
            PeakWarning::shown(&app, "box", CELL, &slot_before),
            Some(json!({"state": "unmeasured", "checked": true, "ram": null, "cards": null, "warn": false})),
            "an engine with no rule that never ran says its consumption is unknown"
        );
        // 60000 MiB of memory is above the 51814 the machine has to give: weighed, it would warn; shown, it only says what it held.
        heard(&app, 4242, 60_000, 30_000);
        let shown = PeakWarning::shown(&app, "box", CELL, &slot(&app)).unwrap();
        assert_eq!(
            shown,
            json!({"state": "measured", "checked": true, "ram": {"mib": 60_000, "at": 4_000},
                "cards": [{"card": 0, "mib": 30_000, "at": 4_000}], "warn": false}),
            "negative: a row of a page is no start, so it says no need, no room and no warning"
        );
        let llama = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"});
        let app = rig(&TestFolder::new("peak-shown-llama"), &llama, None);
        let slot = app.admin.change(|doc| Topology::of(doc).slot(CELL));
        assert_eq!(
            PeakWarning::shown(&app, "box", CELL, &slot),
            None,
            "negative: an engine with a rule, never run, draws nothing"
        );
    }

    /// I3: the row of a measured peak carries the figure the cell window calls «calculated» for the same build, so that a page can mark a peak
    /// above it. The figure is the plan's own (need, else promise), kept by the build's print: the plan is asked once, not at each reading.
    #[test]
    fn the_row_of_a_measured_peak_carries_what_the_plan_calculates_and_only_for_a_peak_that_stands() {
        let folder = TestFolder::new("peak-calc");
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto",
            "PARALLEL": "1", "CACHE_RAM": "0"});
        let app = rig(&folder, &config, None);
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap().set_len(48 * 1024 * 1024 * 1024).unwrap();
        let slot = |app: &App| app.admin.change(|doc| Topology::of(doc).slot(CELL));
        let asked = CellRamPlan::asked(
            &app,
            &json!({"config": config, "hostId": "box", "cellId": CELL}),
            "box",
            &PlannedCell::Named(CELL.to_string()),
        )
        .unwrap();
        report(&app, 20_000);
        let calc = CellRamPlan::calculated_mib(&asked).expect("a 48 GiB model on a 24 GiB card has a figure in memory");
        assert!(PeakWarning::shown(&app, "box", CELL, &slot(&app)).is_none(), "an engine with a rule, never run, draws nothing");
        heard(&app, 4242, 60_000, 30_000);
        let shown = PeakWarning::shown(&app, "box", CELL, &slot(&app)).unwrap();
        assert_eq!(shown["state"], "measured");
        assert_eq!(shown["ram"]["calcMiB"], json!(calc), "the window's figure for the same build: {shown}");
        assert_eq!(PeakWarning::shown(&app, "box", CELL, &slot(&app)).unwrap(), shown, "and the same at the next reading");
        let held = app.slot_sizes.calc.of(CELL, "other".to_string(), app.now(), || Some(1));
        assert_eq!(held, Some(1), "kept by what it was worked out under: another key is worked out again");
        // The build's settings change: its peak is stale, which is shown and decides nothing — and no calculation is put beside it.
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let mut moved = topology.slot(CELL);
            moved["config"]["N_GPU_LAYERS"] = json!("0");
            topology.put_slot(CELL, moved);
        });
        let stale = PeakWarning::shown(&app, "box", CELL, &slot(&app)).unwrap();
        assert_eq!(stale["state"], "stale");
        assert!(stale["ram"].get("calcMiB").is_none(), "negative: a stale peak has no figure beside it: {stale}");
        // A build whose plan says nothing — a custom launch — has a peak and no figure, never a nought.
        let folder = TestFolder::new("peak-calc-none");
        let poly_config = json!({"RUNNER": "polystrata"});
        let app = rig(&folder, &poly_config, None);
        let id = poly(&app);
        adopt(&app, &id);
        report(&app, 20_000);
        heard(&app, 4242, 60_000, 30_000);
        let shown = PeakWarning::shown(&app, "box", CELL, &app.admin.change(|doc| Topology::of(doc).slot(CELL))).unwrap();
        assert!(shown["ram"].get("calcMiB").is_none(), "negative: no figure from the plan, none said: {shown}");
    }

    /// I4: the plan reads the machine's live figures (what its cards have free), which a controller has only from its machine's report, and
    /// which move. So the row asks the plan only once the machine has reported since this controller began, and keeps the figure five minutes.
    #[test]
    fn the_figure_of_a_row_waits_for_the_machine_s_report_and_lives_five_minutes() {
        let folder = TestFolder::new("peak-calc-life");
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m/q.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto",
            "PARALLEL": "1", "CACHE_RAM": "0"});
        let clock = HandClock::at(5_000);
        let app = rig_on(&folder, &config, None, clock.clone());
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap().set_len(48 * 1024 * 1024 * 1024).unwrap();
        let slot = |app: &App| app.admin.change(|doc| Topology::of(doc).slot(CELL));
        let calc = |app: &App| {
            let body = json!({"config": config, "hostId": "box", "cellId": CELL});
            CellRamPlan::calculated_mib(&CellRamPlan::asked(app, &body, "box", &PlannedCell::Named(CELL.to_string())).unwrap())
        };
        let row = |app: &App| PeakWarning::shown(app, "box", CELL, &slot(app)).unwrap()["ram"]["calcMiB"].as_i64();
        report(&app, 1_000);
        let (crowded, roomy) = (calc(&app), {
            report(&app, 20_000);
            calc(&app)
        });
        assert!(
            crowded.is_some() && roomy.is_some() && crowded > roomy,
            "the figure moves with the room on the card: {crowded:?} {roomy:?}"
        );
        // The controller has begun again: the machine's record comes from the file, with its figures and no moment.
        app.admin.saving(|doc| {
            Topology::of(doc).hosts().insert("box".to_string(), machine(20_000));
        });
        heard(&app, 4242, 60_000, 30_000);
        assert_eq!(row(&app), None, "negative: before the machine's report there is no figure, and nothing is kept");
        report(&app, 1_000);
        assert_eq!(row(&app), crowded, "the first reading after the report works the figure out, from the room it reported");
        assert!(row(&app).unwrap() < 60_000, "a peak above the figure is red on the page: the figure is under it");
        report(&app, 20_000);
        clock.pass(299);
        assert_eq!(row(&app), crowded, "negative: the room changed, and the figure stands until its time is out");
        clock.pass(2);
        assert_eq!(row(&app), roomy, "after five minutes the next reading works it out again");
    }

    /// A figure the plan said none of is kept as long as one it said: a build the plan says nothing of is not asked at every reading, and not
    /// asked never again either.
    #[test]
    fn a_kept_figure_and_a_kept_nothing_both_live_five_minutes_and_a_new_print_works_at_once() {
        let memory = crate::topology::server::SlotSizeMemory::default().calc;
        let asked = std::cell::Cell::new(0);
        let work = |figure| {
            asked.set(asked.get() + 1);
            figure
        };
        assert_eq!(memory.of(CELL, "k".to_string(), 1_000.0, || work(None)), None);
        assert_eq!(memory.of(CELL, "k".to_string(), 1_299.0, || work(Some(7))), None, "the nothing stands within its time");
        assert_eq!(asked.get(), 1);
        assert_eq!(memory.of(CELL, "k".to_string(), 1_301.0, || work(Some(7))), Some(7), "and is worked out again after it");
        assert_eq!(
            memory.of(CELL, "k".to_string(), 1_600.0, || work(Some(8))),
            Some(7),
            "negative: a figure's time runs from when it was worked out"
        );
        assert_eq!(
            memory.of(CELL, "other".to_string(), 1_601.0, || work(Some(9))),
            Some(9),
            "another print works at once, whatever the time"
        );
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn the_board_carries_the_peak_on_the_row_of_its_cell() {
        let folder = TestFolder::new("peak-board");
        let config = json!({"RUNNER": "polystrata"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        app.admin.saving(|doc| {
            Topology::of(doc).put_slot(CELL, json!({"id": CELL, "hostId": "box", "config": config, "engineId": id}));
        });
        crate::fleet::reports::FleetReads::of(&app)
            .record(&json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.5"}}), false)
            .unwrap();
        let row = |app: &App| {
            let board = crate::topology::TopologyState::of(app).state(false).unwrap();
            let rows = board["nodes"][0]["servers"].as_array().cloned().unwrap_or_default();
            rows.into_iter().find(|row| row["cellId"] == CELL).unwrap_or(Value::Null)
        };
        assert_eq!(row(&app)["peak"]["state"], "unmeasured", "a row of an engine with no rule that never ran says so");
        heard(&app, 4242, 20_000, 10_000);
        let said = row(&app)["peak"].clone();
        assert_eq!(
            (said["state"].clone(), said["ram"]["mib"].clone(), said["cards"][0]["mib"].clone()),
            (json!("measured"), json!(20_000), json!(10_000))
        );
        assert_eq!(said.get("warn"), Some(&json!(false)));
        // A row of an engine with a rule that never ran has no `peak` key at all: nothing is not a peak of nothing.
        let llama = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"});
        let app = rig(&TestFolder::new("peak-board-llama"), &llama, None);
        crate::fleet::reports::FleetReads::of(&app)
            .record(&json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.5"}}), false)
            .unwrap();
        assert!(row(&app).is_object() && row(&app).get("peak").is_none(), "negative: {}", row(&app));
    }

    /// The build `CELL` keeps `values` (alias ID → value), as a build on values does.
    fn on_values(app: &App, values: &Value) {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            Coerce::put(topology.find_slot(CELL).unwrap(), "values", values.clone());
        });
    }

    /// What the cell window asks of a build it holds (`ram-plan.js` RamPlanAsk): its fields, the role words of its values laid over them
    /// (`roleWords`, a view that is never saved), and — for a build on values — its `values` and `engineId`.
    fn window(config: &Value, values: Option<&Value>, engine_id: &str) -> Value {
        let mut config = config.clone();
        if let Some(values) = values {
            config["roleWords"] = json!({"ctx": values["a1"].clone()});
        }
        let mut body = json!({"hostId": "box", "cellId": CELL, "config": config});
        if let Some(values) = values {
            body["values"] = values.clone();
        }
        if !engine_id.is_empty() {
            body["engineId"] = json!(engine_id);
        }
        body
    }

    #[test]
    fn the_window_of_a_build_on_values_asks_by_its_values_and_its_peak_stands() {
        let folder = TestFolder::new("peak-warn-window-values");
        let config = json!({"RUNNER": "polystrata", "MODEL_FILE": "m.gguf"});
        let values = json!({"a1": "32768"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        adopt(&app, &id);
        on_values(&app, &values);
        heard(&app, 4242, 60_000, 30_000);
        let of = |body: &Value| PeakWarning::of_form(&app, body, "box", &PlannedCell::Named(CELL.to_string())).unwrap();
        let said = of(&window(&config, Some(&values), &id));
        assert_eq!(
            (said["state"].clone(), said["warn"].clone()),
            (json!("measured"), json!(true)),
            "the window says the values and the engine ID of its build, the roles it lays over its fields are no setting: measured, and it warns"
        );
        let said = of(&window(&config, None, &id));
        assert_eq!(
            (said["state"].clone(), said["warn"].clone()),
            (json!("stale"), json!(false)),
            "negative: a window that says no values asks of another build — a peak of the build on values is no peak of it"
        );
        let said = of(&window(&config, Some(&json!({"a1": "65536"})), &id));
        assert_eq!(
            said["state"], "stale",
            "negative: a value changed in the window is another build, whose peak is not measured yet"
        );
    }

    #[test]
    fn a_companion_file_the_build_saved_is_part_of_its_print_and_a_form_that_blanks_it_asks_of_another_build() {
        let folder = TestFolder::new("peak-warn-window-companion");
        let saved = "O/o/IQ2_XS/mtp-q2_0.gguf";
        let config = json!({"RUNNER": "polystrata", "MODEL_FILE": "m.gguf", "SPEC_DRAFT_MODEL_FILE": saved});
        let values = json!({"a1": "32768"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        adopt(&app, &id);
        on_values(&app, &values);
        heard(&app, 4242, 60_000, 30_000);
        let state = |config: &Value| {
            let body = window(config, Some(&values), &id);
            PeakWarning::of_form(&app, &body, "box", &PlannedCell::Named(CELL.to_string())).unwrap()["state"].clone()
        };
        assert_eq!(state(&config), "measured", "the window that asks with the file as saved asks of the saved build");
        // What the cell form did by itself before issue #712 (I6): a companion its engine takes none of was put right to the model's own
        // suggestion — none — at every opening, and the build was another build to the controller.
        assert_eq!(state(&json!({"RUNNER": "polystrata", "MODEL_FILE": "m.gguf", "SPEC_DRAFT_MODEL_FILE": ""})), "stale");
        assert_eq!(
            state(&json!({"RUNNER": "polystrata", "MODEL_FILE": "m.gguf", "SPEC_DRAFT_MODEL_FILE": "O/o/other/mtp.gguf"})),
            "stale",
            "negative: a file the operator picked is another build: its peak is not measured yet"
        );
    }

    #[test]
    fn a_window_of_another_engine_id_than_the_peak_was_measured_under_only_shows_it() {
        let folder = TestFolder::new("peak-warn-engine-id");
        let config = json!({"RUNNER": "polystrata"});
        let app = rig(&folder, &config, None);
        let id = poly(&app);
        adopt(&app, &id);
        heard(&app, 4242, 60_000, 30_000);
        let said = ask(&app, &config, Some(&id)).unwrap();
        assert_eq!(
            (said["state"].clone(), said["warn"].clone()),
            (json!("measured"), json!(true)),
            "the same engine ID: weighed, and above the bound"
        );
        assert_eq!(
            ask(&app, &config, None).unwrap()["state"],
            "measured",
            "a window that says no engine ID asks of the build as it is saved: its own ID, not none"
        );
        // The window moves the build to the next version of the engine, before it is saved: its peak is the version before's.
        let said = ask(&app, &config, Some("E99")).unwrap();
        assert_eq!(said["state"], "stale");
        assert_eq!(
            (said["warn"].clone(), said["ram"].clone()),
            (json!(false), json!({"mib": 60_000, "at": 4_000})),
            "negative: shown, and no warning by the figures of another version"
        );
    }
}
