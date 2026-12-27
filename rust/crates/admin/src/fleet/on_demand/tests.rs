//! The on-demand groups of issue #301 on a controller of the test's own: a machine of two cards, as the first group's is (card 0 another,
//! card 1 the one the group shares), with three assemblies on card 1 — one that loads on one card pinned by its ENV, as Basalt does, a
//! second of the same kind, as Strata, and a llama.cpp one whose DEVICE names the card. Each rule of a group is held here with the
//! request that breaks it.

use super::admission::Gone;
use super::beside::MachineStarts;
use super::demand::{Demand, OutputDemand};
use super::leaving::Leaving;
use super::switch::{GroupSwap, SwapPhase};
use super::*;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::{AssemblyRuns, KeptCells};
use crate::fleet::start::ScoutStart;
use crate::paths::HostIds;
use crate::tests::{HandClock, PinsHeld, StandIn, TestApp, TestFolder};
use std::sync::Arc;

/// The three assemblies of the group, as the first group's are laid (Papyrus `caravan-on-demand-models`).
const PINNED: &str = "cbb38981c";
const SECOND: &str = "cb927c2fa";
const LLAMA: &str = "c110e3740";

/// A controller that has heard machine `hotel` (GPU 0 and GPU 1) and machine `india` (one card) and machine `julia` (one card, whose
/// operator never chose a fast disk for it), each holding every engine as its package installs it (`PinsHeld`, #424), and keeps the
/// three assemblies.
fn controller(name: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(&format!("on-demand-{name}"));
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let card =
        |index: i64, name: &str| json!({"index": index, "uuid": format!("GPU-{index}"), "name": name, "memoryTotalMiB": 32_607});
    // An assembly of a group keeps its files on the group's machine's fast disk (issue #303): the copies are asked of its shelf at the
    // moment the assembly joins the group. `hotel` and `india` are machines whose operator chose that disk; `julia` is one where nobody
    // did, and a group there is refused in words. What the shelf brings is asked of the machine's scout, which this controller of a test
    // has none of: those asks are what the answers say they are, and a start brings the copies as it always did.
    let shelf = |folder: &str, chosen: bool| json!({"keep": 1, "work": {"dir": folder, "chosen": chosen}});
    for (host, gpus, work) in [
        ("hotel", json!([card(0, "NVIDIA GeForce RTX 3090"), card(1, "NVIDIA GeForce RTX 5090")]), shelf("/nvme/work", true)),
        ("india", json!([card(0, "NVIDIA GeForce RTX 4090")]), shelf("/nvme/work", true)),
        ("julia", json!([card(0, "NVIDIA GeForce RTX 3090")]), shelf("/home/u/slow", false)),
    ] {
        let said = json!({"host": {"id": host, "name": host}, "gpus": gpus, "modelCache": work, "installedEngines": PinsHeld::list(&app.runners)});
        FleetReads::of(&app).record(&said, false).unwrap();
    }
    for (cell, config) in [
        (
            PINNED,
            json!({"RUNNER": "basalt", "MODEL_FILE": "sierra/Flash-Basalt", "ENV": "CUDA_VISIBLE_DEVICES=1", "MODEL_NAME": "sierra-basalt"}),
        ),
        (
            SECOND,
            json!({"RUNNER": "strata", "MODEL_FILE": "sierra/Flash-GGUF/Q4/flash-Q4.gguf", "ENV": "CUDA_VISIBLE_DEVICES=1"}),
        ),
        (LLAMA, json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA1", "CTX_SIZE": "262144"})),
    ] {
        assembly(&app, "hotel", cell, config);
    }
    (folder, app)
}

fn assembly(app: &App, host: &str, cell: &str, config: Value) {
    ServerCells::of(app).fixture_slot(host, cell, Some(&config), None, None).unwrap();
}

/// A model the controller can offer to a new group, on the test's local disk.
fn available_model(app: &App, cell: &str) {
    let file = app.admin.read(|doc| crate::fleet::machine_cells::SlotModel::path(app, &doc["topology"]["serverSlots"][cell]));
    let path = app.models_dir().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"model").unwrap();
}

fn desk(app: &App) -> OnDemandGroups<'_> {
    OnDemandGroups::of(app)
}

/// The words and the status of a refusal.
fn refused(said: Result<Value, AppError>) -> (u16, String) {
    let error = said.unwrap_err();
    (error.status, error.message)
}

/// The cards of an assembly never measured, on GPU 1 by its settings, in a group of GPU 1 (issue #356): its settings' card takes it,
/// unweighed — «not measured», by its code (issue #375), never «fits».
fn settings_fit() -> Value {
    json!({"by": "settings", "fixed": "its last run was not measured as it stands", "fixedReason": "unmeasured", "needMiB": null,
        "takes": [1], "refused": [], "words": null})
}

fn made(app: &App, cards: Value, cells: &[&str]) -> Value {
    desk(app).create(&json!({"hostId": "hotel", "cards": cards, "cellIds": cells})).unwrap()["group"].clone()
}

/// A group made and switched on by the operator, as a group is made off (issue #460): for the rules of a group switched on.
fn made_on(app: &App, cards: Value, cells: &[&str]) -> Value {
    let id = made(app, cards, cells)["id"].as_str().unwrap().to_string();
    desk(app).switch(&json!({"groupId": id, "on": true})).unwrap()["group"].clone()
}

/// The row of an assembly of a group switched off that a request would take nowhere: its mark and its course say the group is off.
fn off_row() -> Value {
    json!({"mark": "off", "card": null, "goes": {"card": null, "reason": "off"}, "queue": null, "waits": null})
}

#[test]
fn a_group_of_three_assemblies_saves_and_reads_back() {
    let (folder, app) = controller("three");
    let group = made(&app, json!([1]), &[PINNED, SECOND, LLAMA]);
    let id = group["id"].as_str().unwrap().to_string();
    assert!(id.starts_with('g') && id.len() == 9, "g and eight hex digits: {id}");
    let unmeasured = json!({"state": "unmeasured"});
    // Off, as a group is made (issue #460): its assemblies take no card, and a request goes nowhere. The proxy has said nothing of their
    // requests here (`queue` null), so nothing is said to wait (issue #302). The output is the id the machine's entry names the assembly
    // by — the same id Routing keys its model by (issue #304).
    let cell = |cell: &str, name: &str| {
        let mut row = json!({"cellId": cell, "output": MachineOutputs::output_id("hotel", name), "name": name,
            "lastRun": unmeasured, "cardFit": settings_fit()});
        Coerce::extend(&mut row, &off_row());
        row
    };
    let lane = json!({"state": "no-proxy", "holders": [], "next": null, "since": null});
    let mut switch = lane.clone();
    Coerce::extend(
        &mut switch,
        &json!({"lanes": [{"state": "no-proxy", "holders": [], "next": null, "since": null, "card": 1}], "history": []}),
    );
    let expected = json!({
        "id": id, "hostId": "hotel", "cards": [1], "sliceMinutes": 5, "waitSeconds": 10, "createdAt": 1_000, "on": false,
        "cells": [cell(PINNED, "sierra-basalt"), cell(SECOND, "flash-Q4"), cell(LLAMA, "mini-Q4")], "switch": switch, "heldBy": [],
        "admits": [],
    });
    assert_eq!(
        group, expected,
        "the slice and the wait take the owner's defaults, 5 min and 10 s; made on a free card, it is made off all the same (issue #460)"
    );
    assert_eq!(desk(&app).list("").unwrap(), json!({"ok": true, "groups": [expected.clone()]}));
    assert_eq!(desk(&app).list("hotel").unwrap()["groups"], json!([expected.clone()]), "the groups of its machine");
    assert_eq!(desk(&app).list("india").unwrap()["groups"], json!([]), "negative: not another machine's");
    app.admin.save().unwrap();
    let kept: Value = serde_json::from_slice(&std::fs::read(app.admin.store().path()).unwrap()).unwrap();
    assert_eq!(kept["topology"]["onDemandGroups"][&id]["cellIds"], json!([PINNED, SECOND, LLAMA]), "the file keeps it");
    drop(app);
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
    assert_eq!(desk(&app).list("").unwrap()["groups"], json!([expected]), "and a restart reads it back");
}

#[test]
fn a_single_card_group_can_take_a_build_with_splitting_turned_off() {
    use crate::domain::{aliases::Aliases, engine_ids::EngineIds};
    let (_folder, app) = controller("unsplit");
    app.admin.saving(|doc| {
        let table = Aliases::ready(doc, &app.runners, &app.alias_ids).unwrap();
        let id = |role: &str| {
            table["aliases"].as_array().unwrap().iter().find(|row| row["role"] == role).unwrap()["id"].as_str().unwrap()
        };
        let engine = EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap().number;
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(LLAMA).unwrap();
        slot["engineId"] = json!(engine);
        slot["config"]["DEVICE"] = json!("CUDA0,CUDA1");
        slot["values"] = json!({(id("gpu-split-mode")):"none",(id("primary-gpu")):"1"});
    });
    let group = made(&app, json!([1]), &[LLAMA]);
    assert_eq!(group["cells"][0]["cellId"], LLAMA);
    assert_eq!(group["cells"][0]["cardFit"]["takes"], json!([1]));
}

/// Issue #317: an assembly whose runner a pin moves joins a group whatever card its settings name — the group puts it on the card it
/// fits; one that lands on several cards at once, on none, or whose runner is not moved (vLLM) joins only on the group's cards.
#[test]
fn an_assembly_placed_on_another_card_is_refused_in_words() {
    let (_folder, app) = controller("cards");
    let id = made(&app, json!([1]), &[])["id"].as_str().unwrap().to_string();
    let add = |cell: &str| desk(&app).add(&json!({"groupId": id, "cellId": cell}));
    let gone = add("c0a1b2c3e").unwrap_err();
    assert_eq!(
        (gone.status, said(&gone).0.as_str()),
        (404, "cellGone"),
        "one deleted from another tab since the page read the machine"
    );
    assembly(&app, "hotel", "c0a1b2c3e", json!({"MODEL_FILE": "a/b.gguf"}));
    assert_eq!(
        refused(add("c0a1b2c3e")),
        (409, "b must name both cards explicitly".to_string()),
        "llama.cpp with no DEVICE splits over every card it sees"
    );
    assembly(
        &app,
        "hotel",
        "c0a1b2c3a",
        json!({"RUNNER": "vllm", "VLLM_MODEL": "sierra/Cosmos/", "ENV": "CUDA_VISIBLE_DEVICES=0"}),
    );
    assert_eq!(
        refused(add("c0a1b2c3a")),
        (409, "sierra runs on GPU 0, the group holds GPU 1".to_string()),
        "vLLM is not moved: its settings' card alone (the owner, 2026-11-30)"
    );
    assembly(&app, "hotel", "c0a1b2c40", json!({"MODEL_FILE": "a/c.gguf", "N_GPU_LAYERS": "0"}));
    assert!(refused(add("c0a1b2c40")).1.contains("runs on the processor"), "an assembly of no card has none to share");
    assembly(&app, "hotel", "c0a1b2c41", json!({"RUNNER": "custom", "COMMAND": "serve.sh"}));
    assert!(refused(add("c0a1b2c41")).1.contains("its settings do not say"), "a command of the operator's own says no card");
    assembly(&app, "hotel", "c0a1b2c3d", json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "on-zero"}));
    assembly(&app, "hotel", "c0a1b2c3f", json!({"RUNNER": "basalt", "MODEL_FILE": "sierra/Other-Basalt", "MODEL_NAME": "other"}));
    assembly(&app, "hotel", "c0a1b2c42", json!({"MODEL_FILE": "a/d.gguf", "DEVICE": "CUDA1"}));
    for cell in ["c0a1b2c3d", "c0a1b2c3f", "c0a1b2c42"] {
        assert!(add(cell).is_ok(), "negative: llama.cpp on GPU 0, Basalt unpinned, one on the group's own card: {cell}");
    }
    let kept = desk(&app).list("").unwrap()["groups"][0]["cells"].clone();
    assert_eq!(kept.as_array().map(Vec::len), Some(3), "no refused assembly joined: {kept}");
}

/// Issue #454, the mock-ups of #453 the owner took on 2026-12-02: a machine has a group on each card it gives one — not one group a
/// machine any more —, a card is one group's at most, and an assembly one group's.
#[test]
fn an_assembly_is_one_group_s_and_a_card_is_one_group_s() {
    let (_folder, app) = controller("one-group");
    let first = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let taken = desk(&app).create(&json!({"hostId": "hotel", "cards": [1]})).unwrap_err();
    assert_eq!(
        (taken.status, taken.message.clone()),
        (409, format!("GPU 1 of hotel is in the group {first} already: a card is one group's at most"))
    );
    assert_eq!(
        said(&taken),
        ("onDemandCardTaken".to_string(), json!({"card": "GPU 1", "group": first})),
        "in the page's language too"
    );
    let second = desk(&app).create(&json!({"hostId": "hotel", "cards": [0]})).unwrap()["group"].clone();
    assert_eq!(
        (second["hostId"].clone(), second["cards"].clone(), second["on"].clone()),
        (json!("hotel"), json!([0]), json!(false)),
        "a second group beside the first, on the machine's other card, made off as every group is (issue #460)"
    );
    let ids: Vec<Value> =
        desk(&app).list("hotel").unwrap()["groups"].as_array().unwrap().iter().map(|group| group["id"].clone()).collect();
    assert_eq!(ids, vec![json!(first), second["id"].clone()], "both, in the order they were made");
    let elsewhere = desk(&app).add(&json!({"groupId": second["id"], "cellId": PINNED})).unwrap_err();
    assert_eq!(
        (elsewhere.status, elsewhere.message.clone()),
        (409, format!("{PINNED} is in the group {first} already: an assembly is in one group at most"))
    );
    assert_eq!(said(&elsewhere), ("onDemandJoinOtherGroup".to_string(), json!({"cell": PINNED, "group": first})));
    assert_eq!(
        refused(desk(&app).add(&json!({"groupId": first, "cellId": PINNED}))).1,
        format!("{PINNED} is in this group already")
    );
    assembly(&app, "india", "c0a1b2c50", json!({"MODEL_FILE": "a/e.gguf", "DEVICE": "CUDA0"}));
    let asked_twice = desk(&app).create(&json!({"hostId": "india", "cards": [0], "cellIds": ["c0a1b2c50", "c0a1b2c50"]}));
    assert_eq!(refused(asked_twice), (409, "c0a1b2c50 is in this group already".to_string()), "an assembly named twice");
    assert_eq!(desk(&app).list("india").unwrap()["groups"], json!([]), "negative: nothing is made of that request");
}

