//! A build whose start nobody here reads needs all of its model's folder (#768): the clean-up offered to delete two files such a build reads
//! beside its model. Every case has files that only look near, and nobody needs them.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::super::rename::left::{Left, LeftBehind};
use super::super::tests::{controller_at, put, refused, spellings, topology};
use super::super::*;
use crate::common::stale_copy::StaleCopy;
use crate::models::store_probe::MARKER_NAME;
use crate::models::stores::StoreRegistry;
use crate::models::walk::RelPath;

const MODEL: &str = "Loom-7B-GGUF/weaver/Q4_K_M/loom-Q4_K_M.gguf";
/// What a program finds beside it by itself: right there, in a folder of its own at any depth, and a checkpoint, which the list says whole.
const BESIDE: [&str; 3] = [
    "Loom-7B-GGUF/weaver/Q4_K_M/voice.gguf",
    "Loom-7B-GGUF/weaver/Q4_K_M/parts/sight/sight.gguf",
    "Loom-7B-GGUF/weaver/Q4_K_M/drafts",
];
/// What only looks near: a file above the model's folder, another quant of the model, a folder whose name begins the same, another model.
const ELSEWHERE: [&str; 4] = [
    "Fern-2B-GGUF/botanist/default/fern.gguf",
    "Loom-7B-GGUF/weaver/Q4_K_M-old/voice.gguf",
    "Loom-7B-GGUF/weaver/Q8_0/loom-Q8_0.gguf",
    "Loom-7B-GGUF/weaver/spare.gguf",
];
/// A file that lay beside it, and the library has lost.
const GONE: &str = "Loom-7B-GGUF/weaver/Q4_K_M/gone.gguf";
/// The engine ID that starts by a line of its own, and the one that starts by its package.
const OWN: &str = "E1";
const PACKAGED: &str = "E2";

/// A controller whose models folder holds them all, with both engine IDs. `line`: how the first one starts.
fn library(name: &str, line: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = controller_at(name, 100_000);
    for rel in [MODEL, BESIDE[0], BESIDE[1]].into_iter().chain(ELSEWHERE) {
        put(&app, rel, b"weights");
    }
    put(&app, &format!("{}/config.json", BESIDE[2]), b"{}");
    put(&app, &format!("{}/model.safetensors", BESIDE[2]), b"weights");
    let own = json!({"number": OWN, "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": {"command": line}});
    let packaged = json!({"number": PACKAGED, "name": null, "engine": "llama-server", "version": {"kind": "none"}, "place": 2});
    app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 3, "ids": [own, packaged]})));
    (folder, app)
}

/// The usual line: the program is handed the model, and finds the rest.
const LINE: &str = "serve --model {model} --port {port}";

/// The one saved build, `c1` of the machine `box`: `slot` laid over its record.
fn build(app: &App, slot: Value, hosts: Value) {
    topology(app, &[("box", 1, json!({}))], hosts);
    app.admin.saving(|doc| Coerce::extend(&mut doc["topology"]["serverSlots"]["c1"], &slot));
}

/// A build on the ID that starts by its own line, with `config`.
fn own_build(app: &App, config: Value) {
    build(app, json!({"engineId": OWN, "config": config}), json!({}));
}

/// The paths of the list with who needs each and who reads it now.
fn said(app: &App) -> Vec<(String, Value, Value)> {
    let list = ModelGc::of(app).list_unused();
    let rows = list["files"].as_array().unwrap().iter();
    let mut said: Vec<_> = rows
        .map(|row| {
            assert_eq!(row["referenced"], json!(row["referencedBy"] != json!([])), "what is needed says who needs it: {row}");
            (row["path"].as_str().unwrap().to_string(), row["referencedBy"].clone(), row["readBy"].clone())
        })
        .collect();
    let free = said.iter().filter(|(_, by, _)| *by == json!([])).count();
    assert_eq!(list["unusedCount"], json!(free));
    said.sort_by(|a, b| a.0.cmp(&b.0));
    said
}

/// The paths the build needs.
fn needed(app: &App) -> Vec<String> {
    said(app).into_iter().filter(|(_, by, _)| *by == json!(["box:c1"])).map(|(path, _, _)| path).collect()
}

/// The model and all that lies beside it, as the list says them.
fn whole() -> Vec<String> {
    let mut whole: Vec<String> = [MODEL].into_iter().chain(BESIDE).map(str::to_string).collect();
    whole.sort();
    whole
}

/// The line of an engine ID hands the model to a program of the operator's, which looks for the rest beside it. The build needs that folder with
/// every folder in it, whether it runs, is stopped, or its machine does not answer; what lies anywhere else is nobody's.
#[test]
fn a_build_on_a_line_of_its_own_needs_all_of_its_model_s_folder() {
    let (_folder, app) = library("own-line", LINE);
    let slot = json!({"engineId": OWN, "config": {"RUNNER": "seer", "MODEL_FILE": MODEL}});
    let on = |running: bool| json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 1, "running": running}]}});
    let who = json!(["box:c1"]);
    for (hosts, reads, state) in
        [(on(true), &who, "it runs"), (on(false), &json!([]), "it is stopped"), (json!({}), &who, "its machine does not answer")]
    {
        build(&app, slot.clone(), hosts);
        for (path, by, read_by) in said(&app) {
            let free = ELSEWHERE.contains(&path.as_str());
            let (by_whom, reader) = if free { (&json!([]), &json!([])) } else { (&who, reads) };
            assert_eq!((&by, &read_by), (by_whom, reader), "{path}, {state}");
        }
        assert_eq!(needed(&app), whole(), "{state}");
    }
}

