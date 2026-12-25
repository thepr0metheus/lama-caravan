//! What a deletion takes, what it refuses whole, and what it leaves on the disk with a reason (issues #271 and #762).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::super::tests::{controller, put, refused, topology};
use super::*;
use crate::common::stale_copy::StaleCopy;
use crate::store::topology::Topology;
use crate::tests::StandIn;
use std::sync::Arc;

/// A machine whose scout answers a stop with `said`, and knows nothing else.
fn machine(said: &Value) -> StandIn {
    let row = |target: &str| (target.to_string(), "200 OK".to_string(), String::new(), said.to_string().into_bytes());
    StandIn::table_whole(vec![row("/api/llama-node/stop")])
}

/// A machine that stops what it is asked to, and beside it the board goes on: each stop lasts until `edit` is done to the assemblies.
fn machine_while(app: &Arc<App>, edit: impl Fn(&mut Map<String, Value>) + Send + Sync + 'static) -> StandIn {
    let board = Arc::clone(app);
    StandIn::serving_at_once(move |head| {
        if head.starts_with("POST /api/llama-node/stop") {
            board.admin.saving(|doc| edit(Topology::of(doc).slots()));
        }
        StandIn::answer("200 OK", "", br#"{"ok": true}"#)
    })
}

/// The assembly `c9` of the machine `gpu`, which names `file`.
fn c9(file: &str) -> Value {
    json!({"id": "c9", "hostId": "gpu", "config": {"MODEL_FILE": file}})
}

/// How many stops it was asked for.
fn stops(machine: &StandIn) -> usize {
    machine.targets().iter().filter(|target| target.ends_with("/stop?addressed")).count()
}

fn ask(app: &App, files: &[&str], cells: Value) -> Result<Value, AppError> {
    ModelGc::of(app).delete(&json!({"files": files, "withCells": cells}))
}

/// The assemblies still saved.
fn saved(app: &App) -> Vec<String> {
    app.admin.change(|doc| Topology::of(doc).slots().keys().cloned().collect())
}

/// The list is checked whole before anything goes (#762): a file that may not go used to stop the deletion where it stood, with the files
/// before it gone and the refusal silent about them.
#[test]
fn a_list_with_one_path_that_may_not_go_takes_none() {
    let (_folder, app) = controller("whole-list");
    let free = put(&app, "M/a/free.gguf", b"f");
    let used = put(&app, "M/a/used.gguf", b"u");
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/a/used.gguf"}))], json!({}));
    for (second, status) in [("M/a/used.gguf", 409), ("M/a/notes.txt", 400), ("../outside.gguf", 400)] {
        assert_eq!(refused(&app, json!(["M/a/free.gguf", second])).map(|said| said.0), Some(status), "{second}");
        assert!(free.exists() && used.exists(), "{second}: nothing goes before the whole list is found right");
    }
    assert_eq!(saved(&app), ["c1"]);
}

/// A page sends the assemblies its question named (#762). One more that names a file by the time the request comes was agreed to by nobody:
/// nothing goes, and the page knows the refusal as the picture it read being old (`StaleCopy::is`), reads it again and asks anew. An
/// assembly the question named that names none of the files any more stays: it loses nothing.
#[test]
fn only_the_assemblies_the_question_named_go_with_the_files() {
    let (_folder, app) = controller("agreed");
    let free = put(&app, "M/a/free.gguf", b"f");
    let used = put(&app, "M/a/used.gguf", b"u");
    let names = json!({"MODEL_FILE": "M/a/used.gguf"});
    let other = json!({"MODEL_FILE": "M/a/other.gguf"});
    topology(&app, &[("box", 1, names.clone()), ("gpu", 2, names), ("gpu", 3, other)], json!({}));
    for (agreed, missing) in
        [(json!([]), "box:c1, gpu:c2"), (json!(["box:c1"]), "gpu:c2"), (json!(["gpu:c1", "gpu:c2"]), "box:c1")]
    {
        let error = ask(&app, &["M/a/free.gguf", "M/a/used.gguf"], agreed.clone()).unwrap_err();
        assert!(StaleCopy::is(&error), "{agreed}: {} {}", error.status, error.message);
        assert!(error.message.contains(missing) && error.message.contains("M/a/used.gguf"), "{agreed}: {}", error.message);
        assert!(free.exists() && used.exists());
        assert_eq!(saved(&app), ["c1", "c2", "c3"]);
    }
    assert_eq!(ask(&app, &["M/a/used.gguf"], json!([1])).unwrap_err().status, 400, "no list of names");
    let said = ask(&app, &["M/a/free.gguf", "M/a/used.gguf"], json!(["box:c1", "gpu:c2", "gpu:c3"])).unwrap();
    assert_eq!((&said["ok"], &said["kept"]), (&json!(true), &json!([])));
    assert_eq!(said["cells"], json!([{"cellId": "c1", "hostId": "box"}, {"cellId": "c2", "hostId": "gpu"}]));
    assert!(!free.exists() && !used.exists());
    assert_eq!(saved(&app), ["c3"]);
}

/// Whoever asks with no word of the assemblies is told which of them need the file (#768): the refusal said its path alone, and an agent had to look
/// for them in the list.
#[test]
fn a_refusal_with_no_word_of_the_assemblies_says_who_needs_the_file() {
    let (_folder, app) = controller("says-who");
    let names = json!({"MODEL_FILE": "M/a/used.gguf"});
    let used = put(&app, "M/a/used.gguf", b"u");
    topology(
        &app,
        &[("box", 1, names.clone()), ("gpu", 2, names), ("gpu", 3, json!({"MODEL_FILE": "M/a/other.gguf"}))],
        json!({}),
    );
    for agreed in [json!(null), json!(false)] {
        let error = ask(&app, &["M/a/used.gguf"], agreed.clone()).unwrap_err();
        assert_eq!((error.status, StaleCopy::is(&error)), (409, false), "{agreed}: a request, and no page's old question");
        assert_eq!(error.message, "refusing to delete a referenced model: M/a/used.gguf (needed by box:c1, gpu:c2)", "{agreed}");
    }
    assert!(used.exists());
}

/// The controller's own launch config is refused before anything goes, whichever way the assemblies were agreed to; to a page its question
/// did not say so, and it reads the list again.
#[test]
fn a_file_of_the_controller_s_own_config_keeps_the_whole_list() {
    let (_folder, app) = controller("own-config");
    let free = put(&app, "M/a/free.gguf", b"f");
    let own = put(&app, "L/l.gguf", b"l");
    std::fs::create_dir_all(app.paths.start_script.parent().unwrap()).unwrap();
    std::fs::write(&app.paths.start_script, "# BEGIN LLAMA CONFIG\nMODEL_FILE=\"L/l.gguf\"\n# END LLAMA CONFIG\n").unwrap();
    for (agreed, stale) in [(json!(true), false), (json!([]), true), (json!(["legacy"]), true)] {
        let error = ask(&app, &["M/a/free.gguf", "L/l.gguf"], agreed.clone()).unwrap_err();
        assert_eq!((error.status, StaleCopy::is(&error)), (409, stale), "{agreed}: {}", error.message);
        assert!(error.message.contains("launch config"), "{agreed}: {}", error.message);
        assert!(free.exists() && own.exists());
    }
}

/// An assembly that did not stop keeps its files and its record; the others go, and the answer says which stayed and why (#762). The stop's
/// answer used to be dropped: the file went from under a server that still read it. Its machine is asked once, however many files it names.
#[test]
fn an_assembly_that_did_not_stop_keeps_its_files_and_the_others_go() {
    let (_folder, app) = controller("not-stopped");
    let model = put(&app, "M/a/model.gguf", b"m");
    let sight = put(&app, "M/a/sight.gguf", b"s");
    let (other, free) = (put(&app, "M/a/other.gguf", b"oo"), put(&app, "M/a/free.gguf", b"fff"));
    let refuses = machine(&json!({"ok": false, "error": "port 23001 is held by an unrecognized process"}));
    let stopping = machine(&json!({"ok": true, "pid": 7}));
    topology(
        &app,
        &[
            ("box", 1, json!({"MODEL_FILE": "M/a/model.gguf", "MMPROJ_FILE": "M/a/sight.gguf"})),
            ("gpu", 2, json!({"MODEL_FILE": "M/a/other.gguf"})),
        ],
        json!({"box": {"checksHostId":true,"agentUrl": refuses.address()}, "gpu": {"checksHostId":true,"agentUrl": stopping.address()}}),
    );
    let said = ask(&app, &["M/a/model.gguf", "M/a/sight.gguf", "M/a/other.gguf", "M/a/free.gguf"], json!(true)).unwrap();
    assert_eq!(said["ok"], json!(false), "not all of what was asked: {said}");
    assert_eq!(said["deleted"], json!(["M/a/other.gguf", "M/a/free.gguf"]));
    assert_eq!(said["cells"], json!([{"cellId": "c2", "hostId": "gpu"}]));
    let kept: Vec<(&Value, &Value, &Value)> =
        said["kept"].as_array().unwrap().iter().map(|row| (&row["path"], &row["key"], &row["params"])).collect();
    let words = json!({"cells": "box:c1", "why": "port 23001 is held by an unrecognized process"});
    let key = json!("gcKeptRunning");
    assert_eq!(kept, [(&json!("M/a/model.gguf"), &key, &words), (&json!("M/a/sight.gguf"), &key, &words)]);
    let error = said["kept"][0]["error"].as_str().unwrap();
    assert!(error.contains("box:c1") && error.contains("unrecognized process"), "{error}");
    assert_eq!(
        said["error"],
        json!("kept 2 of 4: M/a/model.gguf — ".to_string() + error),
        "a client that prints the error says it"
    );
    assert!(model.exists() && sight.exists() && !other.exists() && !free.exists());
    assert_eq!(saved(&app), ["c1"], "the assembly stays whole, with its settings");
    assert_eq!(stops(&refuses), 1, "asked once for its two files");
}

/// A machine that does not answer may well be reading: what is not known is taken for yes, as the list says it (`running_owners`).
#[test]
fn a_machine_that_does_not_answer_keeps_the_file_of_its_assembly() {
    let (_folder, app) = controller("silent-machine");
    let file = put(&app, "M/m.gguf", b"m");
    topology(
        &app,
        &[("box", 1, json!({"MODEL_FILE": "M/m.gguf"}))],
        json!({"box": {"checksHostId":true,"agentUrl": "http://127.0.0.1:1"}}),
    );
    let said = ask(&app, &["M/m.gguf"], json!(["box:c1"])).unwrap();
    assert_eq!((&said["ok"], &said["deleted"], &said["cells"]), (&json!(false), &json!([]), &json!([])));
    assert!(said["kept"][0]["error"].as_str().unwrap().contains("box unreachable"), "{said}");
    assert!(file.exists());
    assert_eq!(saved(&app), ["c1"]);
}

/// Two assemblies name one file and one of them does not stop: the file stays, so the other keeps its record too, and the answer says that
/// it was stopped for nothing. One that ran nothing is not said: nothing of it changed.
#[test]
fn an_assembly_stopped_for_a_file_that_stays_is_said_and_kept() {
    for (answer, stopped) in [
        (json!({"ok": true, "pid": 7}), json!([{"cellId": "c1", "hostId": "box"}])),
        (json!({"ok": true, "detail": "not running"}), json!([])),
    ] {
        let (_folder, app) = controller("stopped-for-nothing");
        let file = put(&app, "M/m.gguf", b"m");
        let (stopping, refuses) = (machine(&answer), machine(&json!({"ok": false, "error": "no"})));
        let names = json!({"MODEL_FILE": "M/m.gguf"});
        topology(
            &app,
            &[("box", 1, names.clone()), ("gpu", 2, names)],
            json!({"box": {"checksHostId":true,"agentUrl": stopping.address()}, "gpu": {"checksHostId":true,"agentUrl": refuses.address()}}),
        );
        let said = ask(&app, &["M/m.gguf"], json!(true)).unwrap();
        assert_eq!((&said["stopped"], &said["cells"]), (&stopped, &json!([])), "{answer}");
        assert_eq!(said["kept"][0]["params"]["cells"], json!("gpu:c2"), "only the one that did not stop is the reason");
        assert!(file.exists());
        assert_eq!(saved(&app), ["c1", "c2"]);
    }
}

/// A file the disk does not let go keeps its assembly (#762): the record used to go first, and the assembly was lost with its file still
/// there. The files after it in the list go all the same.
#[test]
fn a_file_the_disk_does_not_let_go_keeps_its_assembly() {
    let (_folder, app) = controller("disk-refuses");
    // A folder by a model file's name: no `unlink` takes it, whoever asks.
    let stuck = put(&app, "M/stuck.gguf/inside", b"s");
    let free = put(&app, "M/a/free.gguf", b"f");
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/stuck.gguf"}))], json!({}));
    let said = ask(&app, &["M/stuck.gguf", "M/a/free.gguf"], json!(["box:c1"])).unwrap();
    assert_eq!((&said["ok"], &said["deleted"], &said["cells"]), (&json!(false), &json!(["M/a/free.gguf"]), &json!([])));
    assert_eq!((&said["kept"][0]["path"], said["kept"][0].get("key")), (&json!("M/stuck.gguf"), None), "the disk's own words");
    assert!(stuck.exists() && !free.exists());
    assert_eq!(saved(&app), ["c1"]);
}

/// A stop takes up to forty seconds, and the board goes on meanwhile: an assembly saved then with a file further down the list names it
/// before the deletion comes to it. Nobody agreed to lose that one, so its file stays. The one being stopped, deleted meanwhile from its own
/// page, is no assembly this deletion took.
#[test]
fn a_file_named_while_an_assembly_was_stopping_stays() {
    let (_folder, app) = controller("named-meanwhile");
    let first = put(&app, "M/first.gguf", b"1");
    let second = put(&app, "M/second.gguf", b"2");
    let machine = machine_while(&app, |slots| {
        slots.shift_remove("c1");
        slots.insert("c9".to_string(), c9("M/second.gguf"));
    });
    topology(
        &app,
        &[("box", 1, json!({"MODEL_FILE": "M/first.gguf"}))],
        json!({"box": {"checksHostId":true,"agentUrl": machine.address()}}),
    );
    let said = ask(&app, &["M/first.gguf", "M/second.gguf"], json!(["box:c1"])).unwrap();
    assert_eq!((&said["deleted"], &said["ok"]), (&json!(["M/first.gguf"]), &json!(false)));
    let kept = &said["kept"][0];
    assert!(kept["error"].as_str().unwrap().contains("gpu:c9"), "{said}");
    assert_eq!((&kept["path"], &kept["key"]), (&json!("M/second.gguf"), &json!("gcKeptNamed")), "the page has words of its own");
    assert_eq!((&kept["params"], &said["cells"]), (&json!({"cells": "gpu:c9"}), &json!([])));
    assert!(!first.exists() && second.exists());
    assert_eq!(saved(&app), ["c9"]);
}

/// The same of the very file whose assembly is being stopped: it used to go from under the one saved meanwhile. Nobody agreed to lose that
/// one, so the file stays, and the one stopped for it is said. Where every assembly was agreed to, the new one goes with the file.
#[test]
fn a_file_named_while_its_own_assembly_was_stopping_does_not_go_from_under_the_new_one() {
    for (agreed, goes) in [(json!(["box:c1"]), false), (json!(true), true)] {
        let (_folder, app) = controller("own-named-meanwhile");
        let file = put(&app, "M/m.gguf", b"m");
        let machine = machine_while(&app, |slots| {
            slots.insert("c9".to_string(), c9("M/m.gguf"));
        });
        topology(
            &app,
            &[("box", 1, json!({"MODEL_FILE": "M/m.gguf"}))],
            json!({"box": {"checksHostId":true,"agentUrl": machine.address()}}),
        );
        let said = ask(&app, &["M/m.gguf"], agreed.clone()).unwrap();
        assert_eq!((&said["ok"], file.exists()), (&json!(goes), !goes), "{agreed}: {said}");
        let (c1, c9) = (json!({"cellId": "c1", "hostId": "box"}), json!({"cellId": "c9", "hostId": "gpu"}));
        let (cells, stopped, left) =
            if goes { (json!([c1, c9]), json!([]), vec![]) } else { (json!([]), json!([c1]), vec!["c1", "c9"]) };
        assert_eq!(
            (&said["cells"], &said["stopped"], saved(&app)),
            (&cells, &stopped, left.into_iter().map(String::from).collect())
        );
        assert_eq!(
            said["kept"].get(0).map(|row| (&row["key"], &row["params"])),
            (!goes).then_some((&json!("gcKeptNamed"), &json!({"cells": "gpu:c9"})))
        );
    }
}

/// One walk of the library serves the whole list (#768): each file had one of its own, and 50 files of a library of 3000 took seconds. What the builds say is read
/// anew before each file all the same. Here a folder leaves the library while the first file's assembly stops: two files bore the name the other assembly says,
/// so it tells neither, and the second file goes.
#[test]
fn a_list_of_many_files_walks_the_library_once() {
    let (folder, app) = controller("one-walk");
    for rel in ["M/a/first.gguf", "M/a/x.gguf", "N/b/x.gguf"] {
        put(&app, rel, b"m");
    }
    let (from, to) = (app.models_dir().join("N"), folder.path.join("N"));
    let machine = machine_while(&app, move |_| drop(std::fs::rename(&from, &to)));
    let hosts = json!({"gpu": {"checksHostId":true,"agentUrl": machine.address()}});
    let says = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft /home/user/x.gguf"});
    topology(&app, &[("gpu", 1, json!({"MODEL_FILE": "M/a/first.gguf"})), ("box", 2, says)], hosts);
    let said = ask(&app, &["M/a/first.gguf", "M/a/x.gguf"], json!(["gpu:c1"])).unwrap();
    assert!(folder.path.join("N/b/x.gguf").exists(), "the folder left in the middle of it");
    assert_eq!((&said["deleted"], &said["kept"]), (&json!(["M/a/first.gguf", "M/a/x.gguf"]), &json!([])), "{said}");
}

/// A folder may go in part before the disk refuses the rest, so the library is walked again after a refusal (#768). Here a folder leaves it while the assembly
/// of a file no disk lets go is being stopped: of two files of one name one is left, and the other assembly says it by the name.
#[test]
fn a_library_is_walked_again_after_the_disk_refused() {
    let (folder, app) = controller("walk-again");
    for rel in ["M/stuck.gguf/inside", "M/a/x.gguf", "N/b/x.gguf"] {
        put(&app, rel, b"m");
    }
    let (from, to) = (app.models_dir().join("N"), folder.path.join("N"));
    let machine = machine_while(&app, move |_| drop(std::fs::rename(&from, &to)));
    let hosts = json!({"gpu": {"checksHostId":true,"agentUrl": machine.address()}});
    let says = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft /home/user/x.gguf"});
    topology(&app, &[("gpu", 1, json!({"MODEL_FILE": "M/stuck.gguf"})), ("box", 2, says)], hosts);
    let said = ask(&app, &["M/stuck.gguf", "M/a/x.gguf"], json!(["gpu:c1"])).unwrap();
    assert_eq!((&said["deleted"], &said["kept"][0]["path"]), (&json!([]), &json!("M/stuck.gguf")), "{said}");
    assert_eq!(
        (&said["kept"][1]["path"], &said["kept"][1]["params"]),
        (&json!("M/a/x.gguf"), &json!({"cells": "box:c2"})),
        "{said}"
    );
}

/// What goes is taken out of the walk: the last file of a name some assembly says is told by it, whatever went before it in the same list, a file, a folder with
/// one of that name in it, or the parts of a split model, which bear their name until the last of them is gone.
#[test]
fn the_last_file_of_a_name_is_kept_whatever_went_before_it_in_the_list() {
    let part = |folder: &str, number: usize| format!("{folder}/x-0000{number}-of-00002.gguf");
    let (one, two, last) = (part("M/a", 1), part("M/a", 2), part("N/b", 1));
    for (name, list, kept) in [
        ("a file", vec!["M/a/x.gguf", "N/b/x.gguf"], Some("N/b/x.gguf")),
        ("a file by another spelling", vec!["M/a/../a/x.gguf", "N/b/x.gguf"], Some("N/b/x.gguf")),
        ("a folder", vec!["C/a/ckpt", "N/b/x.gguf"], Some("N/b/x.gguf")),
        ("a part, and the other stays", vec![&one, &last], None),
        ("both parts", vec![&one, &two, &last], Some(&last)),
    ] {
        let (_folder, app) = controller("last-of-a-name");
        let twin = if name == "a folder" { "C/a/ckpt/x.gguf" } else { "M/a/x.gguf" };
        for rel in [twin, "N/b/x.gguf", "C/a/ckpt/model.safetensors", "C/a/ckpt/config.json", &one, &two, &last] {
            put(&app, rel, b"m");
        }
        let words = "--draft /home/user/x.gguf --more /home/user/x-00001-of-00002.gguf";
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}))], json!({}));
        let said = ask(&app, &list, json!([])).unwrap();
        let left: Vec<&Value> = said["kept"].as_array().unwrap().iter().map(|row| &row["path"]).collect();
        assert_eq!(left, kept.iter().map(|rel| json!(rel)).collect::<Vec<_>>().iter().collect::<Vec<_>>(), "{name}: {said}");
        for rel in list {
            assert_eq!(app.models_dir().join(rel).exists(), kept == Some(rel), "{name}: {rel}");
        }
    }
}

