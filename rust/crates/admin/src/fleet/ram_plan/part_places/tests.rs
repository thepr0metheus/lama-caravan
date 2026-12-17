//! Where a part of an assembly's model may go before it is dropped, what the drop writes, and where the caravan advises it (issue #504), as
//! `POST /api/cell-ram-plan` answers: the Qwen4 cell of the analysis of #501 drawn small — a model in two parts whose second part is the
//! table of n-grams alone —, a MoE of llama whose experts lie in both parts (#514), Strata · DeepSeek's Engram and meta file, and the
//! projector of a vision model (#517).

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::super::tests::{on, two_parts};
use crate::config::args::{ArgPaths, LlamaArgs, ModelHeaders};
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::fleet::ram_plan::PlannedCell;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::{Value, json};

/// A machine of two cards and 64 GiB, `used` of them said resident: with 36, the bound is 26 GiB, under the 32 GiB of a model wholly in
/// its memory and the 2 a promise is given above it; with 4, it is 58 GiB, and the same need fits.
fn machine(used: f64) -> Value {
    json!({"name": "box", "gpus": [{"index": 1, "memoryFreeMiB": 4096}, {"index": 0, "memoryFreeMiB": 4096}],
           "cpu": {"ram": {"totalGb": 64.0, "usedGb": used}}})
}

/// The Qwen4 cell of #501 drawn small: its model in the computer's memory (`-ngl 0`), its table kept there or read from the disk by `pairs`.
fn qwen4(pairs: &[(&str, &str)]) -> Value {
    with(json!({"MODEL_FILE": "qwen4exp/Q-00001-of-00002.gguf", "N_GPU_LAYERS": "0"}), pairs)
}

/// A MoE of llama on GPU 0, its layers laid by the server's own fit: 40 layers, 30 GiB of experts over its two parts, no table of n-grams.
/// Its experts lie with their layers, on the card, until `pairs` keep them in the machine's memory.
fn moe(pairs: &[(&str, &str)]) -> Value {
    with(json!({"MODEL_FILE": "llama/Q-00001-of-00002.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"}), pairs)
}

/// `config` with the fields of `pairs`.
fn with(mut config: Value, pairs: &[(&str, &str)]) -> Value {
    for (key, value) in pairs {
        config[*key] = json!(value);
    }
    config
}

/// Each lane of a part as the page reads it: the place, the card, whether it takes the part, the key of why not with its params, and
/// the fields a drop there writes. The English words travel too, and are pinned where they are new.
fn lanes(part: &Value) -> Vec<Value> {
    let places = part["places"].as_array().unwrap_or_else(|| panic!("no places: {part}"));
    places
        .iter()
        .map(|lane| json!([lane["place"], lane["card"], lane["may"], lane["key"], lane["params"], lane["fields"]]))
        .collect()
}

/// The lanes of the machine's two cards, refusing the table: llama.cpp keeps it on the host.
fn off_cards() -> [Value; 2] {
    let refused = |card: u32| json!(["card", card, false, "partMoveOffCards", {"flag": "--lazy-mode"}, null]);
    [refused(0), refused(1)]
}

/// The lane of card `card`, refusing the experts: llama.cpp lays them on a card only with their layers.
fn with_layers(card: u32) -> Value {
    json!(["card", card, false, "partMoveWithLayers", {}, null])
}

/// The lane of the disk, refusing a part llama.cpp keeps only on a card or in the machine's memory: the experts, the projector.
fn off_disk() -> Value {
    json!(["disk", null, false, "partMoveOffDisk", {}, null])
}

/// A vision model of 4 GiB and 40 layers in the controller's models, with a projector of `mib` MiB beside it (#517): llama.cpp's server
/// reads the projector of `MMPROJ_FILE` whole when it starts, and keeps it on a card or in the machine's memory.
fn vision(app: &crate::app::App, mib: u64) {
    let folder = app.models_dir().join("vision");
    let head = [("general.architecture", json!("gemma3")), ("gemma3.block_count", json!(40))];
    crate::tests::gguf_file(&folder.join("model.gguf"), &head, &[("token_embd.weight", 0)], 4 << 30);
    let clip = [("general.architecture", json!("clip"))];
    crate::tests::gguf_file(&folder.join("mmproj.gguf"), &clip, &[("v.patch_embd.weight", 0)], mib << 20);
}

/// A start of the vision model on GPU 0, half its layers there, its projector placed by `pairs`: by the caravan's own default — an empty
/// `OFFLOAD_MMPROJ`, which the builder says as `--no-mmproj-offload` — in the machine's memory.
fn seeing(pairs: &[(&str, &str)]) -> Value {
    let config =
        json!({"MODEL_FILE": "vision/model.gguf", "MMPROJ_FILE": "vision/mmproj.gguf", "DEVICE": "CUDA0", "N_GPU_LAYERS": "20"});
    with(config, pairs)
}

/// A model nobody read the header of: the words of the line that say where the experts lie need none.
struct Unread;

impl ModelHeaders for Unread {
    fn model_header(&self, _config: &BuildFields, _path: &str) -> Value {
        json!({})
    }
}