/// A file beside the model goes as the model itself does: with its build, named and agreed to, or not at all.
#[test]
fn a_file_beside_the_model_goes_only_with_the_build_that_needs_it() {
    let (_folder, app) = library("own-line-delete", LINE);
    build(&app, json!({"engineId": OWN, "config": {"RUNNER": "seer", "MODEL_FILE": MODEL}}), json!({"box": {"lastSeen": 1}}));
    let gc = ModelGc::of(&app);
    for rel in BESIDE {
        assert_eq!(refused(&app, json!([ELSEWHERE[0], rel])).map(|said| said.0), Some(409), "{rel}");
        let error = gc.delete(&json!({"files": [rel], "withCells": []})).unwrap_err();
        assert!(StaleCopy::is(&error) && error.message.contains("box:c1"), "{rel}: {}", error.message);
        assert!(app.models_dir().join(rel).exists() && app.models_dir().join(ELSEWHERE[0]).exists(), "{rel}: nothing went");
    }
    let said = gc.delete(&json!({"files": [ELSEWHERE[0], ELSEWHERE[1]], "withCells": []})).unwrap();
    assert_eq!((&said["deleted"], &said["cells"]), (&json!([ELSEWHERE[0], ELSEWHERE[1]]), &json!([])), "nobody needs them");
    assert_eq!(needed(&app), whole(), "and the build stands");
}

/// The rows of the libraries, the copies the page of Hugging Face asks of and a move are told the same. A rename of the file beside the model
/// waits for the build that runs, as the model's own does; a stopped one would not find the file under another name, and the rename names it.
#[test]
fn whoever_asks_of_a_file_beside_the_model_is_told_the_same() {
    let (_folder, app) = library("own-line-asked", LINE);
    let slot = json!({"engineId": OWN, "config": {"RUNNER": "seer", "MODEL_FILE": MODEL}});
    let runs = json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 1, "running": true}]}});
    build(&app, slot.clone(), runs);
    let gc = ModelGc::of(&app);
    let who = json!(["box:c1"]);
    let rows = |paths: &[&str]| paths.iter().map(|path| json!({"path": path})).collect::<Vec<Value>>();
    let mut libraries = vec![json!({"id": "lib-a", "files": rows(&[BESIDE[0], BESIDE[1], ELSEWHERE[2]])})];
    gc.name_libraries(&mut libraries);
    let by: Vec<&Value> = libraries[0]["files"].as_array().unwrap().iter().map(|row| &row["referencedBy"]).collect();
    assert_eq!(by, [&who, &who, &json!([])]);
    let mut copies = rows(&[BESIDE[0], ELSEWHERE[2]]);
    gc.name_copies(copies.iter_mut());
    let by: Vec<_> = copies.iter().map(|row| (&row["referencedBy"], &row["readBy"])).collect();
    assert_eq!(by, [(&who, &who), (&json!([]), &json!([]))]);
    assert_eq!(
        (gc.holders(&[BESIDE[0].to_string()]), gc.holders_in(BESIDE[1])),
        (vec!["box:c1".to_string()], vec!["box:c1".to_string()])
    );
    assert_eq!((gc.holders(&[ELSEWHERE[2].to_string()]), gc.holders_in(ELSEWHERE[3])), (vec![], vec![]), "negative");
    build(&app, slot, json!({"box": {"lastSeen": 100_000, "llamaNodes": []}}));
    let left = Some(LeftBehind { why: Left::WholeFolder, cells: vec!["box:c1".to_string()] });
    assert_eq!((gc.holders_in(BESIDE[0]), gc.left_behind(BESIDE[0], "Loom-7B-GGUF/weaver/Q4_K_M/v.gguf", &[])), (vec![], left));
}

/// A rename waits for whoever reads what is renamed, and for no other build of the same folder: the program of one takes all of it, the server of another
/// its one file there.
#[test]
fn a_rename_beside_the_model_waits_for_no_other_build_of_the_folder() {
    let (_folder, app) = library("own-line-rename", LINE);
    let reads = |own: bool, other: bool| {
        let nodes = json!([{"port": 1, "running": own}, {"port": 2, "running": other}]);
        let known = json!({"RUNNER": "llama-server", "MODEL_FILE": BESIDE[0]});
        topology(&app, &[("box", 1, json!({})), ("box", 2, known)], json!({"box": {"lastSeen": 100_000, "llamaNodes": nodes}}));
        let slot = json!({"engineId": OWN, "config": {"RUNNER": "seer", "MODEL_FILE": MODEL}});
        app.admin.saving(|doc| Coerce::extend(&mut doc["topology"]["serverSlots"]["c1"], &slot));
        [BESIDE[0], BESIDE[1], MODEL, "Loom-7B-GGUF/weaver/Q4_K_M"].map(|place| ModelGc::of(&app).holders_in(place).join(" "))
    };
    assert_eq!(reads(false, true), ["box:c2", "", "", "box:c2"], "the one that takes all of the folder is stopped");
    assert_eq!(reads(true, false), ["box:c1"; 4], "it runs, and the other is stopped");
    assert_eq!(reads(true, true), ["box:c1 box:c2", "box:c1", "box:c1", "box:c1 box:c2"]);
}

/// An engine the program describes says which files its start reads, and its build needs those alone. Where the start may be any, the folder is the
/// build's: its engine ID is gone, the list of IDs does not read, or its engine is one nobody here knows.
#[test]
fn only_a_start_nobody_here_reads_takes_the_folder() {
    let (_folder, app) = library("own-line-known", LINE);
    let of = |engine: &str| json!({"RUNNER": engine, "MODEL_FILE": MODEL});
    for (slot, why) in [
        (json!({"engineId": PACKAGED, "config": of("llama-server")}), "its package starts it"),
        (json!({"config": of("llama-server")}), "it names no ID, and its engine is known"),
        (json!({"config": {"MODEL_FILE": MODEL}}), "the usual engine"),
    ] {
        build(&app, slot, json!({}));
        assert_eq!(needed(&app), [MODEL], "negative: {why}");
    }
    for (slot, why) in [
        (json!({"engineId": "E9", "config": of("llama-server")}), "the ID it names is gone"),
        (json!({"config": of("seer")}), "it names no ID, and the first of its engine has a line of its own"),
        (json!({"config": of("nobody-s")}), "nobody here knows its engine"),
    ] {
        build(&app, slot, json!({}));
        assert_eq!(needed(&app), whole(), "{why}");
    }
    app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": "many"})));
    build(&app, json!({"engineId": PACKAGED, "config": of("llama-server")}), json!({}));
    assert_eq!(needed(&app), whole(), "the list of the IDs does not read");
}

