//! Where a kept build and a new one can stand (`BuildPlaces`, #753): a controller with made-up files and a made-up machine, GPU 0 small and almost
//! free, GPU 1 big and almost full.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests name expected words and rows")]
use super::super::super::gate::StartGate;
use super::*;
use crate::domain::aliases::Aliases;
use crate::domain::engine_ids::EngineIds;
use crate::store::topology::Topology;
use crate::tests::{HandClock, PinsHeld, TestApp, TestFolder, gguf_file};
use rules::AliasRole;
use std::sync::Arc;

const CELL: &str = "c0a1b2c01";
const OTHER: &str = "c0a1b2c02";
const GIB: u64 = 1 << 30;
const MIB: f64 = 1024. * 1024.;

struct Rig {
    app: Arc<App>,
    clock: Arc<HandClock>,
    /// Its folder goes with it.
    _folder: TestFolder,
}

/// What a machine or a model is changed by.
type Change<'a> = &'a dyn Fn(&Rig);

impl Rig {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("places-{name}"));
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        std::fs::create_dir_all(app.models_dir()).unwrap();
        app.admin.saving(|doc| Aliases::ready(doc, &app.runners, &app.alias_ids)).unwrap();
        let report = json!({"id": "box", "name": "Box", "lastSeen": 1_000, "scoutVersion": "2.92.0",
            "gpus": [{"index": 0, "uuid": "A", "name": "NVIDIA GeForce RTX 3090", "memoryTotalMiB": 24_576, "memoryFreeMiB": 21_197},
                     {"index": 1, "uuid": "B", "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607, "memoryFreeMiB": 9_011}],
            "cpu": {"physicalCores": 16, "availableCores": 32, "ram": {"totalGb": 60.5, "usedGb": 33.4}}, "llamaNodes": [], "computeApps": [],
            "modelCache": {"work": {"chosen": true}}});
        app.admin.saving(|doc| {
            Topology::of(doc).hosts().insert("box".to_string(), PinsHeld::in_record(&app.runners, report));
        });
        Self { app, clock, _folder: folder }
    }

    /// The machine reports itself anew, changed so.
    fn hears(&self, change: impl FnOnce(&mut Value)) {
        self.app.admin.saving(|doc| change(Topology::of(doc).hosts().get_mut("box").unwrap()));
    }

    /// Another build runs on GPU 1 and holds `mib` of it.
    fn neighbour(&self, mib: i64) {
        self.hears(|host| {
            host["llamaNodes"] = json!([{"id": OTHER, "running": true, "phase": "running", "pid": 22, "pids": [22]}]);
            host["computeApps"] = json!([{"pid": 22, "gpuUuid": "B", "usedMiB": mib}]);
        });
    }

    /// A GGUF of `gib` GiB of weights in sixteen layers.
    fn gguf(&self, file: &str, gib: u64) {
        let layers: Vec<(String, u64)> = (0..16).map(|n| (format!("blk.{n}.weight"), n * gib * GIB / 16)).collect();
        let layers: Vec<(&str, u64)> = layers.iter().map(|(name, at)| (name.as_str(), *at)).collect();
        let header = [
            ("general.architecture", json!("llama")),
            ("llama.block_count", json!(16)),
            ("llama.context_length", json!(8192)),
            ("llama.embedding_length", json!(4096)),
            ("llama.attention.head_count", json!(32)),
            ("llama.attention.head_count_kv", json!(4)),
        ];
        gguf_file(&self.app.models_dir().join(file), &header, &layers, gib * GIB);
    }

    /// A checkpoint of `gib` GiB: a folder of the library, as vLLM reads one.
    fn checkpoint(&self, place: &str, gib: u64) {
        let at = self.app.models_dir().join(place);
        std::fs::create_dir_all(&at).unwrap();
        let config = json!({"model_type": "llama"}).to_string();
        std::fs::File::create(at.join("model.safetensors")).unwrap().set_len(gib * GIB - config.len() as u64).unwrap();
        std::fs::write(at.join("config.json"), config).unwrap();
    }

    /// A pack of 2 GiB of dense weights and `gib` GiB of experts, of a window of 8192 tokens.
    fn pack(&self, file: &str, gib: u64) {
        let head = json!({"general.architecture": "qwen4exp", "qwen4exp.block_count": 48, "qwen4exp.context_length": 8192,
            "qwen4exp.embedding_length": 2560, "qwen4exp.attention.head_count_kv": 2, "qwen4exp.attention.key_length": 256,
            "qwen4exp.attention.value_length": 256, "qwen4exp.full_attention_interval": 4, "qwen4exp.expert_count": 512});
        crate::tests::basalt_pack_at(&self.app.models_dir().join(file), &head, &[("dense", 2 * GIB), ("experts", gib * GIB)]);
    }

    /// The alias that holds `role`.
    fn alias(&self, role: AliasRole) -> String {
        let table = self.app.admin.read(|doc| Aliases::list(doc, &self.app.runners)).unwrap();
        let rows = table["aliases"].as_array().unwrap();
        rows.iter().find(|row| row["role"] == role.id()).unwrap()["id"].as_str().unwrap().to_string()
    }

    /// Keeps the build `CELL` of `config`.
    fn keeps(&self, config: Value) {
        self.app.admin.saving(|doc| {
            Topology::of(doc).put_slot(CELL, json!({"id": CELL, "hostId": "box", "config": config, "values": {}}));
        });
    }

    /// Writes these words into the kept build, each in the value of the alias that holds its role: a build of aliases reads no field for them.
    fn says(&self, words: &[(AliasRole, &str)]) {
        let values: Value =
            words.iter().map(|(role, word)| (self.alias(*role), json!(word))).collect::<serde_json::Map<_, _>>().into();
        self.app.admin.saving(|doc| Topology::of(doc).slots()[CELL]["values"] = values);
    }

    fn asked(&self, body: &Value) -> Value {
        BuildPlaces::asked(&self.app, body, true).unwrap()
    }

    /// The places of the kept build.
    fn places(&self) -> Value {
        self.asked(&json!({"hostId": "box", "cellId": CELL}))
    }

    /// The same question as the wagons over the lanes ask it: of the build laid at `placement`, or as it is kept where that is null.
    fn train(&self, placement: Value) -> Value {
        self.train_asked(placement).unwrap()
    }

    fn train_asked(&self, placement: Value) -> Result<Value, AppError> {
        self.planned(placement, Value::Null)
    }

    /// The plan of the kept build laid at `placement` once the runs of `evict` are gone, as the page asks it before it stops anybody.
    fn planned(&self, placement: Value, evict: Value) -> Result<Value, AppError> {
        let slot = self.app.admin.read(|doc| doc["topology"]["serverSlots"][CELL].clone());
        let mut body =
            json!({"hostId": "box", "cellId": CELL, "train": true, "config": slot["config"], "values": slot["values"]});
        for (key, said) in [("placement", placement), ("evict", evict), ("engineId", slot["engineId"].clone())] {
            if !said.is_null() {
                body[key] = said;
            }
        }
        CellRamPlan::asked(&self.app, &body, "box", &PlannedCell::asked(&body))
    }
}

