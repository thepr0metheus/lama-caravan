//! A build whose start nobody here reads needs all of its model's folder (#768): the clean-up offered to delete two files such a build reads
//! beside its model. Every case has files that only look near, and nobody needs them.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::super::tests::{controller_at, put, refused, spellings, topology};
use super::super::*;
use crate::common::stale_copy::StaleCopy;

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
/// waits for the build that runs, as the model's own does; no text of a stopped one says the path, and nothing is left behind.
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
    assert_eq!((gc.holders_in(BESIDE[0]), gc.left_behind(BESIDE[0], "Loom-7B-GGUF/weaver/Q4_K_M/v.gguf", &[])), (vec![], vec![]));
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
        ("ash/far.gguf", "/Fern-2B-GGUF/botanist/default/fern.gguf"),
        ("rowan/whole", "../Loom-7B-GGUF/weaver/Q4_K_M"),
        ("pine", "Loom-7B-GGUF/weaver"),
        ("fir/three.gguf", "../pine/Q4_K_M/loom-Q4_K_M.gguf"),
    ] {
        link(&app, rel, to);
    }
    for rel in ["hazel/near.gguf", "elm/near.gguf", "ash/near.gguf", "oak/near.gguf", "rowan/near.gguf", "loose.gguf"] {
        put(&app, rel, b"weights");
    }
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
        ("ash/far.gguf", &none, &["ash/near.gguf"]),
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