/// One build does not close the library. A model that is a folder is all there is of it, here and in a library elsewhere: its maker's other
/// folders are other models. One that lies at the library's top has the files beside it, and no folder there.
#[test]
fn one_build_does_not_close_the_library() {
    let (_folder, app) = library("own-line-whole", LINE);
    let (kept, sized) = ("Loom-7B/weaver/default", "Loom-7B/weaver/4.0bpw");
    for folder in [kept, sized] {
        put(&app, &format!("{folder}/config.json"), b"{}");
        put(&app, &format!("{folder}/model.safetensors"), b"weights");
    }
    for folder in [kept, sized] {
        own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": folder}));
        assert_eq!(needed(&app), [folder]);
    }
    let away = "Loom-7B/weaver/BF16";
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": away}));
    assert_eq!(needed(&app), Vec::<String>::new(), "a folder of a library elsewhere, and none of it lies here");
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": "Loom-7B/weaver/Q2/loom.weights"}));
    assert_eq!(needed(&app), Vec::<String>::new(), "a file of a library elsewhere has its own folder around it");
    put(&app, "loose.gguf", b"weights");
    put(&app, "loose-voice.gguf", b"weights");
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": "loose.gguf"}));
    assert_eq!(needed(&app), ["loose-voice.gguf", "loose.gguf"]);
    own_build(&app, json!({"RUNNER": "seer"}));
    assert_eq!(needed(&app), Vec::<String>::new(), "a build with no model yet");
}

/// The model may be said in words alone: by the line itself, in the build's own words, by the value of an alias, or from the root of its machine.
/// Its folder is the build's all the same. A folder said to its end is that folder, and the one it lies in is nobody's.
#[test]
fn a_model_said_in_words_alone_takes_its_folder_too() {
    let (_folder, app) = library("own-line-words", &format!("serve --model /mnt/models/{MODEL} --port {{port}}"));
    own_build(&app, json!({"RUNNER": "seer"}));
    assert_eq!(needed(&app), whole(), "the line says it");
    app.admin.saving(|doc| doc["engineIds"]["ids"][0]["launch"]["command"] = json!("serve {extra} --port {port}"));
    let words = |words: &str| {
        own_build(&app, json!({"RUNNER": "seer", "EXTRA_ARGS": words}));
        needed(&app)
    };
    for said in [
        format!("--model /mnt/models/{MODEL}"),
        format!("--model={MODEL} --top-k 40"),
        format!("--model \"$SHELF/{MODEL}\""),
        format!("[/mnt/models/{MODEL},{MODEL}]"),
    ] {
        assert_eq!(words(&said), whole(), "{said}");
    }
    for said in [format!("--second /mnt/models/{GONE}"), format!("--second {GONE}"), format!("--second=./{GONE} --top-k 40")] {
        assert_eq!(words(&said), whole(), "the library lost the file, and what lay beside it is there: {said}");
    }
    put(&app, "Loom-7B-GGUF/weaver/Q4_K_M/two words.gguf", b"weights");
    let all = needed(&app);
    assert_eq!(words("--model '/mnt/models/Loom-7B-GGUF/weaver/Q4_K_M/two words.gguf' --port 1"), all, "a name with a space");
    let folder = "Loom-7B/weaver/4.0bpw";
    put(&app, &format!("{folder}/model.safetensors"), b"weights");
    put(&app, "Loom-7B/weaver/default/loom.gguf", b"weights");
    for said in [
        format!("--model /mnt/models/{folder}"),
        format!("--model /mnt/models/{folder}/ --name loom.big"),
        format!("--model /mnt/models/{folder} --name loom.big"),
        format!("cd /mnt/models/{folder}; python3 serve.py"),
    ] {
        assert_eq!(words(&said), [folder], "negative: its maker's other folder is another model: {said}");
    }
    for slot in [
        json!({"values": {"A1": format!("/mnt/models/{MODEL}")}}),
        json!({"model": format!("/mnt/models/{MODEL}")}),
        json!({"config": {"RUNNER": "seer", "MODEL_FILE": format!("~/models/{MODEL}")}}),
        json!({"config": {"RUNNER": "seer", "MODEL_FILE": format!("$HOME/models/{MODEL}")}}),
    ] {
        own_build(&app, json!({"RUNNER": "seer"}));
        app.admin.saving(|doc| Coerce::extend(&mut doc["topology"]["serverSlots"]["c1"], &slot));
        assert_eq!(needed(&app), all, "{slot}");
    }
}

/// The path of the model may have more than its folders in it, in the field and in words (#763): it is the same model, and the same folder around it.
#[test]
fn a_model_by_another_spelling_of_its_path_has_the_same_folder() {
    let (_folder, app) = library("own-line-spelled", LINE);
    for path in spellings(MODEL) {
        for config in [
            json!({"RUNNER": "seer", "MODEL_FILE": path}),
            json!({"RUNNER": "seer", "EXTRA_ARGS": format!("--model /mnt/models/{path}")}),
            json!({"RUNNER": "seer", "EXTRA_ARGS": format!("--model {path}")}),
        ] {
            own_build(&app, config.clone());
            assert_eq!(needed(&app), whole(), "{config}");
        }
    }
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": "Loom-7B-GGUF/weaver/Q4_K_M/../Q8_0/loom-Q8_0.gguf"}));
    assert_eq!(needed(&app), [ELSEWHERE[2]], "negative: a step up out of the folder leaves it");
}

/// A command somebody typed is a program nobody here knows, as the line of an engine ID is: the folder of the model it names is its build's, whether a
/// field says the model, the command itself, or one of its variables. A command that names no model needs nothing.
#[test]
fn a_command_typed_by_hand_takes_the_folder_of_its_model() {
    let (_folder, app) = library("own-command", LINE);
    let script = "bash ~/serve.sh $PORT";
    for (config, want) in [
        (json!({"RUNNER": "custom", "COMMAND": script, "MODEL_FILE": MODEL}), whole()),
        (json!({"CELL_KIND": "command", "COMMAND": script, "MODEL_FILE": MODEL}), whole()),
        (json!({"RUNNER": "custom", "COMMAND": format!("./serve --port $PORT -m /mnt/models/{MODEL}")}), whole()),
        (json!({"RUNNER": "custom", "COMMAND": script, "ENV": format!("MODEL=/mnt/models/{MODEL}")}), whole()),
        (json!({"RUNNER": "custom", "COMMAND": script}), Vec::new()),
        (json!({"RUNNER": "llama-server", "COMMAND": script, "MODEL_FILE": MODEL}), vec![MODEL.to_string()]),
    ] {
        build(&app, json!({"config": config}), json!({}));
        assert_eq!(needed(&app), want, "{config}");
    }
}