/// The row of `at` — a card's number, or `ram`.
fn row<'v>(said: &'v Value, at: &str) -> &'v Value {
    let rows = said["places"].as_array().unwrap();
    rows.iter().find(|row| if at == "ram" { row["place"] == "ram" } else { row["card"].as_u64() == at.parse().ok() }).unwrap()
}

fn mib(row: &Value, key: &str) -> f64 {
    row[key].as_f64().unwrap_or_else(|| panic!("{key}: {row}"))
}

fn near(one: f64, other: f64) -> bool {
    (one - other).abs() <= 2.
}

/// Issue #753, the filling s1 of the mock-up: kept on the full card. It goes whole on the free one, that is the place to advise, and where it stands a
/// part of it goes to the machine's memory.
#[test]
fn a_build_kept_on_a_full_card_is_told_what_each_place_does_to_it() {
    let rig = Rig::new("s1");
    rig.gguf("m.gguf", 17);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    let said = rig.places();
    let (free, full) = (row(&said, "0"), row(&said, "1"));
    assert_eq!(
        (free["fit"].as_str(), free["starts"].as_bool(), free["here"].as_bool()),
        (Some("whole"), Some(true), Some(false))
    );
    assert!(mib(free, "takesMiB") > 17. * 1024., "its cache beside its weights: {free}");
    assert!(near(mib(free, "takesMiB") + mib(free, "leavesMiB"), 21_197.), "{free}");
    assert_eq!(
        (full["fit"].as_str(), full["starts"].as_bool(), full["here"].as_bool()),
        (Some("spills"), Some(true), Some(true))
    );
    assert_eq!(mib(full, "takesMiB"), 9_011., "all the room of the card: {full}");
    assert!(near(mib(full, "takesMiB") + mib(full, "spillsMiB"), mib(free, "takesMiB")), "one model on both: {full}");
    assert_eq!(said["best"], json!({"place": "card", "card": 0}));
    assert_eq!(
        (&said["now"]["cards"], &said["now"]["starts"], &said["now"]["refusal"]),
        (&json!([1]), &json!(true), &Value::Null)
    );
    assert_eq!(said["now"]["spillsMiB"], full["spillsMiB"]);
    assert_eq!((&said["running"], &said["group"], &said["cellId"]), (&json!(false), &Value::Null, &json!(CELL)));
    assert_eq!(said["places"].as_array().unwrap().len(), 3, "a row for each card, and one for the memory");
}

/// The step, the wagons over it and the refusal of a start show one set of figures (decision 2 of #753).
#[test]
fn the_figures_of_a_place_are_the_ones_the_wagons_show_there() {
    let rig = Rig::new("parity");
    for (gib, config) in [
        (17, json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"})),
        (30, json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "-1", "FIT_TARGET": "4096"})),
        (5, json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "999"})),
    ] {
        rig.gguf("m.gguf", gib);
        rig.keeps(config);
        let said = rig.places();
        for card in [0, 1] {
            let row = row(&said, &card.to_string());
            let train = rig.train(json!({"kind": "model", "cards": [card]}));
            let lane = &train["train"]["memory"]["cards"][card];
            assert_eq!(lane["card"], card);
            let short = lane["shortGiB"].as_f64().unwrap() * 1024.;
            let whole = lane["totalBytes"].as_f64().unwrap() / MIB;
            let spills = row["spillsMiB"].as_f64().or(row["shortMiB"].as_f64()).unwrap_or(0.);
            assert!(near(spills, short), "{gib} on {card}: {row} {lane}");
            assert!(near(mib(row, "takesMiB") + spills, whole), "{gib} on {card}: {row} {lane}");
            assert_eq!(train["start"]["starts"], row["starts"], "{gib} on {card}: {row}");
        }
        let (ram, train) = (row(&said, "ram"), rig.train(json!({"kind": "model", "place": "ram"})));
        let figure = |key: &str| train["needVsBound"][key].as_f64().unwrap();
        assert!(near(mib(ram, "takesMiB"), figure("needMiB")), "{gib}: {ram} {}", train["needVsBound"]);
        if ram["fit"] == "ramShort" {
            assert!(near(mib(ram, "needMiB"), figure("needMiB") + figure("roomMiB")), "{gib}: {ram}");
        }
        assert_eq!(train["start"]["starts"], ram["starts"], "{gib}: {ram}");
    }
}

/// «Закрыто или открыто, решает сервер. Он же отвечает на вопрос старта» (#753): each place is laid there, kept, and the very request its start would send
/// is held to the machine's checks. The button and the refusal are one word, on a machine with room and on a full one.
#[test]
fn a_place_is_closed_exactly_where_the_start_of_the_build_laid_there_is_refused() {
    let rig = Rig::new("one-word");
    let mut heard = std::collections::BTreeSet::new();
    for (gib, used) in [(17, 33.4), (17, 58.), (30, 33.4), (30, 8.), (50, 8.), (2, 59.9)] {
        rig.gguf("m.gguf", gib);
        rig.hears(|host| host["cpu"]["ram"]["usedGb"] = json!(used));
        for layers in ["auto", "999", "4"] {
            let config = json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": layers});
            rig.keeps(config);
            let said = rig.places();
            let mut placements = vec![("ram", json!({"kind": "model", "place": "ram"}))];
            placements.extend([("0", json!({"kind": "model", "cards": [0]})), ("1", json!({"kind": "model", "cards": [1]}))]);
            for (at, placement) in placements {
                rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": layers}));
                let laid = rig.train(placement)["train"].clone();
                let slot = json!({"id": CELL, "hostId": "box", "config": laid["config"], "values": laid["values"]});
                rig.app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
                let (id, slot) = CellOps::of(&rig.app).placed_by_id(CELL).unwrap();
                let host = CellRamPlan::heard(&rig.app, "box").unwrap();
                let request = CellOps::of(&rig.app).would_start((&id, &host), CELL, &slot).unwrap();
                let cell = PlannedCell::Named(CELL.to_string());
                let lack = StartGate { app: &rig.app, host_id: "box", host: &host, cell: &cell }.lack_of(&request);
                let row = row(&said, at);
                assert_eq!(
                    row["starts"],
                    json!(!lack.refuses()),
                    "{gib} GiB, {used} used, {layers} layers, at {at}: {row}\n{lack:?}"
                );
                heard.insert((at, lack.refuses()));
            }
        }
    }
    assert!(heard.contains(&("ram", true)) && heard.contains(&("ram", false)), "both answers were met: {heard:?}");
    assert!(heard.contains(&("1", true)) && heard.contains(&("0", false)), "on the cards too: {heard:?}");
}