#[test]
fn two_assemblies_of_one_name_are_not_one_group_s() {
    let (_folder, app) = controller("twins");
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    assembly(
        &app,
        "hotel",
        "c0a1b2c3d",
        json!({"RUNNER": "strata", "MODEL_FILE": "x", "ENV": "CUDA_VISIBLE_DEVICES=1", "MODEL_NAME": "sierra-basalt"}),
    );
    assert_eq!(
        refused(desk(&app).add(&json!({"groupId": id, "cellId": "c0a1b2c3d"}))),
        (
            409,
            "c0a1b2c3d answers to «sierra-basalt» at the entry, and so does cbb38981c of the group: a client could not tell them apart — give one of them a name of its own (MODEL_NAME)"
                .to_string()
        )
    );
    assembly(
        &app,
        "hotel",
        "c0a1b2c3d",
        json!({"RUNNER": "strata", "MODEL_FILE": "x", "ENV": "CUDA_VISIBLE_DEVICES=1", "MODEL_NAME": "sierra-strata"}),
    );
    assert!(desk(&app).add(&json!({"groupId": id, "cellId": "c0a1b2c3d"})).is_ok(), "negative: a name of its own joins");
    // Issue #302: an assembly of no group, of the machine, by the name of one that would join — the machine's entry would make them two
    // copies of one model, and the group's hold and stop would fall on the other too.
    assembly(&app, "hotel", "c0a1b2c3e", json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA0"}));
    assert_eq!(
        refused(desk(&app).add(&json!({"groupId": id, "cellId": LLAMA}))),
        (
            409,
            "c110e3740 answers to «mini-Q4» at the entry, and so does c0a1b2c3e of hotel: its entry would take them for copies of one model — give one of them a name of its own (MODEL_NAME)"
                .to_string()
        )
    );
    assembly(&app, "india", "c0a1b2c3e", json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf"}));
    assert!(
        desk(&app).add(&json!({"groupId": id, "cellId": LLAMA})).is_ok(),
        "negative: one of that name on another machine is no twin"
    );
}

#[test]
fn what_a_group_is_made_of_is_held_to_the_fleet() {
    let (_folder, app) = controller("fleet");
    let create = |body: Value| refused(desk(&app).create(&body));
    assert_eq!(create(json!({"cards": [1]})), (400, "hostId is required".to_string()));
    assert_eq!(
        create(json!({"hostId": "juliett", "cards": [0]})),
        (404, "no machine juliett: its scout never reported".to_string())
    );
    assert_eq!(create(json!({"hostId": "hotel", "cards": [2]})), (409, "hotel has no GPU 2: its cards are GPU 0, 1".to_string()));
    assert_eq!(create(json!({"hostId": "hotel"})).0, 400, "a group of no card");
    assert_eq!(create(json!({"hostId": "hotel", "cards": [1], "sliceMinutes": 0})).0, 400);
    assert_eq!(create(json!({"hostId": "hotel", "cards": [1], "waitSeconds": 121})).0, 400);
    FleetReads::of(&app).record(&json!({"host": {"id": "kilo", "name": "kilo"}, "gpus": []}), false).unwrap();
    assert_eq!(
        create(json!({"hostId": "kilo", "cards": [0]})).1,
        "kilo has reported no card: a group shares the cards of its machine"
    );
    assembly(&app, "india", "c0a1b2c3d", json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0"}));
    assert_eq!(
        create(json!({"hostId": "hotel", "cards": [1], "cellIds": ["c0a1b2c3d"]})),
        (409, "c0a1b2c3d is an assembly of india, the group is on hotel".to_string())
    );
    assert_eq!(create(json!({"hostId": "hotel", "cards": [1], "cellIds": ["c9999"]})).0, 404, "an assembly nobody keeps");
    assert_eq!(desk(&app).list("").unwrap()["groups"], json!([]), "negative: no refusal left a group behind");
    let raw = app.admin.read(|doc| doc["topology"].get(OnDemandGroups::SECTION).cloned());
    assert_eq!(raw, None, "negative: nor the section of groups, as a read would have made it (issue #85)");
}

#[test]
fn a_change_keeps_its_assemblies_on_the_group_s_cards() {
    let (_folder, app) = controller("change");
    let id = made(&app, json!([1]), &[PINNED, LLAMA])["id"].as_str().unwrap().to_string();
    let changed = desk(&app).change(&json!({"groupId": id, "sliceMinutes": 10, "waitSeconds": 30})).unwrap()["group"].clone();
    assert_eq!(
        (changed["sliceMinutes"].clone(), changed["waitSeconds"].clone(), changed["cards"].clone()),
        (json!(10), json!(30), json!([1]))
    );
    assembly(
        &app,
        "hotel",
        "c0a1b2c3a",
        json!({"RUNNER": "vllm", "VLLM_MODEL": "sierra/Cosmos/", "ENV": "CUDA_VISIBLE_DEVICES=1"}),
    );
    desk(&app).add(&json!({"groupId": id, "cellId": "c0a1b2c3a"})).unwrap();
    assert_eq!(
        refused(desk(&app).change(&json!({"groupId": id, "cards": [0]}))),
        (409, "sierra runs on GPU 1, the group holds GPU 0".to_string()),
        "new cards are held to every assembly of the group a pin does not move"
    );
    desk(&app).remove(&json!({"groupId": id, "cellId": "c0a1b2c3a"})).unwrap();
    assert_eq!(desk(&app).change(&json!({"groupId":id,"cards":[0,1]})).unwrap()["group"]["cards"], json!([0, 1]));
    assert!(desk(&app).change(&json!({"groupId":id,"cards":[0,1,2]})).is_err());
    assert_eq!(
        desk(&app).change(&json!({"groupId": id, "cards": [0]})).unwrap()["group"]["cards"],
        json!([0]),
        "another card: the group moves there, its assemblies a pin moves with it"
    );
    assert_eq!(refused(desk(&app).change(&json!({"groupId": id, "waitSeconds": "x"}))).0, 400);
    assert_eq!(refused(desk(&app).change(&json!({"groupId": id, "hostId": "india"}))).0, 409, "a group stays on its machine");
    assert_eq!(refused(desk(&app).change(&json!({"groupId": "g00000000"}))).0, 404);
    assert_eq!(refused(desk(&app).change(&json!({}))), (400, "groupId is required".to_string()));
    let kept = desk(&app).list("").unwrap()["groups"][0].clone();
    assert_eq!(
        (kept["sliceMinutes"].clone(), kept["cards"].clone()),
        (json!(10), json!([0])),
        "negative: a refusal changed nothing"
    );
}

#[test]
fn an_assembly_leaves_its_group_and_a_group_goes() {
    let (_folder, app) = controller("leave");
    let id = made(&app, json!([1]), &[PINNED, SECOND, LLAMA])["id"].as_str().unwrap().to_string();
    let removed = desk(&app).remove(&json!({"groupId": id, "cellId": SECOND})).unwrap();
    assert_eq!(
        removed["stopped"],
        json!({"sent": true, "hostId": "hotel", "ok": false, "error": "host hotel reported no scout address"}),
        "an assembly that leaves its group is stopped (issue #333): here no machine answers, and the answer says so"
    );
    let left = removed["group"]["cells"].clone();
    assert_eq!(
        left.as_array().map(|cells| cells.iter().map(|cell| cell["cellId"].clone()).collect()),
        Some(vec![json!(PINNED), json!(LLAMA)])
    );
    assert_eq!(
        refused(desk(&app).remove(&json!({"groupId": id, "cellId": SECOND}))).0,
        404,
        "negative: it is no assembly of it now"
    );
    assert!(ServerCells::of(&app).delete_slot(LLAMA));
    let cells = desk(&app).list("").unwrap()["groups"][0]["cells"].clone();
    let mut row = json!({"cellId": PINNED, "output": MachineOutputs::output_id("hotel", "sierra-basalt"), "name": "sierra-basalt",
        "lastRun": {"state": "unmeasured"}, "cardFit": settings_fit()});
    Coerce::extend(&mut row, &off_row());
    assert_eq!(cells, json!([row]), "a deleted assembly leaves its group");
    ServerCells::of(&app).move_host_cells(&json!({"from": "hotel", "to": "lima"})).unwrap();
    assert_eq!(desk(&app).list("lima").unwrap()["groups"][0]["id"], json!(id), "the group goes with its machine's assemblies");
    let gone = desk(&app).delete(&json!({"groupId": id})).unwrap();
    assert_eq!(
        (gone["ok"].as_bool(), gone["groupId"].as_str()),
        (Some(true), Some(id.as_str())),
        "a group deleted, its assemblies stay what they are"
    );
    // The shelf of the machine they came from is told to stop holding them, and no file of theirs is asked of anyone: what lies there stays
    // there, and a trim that needs the place may take it from now on (issue #303).
    assert_eq!(gone["copies"]["machine"], "lima", "said of the machine the groups lived on: {gone}");
    assert_eq!(refused(desk(&app).delete(&json!({"groupId": id}))).0, 404, "negative: deleted once");
    assert_eq!(desk(&app).list("").unwrap()["groups"], json!([]));
}

/// The slot of `cell` named another machine's, as a move of it leaves it (`ServerCells::move_host_cells`), its group's record kept.
fn moved(app: &App, cell: &str, host: &str) {
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(cell).unwrap(), "hostId", json!(host)));
}

/// What leaving the group would do to `cell` of the group `id`, read as the removal reads it.
fn leaving(app: &App, id: &str, cell: &str) -> Leaving {
    app.admin.read(|doc| {
        let kept = Kept::of(doc);
        Leaving::of(kept.standing(&kept.group(id).unwrap(), cell))
    })
}

/// Issue #354: an assembly moved to another machine is a `gone` row of its group, «this assembly is no longer on the machine». Its
/// removal clears the row and sends no stop: not to the machine its slot names now, where it may serve, nor anywhere else.
#[test]
fn a_moved_assembly_leaves_its_group_with_no_stop_on_its_new_machine() {
    let (_folder, app) = controller("leave-moved");
    let id = made(&app, json!([1]), &[PINNED, SECOND])["id"].as_str().unwrap().to_string();
    moved(&app, SECOND, "india");
    let row = desk(&app).list("hotel").unwrap()["groups"][0]["cells"][1].clone();
    assert_eq!(row, json!({"cellId": SECOND, "gone": "an assembly of india now"}), "the row the operator presses on");
    let leaves = leaving(&app, &id, SECOND);
    assert_eq!(leaves, Leaving::Kept(Gone::Elsewhere("india".to_string())));
    let line = leaves.line(SECOND, &id);
    assert!(!line.contains("stops on"), "negative: the journal names no machine a stop went to: {line}");
    let removed = desk(&app).remove(&json!({"groupId": id, "cellId": SECOND})).unwrap();
    assert_eq!(
        removed["stopped"],
        json!({"sent": false, "why": format!("{SECOND}: an assembly of india now — only its record left the group, nothing was stopped")}),
        "no stop sent, said in words: one sent to india would answer «host india reported no scout address» here"
    );
    let left = removed["group"]["cells"].as_array().unwrap().iter().map(|cell| cell["cellId"].clone()).collect::<Vec<_>>();
    assert_eq!(left, vec![json!(PINNED)], "its record left the group");
    let slot = app.admin.read(|doc| Kept::of(doc).slot(SECOND).cloned()).unwrap();
    assert_eq!(slot["hostId"], json!("india"), "negative: the assembly itself stays where it was moved");
    assert_eq!(
        Leaving::of(Err(Gone::Missing)).act(&app, SECOND)["sent"],
        json!(false),
        "a deleted one is stopped nowhere either"
    );
}

/// Issue #354, the other side: an assembly on its group's machine still stops when it leaves (issue #333), and the stop goes to that
/// machine, the one the reading under the removal's lock named.
#[test]
fn an_assembly_on_its_group_s_machine_stops_there_when_it_leaves() {
    let (_folder, app) = controller("leave-here");
    let id = made(&app, json!([1]), &[PINNED, SECOND])["id"].as_str().unwrap().to_string();
    let leaves = leaving(&app, &id, SECOND);
    assert_eq!(leaves, Leaving::Stops { host: "hotel".to_string() });
    assert_eq!(leaves.line(SECOND, &id), format!("[on-demand] {SECOND} taken out of the group {id}: it stops on hotel"));
    let removed = desk(&app).remove(&json!({"groupId": id, "cellId": SECOND})).unwrap();
    assert_eq!(
        removed["stopped"],
        json!({"sent": true, "hostId": "hotel", "ok": false, "error": "host hotel reported no scout address"}),
        "the stop was sent to hotel: here no machine answers, and the answer says so"
    );
}

#[test]
fn after_a_start_the_group_says_what_its_assembly_took() {
    let (_folder, app) = controller("measured");
    made(&app, json!([1]), &[PINNED, SECOND]);
    let ready = json!({"at": 1_030, "healthSeconds": 29.5, "vramMiB": [{"card": 1, "mib": 32_000}], "ramMiB": 45_056});
    let node = json!({"id": PINNED, "running": true, "phase": "running", "pid": 77, "uptimeSec": 30, "ready": ready});
    let report = json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": [{"index": 1, "name": "NVIDIA GeForce RTX 5090"}], "llamaNodes": [node]});
    FleetReads::of(&app).record(&report, false).unwrap();
    let cells = desk(&app).list("hotel").unwrap()["groups"][0]["cells"].clone();
    let mut measured = json!({"state": "measured"});
    Coerce::extend(&mut measured, &ready);
    assert_eq!(cells[0]["lastRun"], measured, "its seconds to ready, its card's memory and the machine's, from its last run");
    assert_eq!(
        cells[1]["lastRun"],
        json!({"state": "unmeasured"}),
        "negative: an assembly that did not run has no figure, not a 0"
    );
}

#[test]
fn new_settings_of_an_assembly_of_a_group_keep_the_group_s_rules() {
    let (_folder, app) = controller("settings");
    made(&app, json!([1]), &[PINNED, LLAMA]);
    let save = |config: Value| {
        crate::fleet::cell_ops::CellOps::of(&app).save_config(&json!({"values": {}, "cellId": LLAMA, "config": config}), "")
    };
    let split = save(json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA0,CUDA1"}));
    assert_eq!(
        refused(split),
        (
            409,
            format!(
                "{LLAMA} is in the on-demand group {}: mini-Q4 runs on GPU 0, 1, the group holds GPU 1 — keep it on the group's cards, or take it out of the group first",
                group_of(&app)
            )
        )
    );
    let moved = save(json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA0"}));
    assert!(moved.is_ok(), "issue #317: another single card is the group's to move it from: {moved:?}");
    let twin = save(json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-basalt"}));
    assert!(refused(twin).1.ends_with(&format!(
        "it would answer to «sierra-basalt» at the entry, as {PINNED} of the group does — give it a name of its own"
    )));
    let window = save(json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA1", "CTX_SIZE": "131072"}));
    assert_eq!(window.unwrap()["cellId"], json!(LLAMA), "negative: settings that keep the rules are saved");
    let config = app.admin.change(|doc| Topology::of(doc).slot(LLAMA))["config"].clone();
    assert_eq!(config["CTX_SIZE"], json!("131072"), "and kept");
    assembly(&app, "hotel", "c0a1b2c3d", json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    let free = crate::fleet::cell_ops::CellOps::of(&app)
        .save_config(&json!({"values": {}, "cellId": "c0a1b2c3d", "config": {"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0"}}), "");
    assert!(free.is_ok(), "negative: an assembly of no group takes any card: {free:?}");
}

fn group_of(app: &App) -> String {
    desk(app).list("").unwrap()["groups"][0]["id"].as_str().unwrap().to_string()
}

/// The machine `hotel` reports these nodes now, beside its two cards and the processes on them.
fn report(app: &App, nodes: Value, apps: Value) {
    FleetReads::of(app).record(&hotel(nodes, apps), false).unwrap();
}

/// What the scout of `hotel` says of it: these nodes, beside its two cards and the processes on them.
fn hotel(nodes: Value, apps: Value) -> Value {
    let card = |index: i64| json!({"index": index, "uuid": format!("GPU-{index}"), "name": "NVIDIA GeForce RTX 5090"});
    json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": [card(0), card(1)], "llamaNodes": nodes, "computeApps": apps,
        // A scout says its shelves in every report, and the record keeps what the report says (issue #303): the fast disk a group's
        // assemblies live on is one of them.
        "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}})
}

fn running(cell: &str, pid: i64) -> Value {
    json!({"id": cell, "running": true, "phase": "running", "pid": pid, "pids": [pid]})
}

/// The refusal's key and its params, as a page says it in its language.
fn said(error: &AppError) -> (String, Value) {
    let answer = error.answer();
    (answer["key"].as_str().unwrap_or_default().to_string(), answer["params"].clone())
}

const OTHER: &str = "c0a1b2c3d";

/// Issue #460, the mock-ups of #453 the owner took on 2026-12-02, which turn around the decision of #333 of 2026-11-30 («собрал — она
/// работает»): a group is made off, its card free or held. Made on, an empty group held a free card for nobody — the start of an assembly
/// outside it refused there. The operator switches it on, and that is refused while an assembly outside it holds its card, with which card
/// and which assembly — «ждёт моей руки, при попытке включить группу — предупреждение». The caravan never stops that assembly for a group
/// that is off: the operator does.
#[test]
fn a_group_is_made_off_and_switched_on_only_while_no_assembly_outside_it_holds_its_card() {
    let (_folder, app) = controller("switch");
    assembly(&app, "hotel", "c0a1b2c40", json!({"MODEL_FILE": "a/d.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "sierra-zero"}));
    let free = made(&app, json!([0]), &[]);
    assert_eq!((free["on"].clone(), free["heldBy"].clone()), (json!(false), json!([])), "made on a free card, it is made off");
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"]["c0a1b2c40"].clone());
    assert!(
        desk(&app).lets_start("c0a1b2c40", &slot).is_ok(),
        "an empty group holds its free card for nobody: a start is let through"
    );
    desk(&app).switch(&json!({"groupId": free["id"], "on": true})).unwrap();
    let held = desk(&app).lets_start("c0a1b2c40", &slot).unwrap_err();
    assert_eq!(said(&held).0, "onDemandStartHeld", "negative: switched on, the group holds it: {}", held.message);
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    report(&app, json!([running(OTHER, 41)]), json!([]));
    let group = made(&app, json!([1]), &[PINNED]);
    let id = group["id"].as_str().unwrap().to_string();
    assert_eq!(
        group["on"],
        json!(false),
        "made on a card another holds, it is made off too: the warning comes when it is switched on"
    );
    assert_eq!(
        group["heldBy"],
        json!([{"cellId": OTHER, "name": "sierra-other", "cards": [1], "barred": null, "stopping": false}]),
        "and it says what holds them: before the group took the cards, it takes requests as ever"
    );
    let switch = |on: Value| desk(&app).switch(&json!({"groupId": id, "on": on}));
    let error = switch(json!(true)).unwrap_err();
    assert_eq!(
        (error.status, error.message.as_str()),
        (
            409,
            "the on-demand group GPU 1 cannot take its cards: GPU 1: «sierra-other» — an assembly outside the group holds them; stop it, then try again"
        )
    );
    assert_eq!(said(&error), ("onDemandCardsHeld".to_string(), json!({"group": "GPU 1", "held": "GPU 1: «sierra-other»"})));
    assert_eq!(desk(&app).list("").unwrap()["groups"][1]["on"], json!(false), "negative: a refusal switched nothing on");
    report(&app, json!([]), json!([]));
    assert_eq!(switch(json!(true)).unwrap()["group"]["on"], json!(true), "the operator stopped it: the group is on");
    assert_eq!(switch(json!(false)).unwrap()["group"]["on"], json!(false), "and off again, held or not");
    assert_eq!(refused(switch(json!("yes"))), (400, "on must be true or false".to_string()));
    assert_eq!(refused(desk(&app).switch(&json!({"groupId": "g00000000", "on": true}))).0, 404);
    assert_eq!(refused(desk(&app).switch(&json!({"on": true}))), (400, "groupId is required".to_string()));
}

/// Which cards an assembly of no group holds: its settings, and the cards its machine finds its processes on; what neither says is a
/// holder all the same. An assembly on another card, on the processor, stopped or failed holds none of the group's.
#[test]
fn what_holds_a_group_s_cards_is_read_off_the_settings_and_the_report() {
    let (_folder, app) = controller("holders");
    made_on(&app, json!([1]), &[PINNED]);
    let listed = || desk(&app).list("").unwrap()["groups"][0]["heldBy"].clone();
    // What holds the cards, here; why a holder takes no requests, and whether the controller stops it, are the tests of issue #355 below.
    let held = || {
        let mut rows = listed();
        for row in rows.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            row.remove("barred");
            row.remove("stopping");
        }
        rows
    };
    let config = |device: &str| json!({"MODEL_FILE": format!("a/{device}.gguf"), "DEVICE": device});
    for (cell, config) in [
        ("c0a1b2c40", config("CUDA0")),
        ("c0a1b2c41", json!({"MODEL_FILE": "a/cpu.gguf", "N_GPU_LAYERS": "0"})),
        ("c0a1b2c42", json!({"RUNNER": "custom", "COMMAND": "serve.sh", "MODEL_NAME": "own"})),
        ("c0a1b2c43", config("CUDA1")),
    ] {
        assembly(&app, "hotel", cell, config);
    }
    let failed = json!({"id": "c0a1b2c43", "running": false, "phase": "error", "lastError": "out of memory"});
    report(&app, json!([running("c0a1b2c40", 50), running("c0a1b2c41", 51), running(PINNED, 52), failed]), json!([]));
    assert_eq!(held(), json!([]), "negative: another card, the processor, the group's own assembly, a start that failed");
    let apps = json!([{"gpuUuid": "GPU-1", "pid": 50, "usedMiB": 900}, {"gpuUuid": "GPU-0", "pid": 50, "usedMiB": 20_000}]);
    report(&app, json!([running("c0a1b2c40", 50)]), apps);
    assert_eq!(
        held(),
        json!([{"cellId": "c0a1b2c40", "name": "CUDA0", "cards": [1]}]),
        "its settings say GPU 0, and its machine finds it on GPU 1 too: settings changed since its start"
    );
    report(&app, json!([running("c0a1b2c42", 53)]), json!([]));
    assert_eq!(held(), json!([{"cellId": "c0a1b2c42", "name": "own", "cards": null}]), "neither says: a holder, not a free card");
    assert_eq!(listed()[0]["barred"], Value::Null, "cards nobody can name bar no requests: it is not known to be on the group's");
    report(&app, json!([running("c0a1b2c42", 53)]), json!([{"gpuUuid": "GPU-0", "pid": 53, "usedMiB": 900}]));
    assert_eq!(held(), json!([]), "its machine finds it on another card");
    let loading = json!({"id": "c0a1b2c43", "running": false, "phase": "loading"});
    report(&app, json!([loading]), json!([]));
    assert_eq!(
        held(),
        json!([{"cellId": "c0a1b2c43", "name": "CUDA1", "cards": [1]}]),
        "a start on its way holds them as surely"
    );
    report(&app, json!([running("c0a1b2c99", 54)]), json!([{"gpuUuid": "GPU-1", "pid": 54, "usedMiB": 900}]));
    assert_eq!(
        held(),
        json!([{"cellId": "c0a1b2c99", "name": "c0a1b2c99", "cards": [1]}]),
        "one the controller keeps no settings of"
    );
}

/// Issue #355, the owner's exception to #333 of 2026-12-01: «разрешено останавливать чужую сборку только если она находится на
/// видеокарте включённой группы; никогда не останавливать её на другой карте или для выключенной группы». `stopping` says the
/// controller stops a holder: the group is on, the controller keeps the assembly on the group's machine, the machine finds its processes
/// on the group's cards and on no other, and its settings name no other. Each case after the first is one of these facts short.
#[test]
fn the_controller_stops_an_assembly_of_no_group_only_on_the_cards_of_a_group_switched_on_alone() {
    let (_folder, app) = controller("stopping");
    let id = made_on(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let rows = || desk(&app).list("").unwrap()["groups"][0]["heldBy"].clone();
    let stopping = || -> Vec<(String, Value)> {
        let rows = rows();
        rows.as_array()
            .unwrap()
            .iter()
            .map(|row| (row["cellId"].as_str().unwrap().to_string(), row["stopping"].clone()))
            .collect()
    };
    let stops = |cell: &str, stops: bool| vec![(cell.to_string(), json!(stops))];
    let on = |card: i64, pid: i64| json!({"gpuUuid": format!("GPU-{card}"), "pid": pid, "usedMiB": 9_000});
    let config = |device: &str| json!({"MODEL_FILE": format!("a/{device}.gguf"), "DEVICE": device});
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    for (cell, device) in [("c0a1b2c40", "CUDA0,CUDA1"), ("c0a1b2c41", "CUDA0")] {
        assembly(&app, "hotel", cell, config(device));
    }
    assembly(&app, "india", "c0a1b2c42", config("CUDA1"));

    report(&app, json!([running(OTHER, 41)]), json!([on(1, 41)]));
    assert_eq!(stopping(), stops(OTHER, true), "on the group's card alone, by its settings and by its machine: stopped");
    let barred = rows()[0]["barred"].clone();
    assert!(barred.as_str().is_some_and(|words| words.starts_with(&format!("{OTHER} «sierra-other» runs on GPU 1"))), "{barred}");
    report(&app, json!([running(OTHER, 41)]), json!([]));
    assert_eq!(stopping(), stops(OTHER, false), "negative: its machine finds it on no card — loading, or no nvidia-smi");
    assert_eq!(rows()[0]["barred"], barred, "it takes no requests all the same, in the same words: its mark does not flicker");
    report(&app, json!([running(OTHER, 41)]), json!([on(1, 41), on(0, 41)]));
    assert_eq!(stopping(), stops(OTHER, false), "negative: on the group's card and on another");
    report(&app, json!([running("c0a1b2c40", 42)]), json!([on(1, 42)]));
    assert_eq!(stopping(), stops("c0a1b2c40", false), "negative: found on the group's card alone, its settings name another too");
    report(&app, json!([running("c0a1b2c99", 43)]), json!([on(1, 43)]));
    assert_eq!(stopping(), stops("c0a1b2c99", false), "negative: a process the controller keeps no assembly of");
    report(&app, json!([running("c0a1b2c42", 44)]), json!([on(1, 44)]));
    assert_eq!(stopping(), stops("c0a1b2c42", false), "negative: an assembly of another machine: a stop would go there");
    report(&app, json!([running("c0a1b2c41", 45)]), json!([on(0, 45)]));
    assert_eq!(stopping(), Vec::new(), "negative: on another card alone it holds none of the group's");
    desk(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    report(&app, json!([running(OTHER, 41)]), json!([on(1, 41)]));
    assert_eq!(stopping(), stops(OTHER, false), "negative: the group is off");
    assert_eq!(rows()[0]["barred"], Value::Null, "and it takes requests as ever");
}

/// While a group is on, no assembly of no group starts on its cards: a start and a restart alike — and `force`, which
/// passes a start the memory would refuse, does not pass this. The refusal names the card and the group, in the page's language too.
#[test]
fn while_a_group_is_on_no_assembly_of_no_group_starts_on_its_cards() {
    let (_folder, app) = controller("starts");
    let id = made_on(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let start = |cell: &str, extra: Value| {
        let mut body = json!({"cellId": cell, "action": "start"});
        Coerce::extend(&mut body, &extra);
        crate::fleet::cell_ops::CellOps::of(&app).action(&body)
    };
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    let error = start(OTHER, json!({"force": true})).unwrap_err();
    assert_eq!(
        (error.status, error.message.clone()),
        (
            409,
            "b would start on GPU 1, which the on-demand group GPU 1 holds while it is on: run it on another card, or switch the group off first"
                .to_string()
        )
    );
    assert_eq!(said(&error), ("onDemandStartHeld".to_string(), json!({"cell": "b", "cards": "GPU 1", "group": "GPU 1"})));
    let restart = crate::fleet::cell_ops::CellOps::of(&app).action(&json!({"cellId": OTHER, "action": "restart"}));
    assert_eq!(restart.unwrap_err().status, 409, "a restart is a start");
    assembly(&app, "hotel", "c0a1b2c3e", json!({"MODEL_FILE": "a/c.gguf"}));
    assert_eq!(
        said(&start("c0a1b2c3e", json!({})).unwrap_err()).0,
        "onDemandStartHeld",
        "every card of its machine is the group's too"
    );
    assembly(&app, "hotel", "c0a1b2c3f", json!({"RUNNER": "custom", "COMMAND": "serve.sh", "MODEL_NAME": "sierra-own"}));
    let unsaid = start("c0a1b2c3f", json!({})).unwrap_err();
    assert_eq!(
        said(&unsaid),
        ("onDemandStartUnsaid".to_string(), json!({"cell": "sierra-own", "cards": "GPU 1", "group": "GPU 1"}))
    );
    assert!(
        unsaid.message.contains("which card sierra-own starts on") && unsaid.message.contains("holds GPU 1 of hotel"),
        "{unsaid:?}"
    );
    let ours = |error: &AppError| error.message.contains("on-demand group");
    for cell in ["c0a1b2c40", "c0a1b2c41"] {
        let config = if cell == "c0a1b2c40" {
            json!({"MODEL_FILE": "a/d.gguf", "DEVICE": "CUDA0"})
        } else {
            json!({"MODEL_FILE": "a/e.gguf", "N_GPU_LAYERS": "0"})
        };
        assembly(&app, "hotel", cell, config);
        let other = start(cell, json!({}));
        assert!(
            other.as_ref().is_err_and(|error| !ours(error)),
            "negative: another card or the processor passes the group: {other:?}"
        );
    }
    let own = start(PINNED, json!({}));
    assert!(own.as_ref().is_err_and(|error| !ours(error)), "negative: the group's own assembly passes it: {own:?}");
    desk(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    let free = start(OTHER, json!({}));
    assert!(free.as_ref().is_err_and(|error| !ours(error)), "negative: the group off, its cards are anybody's: {free:?}");
    let error = start(PINNED, json!({})).unwrap_err();
    assert_eq!(said(&error), ("onDemandStartGroupOff".to_string(), json!({"cell": "sierra-basalt", "group": "GPU 1"})));
    assert!(error.message.starts_with("sierra-basalt is in the on-demand group GPU 1, which is off"), "{}", error.message);
}

/// Issue #346: the refusal of a start is kept with the assembly, and its row on the machine's page says it after the popup line is gone —
/// the card, the group and the key the page says it by, and when. A second refusal replaces the first, a run heard to begin erases it, and
/// the record outlives a restart of the controller.
#[test]
fn the_last_refusal_of_a_start_stands_in_the_assemblys_row_until_a_run_begins() {
    let (folder, app) = controller("last-refusal");
    made_on(&app, json!([1]), &[PINNED]);
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    let row = |app: &App, cell: &str| {
        let rows = crate::topology::server::TopologyServer::of(app).state()["llamaServers"].clone();
        rows.as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap()["startRefusal"].clone()
    };
    assert_eq!(row(&app, OTHER), Value::Null, "negative: no start refused, nothing said");
    let start = |cell: &str| crate::fleet::cell_ops::CellOps::of(&app).action(&json!({"cellId": cell, "action": "start"}));
    let error = start(OTHER).unwrap_err();
    let first = row(&app, OTHER);
    assert_eq!(first["key"], "onDemandStartHeld");
    assert_eq!(first["params"], json!({"cell": "b", "cards": "GPU 1", "group": "GPU 1"}), "the card and the group");
    assert_eq!(first["error"], json!(error.message), "the words as the answer said them");
    assert_eq!(first["at"], 1_000, "the controller's moment of the refusal");
    assert_eq!(row(&app, PINNED), Value::Null, "negative: another assembly keeps none");

    // Simulate a separate change of runner without exercising the operator's loss-of-values refusal.
    app.admin.saving(|doc| {
        let slot = crate::store::topology::Topology::of(doc).slots().get(OTHER).cloned().unwrap();
        let mut changed = slot;
        changed["config"] = json!({"RUNNER":"custom","COMMAND":"serve.sh"});
        changed.as_object_mut().unwrap().shift_remove("engineId");
        changed.as_object_mut().unwrap().shift_remove("values");
        crate::store::topology::Topology::of(doc).put_slot(OTHER, changed);
    });
    drop(start(OTHER).unwrap_err());
    let second = row(&app, OTHER);
    assert_eq!(second["key"], "onDemandStartUnsaid", "the second refusal replaces the first: one record, not a list");
    assert!(second.get("history").is_none() && second["params"]["cards"] == "GPU 1");

    // A restart of the controller: the admin document written and read again.
    app.admin.save().unwrap();
    let again = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
    assert_eq!(row(&again, OTHER), second, "the record outlives a restart of the controller");

    report(&app, json!([{"id": OTHER, "running": false, "phase": "error", "lastError": "exit 1"}]), json!([]));
    assert_eq!(row(&app, OTHER)["key"], "onDemandStartUnsaid", "negative: a start that failed is no run that began");
    report(&app, json!([]), json!([]));
    report(&app, json!([{"id": OTHER, "running": false, "phase": "loading"}]), json!([]));
    assert_eq!(row(&app, OTHER), Value::Null, "a run heard to begin — a start on its way — erases it, whoever started it");
    report(&app, json!([running(OTHER, 41)]), json!([]));
    assert_eq!(row(&app, OTHER), Value::Null);
}

/// Issue #787: a person knows an assembly by the name of the lists and a group, which has none, by its cards. The codes of the two stand in no refusal of a
/// start: not in what a page says by its key, and not in the English of the machine's journal. The card a start lands on is one thing, the cards of the
/// group another.
#[test]
fn a_refused_start_names_the_assembly_and_the_group_and_says_no_code() {
    let (_folder, app) = controller("no-codes");
    let id = made(&app, json!([0, 1]), &[])["id"].as_str().unwrap().to_string();
    let refused = |cell: &str, config: Value| {
        assembly(&app, "hotel", cell, config);
        let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][cell].clone());
        let error = desk(&app).lets_start(cell, &slot).unwrap_err();
        let whole = error.answer().to_string();
        assert!(!whole.contains(cell) && !whole.contains(&id), "{whole}");
        said(&error)
    };
    desk(&app).switch(&json!({"groupId": id, "on": true})).unwrap();
    assert_eq!(
        refused(OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"})),
        ("onDemandStartHeld".to_string(), json!({"cell": "sierra-other", "cards": "GPU 1", "group": "GPU 0, 1"}))
    );
    assert_eq!(
        refused("c0a1b2c3e", json!({"RUNNER": "custom", "COMMAND": "serve.sh", "MODEL_NAME": "sierra-own"})),
        ("onDemandStartUnsaid".to_string(), json!({"cell": "sierra-own", "cards": "GPU 0, 1", "group": "GPU 0, 1"}))
    );
    // With no name of its own an assembly is known by its model.
    assert_eq!(refused("c0a1b2c40", json!({"MODEL_FILE": "a/Night-Q4.gguf", "DEVICE": "CUDA0"})).1["cell"], "Night-Q4");
    // Its own group refuses it too: off, and then on with no card booked for the pair.
    let pair = json!({"MODEL_FILE": "a/p.gguf", "DEVICE": "CUDA1,CUDA0", "MODEL_NAME": "sierra-pair"});
    assembly(&app, "hotel", "c0a1b2c41", pair.clone());
    desk(&app).add(&json!({"groupId": id, "cellId": "c0a1b2c41"})).unwrap();
    assert_eq!(
        refused("c0a1b2c41", pair.clone()),
        ("onDemandStartUnbooked".to_string(), json!({"cell": "sierra-pair", "cards": "GPU 0, 1"}))
    );
    desk(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    assert_eq!(
        refused("c0a1b2c41", pair),
        ("onDemandStartGroupOff".to_string(), json!({"cell": "sierra-pair", "group": "GPU 0, 1"}))
    );
}

#[test]
fn a_group_switched_on_takes_no_card_an_assembly_of_no_group_holds_by_a_change_of_its_cards() {
    let (_folder, app) = controller("change-held");
    let id = made_on(&app, json!([1]), &[])["id"].as_str().unwrap().to_string();
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0"}));
    report(&app, json!([running(OTHER, 41)]), json!([]));
    let change = || desk(&app).change(&json!({"groupId": id, "cards": [0]}));
    assert_eq!(said(&change().unwrap_err()).0, "onDemandCardsHeld");
    desk(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    assert_eq!(change().unwrap()["group"]["cards"], json!([0]), "negative: off, it may name it, and says what holds it");
    assert_eq!(desk(&app).list("").unwrap()["groups"][0]["heldBy"][0]["cards"], json!([0]));
}

/// Issue #760: assemblies alone hold the cards of a group. The trial of a version held them too (#361), and a machine's record of before may
/// still say one: on a card of the group, or with no word of which card.
#[test]
fn a_trial_a_machine_s_record_still_says_holds_no_card_of_a_group() {
    let (_folder, app) = controller("old-trial");
    let id = made(&app, json!([1]), &[])["id"].as_str().unwrap().to_string();
    let switch = |on: bool| desk(&app).switch(&json!({"groupId": id, "on": on}));
    let tried = |on: Value| {
        let trial = json!({"running": true, "tag": "basalt@0.5.5", "on": on});
        app.admin.saving(|doc| Topology::of(doc).hosts()["hotel"]["engineTrial"] = trial);
    };
    for on in [json!({"card": 1}), Value::Null] {
        tried(on);
        assert_eq!(switch(true).unwrap()["group"]["on"], json!(true));
        switch(false).unwrap();
    }
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    report(&app, json!([running(OTHER, 41)]), json!([]));
    tried(json!({"card": 0}));
    assert_eq!(said(&switch(true).unwrap_err()).0, "onDemandCardsHeld", "negative: an assembly of no group holds them as before");
}

/// A group kept before issue #333 says no switch: at the switch's first pass it is switched by what holds its cards, as #333 made a group
/// then — on where they are free or its own assembly is on them, off where an assembly of no group holds them —, and not off as a group
/// made since issue #460 is: read off, it would stop its own assembly. Once: the document is not written again.
#[test]
fn a_group_kept_before_the_switch_is_switched_by_what_holds_its_cards() {
    let (_folder, app) = controller("unswitched");
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0"}));
    let free = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    assembly(&app, "india", "c0a1b2c50", json!({"MODEL_FILE": "a/e.gguf", "DEVICE": "CUDA0"}));
    let held = desk(&app).create(&json!({"hostId": "india", "cards": [0]})).unwrap()["group"]["id"].as_str().unwrap().to_string();
    report(&app, json!([running(PINNED, 42)]), json!([]));
    let gpus = json!([{"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 4090"}]);
    let nodes = json!([running("c0a1b2c50", 43)]);
    FleetReads::of(&app)
        .record(&json!({"host": {"id": "india", "name": "india"}, "gpus": gpus, "llamaNodes": nodes}), false)
        .unwrap();
    app.admin.saving(|doc| {
        for id in [&free, &held] {
            Coerce::take(&mut doc["topology"][OnDemandGroups::SECTION][id.as_str()], "on");
        }
    });
    assert_eq!(desk(&app).settle_unswitched(), (vec![free.clone()], vec![held.clone()]));
    let on = |id: &str| app.admin.read(|doc| doc["topology"][OnDemandGroups::SECTION][id]["on"].clone());
    assert_eq!((on(&free), on(&held)), (json!(true), json!(false)), "its own assembly on its card keeps a group on");
    assert_eq!(desk(&app).settle_unswitched(), (vec![], vec![]), "negative: once settled, nothing more");
}

/// Issue #361: the journal's line of the groups settled off says what holds each one's cards, in the words of its refusal, in the order of
/// the groups.
#[test]
fn the_line_of_groups_settled_off_says_what_holds_their_cards() {
    let (on, off) = (vec!["g00000001".to_string()], vec!["g00000002".to_string(), "g00000003".to_string()]);
    let why = vec![
        "the on-demand group GPU 1 cannot take its cards: GPU 1: «sierra-other» — an assembly outside the group holds them; stop it, then try again".to_string(),
        "the on-demand group GPU 0 cannot take its cards: GPU 0: «basalt-other» — an assembly outside the group holds them; stop it, then try again".to_string(),
    ];
    let line = OnDemandGroups::settled_line(&on, &off, &why).unwrap();
    assert_eq!(
        line,
        format!(
            r#"[on-demand] groups kept before their switch: on ["g00000001"], off ["g00000002", "g00000003"] — {}; {}"#,
            why[0], why[1]
        )
    );
    assert_eq!(
        OnDemandGroups::settled_line(&on, &[], &[]).unwrap(),
        r#"[on-demand] groups kept before their switch: on ["g00000001"], off []"#,
        "negative: none off, no holder named"
    );
    assert_eq!(OnDemandGroups::settled_line(&[], &[], &[]), None, "negative: nothing settled, no line");
}

/// Issue #317, the owner's decisions of 2026-11-30: the cards of a machine marked for on-demand models are the cards of its groups — one
/// card a group since issue #454: a card marked makes the group of that card, beside the machine's others; the card of a group is not
/// unmarked, the group is deleted whole.
#[test]
fn a_card_marked_for_on_demand_models_is_the_card_of_a_group() {
    let (_folder, app) = controller("mark");
    let mark = |card: Value, on: bool| desk(&app).mark(&json!({"hostId": "hotel", "card": card, "on": on}));
    assert_eq!(mark(json!(1), false).unwrap(), json!({"ok": true, "group": null}), "a card of no group unmarked: nothing to do");
    let group = mark(json!(1), true).unwrap()["group"].clone();
    let id = group["id"].as_str().unwrap().to_string();
    assert_eq!(
        (group["cards"].clone(), group["on"].clone()),
        (json!([1]), json!(false)),
        "a card marked makes the group of it, made off as create makes it (issue #460)"
    );
    assert_eq!(mark(json!(1), true).unwrap()["group"]["id"], json!(id), "marked twice, once");
    let second = mark(json!(0), true).unwrap()["group"].clone();
    assert_eq!(second["cards"], json!([0]), "another card makes a group of its own");
    assert_ne!(second["id"], json!(id), "negative: not a second card of the first");
    assert_eq!(desk(&app).list("hotel").unwrap()["groups"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        refused(mark(json!(1), false)),
        (409, format!("GPU 1 is the card of the on-demand group {id}: delete the group to give the card up"))
    );
    assert_eq!(refused(mark(json!(2), true)), (409, "hotel has no GPU 2: its cards are GPU 0, 1".to_string()));
    assert_eq!(refused(mark(json!("x"), true)).0, 400);
    assert_eq!(refused(desk(&app).mark(&json!({"card": 1, "on": true}))), (400, "hostId is required".to_string()));
    assert_eq!(refused(desk(&app).mark(&json!({"hostId": "hotel", "card": 1}))), (400, "on must be true or false".to_string()));
}

/// The card a group put an assembly on is what every start of it goes by — the watchdog's and the boot's, which ask the controller for
/// it — while it is one of the group's; out of the group, its settings again.
#[test]
fn a_watchdog_start_goes_on_the_card_the_group_put_the_assembly_on() {
    let (_folder, app) = controller("placed");
    let id = made_on(&app, json!([0]), &[LLAMA, PINNED])["id"].as_str().unwrap().to_string();
    let beside = made_on(&app, json!([1]), &[])["id"].as_str().unwrap().to_string();
    desk(&app).place(LLAMA, 0).unwrap();
    desk(&app).place(PINNED, 0).unwrap();
    let ops = crate::fleet::cell_ops::CellOps::of(&app);
    let config = |cell: &str| ops.start_request("hotel", cell)["request"]["config"].clone();
    assert_eq!(config(LLAMA)["DEVICE"], "CUDA0", "llama.cpp by DEVICE; its settings say CUDA1");
    // Basalt's start asks for files this controller has not got, so its slot is read as a start reads it.
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][PINNED].clone());
    assert_eq!(
        desk(&app).placed_slot(PINNED, &slot)["config"]["ENV"],
        "CUDA_VISIBLE_DEVICES=0",
        "a one-card runner by its ENV's pin"
    );
    desk(&app).remove(&json!({"groupId": id, "cellId": LLAMA})).unwrap();
    assert_eq!(
        ops.start_request("hotel", LLAMA)["refused"],
        json!(true),
        "out of the group, its settings name GPU 1, the other group's while it is on (issues #344, #454)"
    );
    desk(&app).switch(&json!({"groupId": beside, "on": false})).unwrap();
    assert_eq!(config(LLAMA)["DEVICE"], "CUDA1", "out of the group, its settings: the group's card is let go with it");
    assert_eq!(app.admin.read(|doc| doc["topology"]["serverSlots"][LLAMA].get(OnDemandGroups::PLACED).cloned()), None);
}

/// Issue #344: the start a machine asks the controller for — its watchdog's restart, its boot's autostart — is let through by the same
/// rule as a start from the board. A group switched on, an assembly of no group with autostart on its card, the controller started again:
/// the machine hears the start refused, in the words of #333 that name the card and the group, and is told not to go by what it kept.
#[test]
fn a_machine_s_own_start_after_the_controller_comes_back_is_refused_on_the_cards_of_a_group_switched_on() {
    let (folder, app) = controller("restart");
    let id = made_on(&app, json!([1]), &[LLAMA])["id"].as_str().unwrap().to_string();
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    assembly(&app, "hotel", "c0a1b2c40", json!({"MODEL_FILE": "a/d.gguf", "DEVICE": "CUDA0"}));
    let card = |index: i64| json!({"index": index, "uuid": format!("GPU-{index}"), "name": "NVIDIA GeForce RTX 5090"});
    let boot = json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": [card(0), card(1)], "autostart": [OTHER, "c0a1b2c40"],
        "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}, "installedEngines": PinsHeld::list(&app.runners)});
    FleetReads::of(&app).record(&boot, false).unwrap();
    app.admin.save().unwrap();
    drop(app);
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
    let ops = crate::fleet::cell_ops::CellOps::of(&app);
    let words = "b would start on GPU 1, which the on-demand group GPU 1 holds while it is on: run it on another card, or switch the group off first";
    assert_eq!(
        ops.start_request("hotel", OTHER),
        json!({"ok": false, "refused": true, "error": words, "key": "onDemandStartHeld",
            "params": {"cell": "b", "cards": "GPU 1", "group": "GPU 1"}}),
        "the words for its journal, and what the board says them by"
    );
    let own = ops.start_request("hotel", LLAMA);
    assert_eq!(
        (own["ok"].clone(), own["request"]["cellId"].clone()),
        (json!(true), json!(LLAMA)),
        "negative: its own starts: {own}"
    );
    assert_eq!(ops.start_request("hotel", "c0a1b2c40")["refused"], Value::Null, "negative: another card is not the group's");
    desk(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    assert_eq!(ops.start_request("hotel", OTHER)["refused"], Value::Null, "negative: the group off, its cards are anybody's");
}

/// Issue #356: whether the group's card takes each assembly, and why not, said in its row whether it waits or not; read off what the
/// admin document keeps, so a restart of the controller says it the same before the machine's next report. A change of the group's card
/// changes it in words; an assembly is never taken away for it.
#[test]
fn the_group_says_which_cards_take_each_assembly_and_why_the_others_do_not() {
    let (folder, app) = controller("card-fit");
    let (big, small, medium) = ("c0a1b2c60", "c0a1b2c61", "c0a1b2c62");
    assembly(&app, "hotel", big, json!({"MODEL_FILE": "a/big.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "big"}));
    assembly(&app, "hotel", small, json!({"MODEL_FILE": "a/small.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "small"}));
    assembly(&app, "hotel", medium, json!({"MODEL_FILE": "a/medium.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "medium"}));
    let id = made(&app, json!([0]), &[big, small, medium])["id"].as_str().unwrap().to_string();
    // Each ran once and was measured: what it held of its one card.
    let ran = |cell: &str, card: u32, mib: u32, pid: i64| {
        let ready = json!({"at": 1_030, "healthSeconds": 20, "vramMiB": [{"card": card, "mib": mib}], "ramMiB": 4_096});
        json!({"id": cell, "running": true, "phase": "running", "pid": pid, "uptimeSec": 30, "ready": ready})
    };
    let gpus = json!([
        {"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 3090", "memoryTotalMiB": 24_576},
        {"index": 1, "uuid": "GPU-1", "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607},
    ]);
    let nodes = json!([ran(big, 1, 33_000, 61), ran(small, 0, 9_000, 62), ran(medium, 1, 28_000, 63)]);
    FleetReads::of(&app)
        .record(&json!({"host": {"id": "hotel", "name": "hotel"}, "gpus": gpus, "llamaNodes": nodes}), false)
        .unwrap();
    let fits = |app: &App| -> Vec<Value> {
        let cells = desk(app).list("hotel").unwrap()["groups"][0]["cells"].clone();
        cells.as_array().unwrap().iter().map(|cell| cell["cardFit"].clone()).collect()
    };
    let before = fits(&app);
    assert_eq!(
        before[0],
        json!({"by": "lastRun", "fixed": null, "fixedReason": null, "needMiB": 33_000.0, "takes": [], "refused": [
            {"card": 0, "reason": "small", "totalMiB": 24_576.0}],
            "words": "big needs 32.2 GiB of a card as its last run held, and no card of the group takes it: GPU 0 24.0 GiB"}),
        "the group's card does not take it: an empty list and the words, not a missing field"
    );
    assert_eq!(
        before[1],
        json!({"by": "lastRun", "fixed": null, "fixedReason": null, "needMiB": 9_000.0, "takes": [0], "refused": [], "words": null}),
        "GPU 0, the card of its last run — and no refusal"
    );
    assert_eq!(
        before[2],
        json!({"by": "lastRun", "fixed": null, "fixedReason": null, "needMiB": 28_000.0, "takes": [],
            "refused": [{"card": 0, "reason": "small", "totalMiB": 24_576.0}],
            "words": "medium needs 27.3 GiB of a card as its last run held, and no card of the group takes it: GPU 0 24.0 GiB"}),
        "negative: GPU 0 is named with its size"
    );
    assert!(
        before.iter().all(|fit| fit["takes"].is_array()),
        "every assembly the group keeps says its cards; a controller of before says no `cardFit` at all — unknown, not none"
    );

    app.admin.save().unwrap();
    let again = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
    assert_eq!(fits(&again), before, "a restart of the controller says the same, before the machine's next report");
    drop(again);

    let moved = desk(&app).change(&json!({"groupId": id, "cards": [1]})).unwrap();
    assert_eq!(moved["group"]["cards"], json!([1]));
    let after = fits(&app);
    assert_eq!(
        after[0]["refused"],
        json!([{"card": 1, "reason": "small", "totalMiB": 32_607.0}]),
        "the RTX 5090 does not take Basalt either: the fact says so in words, it is not taken away"
    );
    assert_eq!(
        (after[1]["takes"].clone(), after[2]["takes"].clone()),
        (json!([1]), json!([1])),
        "the group's new card takes the small one, moved off the card of its last run, and the medium one"
    );
    assert_eq!(
        refused(desk(&app).mark(&json!({"hostId": "hotel", "card": 1, "on": false}))).0,
        409,
        "the card of the group is not unmarked: the group is deleted whole"
    );
}

/// Issue #355: the controller's answer to a machine's heartbeat says, of each of its cells, whether a start of it is refused now — the
/// words a start of it would hear (`startRefused`), null where it would be let through. The machine keeps them as the controller's last
/// word, and goes by it while the controller does not answer: an assembly of no group on the card of a group switched on stays down.
#[test]
fn the_answer_to_a_heartbeat_says_which_starts_are_refused_now() {
    let (_folder, app) = controller("last-word");
    let id = made_on(&app, json!([1]), &[LLAMA])["id"].as_str().unwrap().to_string();
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    assembly(&app, "hotel", "c0a1b2c40", json!({"MODEL_FILE": "a/d.gguf", "DEVICE": "CUDA0"}));
    let answer = || {
        let slots = app.admin.change(|doc| crate::store::topology::Topology::of(doc).slots().clone());
        let cells = crate::fleet::machine_cells::MachineCells::of(&app, &slots, "hotel");
        let word = |cell: &str| cells.iter().find(|row| row["id"] == cell).map(|row| row["startRefused"].clone());
        (word(OTHER), word(LLAMA), word("c0a1b2c40"))
    };
    let words = "b would start on GPU 1, which the on-demand group GPU 1 holds while it is on: run it on another card, or switch the group off first";
    assert_eq!(
        answer(),
        (Some(json!(words)), Some(Value::Null), Some(Value::Null)),
        "the group's card refuses the other; negative: the group's own, and another card"
    );
    desk(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    let (other, _, _) = answer();
    assert_eq!(other, Some(Value::Null), "negative: the group off, its cards are anybody's");
}
/// Issue #303, the first line of the acceptance: the copy of an assembly of a group begins the moment it joins the group, and the machine's
/// shelf is the one asked. The answer says, assembly by assembly, what came of the ask.
#[test]
fn the_copies_of_an_assembly_are_asked_of_the_group_s_machine_at_the_moment_it_joins_it() {
    let (_folder, app) = controller("copies-add");
    let group = made(&app, json!([1]), &[]);
    let id = group["id"].as_str().unwrap().to_string();
    let answer = desk(&app).add(&json!({"groupId": id, "cellId": PINNED})).unwrap();
    assert_eq!(cell_ids(&answer), vec![PINNED], "the assembly joined the group");
    let copies = &answer["copies"];
    assert_eq!((copies["machine"].as_str(), copies["copies"].as_array().map(Vec::len)), (Some("hotel"), Some(1)));
    assert_eq!((copies["copies"][0]["cellId"].as_str(), copies["copies"][0]["asked"].as_bool()), (Some(PINNED), Some(false)));
    // This controller has no scout to ask, and the answer says exactly that: not the shelf refusing, which would be 409 words and no
    // assembly in the group. A machine that says nothing of its disk loses the assembly nothing; its copies come at its first start.
    assert!(copies["copies"][0]["why"].as_str().is_some_and(|why| !why.is_empty()), "{copies}");
    assert_eq!(
        desk(&app).held_on(PINNED),
        Some(("hotel".to_string(), id.clone())),
        "and the start of this assembly is a group's one now"
    );
}

/// The same ask at the moment a group is made with its assemblies in it. A machine where nobody chose the fast disk cannot hold them, and its
/// refusal is heard before a group is made: nothing of the refused change is written (issue #303).
#[test]
fn a_group_is_not_made_on_a_machine_where_nobody_chose_the_fast_disk_for_its_assemblies() {
    let (_folder, app) = controller("copies-shelf");
    app.admin.saving(|doc| {
        crate::store::topology::Topology::of(doc).aliases().insert("julia".into(), json!("Studio"));
    });
    assembly(&app, "julia", LLAMA, json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA0"}));
    let (status, words) = refused(desk(&app).create(&json!({"hostId": "julia", "cards": [0], "cellIds": [LLAMA]})));
    assert_eq!(status, 409);
    assert!(
        words.contains("an assembly of the on-demand group") && words.contains("keeps its files on its machine's disk"),
        "{words}"
    );
    assert!(
        words.contains("no folder is chosen for them on Studio") && words.contains("press “Choose disk”"),
        "{words}: and where to choose it"
    );
    assert_eq!(groups(&app), json!({}), "no group was made by the request that was refused");
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][LLAMA].clone());
    assert_eq!(slot["hostId"], "julia", "the assembly stays exactly where it stood");
    assert_eq!(app.admin.read(|doc| doc["topology"].get(OnDemandGroups::SECTION).cloned()), None, "and no section was even made");
}

/// A group made with no assembly in it asks nothing of a disk: a shell of a group is no reason to refuse a machine whose shelf nobody chose,
/// and the ask, with its refusal, comes with the first assembly put into it (issue #303).
#[test]
fn a_group_made_empty_is_made_where_the_shelf_was_never_chosen_and_the_first_assembly_is_refused_there() {
    let (_folder, app) = controller("copies-empty");
    assembly(&app, "julia", LLAMA, json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA0"}));
    let group = desk(&app).create(&json!({"hostId": "julia", "cards": [0], "cellIds": []})).unwrap()["group"].clone();
    let id = group["id"].as_str().unwrap().to_string();
    assert_eq!((group["hostId"].as_str(), group["cells"].as_array().map(Vec::len)), (Some("julia"), Some(0)));
    let listed = desk(&app).list("julia").unwrap()["groups"][0]["admits"][0].clone();
    let (status, words) = refused(desk(&app).add(&json!({"groupId": id, "cellId": LLAMA})));
    assert_eq!(status, 409, "the first assembly into it is the first ask of the disk: {words}");
    assert_eq!(
        (&listed["cellId"], &listed["may"], &listed["error"]),
        (&json!(LLAMA), &json!(false), &json!(words)),
        "and the list said so"
    );
    assert_eq!(groups(&app)[&id]["cellIds"], json!([]), "and the refused assembly did not join it");
}

/// The third line of the acceptance, from the controller's side: an assembly taken out of a group loses the ask and nothing else. The word is
/// taken back from the shelf, no file is asked of anyone — the shelf deletes nothing here, and is not even asked to (issue #303, the owner:
/// «этот наряд их не удаляет. Совсем»).
#[test]
fn an_assembly_taken_out_of_a_group_loses_the_ask_and_keeps_every_file_it_had() {
    let (_folder, app) = controller("copies-leave");
    let group = made(&app, json!([1]), &[PINNED, SECOND]);
    let id = group["id"].as_str().unwrap().to_string();
    let answer = desk(&app).remove(&json!({"groupId": id, "cellId": PINNED})).unwrap();
    assert_eq!(cell_ids(&answer), vec![SECOND], "the assembly left the group");
    let copies = &answer["copies"];
    assert_eq!((copies["machine"].as_str(), copies["copies"][0]["cellId"].as_str()), (Some("hotel"), Some(PINNED)));
    assert_eq!(copies["copies"][0]["asked"], false, "a word taken back, and no file of it asked of anyone: {copies}");
    assert_eq!(desk(&app).held_on(PINNED), None, "and its starts are no group's starts any more");
}

/// The assemblies a group's answer names, by id.
fn cell_ids(answer: &Value) -> Vec<String> {
    answer["group"]["cells"].as_array().unwrap().iter().map(|cell| cell["cellId"].as_str().unwrap().to_string()).collect()
}

/// The groups the document keeps, by id.
fn groups(app: &App) -> Value {
    app.admin.read(|doc| doc["topology"].get(OnDemandGroups::SECTION).cloned().unwrap_or_else(|| json!({})))
}

/// The other half of the same fact at a start (issue #303): an assembly of a group is told to keep its models on the group's machine's fast
/// disk, whether or not its runner asked for it — its requests are switched to that machine, and a model read over the network while another
/// of the group holds the cards is the delay the group exists to avoid. A llama.cpp assembly of no group is started as it always was.
#[test]
fn an_assembly_of_a_group_keeps_its_models_on_the_machine_its_requests_go_to() {
    let (_folder, app) = controller("copies-start");
    let outside = start_of(&app, LLAMA);
    assert_eq!(outside.get("workFolder"), None, "a llama.cpp assembly of no group: the start is as it was");
    let group = made(&app, json!([1]), &[LLAMA]);
    let id = group["id"].as_str().unwrap().to_string();
    let inside = start_of(&app, LLAMA);
    assert_eq!(inside["workFolder"], true, "the same assembly of a group {id}: {inside}");
    // And a machine where nobody chose that disk is no machine to start an assembly of a group on, in words that say whose files these are:
    // the same refusal the add of that assembly hears, told at the start of all the others the group would have made.
    no_work_shelf(&app, "hotel");
    let refused = ScoutStart::of(&app).payload(&start_body(&app, LLAMA)).map_or_else(|why| why.message, |_| String::new());
    assert!(
        refused.contains("an assembly of the on-demand group") && refused.contains("no folder is chosen for them on hotel"),
        "{refused}"
    );
}

/// The body that would start `cell` on the machine its slot names.
fn start_body(app: &App, cell: &str) -> Value {
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][cell].clone());
    let host = slot["hostId"].as_str().unwrap_or_default().to_string();
    crate::fleet::cell_ops::CellOps::of(app).scout_start_body(&host, cell, &slot, false).unwrap()
}

/// The payload that would start `cell`, as far as it comes: the start of an assembly the machine cannot hold is refused, and that is the
/// answer of the shelf, not of this test.
fn start_of(app: &App, cell: &str) -> Value {
    let body = start_body(app, cell);
    ScoutStart::of(app).payload(&body).unwrap_or_else(|why| panic!("the start of {cell} was refused: {}", why.message))
}

/// The machine's operator took the fast disk away: a scout that says its shelf is not chosen replaces the word it said before, and a start
/// of a group's assembly on it is refused again.
fn no_work_shelf(app: &App, host: &str) {
    let card = |index: i64| json!({"index": index, "uuid": format!("GPU-{index}"), "name": "NVIDIA GeForce RTX 5090"});
    let said = json!({"host": {"id": host, "name": host}, "gpus": [card(0), card(1)],
        "modelCache": {"keep": 1, "work": {"dir": "/home/u/slow", "chosen": false}}});
    FleetReads::of(app).record(&said, false).unwrap();
}

/// Invalid records can still be deleted without leaking their shelf copies.
#[test]
fn a_group_with_invalid_cards_is_said_and_deleted_whole() {
    let (_folder, app) = controller("three-cards");
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    app.admin.saving(|doc| doc["topology"][OnDemandGroups::SECTION][id.as_str()]["cards"] = json!([0, 1, 2]));
    let why = "invalid group cards: GPU 0, 1, 2";
    assert_eq!(desk(&app).list("hotel").unwrap()["groups"], json!([{"id": id, "hostId": "hotel", "unreadable": why}]));
    assert_eq!(
        desk(&app).held_on(PINNED),
        None,
        "negative: its assembly is no group's, never one of a group of one of its cards"
    );
    let gone = desk(&app).delete(&json!({"groupId": id})).unwrap();
    assert_eq!(
        (gone["copies"]["machine"].clone(), gone["copies"]["copies"][0]["cellId"].clone()),
        (json!("hotel"), json!(PINNED)),
        "the word its assembly's copies were held by is taken back: {gone}"
    );
    assert_eq!(desk(&app).list("").unwrap()["groups"], json!([]));
}

/// Issue #754: a record that does not read says its machine, as a group that reads does, wherever the record itself names one: that machine's
/// pages say what they cannot show, and the others go on. What names no machine may be any machine's, and says so by saying none.
#[test]
fn a_record_that_does_not_read_says_whose_it_is() {
    let (_folder, app) = controller("whose-record");
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let machine_of = |record: Value| {
        app.admin.saving(|doc| doc["topology"][OnDemandGroups::SECTION][id.as_str()] = record);
        let said = desk(&app).list("").unwrap()["groups"][0].clone();
        assert!(said["unreadable"].is_string(), "{said}");
        said.get("hostId").cloned()
    };
    let old = HostIds::LEGACY[0];
    assert_eq!(
        machine_of(json!({"hostId": "hotel", "cards": [0, 1, 2], "cellIds": []})),
        Some(json!("hotel")),
        "its cards do not read"
    );
    assert_eq!(
        machine_of(json!({"hostId": "hotel", "cards": [1], "cellIds": [7]})),
        Some(json!("hotel")),
        "its assemblies do not"
    );
    assert_eq!(
        machine_of(json!({"hostId": format!(" {old} ")})),
        Some(json!(HostIds::canonical(old))),
        "by the name the board has for it"
    );
    assert_eq!(machine_of(json!({"cards": [1], "cellIds": []})), None, "no machine is named");
    assert_eq!(machine_of(json!("a word")), None, "nor by a record that is none");
}

/// Issue #454, «взять в группу и включить»: an assembly of no group that holds the card of a group switched off is taken in, and the group
/// switched on, by one change of the document. Where another still holds the card, the request is refused whole: nothing of it is kept.
#[test]
fn an_assembly_is_taken_into_a_group_and_the_group_switched_on_by_one_request() {
    let (_folder, app) = controller("take");
    let second = "c0a1b2c40";
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    assembly(&app, "hotel", second, json!({"MODEL_FILE": "a/two.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-two"}));
    report(&app, json!([running(OTHER, 41), running(second, 42)]), json!([]));
    let group = made(&app, json!([1]), &[PINNED]);
    let id = group["id"].as_str().unwrap().to_string();
    assert_eq!(group["on"], json!(false), "made off, as every group is (issue #460)");
    let take = |cell: &str, on: Value| desk(&app).add(&json!({"groupId": id, "cellId": cell, "switchOn": on}));
    let error = take(OTHER, json!(true)).unwrap_err();
    assert_eq!(said(&error).0, "onDemandCardsHeld", "{}", error.message);
    assert!(
        error.message.contains("GPU 1: «sierra-two» —") && !error.message.contains("sierra-other"),
        "the one that still holds the card, not the one taken in: {}",
        error.message
    );
    let kept = desk(&app).list("hotel").unwrap()["groups"][0].clone();
    assert_eq!(
        (kept["on"].clone(), cell_ids(&json!({"group": kept}))),
        (json!(false), vec![PINNED.to_string()]),
        "negative: refused whole, neither taken in nor switched on"
    );
    report(&app, json!([running(OTHER, 41)]), json!([]));
    let taken = take(OTHER, json!(true)).unwrap();
    assert_eq!(
        (taken["group"]["on"].clone(), taken["group"]["heldBy"].clone()),
        (json!(true), json!([])),
        "taken in, it holds the card as the group's own, and the group is on"
    );
    assert_eq!(cell_ids(&taken), vec![PINNED.to_string(), OTHER.to_string()]);
    assert_eq!(refused(take(second, json!("yes"))), (400, "switchOn must be true or false".to_string()));
}

/// Issue #454: the list says of each assembly of a group's machine outside it whether the add would take it, before any transfer, in the
/// add's own words and under the key a page says them by — and the add answers what the list said.
#[test]
fn the_list_says_of_each_assembly_outside_a_group_whether_the_add_takes_it() {
    let (_folder, app) = controller("admits");
    available_model(&app, SECOND);
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let other = made(&app, json!([0]), &[LLAMA])["id"].as_str().unwrap().to_string();
    let (split, twin) = ("c0a1b2c3e", "c0a1b2c3d");
    assembly(&app, "hotel", split, json!({"MODEL_FILE": "a/b.gguf"}));
    assembly(
        &app,
        "hotel",
        twin,
        json!({"RUNNER": "strata", "MODEL_FILE": "x", "ENV": "CUDA_VISIBLE_DEVICES=1", "MODEL_NAME": "sierra-basalt"}),
    );
    assembly(&app, "india", "c0a1b2c50", json!({"MODEL_FILE": "a/e.gguf", "DEVICE": "CUDA0"}));
    let groups = desk(&app).list("hotel").unwrap()["groups"].clone();
    let admits = groups[0]["admits"].as_array().unwrap().clone();
    let said_of = |row: &Value| (row["cellId"].clone(), row["may"].clone(), row["key"].clone());
    assert_eq!(
        admits.iter().map(said_of).collect::<Vec<_>>(),
        vec![
            (json!(SECOND), json!(true), Value::Null),
            (json!(LLAMA), json!(false), json!("onDemandJoinOtherGroup")),
            (json!(split), json!(false), json!("trainBoth")),
            (json!(twin), json!(false), json!("onDemandJoinTwin")),
        ],
        "every assembly of the machine outside the group, in no group or another, in the document's order; negative: not its own, nor \
         another machine's"
    );
    assert_eq!(
        (admits[1]["params"].clone(), admits[3]["params"].clone()),
        (json!({"cell": LLAMA, "group": other}), json!({"cell": twin, "name": "sierra-basalt", "twin": PINNED})),
        "the figures of the words, for the page's six languages"
    );
    assert_eq!(
        (admits[0]["error"].clone(), admits[0]["params"].clone(), admits[0]["cardFit"]["takes"].clone()),
        (Value::Null, Value::Null, json!([1])),
        "one the add takes says no words, and which card takes it"
    );
    for row in &admits {
        let cell = row["cellId"].as_str().unwrap();
        let added = desk(&app).add(&json!({"groupId": id, "cellId": cell}));
        match added {
            Ok(_) => assert_eq!(row["may"], json!(true), "{cell}"),
            Err(error) => assert_eq!((row["may"].clone(), row["error"].clone()), (json!(false), json!(error.message)), "{cell}"),
        }
    }
    assert_eq!(groups[1]["admits"][0]["cellId"], json!(PINNED), "the other group's list says the first one's assembly");
    assert_eq!(groups[1]["admits"][0]["key"], json!("onDemandJoinOtherGroup"));
}

/// The review's findings 3 and 4 on !1149: a record that waits — the request its scout keeps, which this controller could not take — is no
/// assembly a group can take, on a machine of one card, where its settings, which it has none of, would say no other card. A new group
/// of it is refused with its reason, so is the add, and the list says so before a transfer, in the add's words. Once its settings are
/// saved, it joins as any assembly.
#[test]
fn a_record_that_waits_joins_no_group() {
    let (_folder, app) = controller("waits");
    let settings = json!({"MODEL_FILE": "a/w.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "waiting"});
    let request = json!({"config": settings, "modelPath": "a/w.gguf", "engineId": "E999"});
    let waiting = "c0a1b2c60";
    assert!(KeptCells::of(&app).adopt("india", Some(&json!({"c0a1b2c60": request}))).unwrap().is_empty());
    let formed = desk(&app).create(&json!({"hostId": "india", "cards": [0], "cellIds": [waiting]}));
    let (status, words) = refused(formed);
    assert_eq!(status, 409, "{words}");
    assert!(words.contains(waiting) && words.contains("Settings"), "a new group of it, by its reason: {words}");
    let made = desk(&app).create(&json!({"hostId": "india", "cards": [0], "cellIds": []})).unwrap();
    let id = made["group"]["id"].as_str().unwrap().to_string();
    assert_eq!(refused(desk(&app).add(&json!({"groupId": id, "cellId": waiting}))), (409, words.clone()), "the add");
    let groups = desk(&app).list("india").unwrap()["groups"].clone();
    let admits = groups[0]["admits"].as_array().unwrap().clone();
    let row = admits.iter().find(|row| row["cellId"] == json!(waiting)).cloned().unwrap_or(Value::Null);
    assert_eq!((row["may"].clone(), row["error"].clone()), (json!(false), json!(words)), "the list says it before a transfer");
    let saved =
        crate::fleet::cell_ops::CellOps::of(&app).save_config(&json!({"cellId": waiting, "config": settings, "values":{}}), "");
    assert!(saved.is_ok(), "{saved:?}");
    let added = desk(&app).add(&json!({"groupId": id, "cellId": waiting}));
    assert!(added.is_ok(), "negative: its settings saved, it joins: {added:?}");
}

/// The machine `hotel` reports these nodes now, its cards with their sizes: an RTX 3090 (GPU 0, 24 GiB) and an RTX 5090 (GPU 1, 32 GiB).
fn sized(app: &App, nodes: Value) {
    let card = |index: i64, name: &str, mib: i64| json!({"index": index, "uuid": format!("GPU-{index}"), "name": name, "memoryTotalMiB": mib});
    let payload = json!({"host": {"id": "hotel", "name": "hotel"}, "llamaNodes": nodes,
        "gpus": [card(0, "NVIDIA GeForce RTX 3090", 24_576), card(1, "NVIDIA GeForce RTX 5090", 32_607)],
        "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}});
    FleetReads::of(app).record(&payload, false).unwrap();
}

/// A node of `cell` whose last run held `mib` of GPU 1, measured ready, and a MiB more as it answered; running or not.
fn ran(cell: &str, mib: u32, running: bool) -> Value {
    let ready = json!({"at": 990, "healthSeconds": 20, "vramMiB": [{"card": 1, "mib": mib}], "ramMiB": 4_096});
    let peak = json!({"ramMiB": 4_096, "ramAt": 995, "vramMiB": [{"card": 1, "mib": mib + 1, "at": 995}]});
    let phase = if running { "running" } else { "stopped" };
    json!({"id": cell, "running": running, "phase": phase, "pid": 60, "ready": ready, "peak": peak})
}

#[test]
fn idle_assemblies_start_in_joining_order_when_the_machine_is_quiet() {
    let (_folder, app) = controller("idle-order");
    sized(&app, json!([ran(PINNED, 8_192, true), ran(SECOND, 8_192, false), ran(LLAMA, 8_192, false)]));
    made_on(&app, json!([1]), &[PINNED, SECOND, LLAMA]);
    let mut view = GroupView::all(&app).remove(0);
    let now = app.now();
    let mut swap = GroupSwap::default();
    swap.keep_to(&view, now, true);
    view.rooms[1].free_mib = Some(20_000.0);
    let switch = OnDemandSwitch::of(&app);
    let demand = Demand::default();
    let beside = MachineStarts { count: 1, ram_mib: 4_096.0 };
    switch.plan(&view, &demand, &mut swap, &beside, now);
    assert_eq!(swap.lanes[&1].phase, SwapPhase::Steady, "a start beside the group keeps the machine busy");

    let quiet = MachineStarts::default();
    switch.plan(&view, &demand, &mut swap, &quiet, now);
    assert!(
        matches!(&swap.lanes[&1].phase, SwapPhase::Starting { to, .. } if to == SECOND),
        "joining order, even when IDs are out of order"
    );
    switch.plan(&view, &demand, &mut swap, &quiet, now);
    assert!(swap.lane_of(LLAMA).is_none(), "the second start waits for the first");

    swap.lanes.get_mut(&1).unwrap().phase = SwapPhase::Steady;
    view.cells[1].up = true;
    swap.settled_at = now;
    switch.plan(&view, &demand, &mut swap, &quiet, now);
    assert_eq!(swap.lanes[&1].phase, SwapPhase::Steady, "a start waits for a report newer than the last change");
    view.reported_at = Some(now + 1.0);
    view.rooms[1].free_mib = Some(10_000.0);
    swap.keep_to(&view, now + 1.0, true);
    switch.plan(&view, &demand, &mut swap, &quiet, now + 1.0);
    assert!(matches!(&swap.lanes[&1].phase, SwapPhase::Starting { to, .. } if to == LLAMA), "the next assembly fits too");
}

#[test]
fn an_assembly_that_yielded_waits_for_a_new_report_or_a_request_on_its_old_card() {
    let (_folder, app) = controller("idle-yielded");
    sized(&app, json!([ran(LLAMA, 8_192, false)]));
    made_on(&app, json!([1]), &[LLAMA]);
    let mut view = GroupView::all(&app).remove(0);
    let now = app.now();
    for room in &mut view.rooms {
        room.free_mib = Some(20_000.0);
    }
    // Keep the overall gate open to exercise the veto on the assembly and its card.
    let mut swap = GroupSwap::default();
    swap.yielded.insert(LLAMA.to_string(), (1, now));
    let switch = OnDemandSwitch::of(&app);
    let quiet = MachineStarts::default();
    let silent = Demand::default();
    switch.plan(&view, &silent, &mut swap, &quiet, now);
    assert!(swap.lane_of(LLAMA).is_none(), "the report at the time of the stop is too old for this card");

    let mut another_card = view.clone();
    another_card.group.cards = vec![0];
    let mut moved = swap.clone();
    switch.plan(&another_card, &silent, &mut moved, &quiet, now);
    assert_eq!(moved.lanes[&0].idle.as_deref(), Some(LLAMA), "it may start on another card");

    let mut requested = swap.clone();
    let mut demand = Demand { at: now, ..Demand::default() };
    let output = view.cell(LLAMA).unwrap().output.clone();
    demand.outputs.insert(output, OutputDemand { waiting: 1, waiting_since: Some(now), ..OutputDemand::default() });
    switch.plan(&view, &demand, &mut requested, &quiet, now);
    assert!(!requested.yielded.contains_key(LLAMA), "the request releases the veto before a new report");
    assert!(matches!(&requested.lanes[&1].phase, SwapPhase::Starting { to, .. } if to == LLAMA));
    assert!(requested.lanes[&1].idle.is_none(), "the request uses the ordinary queue");

    view.reported_at = Some(now + 1.0);
    switch.plan(&view, &silent, &mut swap, &quiet, now + 1.0);
    assert!(!swap.yielded.contains_key(LLAMA), "the next report releases the veto");
    assert_eq!(swap.lanes[&1].idle.as_deref(), Some(LLAMA), "the assembly fits without a request again");
}

/// Issue #454, the coordinator's decision of 2026-12-02: a running assembly from a card outside the group joins only where it may go on
/// with its work on the group's card — the card takes it by its last run, and nothing outside the group holds the card: the refusal
/// switching the group on hears. A stopped one joins as before, whatever its size.
#[test]
fn a_running_assembly_from_another_card_joins_only_where_the_group_s_card_takes_it() {
    let (_folder, app) = controller("moves-in");
    let (big, fits, stopped) = ("c0a1b2c60", "c0a1b2c61", "c0a1b2c62");
    for (cell, name) in [(big, "big"), (fits, "fits"), (stopped, "stopped")] {
        assembly(&app, "hotel", cell, json!({"MODEL_FILE": format!("a/{name}.gguf"), "DEVICE": "CUDA1", "MODEL_NAME": name}));
    }
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "sierra-other"}));
    sized(&app, json!([ran(big, 31_000, true), ran(fits, 9_000, true), ran(stopped, 31_000, false)]));
    let id = made(&app, json!([0]), &[])["id"].as_str().unwrap().to_string();
    let add = |cell: &str| desk(&app).add(&json!({"groupId": id, "cellId": cell}));
    let error = add(big).unwrap_err();
    assert_eq!(
        (error.status, error.message.clone()),
        (409, "big needs 30.3 GiB of a card as its last run held, and no card of the group takes it: GPU 0 24.0 GiB".to_string())
    );
    assert_eq!(said(&error), ("onDemandJoinCardFit".to_string(), json!({"cell": big, "cards": "GPU 0"})));
    assert!(add(stopped).is_ok(), "negative: a stopped one joins whatever its size, and goes nowhere until a card takes it");
    sized(&app, json!([ran(fits, 9_000, true), running(OTHER, 41)]));
    let held = add(fits).unwrap_err();
    assert_eq!(said(&held).0, "onDemandCardsHeld", "the group's card held by an assembly outside it: {}", held.message);
    sized(&app, json!([ran(fits, 9_000, true)]));
    assert!(add(fits).is_ok(), "the card free and taking it: it joins, and the group moves it there");
}

/// Issue #454: an assembly of another group of the machine, put by its group on that group's card, holds no card of a neighbour — where
/// it lands is read as every start of it reads it, not off its settings. Before its group put it anywhere, its settings are the word.
#[test]
fn an_assembly_its_group_moved_holds_no_card_of_a_neighbour_group() {
    let (_folder, app) = controller("neighbours");
    let right = made(&app, json!([1]), &[])["id"].as_str().unwrap().to_string();
    made(&app, json!([0]), &[LLAMA]);
    let held = || desk(&app).list("hotel").unwrap()["groups"][0]["heldBy"].clone();
    report(&app, json!([running(LLAMA, 61)]), json!([]));
    assert_eq!(held()[0]["cellId"], json!(LLAMA), "never put anywhere by its group, it runs where its settings say: GPU 1");
    desk(&app).place(LLAMA, 0).unwrap();
    report(&app, json!([running(LLAMA, 61)]), json!([{"gpuUuid": "GPU-0", "pid": 61, "usedMiB": 9_000}]));
    assert_eq!(held(), json!([]), "put on GPU 0 by its group, it holds none of the neighbour's GPU 1");
    assert!(
        desk(&app).switch(&json!({"groupId": right, "on": true})).is_ok(),
        "and the neighbour, made off, is switched on beside it"
    );
}

/// The scout of `hotel` in the tests of issue #459, and the machine's report with its address: it answers `stop` to a stop, and `state` —
/// none for a scout that does not say it — to the read of its machine that follows a stop it confirmed (`ScoutStart::stop`).
fn scout_of_hotel(app: &App, stop: Value, state: Option<Value>, nodes: Value, apps: Value) -> StandIn {
    let row = |path: &str, body: &Value| {
        (path.to_string(), "200 OK".to_string(), "Content-Type: application/json\r\n".to_string(), body.to_string().into_bytes())
    };
    let mut rows = vec![row("/api/pairing", &json!({"hostId":"hotel"})), row("/api/llama-node/stop", &stop)];
    rows.extend(state.iter().map(|state| row("/api/state", state)));
    let scout = StandIn::table_whole(rows);
    let mut said = hotel(nodes, apps);
    Coerce::put(&mut said, "agentUrl", json!(scout.address()));
    FleetReads::of(app).record(&said, false).unwrap();
    scout
}

/// What the scout of `hotel` says of its machine when it is asked, `nodes` running: its state, which names the controller it reports to.
fn hotel_state(nodes: Value) -> Value {
    let mut state = hotel(nodes, json!([]));
    Coerce::put(&mut state, "controllerUrl", json!("http://controller.test"));
    state
}

/// Issue #459, «Остановить её и включить» of frame 4 of the mock-ups of #453: the assembly outside a group that holds its card is stopped,
/// and the group switched on, by one request. Asked as two, the switch heard `onDemandCardsHeld` until the machine's next report, a minute
/// away: the stop did not change the machine's record. It does now — the machine's state is read at the stop —, so the group's list says
/// the card free at once, and the stop's moment is kept with the assembly.
#[test]
fn an_assembly_outside_a_group_is_stopped_and_the_group_switched_on_by_one_request() {
    let (_folder, app) = controller("stop-and-on");
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    let apps = json!([{"gpuUuid": "GPU-1", "pid": 41, "usedMiB": 9_000}]);
    let scout = scout_of_hotel(&app, json!({"ok": true}), Some(hotel_state(json!([]))), json!([running(OTHER, 41)]), apps);
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let plain = desk(&app).switch(&json!({"groupId": id, "on": true})).unwrap_err();
    assert_eq!(said(&plain).0, "onDemandCardsHeld", "by itself, the switch is refused while it holds the card");
    assert_eq!(scout.targets(), Vec::<String>::new(), "negative: and asks nothing of the machine");
    let switched = desk(&app).switch(&json!({"groupId": id, "on": true, "stopCellId": OTHER})).unwrap();
    assert_eq!(
        (switched["group"]["on"].clone(), switched["stopped"].clone()),
        (json!(true), json!({"sent": true, "hostId": "hotel", "ok": true})),
        "the one that held the card stopped, and the group on"
    );
    assert_eq!(
        switched["group"]["heldBy"],
        json!([]),
        "the machine's word, read at the stop: nothing outside the group holds the card"
    );
    assert_eq!(
        scout.targets(),
        ["/api/pairing", "/api/llama-node/stop", "/api/state"],
        "the stop, then the machine's state at once"
    );
    assert!(scout.asked()[1].contains(&format!(r#""cellId": "{OTHER}""#)), "the stop named it: {}", scout.asked()[1]);
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][OTHER].clone());
    assert_eq!(AssemblyRuns::last_stop(&slot), json!({"state": "known", "at": 1_000}), "its stop is kept with it, heard at once");
}

/// Issue #459: a stop is the one step not taken back, so whatever would keep the group off once the named assembly stops is refused before
/// it — here another assembly outside the group on its card —, in the words of a switch refused, naming that one alone: nothing is asked
/// of the machine. One the machine does not stop refuses the request whole, in the machine's words: the group is left as it was.
#[test]
fn a_switch_that_would_stay_refused_stops_nothing_and_a_stop_refused_switches_nothing() {
    let (_folder, app) = controller("stop-refused");
    let second = "c0a1b2c40";
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    assembly(&app, "hotel", second, json!({"MODEL_FILE": "a/two.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-two"}));
    let words = "port 22001 is held by an unrecognized process (pid 99) — not killing it";
    let refusal = json!({"ok": false, "error": words});
    let both = json!([running(OTHER, 41), running(second, 42)]);
    let scout = scout_of_hotel(&app, refusal.clone(), Some(hotel_state(json!([]))), both, json!([]));
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let stop_and_on = || desk(&app).switch(&json!({"groupId": id, "on": true, "stopCellId": OTHER}));
    let error = stop_and_on().unwrap_err();
    assert_eq!(
        (error.status, said(&error)),
        (409, ("onDemandCardsHeld".to_string(), json!({"group": "GPU 1", "held": "GPU 1: «sierra-two»"}))),
        "the one that would hold the card still, not the one named: {}",
        error.message
    );
    assert_eq!(scout.targets(), Vec::<String>::new(), "negative: nothing stopped for nothing");
    let scout = scout_of_hotel(&app, refusal, Some(hotel_state(json!([]))), json!([running(OTHER, 41)]), json!([]));
    let error = stop_and_on().unwrap_err();
    assert_eq!(
        (error.status, error.message.clone()),
        (502, format!("{OTHER} did not stop on hotel: {words} — the on-demand group {id} is left as it was"))
    );
    assert_eq!(said(&error), ("onDemandStopFailed".to_string(), json!({"cell": OTHER, "group": id, "error": words})));
    assert_eq!(scout.targets(), ["/api/pairing", "/api/llama-node/stop"], "negative: a stop refused reads nothing more");
    let kept = desk(&app).list("hotel").unwrap()["groups"][0].clone();
    assert_eq!(
        (kept["on"].clone(), kept["heldBy"][0]["cellId"].clone()),
        (json!(false), json!(OTHER)),
        "the group left as it was"
    );
}

/// Issue #459: an assembly named to stop that holds no card of the group is not stopped — what the operator asked for is the card free, and
/// it is: the group is switched on, and the answer says no stop was sent, and why. A `stopCellId` that names no assembly, or goes with a
/// switch off, is refused; one of null is none, and the switch is the switch as ever.
#[test]
fn an_assembly_that_holds_no_card_of_the_group_is_not_stopped_to_switch_it_on() {
    let (_folder, app) = controller("stop-none");
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "sierra-other"}));
    let scout = scout_of_hotel(&app, json!({"ok": true}), Some(hotel_state(json!([]))), json!([running(OTHER, 41)]), json!([]));
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let switch = |said: Value| {
        let mut body = json!({"groupId": id});
        Coerce::extend(&mut body, &said);
        desk(&app).switch(&body)
    };
    assert_eq!(
        refused(switch(json!({"on": false, "stopCellId": OTHER}))),
        (400, "stopCellId names the assembly to stop before the group is switched on: it goes with on true".to_string())
    );
    assert_eq!(
        refused(switch(json!({"on": true, "stopCellId": "gpu-1"}))),
        (400, "stopCellId must name an assembly by its id, as c0a1b2c3d".to_string())
    );
    let switched = switch(json!({"on": true, "stopCellId": OTHER})).unwrap();
    let why = format!("{OTHER} holds no card of the on-demand group {id}: nothing was stopped");
    assert_eq!(
        (switched["group"]["on"].clone(), switched["stopped"].clone()),
        (json!(true), json!({"sent": false, "why": why})),
        "it runs on GPU 0, and the group's card is GPU 1"
    );
    assert_eq!(scout.targets(), Vec::<String>::new(), "negative: no stop sent, nothing read");
    let plain = switch(json!({"on": false, "stopCellId": null})).unwrap();
    assert_eq!((plain["group"]["on"].clone(), plain.get("stopped")), (json!(false), None), "a stopCellId of null is none");
}

/// Issue #459, after the stop: its scout's word that it stopped stands where the machine's state could not be read since — the group is
/// switched on, and the record names the stopped one until the machine's next report. What came onto the card meanwhile — the state read
/// at the stop names another one there — keeps the group off, and the words say the stop that was made.
#[test]
fn after_the_stop_the_group_goes_by_its_scout_s_word_and_by_what_came_onto_the_card() {
    let (_folder, app) = controller("stop-after");
    let second = "c0a1b2c40";
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    assembly(&app, "hotel", second, json!({"MODEL_FILE": "a/two.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-two"}));
    let came = Some(hotel_state(json!([running(second, 42)])));
    let scout = scout_of_hotel(&app, json!({"ok": true}), came, json!([running(OTHER, 41)]), json!([]));
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let stop_and_on = || desk(&app).switch(&json!({"groupId": id, "on": true, "stopCellId": OTHER}));
    let error = stop_and_on().unwrap_err();
    let held = "the on-demand group GPU 1 cannot take its cards: GPU 1: «sierra-two»";
    assert!(
        error.message.starts_with(&format!("{OTHER} stopped on hotel, and the group stays off: {held}")),
        "{}",
        error.message
    );
    assert_eq!((error.status, said(&error).0), (409, "onDemandCardsHeld".to_string()), "the page says what holds it now");
    assert_eq!(scout.targets(), ["/api/pairing", "/api/llama-node/stop", "/api/state"]);
    assert_eq!(desk(&app).list("hotel").unwrap()["groups"][0]["on"], json!(false));
    let scout = scout_of_hotel(&app, json!({"ok": true}), None, json!([running(OTHER, 41)]), json!([]));
    let switched = stop_and_on().unwrap();
    assert_eq!((switched["group"]["on"].clone(), switched["stopped"]["sent"].clone()), (json!(true), json!(true)));
    assert_eq!(scout.targets(), ["/api/pairing", "/api/llama-node/stop", "/api/state"], "its state asked, and not said");
    assert_eq!(switched["group"]["heldBy"][0]["cellId"], json!(OTHER), "the record not read again still names it");
    report(&app, json!([]), json!([]));
    assert_eq!(desk(&app).list("hotel").unwrap()["groups"][0]["heldBy"], json!([]), "and the machine's next report does not");
}

#[test]
fn train_place_pair_can_join_its_own_group_in_declared_order() {
    let (_folder, app) = controller("train-pair");
    let cell = "c0a1b2c3e";
    assembly(&app, "hotel", cell, json!({"MODEL_FILE":"a/b.gguf","DEVICE":"CUDA1,CUDA0"}));
    let group = made(&app, json!([0, 1]), &[cell]);
    assert_eq!(group["cards"], json!([0, 1]));
}

#[test]
fn train_pair_refusal_names_only_the_card_that_cannot_compute_nvfp4() {
    let (_folder, app) = controller("train-pair-miss");
    let cell = "c0a1b2c3e";
    assembly(&app, "hotel", cell, json!({"MODEL_FILE":"a/x-NVFP4.gguf","DEVICE":"CUDA1,CUDA0"}));
    let error = desk(&app).create(&json!({"hostId":"hotel","cards":[0,1],"cellIds":[cell]})).unwrap_err();
    assert_eq!(error.message, "x-NVFP4 needs a compatible pair: GPU 0 unavailable or incompatible");
    assert_eq!(said(&error), ("trainFitPair".to_string(), json!({"cell": "x-NVFP4", "cards": "GPU 0"})));
}

#[test]
fn train_review_confirmed_nvfp4_expert_peer_can_join_the_group() {
    peer_proof("x-NVFP4.basalt");
}

#[test]
fn train_review_ordinary_name_needs_the_same_pair_proof() {
    peer_proof("x.basalt");
}

/// The version of the engine of packs that runs some models on an RTX 5090 and an RTX 3090.
const PEER: &str = "0.7.3-peer-aaec0942c";

/// A machine of both cards with that engine on it.
pub(super) fn peer_machine(app: &App, host: &str) {
    let card =
        |index: i64, name: &str| json!({"index": index, "uuid": format!("GPU-{index}"), "name": name, "memoryTotalMiB": 32_607});
    let engine = json!({"state": "installed", "engine": "basalt", "version": PEER, "path": "/fake",
        "commit": "aaec0942c50a7c5877833cab6fc7a8b99df29564", "peerAmpere": true});
    let said = json!({"host": {"id": host, "name": host}, "gpus": [card(0, "NVIDIA GeForce RTX 3090"), card(1, "NVIDIA GeForce RTX 5090")],
        "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}, "installedEngines": [engine]});
    FleetReads::of(app).record(&said, false).unwrap();
}

/// A model file of that engine's in the library, of architecture `arch`.
pub(super) fn peer_model(app: &App, model: &str, arch: &str) {
    std::fs::create_dir_all(app.models_dir()).unwrap();
    let path = app.models_dir().join(model);
    let meta = json!({"gguf_kv": {"general.architecture": arch}}).to_string();
    crate::models::part_index::tests::Sample::with_meta(&path, &[("experts", 2 << 20, 4096)], 4 << 20, meta.as_bytes());
}

/// An assembly on both cards of `host` with that engine.
pub(super) fn peer_assembly(app: &App, host: &str, cell: &str, model: &str) {
    use crate::domain::{aliases::Aliases, engine_ids::EngineIds};
    use crate::store::topology::Topology;
    assembly(app, host, cell, json!({"RUNNER": "basalt", "MODEL_FILE": model, "trainLayout": {"cards": [1, 0], "mode": "peer"}}));
    app.admin.saving(|doc| {
        Aliases::ready(doc, &app.runners, &app.alias_ids).unwrap();
        let source = EngineIds::first_of_engine(doc, &app.runners, "basalt").unwrap().unwrap().number;
        let said = json!({"name": format!("peer of {cell}"), "engine": "basalt", "version": {"kind": "exact", "value": PEER}, "copyCommandsFrom": source});
        let id = EngineIds::put(doc, &app.runners, &said).unwrap();
        Topology::of(doc).find_slot(cell).unwrap()["engineId"] = id["engineId"]["number"].clone();
    });
}

fn peer_proof(model: &str) {
    use crate::store::topology::Topology;
    let (_folder, app) = controller(&format!("peer-proof-{model}"));
    let cell = "c0a1b2c3e";
    peer_machine(&app, "hotel");
    peer_model(&app, model, "qwen4exp");
    peer_assembly(&app, "hotel", cell, model);
    app.admin
        .saving(|doc| Topology::of(doc).hosts().get_mut("hotel").unwrap()["installedEngines"][0]["peerAmpere"] = json!(false));
    let create = || desk(&app).create(&json!({"hostId":"hotel","cards":[0,1],"cellIds":[cell]}));
    assert_eq!(refused(create()).0, 409);
    app.admin
        .saving(|doc| Topology::of(doc).hosts().get_mut("hotel").unwrap()["installedEngines"][0]["peerAmpere"] = json!(true));
    create().unwrap();
}

#[path = "copies/tests.rs"]
mod copies;
#[path = "pair_files/tests.rs"]
mod pair_files;
#[path = "transfer/tests.rs"]
mod transfers;
#[path = "verdicts/tests.rs"]
mod verdicts;