/// A file in the folder of an engine's table is a part of the folder's model (#529), and the list shows only the folder. Asked for by its
/// own path it used to go from under the assembly that names the folder, unasked.
#[test]
fn a_file_of_an_engine_s_table_is_the_assembly_s_that_names_its_folder() {
    let (_folder, app) = controller("table-file");
    let build = "Qwen4-35B-A3B-Strata/strata-engine/compact";
    let named = format!("{build}/Qwen4-35B-A3B-Compact.strata");
    let table = format!("{build}/Qwen4-35B-A3B-PLE-Q4.gguf");
    put(&app, &named, b"build");
    let file = put(&app, &table, b"GGUF");
    topology(&app, &[("box", 1, json!({"RUNNER": "strata", "MODEL_FILE": named}))], json!({}));
    assert_eq!(refused(&app, json!([table])).map(|said| said.0), Some(409));
    assert!(ask(&app, &[&table], json!([])).is_err_and(|error| StaleCopy::is(&error)));
    assert!(file.exists());
    let said = ask(&app, &[&table], json!(["box:c1"])).unwrap();
    assert_eq!((&said["deleted"], &said["cells"]), (&json!([table]), &json!([{"cellId": "c1", "hostId": "box"}])));
}

/// The same for an assembly that names a file of such a folder in its own words alone, and is asked about the file beside it: the folder is one
/// model, and goes whole or not at all. Nothing but the folder of the table ties the two files together.
#[test]
fn a_file_beside_the_one_said_in_words_is_that_assembly_s_in_a_folder_of_a_table() {
    let (_folder, app) = controller("table-file-words");
    let build = "Qwen4-35B-A3B-Strata/strata-engine/compact";
    let named = format!("{build}/Qwen4-35B-A3B-Compact.strata");
    let table = format!("{build}/Qwen4-35B-A3B-PLE-Q4.gguf");
    put(&app, &named, b"build");
    let file = put(&app, &table, b"GGUF");
    let words = json!({"RUNNER": "llama-server", "MODEL_FILE": "N/n.gguf", "EXTRA_ARGS": format!("--draft /mnt/models/{named}")});
    topology(&app, &[("box", 1, words)], json!({}));
    assert_eq!(refused(&app, json!([table])).map(|said| said.0), Some(409));
    assert!(file.exists());
}