/// The start line of `config`, as the builder says it: what the page shows before the start (PartLine).
fn start_line(config: &Value) -> Vec<String> {
    LlamaArgs::build(&BuildFields::of_value(config), &ArgPaths { model: "model.gguf", ..ArgPaths::default() }, &Unread)
}

/// The config with the fields a drop onto `place` writes, as its lane says them.
fn dropped(config: &Value, part: &Value, place: &str) -> Value {
    let lane = part["places"].as_array().unwrap().iter().find(|lane| lane["place"] == place).unwrap();
    let mut config = config.clone();
    for (field, word) in lane["fields"].as_object().unwrap_or_else(|| panic!("{place} takes no drop: {lane}")) {
        config[field] = word.clone();
    }
    config
}

/// The issue's case: the table of n-grams kept in memory (`LAZY_MODE=off`) on a machine short of it. Each card refuses it, the memory
/// is where it lies, the disk takes it and writes `LAZY_MODE=on`; the caravan advises the disk because the memory is short, by the very
/// difference of the figures `needVsBound` shows. The drop changes nothing but where the table lies: the rule then says it on the disk,
/// the promise sheds exactly the table, and the assembly is the one it was (`contract/assembly.json`, `place`).
#[test]
fn a_table_in_a_memory_too_small_is_advised_onto_the_disk_and_the_drop_keeps_the_assembly() {
    let folder = TestFolder::new("part-places-short");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "qwen4exp", 20, 12, true);
    let config = qwen4(&[("LAZY_MODE", "off")]);
    let plan = on(&app, machine(36.0), &config);
    let table = &plan["parts"][0];
    assert_eq!(table["kind"], "ple");
    assert_eq!(table["now"], json!({"place": "ram", "by": "rule", "field": "LAZY_MODE"}));
    let [card0, card1] = off_cards();
    assert_eq!(
        lanes(table),
        [
            card0,
            card1,
            json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]),
            json!(["disk", null, true, null, null, {"LAZY_MODE": "on"}]),
        ],
        "a card of the machine each, in its order, then the memory and the disk"
    );
    assert_eq!(table["places"][2]["error"], "this part lies in the machine's memory already");
    assert_eq!(table["places"][3]["error"], Value::Null, "a lane that takes the part has no words of refusal");
    let fit = &plan["needVsBound"];
    assert_eq!(fit["said"], "above", "{fit}");
    assert_eq!(table["recommend"], json!({"place": "disk", "card": null, "why": "ramShort", "params": {"shortMiB": 16384}}));
    let shown = fit["needMiB"].as_i64().unwrap() + fit["roomMiB"].as_i64().unwrap() - fit["boundMiB"].as_i64().unwrap();
    assert_eq!(table["recommend"]["params"]["shortMiB"], shown, "the shortfall is the difference of the figures the plan shows");

    let laid = dropped(&config, table, "disk");
    let after = on(&app, machine(36.0), &laid);
    assert_eq!(after["parts"][0]["now"]["place"], "disk", "the place a drop lays is the place the rule then says");
    let shed = plan["ram"]["reserveMiB"].as_i64().unwrap() - after["ram"]["reserveMiB"].as_i64().unwrap();
    assert_eq!(shed * 1024 * 1024, table["bytes"].as_i64().unwrap(), "the promise sheds the table, and nothing else");
    let fields = AssemblyFields::read(&app.runners).unwrap();
    let as_config = |value: &Value| value.as_object().unwrap().clone();
    assert!(
        fields
            .assembly(&BuildFields::of_map(as_config(&config)))
            .same_as(&fields.assembly(&BuildFields::of_map(as_config(&laid)))),
        "the drop moves the table and keeps the assembly: LAZY_MODE is where it lies"
    );
    let back = dropped(&laid, &after["parts"][0], "ram");
    assert_eq!(back["LAZY_MODE"], "off", "and the memory's lane writes the word back");
    assert_eq!(on(&app, machine(36.0), &back)["parts"][0]["now"]["place"], "ram");
}

/// The same table in a memory the need fits: the caravan advises it where it lies. On the disk, it is advised where it lies whatever the
/// memory; and a machine nobody named weighs no bound, so the table in its memory is advised nowhere — nobody can say the memory holds it.
#[test]
fn a_table_is_advised_where_it_lies_unless_the_memory_is_short_and_nowhere_where_nobody_weighed_it() {
    let folder = TestFolder::new("part-places-there");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "qwen4exp", 20, 12, true);
    let roomy = on(&app, machine(4.0), &qwen4(&[("LAZY_MODE", "off")]));
    assert_eq!(roomy["needVsBound"]["said"], "fits");
    assert_eq!(roomy["parts"][0]["recommend"], json!({"place": "ram", "card": null, "why": "alreadyThere", "params": null}));

    let read = on(&app, machine(36.0), &qwen4(&[("LAZY_MODE", "on")]));
    let table = &read["parts"][0];
    assert_eq!(table["now"]["place"], "disk");
    let [card0, card1] = off_cards();
    assert_eq!(
        lanes(table),
        [
            card0,
            card1,
            json!(["ram", null, true, null, null, {"LAZY_MODE": "off"}]),
            json!(["disk", null, false, "partMoveHere", {"place": "disk"}, null]),
        ]
    );
    assert_eq!(table["places"][3]["error"], "this part lies on the disk its file lies on already");
    assert_eq!(table["recommend"], json!({"place": "disk", "card": null, "why": "alreadyThere", "params": null}));
    let auto = on(&app, machine(36.0), &qwen4(&[]));
    assert_eq!(auto["parts"][0]["now"]["place"], "disk", "the server's own auto reads a table over 4 GiB from the disk");
    assert_eq!(auto["parts"][0]["recommend"]["why"], "alreadyThere");

    let nowhere = super::super::tests::form(&app, &qwen4(&[("LAZY_MODE", "off")]), "", &PlannedCell::Unnamed);
    assert_eq!(nowhere["needVsBound"]["said"], "machineUnsaid");
    assert_eq!(
        lanes(&nowhere["parts"][0]),
        [
            json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]),
            json!(["disk", null, true, null, null, {"LAZY_MODE": "on"}]),
        ],
        "negative: a machine nobody named has no cards to draw a lane of"
    );
    assert_eq!(nowhere["parts"][0]["recommend"], Value::Null, "negative: a bound nobody weighed advises nothing");
}