/// The issue's own check: `FIT_TARGET` counted for an emptier moment keeps the card's room from the model, and «fits whole» would not come true. Laid
/// anew, the model is told the margin and the threads of its new place.
#[test]
fn a_margin_of_another_moment_is_counted_where_it_stands_and_written_anew_where_it_goes() {
    let rig = Rig::new("margin");
    rig.gguf("m.gguf", 6);
    let config = |more: Value| {
        let mut config = json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"});
        config.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        config
    };
    rig.keeps(config(json!({})));
    assert_eq!(row(&rig.places(), "1")["fit"], "whole", "with no margin written it fits");
    rig.keeps(config(json!({"FIT_TARGET": "5000", "PLACE_THREADS": "1"})));
    let said = rig.places();
    let here = row(&said, "1");
    assert_eq!((here["fit"].as_str(), here["here"].as_bool()), (Some("spills"), Some(true)), "{here}");
    assert!(mib(here, "takesMiB") <= 9_011. - 5_000. + 257., "the margin is not the model's: {here}");
    assert_eq!(row(&said, "0")["fit"], "whole");
    let kept = rig.train(Value::Null);
    assert!(
        near(kept["train"]["memory"]["cards"][1]["shortGiB"].as_f64().unwrap() * 1024., mib(here, "spillsMiB")),
        "the wagons say it too"
    );
    assert_eq!(kept["train"]["config"]["FIT_TARGET"], "5000", "and nobody rewrites what did not move");
    let there = rig.train(json!({"kind": "model", "cards": [0]}))["train"].clone();
    assert_eq!((&there["config"]["FIT_TARGET"], &there["config"]["PLACE_THREADS"]), (&json!("256"), &json!("1")));
    let line: Vec<&str> = there["argv"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(line.windows(2).any(|pair| pair == ["--fit-target", "256"]), "the line says what the settings do: {line:?}");
    let ram = rig.train(json!({"kind": "model", "place": "ram"}))["train"].clone();
    assert_eq!(
        (&ram["config"]["FIT_TARGET"], &ram["config"]["PLACE_THREADS"]),
        (&json!(""), &json!("16")),
        "one thread would compute it all"
    );
    // Whoever saves by the gesture itself, and not by what its preview proposed, keeps the same settings.
    let slot = rig.app.admin.read(|doc| doc["topology"]["serverSlots"][CELL].clone());
    for (placement, laid) in [(json!({"kind": "model", "cards": [0]}), there), (json!({"kind": "model", "place": "ram"}), ram)] {
        for cell in [json!(CELL), json!({"id": CELL, "hostId": "box", "version": "1"})] {
            let save = json!({"cellId": cell, "config": slot["config"], "values": slot["values"], "placement": placement});
            let kept = Train::for_save(&rig.app, &save, "box").unwrap().unwrap();
            assert_eq!(kept["config"], laid["config"], "{save}");
        }
    }
}

/// The margin of the place a build leaves takes no room where it goes: the plan writes a new one there, and the row, the wagons and the threads go by
/// that one. On the stand a model that lay whole on the other card was told «11.3 GiB go to RAM» (#753).
#[test]
fn the_margin_of_the_place_it_leaves_takes_no_room_where_it_goes() {
    let rig = Rig::new("margin-left");
    // Beside the old margin GPU 0 would have 6.5 GiB for it.
    rig.gguf("m.gguf", 10);
    for layers in ["auto", "999"] {
        rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": layers, "FIT_TARGET": "15000"}));
        let said = rig.places();
        let there = row(&said, "0");
        assert_eq!(told(there), ("whole", true, ""), "{layers}: {there}");
        let plan = rig.train(json!({"kind": "model", "cards": [0]}))["train"].clone();
        assert_eq!(plan["memory"]["cards"][0]["shortGiB"].as_f64(), Some(0.), "{layers}: {}", plan["memory"]);
        let told = (&plan["config"]["FIT_TARGET"], &plan["config"]["PLACE_THREADS"]);
        assert_eq!(told, (&json!("256"), &json!("1")), "{layers}: a whole model needs one thread");
    }
}

/// Issue #712 and the owner's word of 2026-12-19: what is known of its past runs alone warns, and closes nothing.
#[test]
fn a_past_peak_that_does_not_fit_warns_and_the_place_stays_open() {
    let rig = Rig::new("peak");
    let id = rig.app.admin.saving(|doc| {
        let own = json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1.0"},
            "launch": {"command": "{adapter}/run.sh --port {port}", "health": "/readyz"}});
        EngineIds::put(doc, &rig.app.runners, &own).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    let slot =
        json!({"id": CELL, "hostId": "box", "engineId": id, "config": {"RUNNER": "polystrata", "ENV": "CUDA_VISIBLE_DEVICES=0"}});
    rig.app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
    let never_ran = rig.places();
    let here = row(&never_ran, "0");
    assert_eq!(
        (here["fit"].as_str(), here["starts"].as_bool(), &here["takesMiB"]),
        (Some("unsized"), Some(true), &Value::Null),
        "{here}"
    );
    let fields = crate::domain::assembly::AssemblyFields::read(&rig.app.runners).unwrap();
    let ran = json!({"host": {"id": "box"}, "llamaNodes": [{"id": CELL, "pid": 77, "running": true,
        "peak": {"ramMiB": 1_000, "ramAt": 900, "vramMiB": [{"card": 0, "mib": 23_000, "at": 900}]}}]});
    rig.app.admin.saving(|doc| crate::fleet::server_cells::PeakKeep::follow(&mut Topology::of(doc), &fields, "box", &ran));
    let said = rig.places();
    let here = row(&said, "0");
    assert_eq!(
        (here["fit"].as_str(), here["starts"].as_bool(), here["byPeak"].as_bool()),
        (Some("cardShort"), Some(true), Some(true)),
        "{here}"
    );
    assert!(near(mib(here, "shortMiB"), mib(here, "needMiB") - 21_197.), "{here}");
}

/// A machine that is silent is not guessed about, and a question of another machine is not answered by this one.
#[test]
fn a_silent_machine_and_a_wrong_one_have_no_places() {
    let rig = Rig::new("silent");
    rig.gguf("m.gguf", 2);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0"}));
    let refused = |body: Value| {
        let why = BuildPlaces::asked(&rig.app, &body, true).err().unwrap();
        (why.status, why.answer()["key"].as_str().unwrap_or_default().to_string())
    };
    assert_eq!(refused(json!({"hostId": "attic", "cellId": CELL})), (409, "trainReload".to_string()), "it was moved meanwhile");
    assert_eq!(refused(json!({"hostId": "box", "cellId": "c0a1b2c99"})).0, 404, "deleted meanwhile");
    assert_eq!(refused(json!({"hostId": "box"})).0, 400, "no build at all");
    rig.clock.pass(10_000);
    assert_eq!(refused(json!({"hostId": "box", "cellId": CELL})), (502, "engineMachineSilent".to_string()));
    rig.hears(|host| host["lastSeen"] = json!(11_000));
    assert_eq!(rig.places()["places"].as_array().unwrap().len(), 3, "and as soon as it reports it is answered");
}

/// A guest asks of a kept build alone, and what it sends of its own is not read (decision of 2026-12-27).
#[test]
fn a_guest_hears_of_the_kept_build_and_of_nothing_it_made_up() {
    let rig = Rig::new("guest");
    rig.gguf("m.gguf", 17);
    rig.gguf("big.gguf", 40);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0"}));
    let guest = |body: &Value| BuildPlaces::asked(&rig.app, body, false);
    let kept = rig.places();
    assert_eq!(guest(&json!({"hostId": "box", "cellId": CELL})).unwrap(), kept);
    let made_up = json!({"hostId": "box", "cellId": CELL, "config": {"MODEL_FILE": "big.gguf", "DEVICE": "CUDA1"}, "values": {"x": "1"},
        "placement": {"place": "card", "card": 1}, "evict": [{"cellId": "c0a1b2c02", "pid": 1}]});
    assert_eq!(guest(&made_up).unwrap(), kept, "nothing of it is read");
    assert_ne!(
        rig.asked(&json!({"hostId": "box", "cellId": CELL, "config": made_up["config"]}))["places"],
        kept["places"],
        "negative: of an administrator it is"
    );
    let why = guest(&json!({"hostId": "box", "config": made_up["config"]})).unwrap_err();
    assert_eq!((why.status, &why.answer()["key"]), (403, &json!("accountOnlyReads")));
}

/// A new build asks with its own settings; it stands nowhere yet, and a model larger than any card goes to the one that takes the most of it.
#[test]
fn a_new_build_stands_nowhere_and_a_big_one_is_advised_the_card_that_takes_the_most() {
    let rig = Rig::new("fresh");
    rig.gguf("m.gguf", 5);
    rig.gguf("big.gguf", 22);
    rig.gguf("huge.gguf", 30);
    let engine =
        rig.app.admin.read(|doc| EngineIds::first_of_engine(doc, &rig.app.runners, "llama-server")).unwrap().unwrap().number;
    let fresh = |file: &str| {
        rig.asked(
            &json!({"hostId": "box", "engineId": engine, "values": {}, "config": {"MODEL_FILE": file, "N_GPU_LAYERS": "auto"}}),
        )
    };
    let small = fresh("m.gguf");
    assert_eq!((&small["now"], &small["cellId"], &small["running"]), (&Value::Null, &Value::Null, &json!(false)));
    assert!(small["places"].as_array().unwrap().iter().all(|row| row["here"] == false), "{small}");
    assert_eq!(small["best"], json!({"place": "card", "card": 0}), "both hold it, and the first has more to spare");
    let big = fresh("big.gguf");
    assert_eq!((&row(&big, "0")["fit"], &row(&big, "1")["fit"]), (&json!("spills"), &json!("spills")), "{big}");
    assert_eq!(big["best"], json!({"place": "card", "card": 0}));
    assert!(mib(row(&big, "0"), "spillsMiB") < mib(row(&big, "1"), "spillsMiB"));
    // Beside the fuller card the memory is short of what is left of a larger one: that place is closed, and the other one advised.
    let huge = fresh("huge.gguf");
    assert_eq!((told(row(&huge, "0")), told(row(&huge, "1"))), (("spills", true, ""), ("ramShort", false, "")), "{huge}");
    assert_eq!(huge["best"], json!({"place": "card", "card": 0}));
}

/// Its run stands where the machine measured it; the other places are weighed with what its stop frees.
#[test]
fn a_running_build_holds_what_its_machine_measured_and_moves_with_its_own_memory_back() {
    let rig = Rig::new("running");
    rig.gguf("m.gguf", 20);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"}));
    assert_eq!(row(&rig.places(), "0")["fit"], "whole");
    rig.hears(|host| {
        host["gpus"][0]["memoryFreeMiB"] = json!(500);
        host["llamaNodes"] = json!([{"id": CELL, "running": true, "phase": "running", "pid": 21, "pids": [21], "memory": {"chargeBytes": 3 * GIB}}]);
        host["computeApps"] = json!([{"pid": 21, "gpuUuid": "A", "usedMiB": 20_697}]);
    });
    let said = rig.places();
    let here = row(&said, "0");
    assert_eq!((here["fit"].as_str(), here["here"].as_bool(), here["starts"].as_bool()), (Some("runs"), Some(true), Some(true)));
    assert_eq!((mib(here, "takesMiB"), mib(here, "ramMiB")), (20_697., 3_072.));
    assert_eq!(
        (&said["running"], &said["now"]["running"], &said["best"]),
        (&json!(true), &json!(true), &Value::Null),
        "nobody advises a move"
    );
    let there = row(&said, "1");
    assert_eq!(
        (there["fit"].as_str(), mib(there, "freeMiB")),
        (Some("spills"), 9_011.),
        "its own copy holds nothing there: {there}"
    );
    let ram = row(&said, "ram");
    assert_eq!(mib(ram, "partMiB"), 3_072.);
}

/// A run on the processor holds no card, though its machine says no word of it there: its row on each card has its figures, and the wagons theirs. A probe
/// that failed says as little of a run on a card, and that one stays unknown.
#[test]
fn a_run_on_the_processor_frees_nothing_on_a_card() {
    let rig = Rig::new("runs-in-ram");
    rig.gguf("m.gguf", 5);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "N_GPU_LAYERS": "0"}));
    rig.hears(|host| {
        host["llamaNodes"] = json!([{"id": CELL, "running": true, "phase": "running", "pid": 21, "pids": [21], "memory": {"chargeBytes": 6 * GIB}}]);
    });
    let said = rig.places();
    assert_eq!((row(&said, "ram")["fit"].as_str(), mib(row(&said, "ram"), "takesMiB")), (Some("runs"), 6_144.));
    assert_eq!((told(row(&said, "0")), told(row(&said, "1"))), (("whole", true, ""), ("whole", true, "")), "{said}");
    let freed = || rig.train(json!({"kind": "model", "cards": [0]}))["train"]["memory"]["cards"][0]["releaseMiB"].clone();
    assert_eq!(freed(), json!(0.));
    rig.hears(|host| host["computeApps"] = json!([{"pid": 21, "gpuUuid": "A", "usedMiB": 0}]));
    assert_eq!(
        (&row(&rig.places(), "0")["fit"], freed()),
        (&json!("unsized"), Value::Null),
        "its machine names it on a card and cannot read how much"
    );
    rig.hears(|host| host["computeApps"] = json!([]));
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    assert_eq!(row(&rig.places(), "0")["fit"], "unsized", "its settings put it on a card, and nobody measured it");
}