/// A folder goes whole, with every file in it: it is the assembly's that names one of them. A checkpoint's folder that also holds the
/// projector of an assembly was listed as nobody's, and went with the projector.
#[test]
fn a_folder_is_the_assembly_s_that_names_a_file_in_it() {
    let (_folder, app) = controller("file-in-folder");
    put(&app, "M/a/BF16/model.safetensors", b"weights");
    let sight = put(&app, "M/a/BF16/sight.gguf", b"s");
    let words = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--mmproj /mnt/models/M/a/BF16/sight.gguf"});
    for config in [json!({"MODEL_FILE": "N/n.gguf", "MMPROJ_FILE": "M/a/BF16/sight.gguf"}), words] {
        topology(&app, &[("box", 1, config.clone())], json!({}));
        let listing = ModelGc::of(&app).list_unused();
        let row = listing["files"].as_array().unwrap().iter().find(|row| row["path"] == "M/a/BF16").cloned().unwrap();
        assert_eq!((&row["kind"], &row["referencedBy"]), (&json!("safetensors"), &json!(["box:c1"])), "{config}");
        assert_eq!(refused(&app, json!(["M/a/BF16"])).map(|said| said.0), Some(409), "{config}");
        assert!(sight.exists());
    }
}

/// The path that was named goes, and nothing else (#762). A link is a path of its own: the file it comes to is another row of the list, named
/// by nobody's question. The door took that file and left the link, dead; so a link to a named model was refused, and the page's list, which
/// names the link's own assemblies, had nobody to say.
#[test]
fn a_link_goes_itself_and_the_file_it_comes_to_stays() {
    let (folder, app) = controller("links");
    let models = app.models_dir();
    let model = put(&app, "R/r.gguf", b"1");
    let secret = folder.path.join("secret.gguf");
    std::fs::write(&secret, b"s").unwrap();
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "R/r.gguf"}))], json!({}));
    for (link, comes_to) in
        [("alias.gguf", Path::new("R/r.gguf")), ("out.gguf", secret.as_path()), ("dead.gguf", Path::new("nowhere.gguf"))]
    {
        std::os::unix::fs::symlink(comes_to, models.join(link)).unwrap();
        let said = ask(&app, &[link], json!([])).unwrap();
        assert_eq!((&said["ok"], &said["deleted"]), (&json!(true), &json!([link])), "{link}: {said}");
        assert!(!models.join(link).is_symlink(), "{link}: it is gone");
        assert!(model.exists() && secret.exists(), "{link}: what it came to is there");
    }
    assert_eq!(saved(&app), ["c1"]);
    // Named by a link of its own, the assembly loses its model with the link.
    std::os::unix::fs::symlink("R/r.gguf", models.join("alias.gguf")).unwrap();
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "alias.gguf"}))], json!({}));
    assert_eq!(refused(&app, json!(["alias.gguf"])).map(|said| said.0), Some(409));
    // A folder's link that leads out of the models folder does not take a path out with it.
    std::os::unix::fs::symlink(&folder.path, models.join("elsewhere")).unwrap();
    assert!(refused(&app, json!(["elsewhere/secret.gguf"])).unwrap().1.contains("escapes"));
    assert!(refused(&app, json!(["../secret.gguf"])).unwrap().1.contains("escapes"));
    assert!(secret.exists() && model.exists());
}