/// At the top of the library no folder is around the model, and every file there is beside it: whether a field says the model or the build's words, and also one
/// the library has lost, for a machine asks so of its last copy. A folder there is another model, and so is a file in one.
#[test]
fn a_model_at_the_library_s_top_has_every_file_there_beside_it() {
    let (_folder, app) = library("own-line-top", "serve {extra} --port {port}");
    for rel in ["loose.gguf", "loose-voice.gguf", "Loom-1B/model.safetensors", "Loom-1B/config.json"] {
        put(&app, rel, b"{}");
    }
    let top = ["loose-voice.gguf", "loose.gguf"];
    for (config, want) in [
        (json!({"RUNNER": "seer", "MODEL_FILE": "loose.gguf"}), &top[..]),
        (json!({"RUNNER": "seer", "EXTRA_ARGS": "--model /mnt/models/loose.gguf"}), &top),
        (json!({"RUNNER": "seer", "MODEL_FILE": "Loom-1B"}), &["Loom-1B"]),
        (json!({"RUNNER": "seer", "EXTRA_ARGS": "--model /mnt/models/Loom-1B/model.safetensors"}), &["Loom-1B"]),
    ] {
        own_build(&app, config.clone());
        assert_eq!(needed(&app), want, "{config}");
        let lost = ModelGc::of(&app).losing(&Owners::of(&ModelGc::of(&app).references()), "words.json");
        assert_eq!(lost.len(), usize::from(want == top), "a file the library has lost: {config}");
    }
    build(&app, json!({"config": {"RUNNER": "llama-server", "MODEL_FILE": "loose.gguf"}}), json!({}));
    assert_eq!(needed(&app), ["loose.gguf"], "negative: an engine the program knows");
}

/// The model of such a build may be said by the end of its path alone, after a place nobody knows or with none before it. Every folder of that end which
/// has the file may be the one the program looks through; a folder the file does not lie in is none of it.
#[test]
fn a_model_said_by_the_end_of_its_path_takes_every_folder_of_that_end() {
    let (_folder, app) = library("own-line-ends", "serve {extra} --port {port}");
    let twins = ["Fern-2B-GGUF/botanist/Q4_K_M/fern.gguf", "Fern-2B-GGUF/botanist/Q4_K_M/voice.gguf"];
    twins.iter().for_each(|rel| drop(put(&app, rel, b"weights")));
    let words = |words: &str| {
        own_build(&app, json!({"RUNNER": "seer", "EXTRA_ARGS": words}));
        needed(&app)
    };
    let both: Vec<String> = twins.into_iter().map(str::to_string).chain(whole()).collect();
    for place in ["../", "$SHELF/", "/mnt/models/*/", ""] {
        assert_eq!(words(&format!("--model {place}weaver/Q4_K_M/loom-Q4_K_M.gguf")), whole(), "{place}");
        assert_eq!(words(&format!("--model {place}Q4_K_M/loom-Q4_K_M.gguf")), whole(), "{place}: the twin has no such file");
        assert_eq!(words(&format!("--model {place}Q4_K_M/voice.gguf")), both, "{place}: both have it");
        assert_eq!(words(&format!("--model {place}botanist/default/fern.gguf")), [ELSEWHERE[0]], "{place}");
        for none in ["botanist/default/none.gguf", "weaver/Q9/loom.gguf"] {
            assert_eq!(words(&format!("--model {place}{none}")), Vec::<String>::new(), "negative: {place}{none}");
        }
    }
}

/// Two more files of the name `voice.gguf`: one of them lies beside a model of its own.
const VOICES: [&str; 2] = ["Fern-2B-GGUF/botanist/Q4_K_M/voice.gguf", "Fern-2B-GGUF/botanist/Q4_K_M/fern.gguf"];

/// A file may be said right behind a folder nobody says, `$DIR/loom.gguf`, and it may be the library's (#768): the file was kept, and what lies beside it went.
/// Each file of the name may be the one, and what lies beside each is the build's. Said behind a folder by its name, it is a copy elsewhere, with a folder of its own.
#[test]
fn a_model_said_right_behind_a_folder_nobody_says_takes_what_lies_beside_it() {
    let (_folder, app) = library("own-line-behind", "serve {extra} --port {port}");
    VOICES.iter().for_each(|rel| drop(put(&app, rel, b"weights")));
    put(&app, &format!("{}/modeling.py", BESIDE[2]), b"");
    let config = |runner: &str, words: &str| match runner {
        "custom" => json!({"RUNNER": runner, "COMMAND": format!("serve --port $PORT {words}")}),
        _ => json!({"RUNNER": runner, "EXTRA_ARGS": words}),
    };
    let told = |runner: &str, words: &str| {
        build(&app, json!({"config": config(runner, words)}), json!({}));
        needed(&app)
    };
    let mut voices: Vec<String> = VOICES.iter().chain(&[ELSEWHERE[1]]).map(|rel| rel.to_string()).chain(whole()).collect();
    voices.sort();
    let name = RelPath::name(MODEL);
    for runner in ["seer", "custom"] {
        for place in ["$DIR/", "${DIR}", "$(cat dir)/", "../", "../../", "/mnt/*/", "$DIR/x/../", "cd $DIR && serve -m "] {
            assert_eq!(told(runner, &format!("-m {place}{name}")), whole(), "{runner}: {place}{name}");
            assert_eq!(told(runner, &format!("-m {place}voice.gguf -v")), voices, "{runner}: {place}voice.gguf: any of the name");
            assert_eq!(
                told(runner, &format!("-m {place}none.gguf")),
                Vec::<String>::new(),
                "negative: {runner}: {place}none.gguf"
            );
        }
        for (words, want) in [
            (format!("-m /home/user/{name}"), vec![MODEL.to_string()]),
            (format!("-m ~/{name}"), vec![MODEL.to_string()]),
            (format!("-m $DIR/copies/{name}"), vec![MODEL.to_string()]),
            ("-m $DIR/*.gguf".to_string(), Vec::new()),
            ("-m $DIR".to_string(), Vec::new()),
            // Every model that is a folder has files of these names: they tell none.
            ("-c $HOME/config.json".to_string(), Vec::new()),
            ("-c ${DIR}modeling.py".to_string(), Vec::new()),
        ] {
            assert_eq!(told(runner, &words), want, "negative: {runner}: {words}");
        }
        assert_eq!(
            told(runner, "-m $DIR/model.safetensors"),
            [BESIDE[2]],
            "{runner}: a file of weights tells the model it is of"
        );
    }
    assert_eq!(told("llama-server", &format!("-m $DIR/{name}")), [MODEL], "negative: an engine the program knows");
    put(&app, "loose.gguf", b"weights");
    put(&app, "loose-voice.gguf", b"weights");
    assert_eq!(told("seer", "-m $DIR/loose.gguf"), ["loose-voice.gguf", "loose.gguf"], "at the library's top, every file there");
}