/// The disk refused, and why, before the drop: a start that maps no model reads the table whole — LOAD_MODE none, and a machine whose
/// cache is off reads its model over the network, which is never mapped —, and the cell's own words that say `--lazy-mode` lead the field,
/// whose word a drop would write for nothing. Short of memory, the caravan advises the table nowhere it cannot go.
#[test]
fn the_disk_refuses_a_table_no_word_of_the_field_would_leave_there() {
    let folder = TestFolder::new("part-places-refused");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "qwen4exp", 20, 12, true);
    let whole = on(&app, machine(36.0), &qwen4(&[("LAZY_MODE", "on"), ("LOAD_MODE", "none")]));
    let table = &whole["parts"][0];
    assert_eq!(
        table["now"],
        json!({"place": "ram", "by": "rule", "field": "LAZY_MODE"}),
        "unmapped, the word on keeps nothing out"
    );
    assert_eq!(lanes(table)[3], json!(["disk", null, false, "partMoveNeedsMap", {"mode": "none"}, null]));
    assert!(table["places"][3]["error"].as_str().unwrap().contains("--load-mode none"), "{}", table["places"][3]);
    assert_eq!(whole["needVsBound"]["said"], "above");
    assert_eq!(table["recommend"], Value::Null, "negative: no advice of a place that does not take it");

    let mut far = machine(36.0);
    far["modelCache"] = json!({"off": true});
    let networked = on(&app, far, &qwen4(&[("LAZY_MODE", "on")]));
    assert_eq!(lanes(&networked["parts"][0])[3], json!(["disk", null, false, "partMoveNeedsMap", {"mode": "none"}, null]));

    let own = on(&app, machine(4.0), &qwen4(&[("LAZY_MODE", "on"), ("EXTRA_ARGS", "--jinja --lazy-mode off")]));
    let table = &own["parts"][0];
    assert_eq!(table["now"], json!({"place": "ram", "by": "rule", "field": "EXTRA_ARGS"}));
    assert_eq!(
        lanes(table)[2..],
        [
            json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]),
            json!(["disk", null, false, "partMoveOwnWords", {"field": "EXTRA_ARGS", "flag": "--lazy-mode"}, null]),
        ]
    );
    let led = on(&app, machine(4.0), &qwen4(&[("LAZY_MODE", "off"), ("EXTRA_ARGS", "-lzm=on")]));
    assert_eq!(led["parts"][0]["now"]["place"], "disk");
    assert_eq!(lanes(&led["parts"][0])[2][3], "partMoveOwnWords", "the memory refused as well: the words lead whichever way");
}

/// Where no word of the start moves the table, every lane says why: Prism's pinned release has no `--lazy-mode`, and the loader of an
/// architecture that reads no table lazily keeps it in memory whatever the word. Nothing is advised: where it lies the rule does not say.
#[test]
fn a_table_no_field_moves_is_refused_everywhere_and_advised_nowhere() {
    let folder = TestFolder::new("part-places-no-field");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "qwen4exp", 20, 12, true);
    let prism = on(&app, machine(4.0), &qwen4(&[("RUNNER", "prism"), ("LAZY_MODE", "on")]));
    let table = &prism["parts"][0];
    assert_eq!(table["now"], Value::Null);
    let [card0, card1] = off_cards();
    assert_eq!(
        lanes(table),
        [
            card0,
            card1,
            json!(["ram", null, false, "partMoveNoField", {"engine": "prism", "flag": "--lazy-mode"}, null]),
            json!(["disk", null, false, "partMoveNoField", {"engine": "prism", "flag": "--lazy-mode"}, null]),
        ]
    );
    assert_eq!(table["recommend"], Value::Null);

    two_parts(&app, "gemma3n", 20, 12, true);
    let config = json!({"MODEL_FILE": "gemma3n/Q-00001-of-00002.gguf", "N_GPU_LAYERS": "0", "LAZY_MODE": "on"});
    let gemma = on(&app, machine(4.0), &config);
    let table = &gemma["parts"][0];
    assert_eq!((table["kind"].clone(), table["now"].clone()), (json!("ple"), Value::Null));
    assert_eq!(lanes(table)[3], json!(["disk", null, false, "partMoveNotLazy", {"architecture": "gemma3n"}, null]));
    assert_eq!(table["recommend"], Value::Null);
}