/// A stop asked about is counted at the place it was asked for alone.
#[test]
fn a_stop_that_was_agreed_frees_the_room_of_its_own_place_and_no_other() {
    let rig = Rig::new("stops");
    rig.gguf("m.gguf", 17);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"}));
    rig.hears(|host| {
        host["llamaNodes"] = json!([{"id": "c0a1b2c02", "running": true, "phase": "running", "pid": 22, "pids": [22]}]);
        // It lies on both cards, so a stop counted at every place would show at the other one.
        host["computeApps"] =
            json!([{"pid": 22, "gpuUuid": "B", "usedMiB": 22_000}, {"pid": 22, "gpuUuid": "A", "usedMiB": 3_000}]);
    });
    let before = rig.places();
    assert_eq!((&row(&before, "1")["fit"], &row(&before, "1")["freed"]), (&json!("spills"), &json!(false)));
    let mut ask = json!({"hostId": "box", "cellId": CELL, "placement": {"place": "card", "card": 1}, "evict": [{"cellId": "c0a1b2c02", "pid": 22}]});
    let after = rig.asked(&ask);
    let there = row(&after, "1");
    assert_eq!((there["fit"].as_str(), mib(there, "freeMiB")), (Some("whole"), 31_011.), "{there}");
    assert_eq!(there["freed"], true, "and it says that this is counted");
    for at in ["0", "ram"] {
        assert_eq!(row(&after, at), row(&before, at), "the other places as they were");
    }
    ask["evict"][0]["pid"] = json!(99);
    let why = BuildPlaces::asked(&rig.app, &ask, true).unwrap_err();
    assert_eq!((why.status, &why.answer()["key"]), (409, &json!("trainReload")), "another run stands there since");
}