/// Such a build loses nothing for good while another file of the name is there: its record stays when one of them goes, or what lies beside one
/// (`Owners::for_good`). What lies beside a file it may mean keeps its name, and that file does not leave its folder.
#[test]
fn a_build_that_may_mean_another_file_keeps_its_record_and_the_names_beside_each() {
    let (_folder, app) = library("own-line-behind-goes", "serve {extra} --port {port}");
    VOICES.iter().for_each(|rel| drop(put(&app, rel, b"weights")));
    own_build(&app, json!({"RUNNER": "seer", "EXTRA_ARGS": "-m $DIR/voice.gguf"}));
    let gc = ModelGc::of(&app);
    let left = |from: &str, to: &str| gc.left_behind(from, to, &[]).map(|left| left.why);
    let folder = "Fern-2B-GGUF/botanist/Q4_K_M";
    for (from, to, why) in [
        (VOICES[1].to_string(), format!("{folder}/fern-2.gguf"), Some(Left::WholeFolder)),
        (VOICES[1].to_string(), "Fern-2B-GGUF/botanist/Q5/fern.gguf".to_string(), Some(Left::WholeFolder)),
        (VOICES[0].to_string(), "Fern-2B-GGUF/botanist/Q5/voice.gguf".to_string(), Some(Left::OwnWords)),
        (VOICES[0].to_string(), format!("{folder}/sound.gguf"), Some(Left::OwnWords)),
        (ELSEWHERE[2].to_string(), "Loom-7B-GGUF/weaver/Q8_0/loom.gguf".to_string(), None),
    ] {
        assert_eq!(left(&from, &to), why, "{from} as {to}");
    }
    let saved = || app.admin.read(|doc| doc["topology"]["serverSlots"].as_object().unwrap().len());
    for (gone, stays) in [(vec![VOICES[1]], 1), (vec![VOICES[0], ELSEWHERE[1]], 1), (vec![BESIDE[0]], 0)] {
        let error = gc.delete(&json!({"files": gone, "withCells": []})).unwrap_err();
        assert!(StaleCopy::is(&error) && error.message.contains("box:c1"), "{gone:?}: {}", error.message);
        let said = gc.delete(&json!({"files": gone, "withCells": ["box:c1"]})).unwrap();
        assert_eq!((&said["deleted"], saved()), (&json!(gone), stays), "{gone:?}: {said}");
    }
}

/// So it is with the name of a link: what lies beside the file it leads to goes, and the build may mean another file of the link's name.
#[test]
fn a_build_that_may_mean_another_file_than_a_link_keeps_its_record() {
    let (_folder, app) = library("own-line-link-goes", "serve {extra} --port {port}");
    link(&app, "hazel/one.gguf", &format!("../{MODEL}"));
    for (words, has_another, goes) in [
        ("-m ../one.gguf", true, false),
        ("-m ../one.gguf", false, true),
        ("-m ../hazel/one.gguf", true, true),
        ("-m /mnt/models/hazel/one.gguf", true, true),
    ] {
        put(&app, BESIDE[0], b"weights");
        let another = put(&app, "pine/one.gguf", b"weights");
        if !has_another {
            std::fs::remove_file(another).unwrap();
        }
        own_build(&app, json!({"RUNNER": "seer", "EXTRA_ARGS": words}));
        assert_eq!(refused(&app, json!([BESIDE[0]])).map(|said| said.0), Some(409), "{words}: it is asked of");
        let said = ModelGc::of(&app).delete(&json!({"files": [BESIDE[0]], "withCells": ["box:c1"]})).unwrap();
        assert_eq!(said["deleted"], json!([BESIDE[0]]), "{words}: {said}");
        let is_saved = app.admin.read(|doc| !doc["topology"]["serverSlots"].as_object().unwrap().is_empty());
        assert_eq!(is_saved, !goes, "{words}, another of the name: {has_another}");
    }
}