/// Both files Strata · DeepSeek reads beside a set lie on the disk by its engine's rule, and no field moves either (#515): the Engram,
/// which it reads there while it answers, and the meta file, whose header alone it reads there when it makes its pack. Each other lane
/// says so, and each is advised where it is, because it can be nowhere else. llama.cpp's experts were a part the caravan had no word for
/// until #514: the meaning «Experts in RAM» of their engine's package says them now, and their lanes are drawn.
#[test]
fn the_files_strata_reads_beside_a_set_are_fixed_on_the_disk_and_advised_disk_only() {
    let folder = TestFolder::new("part-places-fixed");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "qwen4exp", 20, 12, true);
    let experts = &on(&app, machine(36.0), &qwen4(&[]))["parts"][1];
    assert_eq!(experts["kind"], "experts");
    assert_eq!(
        lanes(experts)[2..],
        [json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]), off_disk()],
        "said by their own rule (#514), no longer null: {experts}"
    );

    std::fs::write(app.models_dir().join("engram.gguf"), b"table").unwrap();
    let config = json!({"RUNNER": "strata-ds", "STRATA_ENGRAM_FILE": "engram.gguf", "STRATA_META_FILE": "meta.gguf"});
    let plan = on(&app, machine(36.0), &config);
    let (engram, meta) = (&plan["parts"][0], &plan["parts"][1]);
    assert_eq!(engram["kind"], "engram");
    let fixed = |place: &str, card: Value| json!([place, card, false, "partMoveFixed", {"place": "disk"}, null]);
    let on_disk = [
        fixed("card", json!(0)),
        fixed("card", json!(1)),
        fixed("ram", Value::Null),
        json!(["disk", null, false, "partMoveHere", {"place": "disk"}, null]),
    ];
    assert_eq!(lanes(engram), on_disk);
    assert_eq!(
        engram["places"][2]["error"],
        "its engine lays this part on the disk its file lies on by its own rule: no field of the start moves it"
    );
    let disk_only = json!({"place": "disk", "card": null, "why": "diskOnly", "params": null});
    assert_eq!(engram["recommend"], disk_only);
    assert_eq!(meta["kind"], "meta");
    assert_eq!(meta["now"], json!({"place": "disk", "by": "rule", "field": null}), "by Strata's rule, no field: {meta}");
    assert_eq!(lanes(meta), on_disk, "the meta file's lanes are the Engram's");
    assert_eq!(meta["places"][0]["error"], engram["places"][0]["error"]);
    assert_eq!(meta["recommend"], disk_only);
}

/// What the caravan has no word for stays not said: a part whose kind no rule takes and whose `now` names no place has its places and its
/// advice null — no lane is drawn refusing it. No runner names such a part since #515; the answer keeps the shape for the next one.
#[test]
fn a_part_nobody_has_a_word_for_is_not_said() {
    let folder = TestFolder::new("part-places-unsaid");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let (fit, weighed, header) = (json!({"said": "fits"}), BuildFields::new(), json!({}));
    let gpus = [json!({"index": 0})];
    let places = super::PartPlaces::new(Some(&gpus), &fit, app.runners.get("llama-server"), &weighed, &header);
    let said = [places.companion(json!({"kind": "some", "fileField": "SOME_FILE", "bytes": 5, "now": null}))];
    assert_eq!((said[0]["places"].clone(), said[0]["recommend"].clone()), (Value::Null, Value::Null), "not said: {}", said[0]);
}

/// The words a drop writes are the package's own: `legacy field mapping` of llama.cpp closes the field to these.
#[test]
fn the_words_a_drop_writes_are_the_engines_own() {
    let folder = TestFolder::new("part-places-words");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let choices = app.runners.get("llama-server").row().choices_of("LAZY_MODE");
    assert!(choices.contains(&"on") && choices.contains(&"off"), "{choices:?}");
}

/// A part is fixed only where its engine's rule names its place and no field: a place measured is nobody's rule, and one a field says is
/// a place a drop could move — neither is a lane refused for good. A display kind cannot grant a move.
#[test]
fn only_a_place_the_rule_names_with_no_field_is_fixed() {
    use super::{Fixed, PartPlace};
    let rule = |part: Value| Fixed::of(&part).map(|at| at.0);
    let engram = json!({"kind": "engram", "now": {"place": "disk", "by": "rule", "field": null}});
    assert_eq!(rule(engram), Some(PartPlace::Disk));
    let measured = json!({"kind": "some", "now": {"place": "disk", "by": "measured", "field": null}});
    assert_eq!(rule(measured), None, "negative: a place measured is no rule of the engine's");
    let said = json!({"kind": "some", "now": {"place": "ram", "by": "rule", "field": "SOME_FIELD"}});
    assert_eq!(rule(said), None, "negative: a place a field says is no fixed place");
    let carded = json!({"kind": "some", "now": {"place": "card", "card": 0, "by": "rule", "field": null}});
    assert_eq!(rule(carded), None, "negative: no rule lays a part on a card apart from its assembly");
    assert_eq!(rule(json!({"kind":"experts","now":null})), None);
    let meta = json!({"kind": "meta", "now": {"place": "disk", "by": "rule", "field": null}});
    assert_eq!(rule(meta), Some(PartPlace::Disk), "the meta file by Strata's rule, as the Engram (#515)");
    assert_eq!(rule(json!({"kind": "some", "now": null})), None, "negative: a part nobody has a word for is not said");
    assert_eq!(rule(json!({"kind": "ple", "now": null})), None);
    assert_eq!(rule(json!({"kind": "mmproj", "now": null})), None);
}