/// A plan of a kept build names itself and the runs it stops. The word of its start is of the machine after those stops: a card they make room on is
/// not said to be short, and a card they do not is (#753).
#[test]
fn the_start_of_a_plan_is_weighed_after_the_stops_it_names() {
    let rig = Rig::new("plan-stops");
    rig.checkpoint("maker/ten", 10);
    rig.keeps(json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/ten", "ENV": "CUDA_VISIBLE_DEVICES=0"}));
    rig.says(&[(AliasRole::GpuMemory, "0.6")]);
    let there = || json!({"kind": "model", "cards": [1]});
    let stops = json!([{"cellId": OTHER, "pid": 22}]);
    rig.neighbour(22_000);
    let as_it_is = rig.train(there())["start"].clone();
    assert_eq!((&as_it_is["starts"], &as_it_is["card"]["card"], &as_it_is["refusal"]), (&json!(false), &json!(1), &Value::Null));
    let after = rig.planned(there(), stops.clone()).unwrap();
    assert_eq!(after["start"], json!({"starts": true, "card": null, "ram": null, "refusal": null}));
    rig.neighbour(3_000);
    let little = rig.planned(there(), stops).unwrap()["start"].clone();
    assert_eq!((&little["starts"], &little["card"]["roomMiB"]), (&json!(false), &json!(12_011)), "{little}");
    // Its own copy is set aside by its name. Among the stops it would be counted twice.
    rig.hears(|host| host["llamaNodes"] = json!([{"id": CELL, "running": true, "phase": "running", "pid": 21, "pids": [21]}]));
    let why = rig.planned(there(), json!([{"cellId": CELL, "pid": 21}])).unwrap_err();
    assert_eq!((why.status, &why.answer()["key"]), (409, &json!("trainReload")));
}

/// Nobody is stopped for a start that this controller refuses, whatever the reason: the plan says it in the start's own words before anybody presses,
/// and the rows keep their figures, for it is no word on a place (#753).
#[test]
fn a_plan_that_stops_a_neighbour_says_what_would_refuse_its_start() {
    let llama = || json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"});
    let vllm = || json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/ten", "ENV": "CUDA_VISIBLE_DEVICES=1"});
    let basalt = || json!({"RUNNER": "basalt", "MODEL_FILE": "x.basalt", "ENV": "CUDA_VISIBLE_DEVICES=1"});
    let old_scout = |rig: &Rig| rig.hears(|host| host["scoutVersion"] = json!("2.40.0"));
    let no_version = |rig: &Rig| rig.hears(|host| host["installedEngines"] = json!([]));
    let no_folder = |rig: &Rig| rig.hears(|host| host["modelCache"]["work"]["chosen"] = json!(false));
    let own_code = |rig: &Rig| {
        let config = json!({"model_type": "llama", "auto_map": {"AutoModelForCausalLM": "modeling_ten.Ten"}}).to_string();
        std::fs::write(rig.app.models_dir().join("maker/ten/config.json"), config).unwrap();
    };
    let cases: [(&str, Value, Change<'_>); 5] = [
        ("old-scout", llama(), &old_scout),
        ("no-version", llama(), &no_version),
        ("no-version-vllm", vllm(), &no_version),
        ("no-folder", basalt(), &no_folder),
        ("own-code", vllm(), &own_code),
    ];
    for (name, config, breaks) in cases {
        let rig = Rig::new(&format!("plan-{name}"));
        rig.gguf("m.gguf", 5);
        rig.checkpoint("maker/ten", 10);
        rig.pack("x.basalt", 8);
        rig.keeps(config);
        rig.neighbour(22_000);
        let plan = || {
            rig.planned(json!({"kind": "model", "cards": [1]}), json!([{"cellId": OTHER, "pid": 22}])).unwrap()["start"].clone()
        };
        assert_eq!(plan()["starts"], true, "{name}: the condition, nothing refuses it: {}", plan());
        let rows = rig.places()["places"].clone();
        breaks(&rig);
        let (said, start) = (plan(), CellOps::of(&rig.app).start_request("box", CELL));
        assert_eq!((&said["starts"], &said["card"], &said["ram"]), (&json!(false), &Value::Null, &Value::Null), "{name}: {said}");
        assert_eq!(said["refusal"]["error"], start["error"], "{name}: the start's own words");
        assert!(start["error"].is_string(), "{name}: {start}");
        let after = rig.places();
        assert_eq!((&after["places"], &after["now"]["refusal"]), (&rows, &said["refusal"]), "{name}");
    }
}

/// The filling s8 of the mock-up: a build dropped on the run beside it on its own card. Its row is weighed after the stop; where it stands today is
/// told as it was.
#[test]
fn a_stop_agreed_where_the_build_stands_changes_its_row_and_not_what_it_takes_today() {
    let rig = Rig::new("stops-here");
    rig.gguf("m.gguf", 17);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    rig.hears(|host| {
        host["llamaNodes"] = json!([{"id": "c0a1b2c02", "running": true, "phase": "running", "pid": 22, "pids": [22]}]);
        host["computeApps"] = json!([{"pid": 22, "gpuUuid": "B", "usedMiB": 22_000}]);
    });
    let before = rig.places();
    let stood = row(&before, "1");
    assert_eq!((told(stood), mib(stood, "freeMiB"), &stood["here"]), (("spills", true, ""), 9_011., &json!(true)));
    let ask = json!({"hostId": "box", "cellId": CELL, "placement": {"place": "card", "card": 1}, "evict": [{"cellId": "c0a1b2c02", "pid": 22}]});
    let after = rig.asked(&ask);
    let there = row(&after, "1");
    assert_eq!((told(there), mib(there, "freeMiB"), &there["here"]), (("whole", true, ""), 31_011., &json!(true)));
    assert_eq!(after["now"], before["now"], "the other one runs yet");
    assert_eq!(row(&after, "0"), row(&before, "0"));
}

/// The word, the gate and the reason of a row.
fn told(row: &Value) -> (&str, bool, &str) {
    (row["fit"].as_str().unwrap(), row["starts"].as_bool().unwrap(), row["refusal"]["key"].as_str().unwrap_or_default())
}

/// What an engine cannot do is no shortage of room: such a place is closed with the engine's own reason, the others are weighed (the fillings s3 and s7
/// of the mock-up).
#[test]
fn an_engine_goes_only_where_it_computes() {
    let rig = Rig::new("engines");
    rig.keeps(json!({"RUNNER": "whisper", "WHISPER_MODEL": "base", "ENV": "CUDA_VISIBLE_DEVICES=1"}));
    let said = rig.places();
    assert_eq!(told(row(&said, "ram")), ("never", false, "trainGpu"));
    assert_eq!(
        (told(row(&said, "0")), told(row(&said, "1"))),
        (("unsized", true, ""), ("unsized", true, "")),
        "its first run shows what it takes"
    );
    assert_eq!((&said["now"]["cards"], &row(&said, "1")["here"]), (&json!([1]), &json!(true)));
    rig.pack("x.basalt", 30);
    rig.keeps(json!({"RUNNER": "basalt", "MODEL_FILE": "x.basalt", "ENV": "CUDA_VISIBLE_DEVICES=1"}));
    let said = rig.places();
    assert_eq!(told(row(&said, "0")), ("never", false, "trainFirst"), "an older card");
    assert_eq!(told(row(&said, "ram")), ("never", false, "trainGpu"));
    let here = row(&said, "1");
    assert_eq!(
        (here["fit"].as_str(), here["starts"].as_bool()),
        (Some("whole"), Some(true)),
        "nobody said how many experts: it takes what is free: {here}"
    );
    let of_experts = |gib: &str| {
        rig.says(&[(AliasRole::ExpertsInRamGib, gib)]);
        rig.places()
    };
    let said = of_experts("30");
    let here = row(&said, "1");
    assert_eq!(
        (here["fit"].as_str(), here["starts"].as_bool()),
        (Some("ramShort"), Some(false)),
        "30 GiB of experts beside 33 GiB taken: {here}"
    );
    assert!(near(mib(here, "shortMiB"), mib(here, "needMiB") - mib(row(&said, "ram"), "roomMiB")), "{here}");
    assert_eq!(
        (&said["now"]["starts"], &said["now"]["refusal"]),
        (&json!(false), &Value::Null),
        "and it is the room its start lacks: {}",
        said["now"]
    );
    // Fewer of them in the memory, and it goes: the figure of the settings is the one weighed.
    let said = of_experts("8");
    let here = row(&said, "1");
    assert_eq!(
        (here["fit"].as_str(), here["starts"].as_bool(), &here["spillsMiB"]),
        (Some("whole"), Some(true), &Value::Null),
        "{here}"
    );
    assert!(
        mib(here, "ramMiB") >= 10. * 1024.,
        "what it keeps in the memory by its design is told apart from what did not fit: {here}"
    );
    assert_eq!(said["now"]["starts"], json!(true), "{}", said["now"]);
}

/// An engine that takes a share of its card whatever its model: the share is what the card is short of, and the machine refuses such a start. A model
/// that the share does not hold with its cache is the engine's own to refuse, so it is told and nothing is closed (#753).
#[test]
fn a_share_of_a_card_is_held_to_the_card_and_the_model_to_the_share() {
    let rig = Rig::new("share");
    rig.checkpoint("maker/ten", 10);
    let keep = |share: &str| {
        rig.keeps(json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/ten", "ENV": "CUDA_VISIBLE_DEVICES=1"}));
        rig.says(&[(AliasRole::GpuMemory, share)]);
        rig.places()
    };
    let said = keep("0.9");
    for (at, total, free) in [("0", 24_576., 21_197.), ("1", 32_607., 9_011.)] {
        let row = row(&said, at);
        assert_eq!(
            (row["fit"].as_str(), row["starts"].as_bool(), mib(row, "percent")),
            (Some("cardShort"), Some(false), 90.),
            "{row}"
        );
        assert!(near(mib(row, "shortMiB"), total * 0.9 - free) && near(mib(row, "modelMiB"), 10. * 1024.), "{row}");
    }
    assert_eq!(said["best"], Value::Null, "no card to advise");
    let said = keep("0.25");
    let here = row(&said, "1");
    assert_eq!(
        (here["fit"].as_str(), here["starts"].as_bool(), mib(here, "percent")),
        (Some("cardShort"), Some(true), 25.),
        "{here}"
    );
    assert!(near(mib(here, "needMiB"), 11. * 1024.), "the model and a GiB beside it: {here}");
    // Laid on another card it leaves there as much of its weights as the share of that card does not hold.
    let there = row(&said, "0");
    assert_eq!(
        (there["fit"].as_str(), there["starts"].as_bool(), mib(there, "spillsMiB")),
        (Some("spills"), Some(true), 5. * 1024.),
        "{there}"
    );
    let laid = rig.train(json!({"kind": "model", "cards": [0]}))["train"].clone();
    assert_eq!(
        (&laid["values"][rig.alias(AliasRole::CpuOffload)], &laid["config"]["ENV"]),
        (&json!("5"), &json!("CUDA_VISIBLE_DEVICES=0")),
        "{laid}"
    );
    assert_eq!(told(row(&said, "ram")), ("never", false, "trainGpu"));
}

/// A model whose file the library has not is of no known size, and no figure closes a place for it (the filling s10). What the start would say stands
/// apart. llama.cpp's is taken by a machine that says nothing of its copies, for it may have one; where that machine lacks the file too, the start is
/// refused here, and so is the plan of it. A model named by its folder is refused here before the machine is asked (#228).
#[test]
fn a_model_nobody_has_is_of_no_size_and_its_start_says_why() {
    let rig = Rig::new("nofile");
    rig.keeps(json!({"MODEL_FILE": "gone.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    let said = rig.places();
    for at in ["0", "1", "ram"] {
        let row = row(&said, at);
        assert_eq!(
            (row["fit"].as_str(), row["starts"].as_bool(), &row["takesMiB"]),
            (Some("unsized"), Some(true), &Value::Null),
            "{row}"
        );
    }
    assert_eq!((&said["now"]["starts"], &said["now"]["cards"], &said["best"]), (&json!(true), &json!([1]), &Value::Null));
    rig.hears(|host| host["modelCache"]["work"]["inventory"] = json!([]));
    rig.neighbour(22_000);
    let lacking = rig.places();
    assert_eq!(lacking["places"], said["places"], "the places are what they were");
    let plan = rig.planned(json!({"kind": "model", "cards": [1]}), json!([{"cellId": OTHER, "pid": 22}])).unwrap();
    for start in [&lacking["now"], &plan["start"]] {
        assert_eq!((&start["starts"], &start["refusal"]["key"]), (&json!(false), &json!("engineRestartFile")), "{start}");
    }
    rig.keeps(json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/gone", "ENV": "CUDA_VISIBLE_DEVICES=0"}));
    let said = rig.places();
    assert_eq!(
        (&said["now"]["starts"], &said["now"]["cards"], &row(&said, "0")["modelMiB"]),
        (&json!(false), &json!([0]), &Value::Null)
    );
    assert!(said["now"]["refusal"]["error"].as_str().unwrap().contains("maker/gone"), "{}", said["now"]);
    assert_ne!(row(&said, "0")["fit"], "never", "its engine does compute there");
}

/// A build over two cards stands at no one place: its rows weigh it whole on each, and what it takes now is the sum of both (the filling s13).
#[test]
fn a_build_over_two_cards_is_weighed_whole_on_each() {
    let rig = Rig::new("pair");
    rig.gguf("m.gguf", 13);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    let pair = rig.train(json!({"kind": "model", "cards": [1, 0], "mode": "layer", "shares": [1, 1]}))["train"]["config"].clone();
    rig.keeps(pair);
    let said = rig.places();
    assert_eq!((&said["now"]["cards"], &said["now"]["confirmed"]), (&json!([1, 0]), &json!(true)), "{}", said["now"]);
    assert!(said["places"].as_array().unwrap().iter().all(|row| row["here"] == false), "{said}");
    let alone = row(&said, "0");
    assert_eq!(alone["fit"], "whole");
    assert!(near(mib(&said["now"], "takesMiB"), mib(alone, "takesMiB")), "one model, however it lies: {}", said["now"]);
    assert_eq!(said["best"], json!({"place": "card", "card": 0}));
}

/// Not every version of an engine has a confirmed launch over two cards. The settings still say where the build stands, and no figure is made up for it.
#[test]
fn a_build_over_two_cards_of_a_version_with_no_confirmed_pair_says_so() {
    let rig = Rig::new("no-pair");
    rig.gguf("m.gguf", 13);
    let id = rig.app.admin.saving(|doc| {
        let old = json!({"name": "old", "engine": "llama-server", "version": {"kind": "exact", "value": "b100"}});
        EngineIds::put(doc, &rig.app.runners, &old).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    let slot = json!({"id": CELL, "hostId": "box", "engineId": id, "config": {"MODEL_FILE": "m.gguf", "N_GPU_LAYERS": "999"}, "values": {}});
    rig.app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
    let said = rig.places();
    let now = &said["now"];
    assert_eq!((&now["cards"], &now["confirmed"], &now["sizeMiB"]), (&json!([0, 1]), &json!(false), &Value::Null), "{now}");
    assert!(mib(row(&said, "0"), "sizeMiB") > 13. * 1024., "whole on one card it has its figures: {said}");
}

/// Settings of before keep the words of a split for a model on one card, or on none. They place nothing there: the wagons of such a build are drawn and
/// say the figures it has without them, and its start keeps the words (#794). They were refused, and the line about two cards stood in their place.
#[test]
fn the_words_of_a_split_place_nothing_on_one_card() {
    let rig = Rig::new("idle-split");
    rig.gguf("m.gguf", 13);
    for (device, layers, cards) in [("CUDA1", "auto", json!([1])), ("none", "0", json!([]))] {
        rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": device, "N_GPU_LAYERS": layers}));
        let plain = rig.train(Value::Null)["train"].clone();
        for words in [
            &[(AliasRole::GpuSplitMode, "layer")][..],
            &[(AliasRole::GpuSplitMode, "row"), (AliasRole::PrimaryGpu, "0")],
            &[(AliasRole::GpuSplitProportions, "3,1")],
        ] {
            rig.says(words);
            let said = rig.train(Value::Null)["train"].clone();
            let layout = &said["layout"];
            assert_eq!(
                (&layout["cards"], &layout["mode"], &layout["shares"]),
                (&cards, &Value::Null, &Value::Null),
                "{words:?}: {layout}"
            );
            assert_eq!(said["memory"], plain["memory"], "{words:?}");
            for (role, word) in words {
                assert_eq!(said["values"][rig.alias(*role)], json!(word), "what the operator wrote stays");
            }
        }
    }
}

/// A build over two cards may miss the words of its split, and the wagons refuse it. The step names the cards out loud, as a press would, so the build has its
/// figures where it stands.
#[test]
fn a_build_whose_settings_miss_a_word_of_the_placement_is_weighed_where_it_stands() {
    let rig = Rig::new("words");
    rig.gguf("m.gguf", 13);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1,CUDA0", "N_GPU_LAYERS": "auto"}));
    let refused = rig.train_asked(Value::Null).unwrap_err();
    assert_eq!(refused.answer()["key"], "trainBadSplit", "the condition: the wagons do not take it as it is kept");
    let now = &rig.places()["now"];
    assert_eq!((&now["cards"], &now["confirmed"]), (&json!([1, 0]), &json!(true)), "{now}");
    assert!(mib(now, "sizeMiB") > 13. * 1024., "{now}");
}

/// The place of a build in an on-demand group is the group's to pick: no other place is offered, on or off, and its own card is weighed with the
/// group's other assembly stopped (decision 7 of #753).
#[test]
fn a_group_picks_the_place_of_its_builds() {
    let rig = Rig::new("group");
    rig.gguf("m.gguf", 17);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"}));
    let other = "c0a1b2c02";
    rig.hears(|host| {
        let memory = json!({"chargeBytes": 12 * GIB});
        host["llamaNodes"] =
            json!([{"id": other, "running": true, "phase": "running", "pid": 22, "pids": [22], "memory": memory}]);
        host["computeApps"] = json!([{"pid": 22, "gpuUuid": "B", "usedMiB": 22_000}]);
    });
    for on in [true, false] {
        rig.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.put_slot(other, json!({"id": other, "hostId": "box", "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1"}, "values": {}}));
            let group = json!({"id": "odg-1", "hostId": "box", "cards": [1], "cellIds": [CELL, other], "sliceMinutes": 1, "waitSeconds": 10, "createdAt": 100, "on": on});
            topology.named(OnDemandGroups::SECTION).insert("odg-1".to_string(), group);
        });
        let said = rig.places();
        assert_eq!(said["group"], json!({"id": "odg-1", "cards": [1], "on": on}));
        for at in ["0", "ram"] {
            assert_eq!(told(row(&said, at)), ("never", false, "onDemandPicksPlace"));
        }
        assert_eq!(row(&said, "0")["refusal"]["params"], json!({"cards": "GPU 1"}));
        let here = row(&said, "1");
        assert_eq!(
            (here["here"].as_bool(), here["fit"].as_str(), mib(here, "freeMiB")),
            (Some(true), Some("whole"), 31_011.),
            "{here}"
        );
        assert_eq!(
            (&said["now"]["cards"], &said["best"]),
            (&json!([1]), &Value::Null),
            "the card of the group, whatever its settings say"
        );
        let refusal = said["now"]["refusal"]["key"].as_str();
        assert_eq!(
            refusal,
            (!on).then_some("onDemandStartGroupOff"),
            "only a group that is off refuses a start by hand: {}",
            said["now"]
        );
    }
}

/// The usual hour of a group: it is on, its card is free, and a start by hand goes there.
#[test]
fn a_start_by_hand_goes_where_the_card_of_its_group_is_free() {
    let rig = Rig::new("group-free");
    rig.hears(|host| host["gpus"][1]["memoryFreeMiB"] = json!(31_011));
    rig.gguf("m.gguf", 17);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    rig.app.admin.saving(|doc| {
        let group = json!({"id": "odg-1", "hostId": "box", "cards": [1], "cellIds": [CELL], "sliceMinutes": 1, "waitSeconds": 10, "createdAt": 100, "on": true});
        Topology::of(doc).named(OnDemandGroups::SECTION).insert("odg-1".to_string(), group);
    });
    let said = rig.places();
    assert_eq!((&said["now"]["starts"], &said["now"]["refusal"]), (&json!(true), &Value::Null), "{}", said["now"]);
    assert_eq!(told(row(&said, "1")), ("whole", true, ""));
}

/// One card, and the group's other assembly runs on it: the group stops that one before this starts there. Its row counts the stop, in the figures
/// and in the word alike, and says so. A start by hand stops nobody, and its machine refuses it (#753).
#[test]
fn the_card_of_a_group_is_weighed_after_its_neighbour_gives_it_up() {
    let rig = Rig::new("group-turn");
    rig.gguf("m.gguf", 17);
    rig.checkpoint("maker/ten", 10);
    // A group moves no engine that takes a share of its card: the build itself names the card of the group.
    rig.keeps(json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/ten", "ENV": "CUDA_VISIBLE_DEVICES=1"}));
    rig.says(&[(AliasRole::GpuMemory, "0.6")]);
    rig.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        topology.put_slot(OTHER, json!({"id": OTHER, "hostId": "box", "config": {"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1"}, "values": {}}));
        let group = json!({"id": "odg-1", "hostId": "box", "cards": [1], "cellIds": [CELL, OTHER], "sliceMinutes": 1, "waitSeconds": 10, "createdAt": 100, "on": true});
        topology.named(OnDemandGroups::SECTION).insert("odg-1".to_string(), group);
    });
    rig.neighbour(22_000);
    let said = rig.places();
    let here = row(&said, "1");
    assert_eq!((told(here), &here["here"], &here["freed"]), (("whole", true, ""), &json!(true), &json!(true)), "{here}");
    assert!(near(mib(here, "takesMiB") + mib(here, "leavesMiB"), 31_011.) && mib(here, "freeMiB") == 31_011., "{here}");
    assert_eq!((&said["now"]["starts"], &said["now"]["refusal"]), (&json!(false), &Value::Null), "{}", said["now"]);
    for at in ["0", "ram"] {
        assert_eq!(row(&said, at)["freed"], false, "nobody weighed it");
    }
    // The other one is down and somebody else holds the card: nothing frees it, and both words are one again.
    rig.hears(|host| host["llamaNodes"] = json!([]));
    let said = rig.places();
    let here = row(&said, "1");
    assert_eq!(
        (told(here), &here["freed"], &said["now"]["starts"]),
        (("cardShort", false, ""), &json!(false), &json!(false)),
        "{here}"
    );
}

/// llama.cpp puts in the machine's memory what its card does not hold, as long as nobody said how much goes where: the page tells by it what goes to the
/// memory from what the card is short of. Another engine never does.
#[test]
fn the_layout_says_whether_the_engine_sends_the_rest_to_the_memory_itself() {
    let rig = Rig::new("yields");
    rig.gguf("m.gguf", 5);
    rig.checkpoint("maker/ten", 10);
    for (layers, yields) in [("auto", true), ("", true), ("-1", true), ("10", false), ("all", false)] {
        rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": layers}));
        assert_eq!(rig.train(Value::Null)["train"]["layout"]["yields"], json!(yields), "{layers:?} layers");
    }
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto", "FIT": "0"}));
    assert_eq!(rig.train(Value::Null)["train"]["layout"]["yields"], json!(false), "it was told not to");
    rig.keeps(json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/ten", "ENV": "CUDA_VISIBLE_DEVICES=1"}));
    assert_eq!(rig.train(Value::Null)["train"]["layout"]["yields"], json!(false), "a share of a card yields nothing");
}

/// A build of no group is not offered the card of a group that is on: its start is refused there.
#[test]
fn the_card_of_a_group_that_is_on_is_no_place_for_another_build() {
    let rig = Rig::new("booked");
    rig.gguf("m.gguf", 5);
    rig.keeps(json!({"MODEL_FILE": "m.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "auto"}));
    let book = |on: bool| {
        let group = json!({"id": "odg-1", "hostId": "box", "cards": [0], "cellIds": [], "sliceMinutes": 1, "waitSeconds": 10, "createdAt": 100, "on": on});
        rig.app.admin.saving(|doc| Topology::of(doc).named(OnDemandGroups::SECTION).insert("odg-1".to_string(), group));
        rig.places()
    };
    assert_eq!(told(row(&book(false), "0")), ("whole", true, ""));
    let said = book(true);
    assert_eq!(told(row(&said, "0")), ("never", false, "onDemandStartHeld"));
    assert_eq!((told(row(&said, "1")), &said["best"]), (("whole", true, ""), &Value::Null), "it stands well where it is");
}

/// An engine by its own line has no rule of its own and says nothing of its cards: it is moved by the one variable every engine reads.
#[test]
fn an_engine_by_its_own_line_is_moved_too() {
    let rig = Rig::new("own-line");
    let id = rig.app.admin.saving(|doc| {
        let own = json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1.0"},
            "launch": {"command": "{adapter}/run.sh --port {port}", "health": "/readyz"}});
        EngineIds::put(doc, &rig.app.runners, &own).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    let slot = json!({"id": CELL, "hostId": "box", "engineId": id, "config": {"RUNNER": "polystrata", "ENV": "USER_OPT=X\nCUDA_VISIBLE_DEVICES=0"}, "values": {}});
    rig.app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
    let said = rig.places();
    assert_eq!((told(row(&said, "0")), told(row(&said, "1"))), (("unsized", true, ""), ("unsized", true, "")));
    let laid = rig.train(json!({"kind": "model", "cards": [1]}));
    assert_eq!(laid["train"]["config"]["ENV"], "USER_OPT=X\nCUDA_VISIBLE_DEVICES=1", "{laid:#}");
}