/// The name of a model's folder may end as a file's does, `loom.big`, in a library elsewhere that the walk of this disk does not see (#768): the build that
/// reads it needed the folder around it, with every other model there. The rows of the libraries say what is a folder, and so does the last look at each.
#[test]
fn a_model_s_folder_of_a_library_elsewhere_is_no_file_whatever_its_name() {
    let (folder, app) = library("own-line-folder-away", LINE);
    let (model, near) = ("Loom-7B/weaver/loom.big", "Loom-7B/weaver/near.gguf");
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": model}));
    let who = json!(["box:c1"]);
    let by = |kind: Value| {
        let mut libraries = vec![json!({"id": "lib-a", "files": [{"path": model, "kind": kind}, {"path": near}]})];
        ModelGc::of(&app).name_libraries(&mut libraries);
        libraries[0]["files"].as_array().unwrap().iter().map(|row| row["referencedBy"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(by(json!("safetensors")), [who.clone(), json!([])], "a folder, and what lies beside it is another model");
    assert_eq!(by(Value::Null), [who.clone(), who], "negative: a file has its folder around it");
    put(&app, near, b"weights");
    assert_eq!(needed(&app), [near], "no look at a library told yet what lies there");
    libraries(&app, &folder, &[("lib-a", &["config.json", "model.safetensors"].map(|file| format!("{model}/{file}")))]);
    assert_eq!(needed(&app), Vec::<String>::new(), "the last look at the library says it is a folder");
}

/// Libraries elsewhere, by their ids, each with its files; the caravan has looked at them.
fn libraries(app: &App, folder: &crate::tests::TestFolder, all: &[(&str, &[String])]) {
    let mut stores = Vec::new();
    for (id, files) in all {
        let root = folder.path.join(id);
        for file in files.iter().map(|file| root.join(file)) {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"{}").unwrap();
        }
        std::fs::write(root.join(MARKER_NAME), json!({"id": id, "name": id}).to_string()).unwrap();
        stores.push(json!({"id": id, "name": id, "path": root.to_string_lossy()}));
    }
    app.admin.saving(|doc| doc.insert("modelStores".to_string(), json!(stores)));
    StoreRegistry::of(app).library_files(true, true);
}

/// One path may be a file here, or in one library, and a model's folder in another (#768). The folder was asked of first, and what lies beside the file was nobody's
/// under the build that reads it. The file is one for whoever asks: the list of this disk, the rows of the libraries, who reads it, a rename; by its own path,
/// through a link to it, by its name behind a folder nobody says. So it is where that folder is no model itself, and other files lie in it. A folder alone is no file.
#[test]
fn a_file_stays_one_where_another_library_has_a_model_s_folder_at_its_path() {
    let (model, near) = ("ash/both.gguf", "ash/side.gguf");
    let (whole, around) = (["config.json", "model.safetensors"], ["part.gguf"]);
    for (at, file_in, folder_in, there) in [
        ("here", "here", "lib-a", &whole[..]),
        ("first", "lib-a", "lib-b", &whole),
        ("last", "lib-b", "lib-a", &whole),
        ("around", "here", "lib-a", &around),
        ("nowhere", "", "lib-a", &whole),
    ] {
        let (folder, app) = library(&format!("own-line-file-{at}"), "serve --model {model} {extra} --port {port}");
        link(&app, "pine/one.gguf", "../ash/both.gguf");
        let of = |store: &str| {
            let file = (store == file_in).then(|| model.to_string());
            let folder = there.iter().filter(|_| store == folder_in).map(|file| format!("{model}/{file}"));
            [near.to_string()].into_iter().chain(file).chain(folder).collect::<Vec<_>>()
        };
        of("here").iter().for_each(|rel| drop(put(&app, rel, b"weights")));
        libraries(&app, &folder, &[("lib-a", &of("lib-a")), ("lib-b", &of("lib-b"))]);
        let asked = || {
            let mut rows = StoreRegistry::of(&app).library_files(false, true);
            ModelGc::of(&app).name_libraries(&mut rows);
            let rows = rows.iter().flat_map(|library| library["files"].as_array().unwrap()).filter(|row| row["path"] == near);
            let by: Vec<bool> = rows.map(|row| row["referencedBy"] == json!(["box:c1"])).collect();
            assert_eq!(by.len(), 2, "{at}: a row of each library");
            let views = [ModelGc::of(&app), ModelGc::of_store(&app, "library")];
            let reads = views.iter().map(|gc| !gc.holders(&[near.to_string()]).is_empty());
            let left = views.iter().map(|gc| gc.left_behind(near, "ash/other.gguf", &[]).is_some());
            [needed(&app).contains(&near.to_string())].into_iter().chain(by).chain(reads).chain(left).collect::<Vec<_>>()
        };
        let (field, words) = (
            |rel: &str| json!({"RUNNER": "seer", "MODEL_FILE": rel}),
            |words: &str| json!({"RUNNER": "seer", "EXTRA_ARGS": words}),
        );
        let by_name = (file_in == "here").then(|| words("-m $DIR/both.gguf"));
        for config in [field(model), field("pine/one.gguf"), words("-m /mnt/models/pine/one.gguf")].into_iter().chain(by_name) {
            own_build(&app, config.clone());
            assert_eq!(asked(), [!file_in.is_empty(); 7], "the file is in {file_in:?}, the folder in {folder_in}: {config}");
        }
    }
}

/// A link of the library at `rel` that says `to`.
fn link(app: &App, rel: &str, to: &str) {
    let at = app.models_dir().join(rel);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(to, at).unwrap();
}

/// Whether the model is a file is told by the walk and by names: the disk behind a link is not asked, for one that does not answer would hold up every page
/// that asks who needs a file (#768). Here it would say the opposite: a folder lies outside under a name of a file, and a file under a name of a folder.
#[test]
fn a_model_behind_a_link_out_of_the_library_is_told_by_its_name() {
    let (folder, app) = library("own-line-out", LINE);
    let away = folder.path.join("away");
    std::fs::create_dir_all(away.join("loom.gguf")).unwrap();
    std::fs::write(away.join("loom"), b"weights").unwrap();
    let away = away.to_string_lossy().into_owned();
    let at = |name: &str| format!("Loom-7B-GGUF/weaver/Q4_K_M/{name}");
    for (rel, to) in
        [("one.gguf", "loom.gguf"), ("two", "loom.gguf"), ("three.gguf", "loom"), ("four", "loom"), ("five.gguf", "lost")]
    {
        link(&app, &at(rel), &format!("{away}/{to}"));
    }
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": MODEL}));
    let all = needed(&app);
    for file in ["one.gguf", "two", "three.gguf", "five.gguf"] {
        own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": at(file)}));
        assert_eq!(needed(&app), all, "{file}: its name says a file, or the name the link says");
    }
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": at("four")}));
    assert_eq!(needed(&app), Vec::<String>::new(), "negative: neither name does");
}

/// What the walk knows is told by it, whatever the names say: a folder with a dot in its name is a folder, and a file with none a file, by its own path and
/// through links of the library. A ring of links leads to nothing, and is not followed for ever.
#[test]
fn a_model_the_walk_knows_is_what_lies_there() {
    let (_folder, app) = library("own-line-walk", LINE);
    let (model, blob) = ("Loom-7B/weaver/loom.big", "blobs/0a1b2c");
    for rel in [&format!("{model}/config.json"), &format!("{model}/model.safetensors"), blob] {
        put(&app, rel, b"{}");
    }
    for rel in ["Loom-7B/weaver/near.gguf", "blobs/near.gguf", "blobs/0a1b2c3/x.gguf", "pine/near.gguf", "loose.gguf"] {
        put(&app, rel, b"weights");
    }
    for (rel, to) in [
        ("pine/loom.gguf", "../Loom-7B/weaver/loom.big"),
        ("pine/loom", "../oak/loom"),
        ("oak", "elm"),
        ("elm/loom", "../blobs/0a1b2c"),
        ("ring", "gnir"),
        ("gnir", "ring"),
        ("round.gguf", "round.gguf"),
        ("whole", "."),
    ] {
        link(&app, rel, to);
    }
    let of = |rel: &str| {
        own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": rel}));
        needed(&app)
    };
    assert_eq!(of(model), [model], "a folder, and its maker's other files are nobody's");
    assert_eq!(of("pine/loom.gguf"), [model, "pine/loom.gguf"], "a link to a folder");
    for file in [blob, &format!("whole/{blob}")] {
        assert_eq!(of(file), ["blobs/0a1b2c3/x.gguf", "blobs/near.gguf"], "a file, and what lies beside it: {file}");
    }
    assert!(of("pine/loom").contains(&"pine/near.gguf".to_string()), "a link to a file, by three links");
    assert_eq!(of("whole/Loom-7B/weaver/near.gguf"), [model, "Loom-7B/weaver/near.gguf"], "by a link to the library itself");
    assert_eq!(of("ring"), Vec::<String>::new(), "a ring, and its name is a folder's");
    assert_eq!(of("round.gguf"), ["loose.gguf"], "a ring at the library's top, and its name is a file's");
}

/// A model may be read through a link to one file, whether a field says it or the build's words. A program looks beside the path it is handed, and one that
/// follows the link first looks beside the file itself: both folders are the build's, and any on the way.
#[test]
fn a_model_read_through_a_link_to_one_file_takes_both_folders() {
    let (_folder, app) = library("own-line-link", "serve --model {model} {extra} --port {port}");
    for (rel, to) in [
        ("hazel/one.gguf", &format!("../{MODEL}")[..]),
        ("elm/two.gguf", "../hazel/one.gguf"),
        ("top.gguf", MODEL),
        ("oak/four.gguf", "../loose.gguf"),
        ("ash/far.gguf", "/Fern-2B-GGUF/botanist/default/gone.gguf"),
        ("holly/far.gguf", "/mnt/models/Fern-2B-GGUF/botanist/default/fern.gguf"),
        ("rowan/whole", "../Loom-7B-GGUF/weaver/Q4_K_M"),
        ("pine", "Loom-7B-GGUF/weaver"),
        ("fir/three.gguf", "../pine/Q4_K_M/loom-Q4_K_M.gguf"),
    ] {
        link(&app, rel, to);
    }
    for rel in ["hazel", "elm", "ash", "holly", "oak", "rowan"] {
        put(&app, &format!("{rel}/near.gguf"), b"weights");
    }
    put(&app, "loose.gguf", b"weights");
    let said = |rel: &str| {
        [
            json!({"RUNNER": "seer", "MODEL_FILE": rel}),
            json!({"RUNNER": "seer", "EXTRA_ARGS": format!("-m /mnt/models/{rel} -x 1")}),
        ]
    };
    let (all, none) = (whole(), Vec::new());
    for (rel, around, more) in [
        ("hazel/one.gguf", &all, &["hazel/near.gguf", "hazel/one.gguf"][..]),
        ("elm/two.gguf", &all, &["elm/near.gguf", "elm/two.gguf", "hazel/near.gguf", "hazel/one.gguf"]),
        ("top.gguf", &all, &["loose.gguf", "top.gguf"]),
        ("pine/Q4_K_M/loom-Q4_K_M.gguf", &all, &[]),
        ("fir/three.gguf", &all, &["fir/three.gguf"]),
        ("oak/four.gguf", &none, &["loose.gguf", "oak/near.gguf", "oak/four.gguf", "top.gguf"]),
        // It leads out of the library, and nothing here lies at the end of its path.
        ("ash/far.gguf", &none, &["ash/near.gguf"]),
        ("holly/far.gguf", &none, &[ELSEWHERE[0], "holly/near.gguf"]),
        ("rowan/whole", &all, &[]),
    ] {
        for config in said(rel) {
            own_build(&app, config.clone());
            let found = needed(&app);
            let mut want: Vec<String> = around.iter().cloned().chain(more.iter().map(|rel| rel.to_string())).collect();
            // What lies at the library's top by a link alone is beside a model there.
            want.extend((rel == "oak/four.gguf").then(|| MODEL.to_string()));
            want.sort();
            assert_eq!(found, want, "{config}");
        }
    }
    for config in ["hazel/one.gguf", "elm/two.gguf"].into_iter().flat_map(said) {
        let mut known = config.clone();
        known["RUNNER"] = json!("llama-server");
        build(&app, json!({"config": known}), json!({}));
        assert!(!needed(&app).iter().any(|rel| rel.ends_with("voice.gguf") || rel.ends_with("near.gguf")), "negative: {known}");
    }
}

/// The link may be one of a library elsewhere (#787): what the program finds beside the link's file is the build's, on this disk and in the library.
#[test]
fn a_model_read_through_a_link_of_a_library_takes_the_folder_it_leads_to() {
    let (folder, app) = library("own-line-link-away", LINE);
    let files = [MODEL, BESIDE[0], ELSEWHERE[2], "hazel/near.gguf"].map(str::to_string);
    let root = folder.path.join("lib-a");
    std::fs::create_dir_all(root.join("hazel")).unwrap();
    std::os::unix::fs::symlink(format!("../{MODEL}"), root.join("hazel/one.gguf")).unwrap();
    libraries(&app, &folder, &[("lib-a", &files)]);
    let of_library = || {
        let mut rows = StoreRegistry::of(&app).library_files(false, true);
        ModelGc::of(&app).name_libraries(&mut rows);
        let rows = rows[0]["files"].as_array().unwrap().iter().filter(|row| row["referencedBy"] == json!(["box:c1"]));
        rows.map(|row| row["path"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    for config in [
        json!({"RUNNER": "seer", "MODEL_FILE": "hazel/one.gguf"}),
        json!({"RUNNER": "seer", "EXTRA_ARGS": "-m /mnt/models/hazel/one.gguf -x 1"}),
    ] {
        own_build(&app, config.clone());
        assert_eq!(needed(&app), whole(), "{config}");
        assert_eq!(of_library(), [MODEL, BESIDE[0], "hazel/near.gguf", "hazel/one.gguf"], "{config}");
    }
    // The link lies beside another model of its folder: its file goes with it, and what lies beside that file is nobody's.
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": "hazel/two.gguf"}));
    assert_eq!(needed(&app), [MODEL], "a link beside the model");
    assert_eq!(of_library(), [MODEL, "hazel/near.gguf", "hazel/one.gguf"], "a link beside the model");
}

/// A move takes a model's neighbour to a library, or the model from beside it (#787). Which place the machine reads the model in nobody here knows: the neighbour is
/// the build's wherever it lies at its path, and a deletion does not take it for a file nobody needs.
#[test]
fn a_neighbour_of_the_model_is_the_build_s_wherever_a_move_left_it() {
    let (folder, app) = library("own-line-moved", LINE);
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": MODEL}));
    let all = whole();
    let of_library = || -> BTreeMap<String, bool> {
        let mut rows = StoreRegistry::of(&app).library_files(false, true);
        ModelGc::of(&app).name_libraries(&mut rows);
        let rows = rows[0]["files"].as_array().unwrap().iter();
        rows.map(|row| (row["path"].as_str().unwrap().to_string(), row["referencedBy"] == json!(["box:c1"]))).collect()
    };
    let there =
        |files: &[(&str, bool)]| -> BTreeMap<String, bool> { files.iter().map(|(rel, its)| (rel.to_string(), *its)).collect() };
    let away = |rel: &str| std::fs::remove_file(app.models_dir().join(rel)).unwrap();
    away(BESIDE[0]);
    away(ELSEWHERE[1]);
    libraries(&app, &folder, &[("lib-a", &[BESIDE[0], ELSEWHERE[1]].map(str::to_string))]);
    let mut held = vec![(ELSEWHERE[1], false), (BESIDE[0], true)];
    assert_eq!(of_library(), there(&held), "a file of another folder, and the neighbour");
    assert_eq!(needed(&app), all.iter().filter(|rel| *rel != BESIDE[0]).cloned().collect::<Vec<_>>());
    away(MODEL);
    libraries(&app, &folder, &[("lib-a", &[MODEL.to_string()])]);
    held.push((MODEL, true));
    assert_eq!(of_library(), there(&held), "and the model itself");
    let left: Vec<String> = all.into_iter().filter(|rel| rel != BESIDE[0] && rel != MODEL).collect();
    assert_eq!(needed(&app), left, "the model is gone from here, and what lay beside it stays the build's");
    assert_eq!(refused(&app, json!([BESIDE[1]])).map(|said| said.0), Some(409));
}

/// A link to a file is one word of many: a program is handed it by a path from its own folder, by a pattern, or by its name after a `cd`. A folder of links,
/// said to its end, is a model of its own, and what lies beside the files of others is not the build's.
#[test]
fn a_link_to_one_file_is_said_in_words_as_any_file_is() {
    let (_folder, app) = library("own-line-link-words", LINE);
    link(&app, "shelf/hazel/one.gguf", &format!("../../{MODEL}"));
    link(&app, "shelf/hazel/two.gguf", &format!("../../{}", ELSEWHERE[0]));
    link(&app, "shelf/hazel/top.gguf", "../../loose.gguf");
    for rel in ["Fern-2B-GGUF/botanist/default/near.gguf", "loose.gguf", "near.gguf"] {
        put(&app, rel, b"weights");
    }
    let of = |words: &str| {
        own_build(&app, json!({"RUNNER": "seer", "EXTRA_ARGS": words}));
        needed(&app)
    };
    let both = |links: &[&str]| {
        let mut want: Vec<String> = whole().into_iter().chain(links.iter().map(|rel| rel.to_string())).collect();
        want.sort();
        want
    };
    let shelf = ["shelf/hazel/one.gguf", "shelf/hazel/top.gguf", "shelf/hazel/two.gguf"];
    let one = [ELSEWHERE[0], "loose.gguf", shelf[0], shelf[1], shelf[2]];
    for words in [
        "-m /mnt/models/shelf/hazel/one.gguf --x 1",
        "-m ../hazel/one.gguf",
        "-m $SHELF/hazel/one.gguf",
        "cd /mnt/models/shelf/hazel && serve -m one.gguf",
    ] {
        assert_eq!(of(words), both(&one), "{words}");
    }
    let every = [&one[..], &["Fern-2B-GGUF/botanist/default/near.gguf", "near.gguf"]].concat();
    for words in ["-m /mnt/models/shelf/hazel/*.gguf", "-m $SHELF/hazel/*.gguf --x 1"] {
        assert_eq!(of(words), both(&every), "a pattern may be any of them: {words}");
    }
    let mut files = [&one[..], &[MODEL]].concat();
    files.sort_unstable();
    for words in
        ["--models-dir /mnt/models/shelf/hazel", "--models-dir ../hazel/ --x 1", "--models-dir /mnt/models/shelf/hazel/*"]
    {
        assert_eq!(of(words), files, "negative: the files of the folder's links, and no more: {words}");
    }
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": "shelf/hazel"}));
    assert_eq!(needed(&app), files, "negative: the same folder in a field");
}

/// A file may lie at the library's top by a link alone. A program that is handed a model there finds it beside the model.
#[test]
fn a_file_at_the_library_s_top_by_a_link_is_beside_the_model_there() {
    let (_folder, app) = library("own-line-top-link", LINE);
    put(&app, "loose.gguf", b"weights");
    link(&app, "voice.gguf", ELSEWHERE[2]);
    own_build(&app, json!({"RUNNER": "seer", "MODEL_FILE": "loose.gguf"}));
    assert_eq!(needed(&app), [ELSEWHERE[2], "loose.gguf", "voice.gguf"]);
    build(&app, json!({"config": {"RUNNER": "llama-server", "MODEL_FILE": "loose.gguf"}}), json!({}));
    assert_eq!(needed(&app), ["loose.gguf"], "negative: an engine the program knows");
}