/// The issue's case (#514): a MoE on GPU 0 whose experts lie with their layers there. The machine's memory takes them, and the drop writes
/// what «Experts in RAM» = all writes (#485): `CPU_MOE=1`, `N_CPU_MOE` empty and auto-fit off, `FIT=0` — the start line says `--cpu-moe`
/// and `--fit off`, which the page shows before the start (PartLine). A card takes them only with their layers, the disk never: llama.cpp
/// reads only the table of n-grams from it. The drop moves the experts and keeps the assembly; the rule then says them in the memory, the
/// promise holds them, and the card's lane writes them back as «Experts in RAM» = 0.
#[test]
fn experts_on_a_card_go_into_the_memory_as_experts_in_ram_all_and_back_with_their_layers() {
    let folder = TestFolder::new("part-places-experts");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "llama", 20, 12, false);
    let config = moe(&[]);
    let plan = on(&app, machine(4.0), &config);
    let experts = &plan["parts"][0];
    assert_eq!(
        (experts["kind"].clone(), experts["now"].clone()),
        (json!("experts"), Value::Null),
        "with their layers: {experts}"
    );
    let all = json!({"N_CPU_MOE": "", "CPU_MOE": "1", "FIT": "0"});
    assert_eq!(lanes(experts), [with_layers(0), with_layers(1), json!(["ram", null, true, null, null, all]), off_disk()]);
    let words = |lane: usize| experts["places"][lane]["error"].as_str().unwrap().to_string();
    assert!(words(0).contains("they lie with them already"), "{}", words(0));
    assert!(words(1).contains("lays its layers on GPU 0: move the assembly onto GPU 1"), "{}", words(1));
    assert!(words(3).contains("reads only the table of n-grams from the disk"), "{}", words(3));
    assert_eq!(experts["recommend"], Value::Null, "negative: what a card holds of them nobody weighs part by part");
    let laid = dropped(&config, experts, "ram");
    assert_eq!((&laid["CPU_MOE"], &laid["N_CPU_MOE"]), (&json!("1"), &json!("")));
    let line = start_line(&laid);
    assert!(line.contains(&"--cpu-moe".to_string()), "{line:?}");
    assert!(line.windows(2).any(|pair| pair == ["--fit", "off"]), "the operator sees auto-fit off on the line: {line:?}");
    let fields = AssemblyFields::read(&app.runners).unwrap();
    let as_config = |value: &Value| value.as_object().unwrap().clone();
    assert!(
        fields
            .assembly(&BuildFields::of_map(as_config(&config)))
            .same_as(&fields.assembly(&BuildFields::of_map(as_config(&laid)))),
        "the drop moves the experts and keeps the assembly: their fields are where its parts lie"
    );
    let after = on(&app, machine(4.0), &laid);
    let moved = &after["parts"][0];
    assert_eq!(
        moved["now"],
        json!({"place": "ram", "by": "rule", "field": "CPU_MOE"}),
        "the place a drop lays is the one the rule says"
    );
    assert!(after["ram"]["why"].as_str().unwrap().contains("its experts"), "the promise holds them: {}", after["ram"]);
    assert_eq!(moved["recommend"], json!({"place": "ram", "card": null, "why": "alreadyThere", "params": null}));
    let back = json!({"N_CPU_MOE": "0", "CPU_MOE": "0"});
    assert_eq!(
        lanes(moved),
        [
            json!(["card", 0, true, null, null, back]),
            with_layers(1),
            json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]),
            off_disk(),
        ]
    );
    let returned = dropped(&laid, moved, "card");
    assert_eq!(returned["N_CPU_MOE"], "0");
    assert_eq!(on(&app, machine(4.0), &returned)["parts"][0]["now"], Value::Null, "with their layers on the card again");
    let short = on(&app, machine(36.0), &laid);
    assert_eq!(short["needVsBound"]["said"], "above");
    assert_eq!(short["parts"][0]["recommend"], Value::Null, "negative: a memory short of the need is advised to nobody");
}