/// What the page's list says of a model is what the deletion would take (#271, #762): one rule, whether a file, a part, a folder or a text
/// names it. A row that named fewer would be refused at every press, the question never saying why.
#[test]
fn every_row_of_the_list_names_the_assemblies_its_deletion_takes() {
    let (_folder, app) = controller("rows");
    for rel in ["M/a/one.gguf", "M/a/big-00001-of-00002.gguf", "M/a/big-00002-of-00002.gguf", "S/a/said.gguf", "M/a/free.gguf"] {
        put(&app, rel, b"m");
    }
    for rel in ["C/a/ckpt/config.json", "C/a/ckpt/model.safetensors", "C/a/ckpt/projector.gguf"] {
        put(&app, rel, b"{}");
    }
    topology(
        &app,
        &[
            ("box", 1, json!({"MODEL_FILE": "M/a/one.gguf"})),
            ("box", 2, json!({"MODEL_FILE": "M/a/big-00001-of-00002.gguf", "MMPROJ_FILE": "M/a/one.gguf"})),
            ("box", 3, json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "serve --model /models/S/a/said.gguf"})),
            ("box", 4, json!({"MODEL_FILE": "M/a/one.gguf", "MMPROJ_FILE": "C/a/ckpt/projector.gguf"})),
        ],
        json!({}),
    );
    let gc = ModelGc::of(&app);
    let found = gc.references();
    let owners = Owners::of(&found);
    let listing = gc.list_unused();
    let mut nobody = Vec::new();
    for row in listing["files"].as_array().unwrap() {
        let rel = Coerce::text(row.get("path"));
        let mut listed: Vec<String> = row["referencedBy"].as_array().unwrap().iter().map(|who| Coerce::text(Some(who))).collect();
        listed.sort();
        assert_eq!(listed, gc.losing(&owners, &rel).into_iter().collect::<Vec<_>>(), "{rel}");
        if listed.is_empty() {
            nobody.push(rel);
        }
    }
    assert_eq!(nobody, ["M/a/free.gguf"], "every other row is named by an assembly, in a field or in its words: {listing}");
}