/// A start on the processor (`N_GPU_LAYERS=0`) keeps every layer in the machine's memory, and the experts with them: the rule says them
/// there by that field, a card takes them only with the assembly, and the caravan advises them where they lie while the need fits the
/// memory. A count of layers that covers every layer says the same of a start on a card (`N_CPU_MOE`); a count of some layers, no one
/// place.
#[test]
fn experts_of_a_start_on_the_processor_lie_in_the_memory_and_go_onto_a_card_only_with_the_assembly() {
    let folder = TestFolder::new("part-places-experts-cpu");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "qwen4exp", 20, 12, true);
    let roomy = on(&app, machine(4.0), &qwen4(&[("LAZY_MODE", "off")]));
    let experts = &roomy["parts"][1];
    assert_eq!(experts["now"], json!({"place": "ram", "by": "rule", "field": "N_GPU_LAYERS"}));
    assert_eq!(
        lanes(experts),
        [with_layers(0), with_layers(1), json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]), off_disk()]
    );
    let words = experts["places"][0]["error"].as_str().unwrap();
    assert!(words.contains("keeps every layer in the machine's memory (N_GPU_LAYERS 0)"), "{words}");
    assert_eq!(experts["recommend"], json!({"place": "ram", "card": null, "why": "alreadyThere", "params": null}));
    let short = on(&app, machine(36.0), &qwen4(&[("LAZY_MODE", "off")]));
    assert_eq!(short["needVsBound"]["said"], "above");
    assert_eq!(short["parts"][1]["recommend"], Value::Null, "negative: a memory short of the need is advised to nobody");

    two_parts(&app, "llama", 20, 12, false);
    let counted = &on(&app, machine(4.0), &moe(&[("N_CPU_MOE", "40")]))["parts"][0];
    assert_eq!(counted["now"], json!({"place": "ram", "by": "rule", "field": "N_CPU_MOE"}));
    assert_eq!(lanes(counted)[0], json!(["card", 0, true, null, null, {"N_CPU_MOE": "0", "CPU_MOE": "0"}]));
    let some = &on(&app, machine(4.0), &moe(&[("N_CPU_MOE", "8")]))["parts"][0];
    assert_eq!(some["now"], Value::Null, "negative: the experts of 8 layers of 40 lie in no one place");
    assert_eq!(lanes(some)[2], json!(["ram", null, true, null, null, {"N_CPU_MOE": "", "CPU_MOE": "1", "FIT": "0"}]));
    assert_eq!(lanes(some)[0], json!(["card", 0, true, null, null, {"N_CPU_MOE": "0", "CPU_MOE": "0"}]));
}

/// Where a drop of the experts would not move them, its lane says why before the drop: the cell's own words say the flag and lead the fields
/// on the line (`EXTRA_ARGS`, whichever spelling); Prism's pinned release keeps only a count of layers, no `--cpu-moe`; and a DEVICE that
/// names no CUDA card does not say where the layers lie. A start on every card lays its experts on each card it lays its layers on.
#[test]
fn a_drop_of_the_experts_is_refused_where_their_fields_would_not_move_them() {
    let folder = TestFolder::new("part-places-experts-refused");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    two_parts(&app, "llama", 20, 12, false);
    for (words, flag) in [("--jinja --cpu-moe", "--cpu-moe"), ("-cmoe", "-cmoe"), ("--n-cpu-moe=8", "--n-cpu-moe")] {
        let plan = on(&app, machine(4.0), &moe(&[("EXTRA_ARGS", words)]));
        let own = json!({"field": "EXTRA_ARGS", "flag": flag});
        let refused = |place: &str, card: Value| json!([place, card, false, "partMoveOwnWords", own, null]);
        assert_eq!(plan["parts"][0]["now"], Value::Null, "the rule reads no cell's own words: {words}");
        assert_eq!(
            lanes(&plan["parts"][0]),
            [refused("card", json!(0)), refused("card", json!(1)), refused("ram", Value::Null), off_disk()],
            "{words}"
        );
    }

    let back = json!({"N_CPU_MOE": "0", "CPU_MOE": "0"});
    let every = on(&app, machine(4.0), &moe(&[("DEVICE", ""), ("CPU_MOE", "1")]));
    assert_eq!(
        lanes(&every["parts"][0])[..2],
        [json!(["card", 0, true, null, null, back]), json!(["card", 1, true, null, null, back])],
        "every card the start sees takes them with its layers"
    );
    let unsaid = on(&app, machine(4.0), &moe(&[("DEVICE", "Vulkan0"), ("CPU_MOE", "1")]));
    assert_eq!(lanes(&unsaid["parts"][0])[..2], [with_layers(0), with_layers(1)]);
    let words = unsaid["parts"][0]["places"][0]["error"].as_str().unwrap();
    assert!(words.contains("its DEVICE does not say"), "{words}");

    let prism = on(&app, machine(4.0), &moe(&[("RUNNER", "prism"), ("N_CPU_MOE", "8")]));
    assert_eq!(
        lanes(&prism["parts"][0]),
        [
            json!(["card", 0, true, null, null, {"N_CPU_MOE": "0"}]),
            with_layers(1),
            json!(["ram", null, false, "partMoveNoField", {"engine": "prism", "flag": "--cpu-moe"}, null]),
            off_disk(),
        ]
    );
}

/// The issue's case (#517): a vision model on GPU 0 whose projector the caravan's own default keeps in the machine's memory (`OFFLOAD_MMPROJ`
/// empty: the builder says `--no-mmproj-offload`). The card of its start takes it, and the drop writes `OFFLOAD_MMPROJ=1` — the start
/// line says `--mmproj-offload`, which the page shows before the start (PartLine); another card takes it only with the assembly, and the
/// disk never: llama.cpp reads the projector whole when it starts. The drop moves the projector and keeps the assembly; the rule then says
/// it on the card, and the memory's lane writes it back as `OFFLOAD_MMPROJ=0`.
#[test]
fn a_projector_goes_onto_the_card_of_its_start_and_back_into_the_memory_by_its_switch() {
    let folder = TestFolder::new("part-places-projector");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    vision(&app, 800);
    let config = seeing(&[]);
    let plan = on(&app, machine(4.0), &config);
    let projector = &plan["parts"][0];
    assert_eq!(
        (projector["kind"].clone(), projector["fileField"].clone(), projector["now"].clone()),
        (json!("mmproj"), json!("MMPROJ_FILE"), json!({"place": "ram", "by": "rule", "field": "OFFLOAD_MMPROJ"})),
        "{plan}"
    );
    assert_eq!(
        lanes(projector),
        [
            json!(["card", 0, true, null, null, {"OFFLOAD_MMPROJ": "1"}]),
            with_layers(1),
            json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]),
            off_disk(),
        ]
    );
    let words = |part: &Value, lane: usize| part["places"][lane]["error"].as_str().unwrap().to_string();
    let away = "llama.cpp lays the projector on a card only with the layers, and this start lays its layers on GPU 0: move the assembly onto GPU 1";
    assert_eq!(words(projector, 1), away);
    assert!(words(projector, 3).contains("reads the projector whole when it starts"), "{}", words(projector, 3));
    assert!(start_line(&config).contains(&"--no-mmproj-offload".to_string()), "kept in the memory before the drop");

    let laid = dropped(&config, projector, "card");
    let line = start_line(&laid);
    assert!(line.contains(&"--mmproj-offload".to_string()), "the operator sees the projector offloaded on the line: {line:?}");
    let fields = AssemblyFields::read(&app.runners).unwrap();
    let as_config = |value: &Value| value.as_object().unwrap().clone();
    assert!(
        fields
            .assembly(&BuildFields::of_map(as_config(&config)))
            .same_as(&fields.assembly(&BuildFields::of_map(as_config(&laid)))),
        "the drop moves the projector and keeps the assembly: OFFLOAD_MMPROJ is where it lies"
    );
    let after = on(&app, machine(4.0), &laid);
    let moved = &after["parts"][0];
    assert_eq!(
        moved["now"],
        json!({"place": "card", "card": 0, "by": "rule", "field": "OFFLOAD_MMPROJ"}),
        "the place a drop lays is the one the rule says"
    );
    assert_eq!(
        lanes(moved),
        [
            json!(["card", 0, false, "partMoveHere", {"place": "card", "card": "0"}, null]),
            with_layers(1),
            json!(["ram", null, true, null, null, {"OFFLOAD_MMPROJ": "0"}]),
            off_disk(),
        ]
    );
    assert_eq!(words(moved, 0), "this part lies on GPU 0 already");
    assert_eq!(moved["recommend"], Value::Null, "negative: what a card holds beside the layers nobody weighs part by part");
    let back = dropped(&laid, moved, "ram");
    assert_eq!(back["OFFLOAD_MMPROJ"], "0");
    assert!(start_line(&back).contains(&"--no-mmproj-offload".to_string()));
    assert_eq!(on(&app, machine(4.0), &back)["parts"][0]["now"]["place"], "ram");
}

/// Where the projector lies by more than its switch, the lanes say so before the drop. A start on the processor (`N_GPU_LAYERS=0`) sees
/// no card and keeps the projector in the machine's memory whatever `OFFLOAD_MMPROJ` says: a card takes it only with the assembly. A start
/// on several cards lays an offloaded projector on one of them by llama.cpp's own choice — `--mmproj-device` follows `--device`, and no
/// field of the caravan names it —, so where it lies is not said and no card's lane takes it: only the memory, where it lies in one place
/// whatever the cards. A DEVICE that names no CUDA card does not say where the layers lie.
#[test]
fn a_projector_goes_onto_no_card_its_start_does_not_name_alone() {
    let folder = TestFolder::new("part-places-projector-cards");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    vision(&app, 800);
    for offload in ["", "1"] {
        let cpu = on(&app, machine(4.0), &seeing(&[("N_GPU_LAYERS", "0"), ("OFFLOAD_MMPROJ", offload)]));
        let projector = &cpu["parts"][0];
        assert_eq!(
            projector["now"],
            json!({"place": "ram", "by": "rule", "field": "N_GPU_LAYERS"}),
            "OFFLOAD_MMPROJ={offload:?}"
        );
        assert_eq!(
            lanes(projector),
            [with_layers(0), with_layers(1), json!(["ram", null, false, "partMoveHere", {"place": "ram"}, null]), off_disk()]
        );
        let words = projector["places"][0]["error"].as_str().unwrap();
        assert!(words.contains("keeps every layer in the machine's memory (N_GPU_LAYERS 0)"), "{words}");
    }

    let no_field = json!({"engine": "llama-server", "flag": "--mmproj-device"});
    for device in ["CUDA0,CUDA1", ""] {
        let two = on(&app, machine(4.0), &seeing(&[("DEVICE", device), ("OFFLOAD_MMPROJ", "1")]));
        let projector = &two["parts"][0];
        assert_eq!(projector["now"], Value::Null, "negative: on one of two cards, and which one nobody says (DEVICE={device:?})");
        assert_eq!(
            lanes(projector),
            [
                json!(["card", 0, false, "partMoveNoField", no_field, null]),
                json!(["card", 1, false, "partMoveNoField", no_field, null]),
                json!(["ram", null, true, null, null, {"OFFLOAD_MMPROJ": "0"}]),
                off_disk(),
            ],
            "DEVICE={device:?}"
        );
        let words = projector["places"][1]["error"].as_str().unwrap();
        assert!(words.contains("llama-server has no field for --mmproj-device") && words.contains("one of GPU 0, 1"), "{words}");
        assert_eq!(projector["recommend"], Value::Null);
    }
    let kept = on(&app, machine(4.0), &seeing(&[("DEVICE", "CUDA0,CUDA1")]));
    assert_eq!(
        kept["parts"][0]["now"],
        json!({"place": "ram", "by": "rule", "field": "OFFLOAD_MMPROJ"}),
        "kept in the memory, it lies in one place whatever the cards"
    );

    let unsaid = on(&app, machine(4.0), &seeing(&[("DEVICE", "Vulkan0"), ("OFFLOAD_MMPROJ", "1")]));
    let projector = &unsaid["parts"][0];
    assert_eq!(projector["now"], Value::Null);
    assert_eq!(
        lanes(projector)[..3],
        [with_layers(0), with_layers(1), json!(["ram", null, true, null, null, {"OFFLOAD_MMPROJ": "0"}])]
    );
    let words = projector["places"][0]["error"].as_str().unwrap();
    assert!(words.contains("its DEVICE does not say"), "{words}");
}

/// Where the cell's own words say a flag of the projector, they decide where it lies, after the field on the start line: every lane but
/// the disk's says so before the drop, whichever spelling — the switch either way, and the device it is laid on, which no field says.
#[test]
fn a_drop_of_the_projector_is_refused_where_the_cells_own_words_say_where_it_lies() {
    let folder = TestFolder::new("part-places-projector-own");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    vision(&app, 800);
    let spelled = [
        ("--jinja --no-mmproj-offload", "--no-mmproj-offload"),
        ("--mmproj-offload", "--mmproj-offload"),
        ("-mmdev CUDA1", "-mmdev"),
        ("--mmproj-device=none", "--mmproj-device"),
    ];
    for (words, flag) in spelled {
        let plan = on(&app, machine(4.0), &seeing(&[("EXTRA_ARGS", words)]));
        let projector = &plan["parts"][0];
        let own = json!({"field": "EXTRA_ARGS", "flag": flag});
        let refused = |place: &str, card: Value| json!([place, card, false, "partMoveOwnWords", own, null]);
        assert_eq!(projector["now"], Value::Null, "the rule reads no cell's own words: {words}");
        assert_eq!(
            lanes(projector),
            [refused("card", json!(0)), refused("card", json!(1)), refused("ram", Value::Null), off_disk()],
            "{words}"
        );
        assert_eq!(projector["recommend"], Value::Null, "{words}");
    }
}

/// The caravan advises the projector where it lies in the machine's memory only where that memory holds it beside the need. The need weighs
/// no projector (`LlamaRam`: «`MMPROJ_FILE` is weighed by neither rule»), so a need that fits says nothing of it: what the bound leaves past
/// the need and its room must hold the projector's bytes. A machine nobody named weighs no bound, and is advised nothing.
#[test]
fn a_projector_is_advised_in_the_memory_only_where_the_memory_holds_it_beside_the_need() {
    let folder = TestFolder::new("part-places-projector-advice");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    vision(&app, 800);
    let roomy = on(&app, machine(4.0), &seeing(&[]));
    let fit = roomy["needVsBound"].clone();
    assert_eq!(fit["said"], "fits", "{fit}");
    assert_eq!(roomy["parts"][0]["recommend"], json!({"place": "ram", "card": null, "why": "alreadyThere", "params": null}));

    let figure = |name: &str| fit[name].as_u64().unwrap();
    let spare = figure("boundMiB") - figure("needMiB") - figure("roomMiB");
    vision(&app, spare + 1);
    let crowded = on(&app, machine(4.0), &seeing(&[]));
    assert_eq!(crowded["needVsBound"], fit, "the need weighs no projector: the same figures");
    assert!(crowded["parts"][0]["bytes"].as_u64().unwrap() > spare << 20, "{}", crowded["parts"][0]);
    assert_eq!(
        crowded["parts"][0]["recommend"],
        Value::Null,
        "negative: a memory that holds the need but not the projector beside it advises nothing"
    );

    vision(&app, 800);
    let nowhere = super::super::tests::form(&app, &seeing(&[]), "", &PlannedCell::Unnamed);
    assert_eq!(nowhere["needVsBound"]["said"], "machineUnsaid");
    assert_eq!(nowhere["parts"][0]["now"]["place"], "ram");
    assert_eq!(nowhere["parts"][0]["recommend"], Value::Null, "negative: a bound nobody weighed advises nothing");
}
