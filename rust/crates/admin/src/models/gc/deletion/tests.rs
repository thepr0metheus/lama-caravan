//! What a deletion takes, what it refuses whole, and what it leaves on the disk with a reason (issues #271 and #762).

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::super::tests::{controller, controller_at, put, refused, topology};
use super::*;
use crate::common::stale_copy::StaleCopy;
use crate::store::topology::Topology;
use crate::tests::{Meanwhile, StandIn};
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

/// A folder nothing may be taken out of, until it is let go.
struct Shut(PathBuf);

impl Shut {
    fn at(folder: &Path) -> Self {
        Self::put(folder, 0o555);
        Self(folder.to_path_buf())
    }

    /// A superuser takes what he likes.
    fn holds(&self) -> bool {
        std::fs::File::create(self.0.join("probe")).is_err()
    }

    fn put(folder: &Path, mode: u32) {
        std::fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(mode)).unwrap();
    }
}

impl Drop for Shut {
    fn drop(&mut self) {
        Self::put(&self.0, 0o755);
    }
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
    let words = json!({"cells": "model (box)", "why": "port 23001 is held by an unrecognized process"});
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
        json!({"box": {"name": "Studio", "checksHostId":true,"agentUrl": "http://127.0.0.1:1"}}),
    );
    let said = ask(&app, &["M/m.gguf"], json!(["box:c1"])).unwrap();
    assert_eq!((&said["ok"], &said["deleted"], &said["cells"]), (&json!(false), &json!([]), &json!([])));
    assert!(said["kept"][0]["error"].as_str().unwrap().contains("box unreachable"), "{said}");
    // A person reads it in the language of the page, with the machine as the board calls it (#787).
    let words = (&said["kept"][0]["key"], &said["kept"][0]["params"]);
    assert_eq!(words, (&json!("gcKeptSilent"), &json!({"cells": "m (Studio)", "hosts": "Studio"})));
    assert!(file.exists());
    assert_eq!(saved(&app), ["c1"]);
}

/// A machine that is silent is asked once, whatever the deletion has to stop on it (#768): it waited forty seconds for each of its assemblies, and past the
/// first the page gave up before the reason came. One that answers, with a refusal of its own or an unusable word, is asked of each of them. A scout of before is
/// asked who it is first (#771), and where that has no answer no stop is sent at all.
#[test]
fn a_silent_machine_is_asked_once_for_all_its_assemblies() {
    let refusal = StandIn::answer("500 Internal Server Error", "", br#"{"error": "no such process"}"#);
    let (stop, who) = ("/api/llama-node/stop?addressed", "/api/pairing");
    for (name, checks, answer, asked) in [
        ("silent", true, Vec::new(), vec![stop]),
        ("refuses", true, refusal, vec![stop; 3]),
        ("unusable", true, StandIn::answer("200 OK", "", b"<html>"), vec![stop; 3]),
        ("silent, a scout of before", false, Vec::new(), vec![who]),
    ] {
        let (_folder, app) = controller("silent-once");
        for rel in ["M/one.gguf", "M/two.gguf"] {
            put(&app, rel, b"m");
        }
        let machine = StandIn::serving_at_once(move |_| answer.clone());
        let one = json!({"MODEL_FILE": "M/one.gguf"});
        let cells = [("box", 1, one.clone()), ("box", 2, one), ("box", 3, json!({"MODEL_FILE": "M/two.gguf"}))];
        topology(&app, &cells, json!({"box": {"checksHostId": checks, "agentUrl": machine.address()}}));
        let said = ask(&app, &["M/one.gguf", "M/two.gguf"], json!(true)).unwrap();
        assert_eq!(machine.targets(), asked, "{name}: {said}");
        assert_eq!(said["deleted"], json!([]), "{name}: {said}");
        let kept: Vec<(&Value, &Value, &Value)> = said["kept"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (&row["key"], &row["params"]["cells"], &row["params"]["hosts"]))
            .collect();
        let silent = name.starts_with("silent");
        let key = json!(if silent { "gcKeptSilent" } else { "gcKeptRunning" });
        let words = [json!("one (box, c1), one (box, c2)"), json!("two (box)")];
        let hosts = if silent { json!("box") } else { Value::Null };
        assert_eq!(kept, [(&key, &words[0], &hosts), (&key, &words[1], &hosts)], "{name}: every file says why it stays");
        assert_eq!(saved(&app), ["c1", "c2", "c3"], "{name}");
    }
}

/// One file, and its assemblies on three machines (#787): the second refuses in words of its own, the last gives no answer. The page says the silence, in the
/// language of its reader, and of the silent one alone: no other machine is called silent. Who asks the API reads both reasons.
#[test]
fn of_the_machines_that_did_not_stop_the_silent_one_is_named() {
    let (_folder, app) = controller("silent-and-refusing");
    let file = put(&app, "M/m.gguf", b"m");
    let (stops, refuses) = (machine(&json!({"ok": true, "pid": 7})), machine(&json!({"ok": false, "error": "no such process"})));
    let mute = StandIn::serving_at_once(|_| Vec::new());
    let names = json!({"MODEL_FILE": "M/m.gguf"});
    let host = |name: &str, url: &str| json!({"name": name, "checksHostId": true, "agentUrl": url});
    topology(
        &app,
        &[("a", 1, names.clone()), ("b", 2, names.clone()), ("c", 3, names)],
        json!({"a": host("One", stops.address()), "b": host("Two", refuses.address()), "c": host("Three", mute.address())}),
    );
    let said = ask(&app, &["M/m.gguf"], json!(true)).unwrap();
    let kept = &said["kept"][0];
    assert_eq!(
        (&kept["key"], &kept["params"]),
        (&json!("gcKeptSilent"), &json!({"cells": "m (Two), m (Three)", "hosts": "Three"}))
    );
    let error = kept["error"].as_str().unwrap();
    assert!(error.starts_with("b:c2, c:c3 did not stop: ") && error.contains("no such process"), "{error}");
    assert!(file.exists());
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
        assert_eq!(said["kept"][0]["params"]["cells"], json!("m (gpu)"), "only the one that did not stop is the reason");
        assert!(file.exists());
        assert_eq!(saved(&app), ["c1", "c2"]);
    }
}

/// An assembly whose words say no more than the end of a path may mean any file of that end (#768): a reader of pictures of one model, deleted, took the record
/// of an assembly of another, whose own reader lay where it was. Nobody here knows which of them it reads, so it is asked of and stopped as before, and the
/// answer says it was; its record goes with the last file its words may mean, and with one they say by the whole path.
#[test]
fn an_assembly_whose_words_may_mean_another_file_keeps_its_record() {
    let (own, others, link) = ("A/a/Q4/sight.gguf", "B/b/Q4/sight.gguf", "C/c/sight.gguf");
    // One of a name at the library's top, a file and a folder, and one in the bin of the deleted.
    let (top, deep, last) = ("top.gguf", "D/d/deep.gguf", "E/e/Q9/last.gguf");
    for (words, field, list, goes) in [
        ("--mmproj sight.gguf", "", vec![others], false),
        ("--mmproj $SHELF/sight.gguf", "", vec![others], false),
        ("--mmproj ../Q4/sight.gguf", "", vec![others], false),
        ("--from ../Q4", "", vec![others], false),
        ("--from ../Q4/*.gguf", "", vec![others], false),
        ("--mmproj sight.gguf", "", vec![link], false),
        // The link leads nowhere by then, and what is hidden is nobody's model.
        ("--mmproj sight.gguf", "", vec![others, own], true),
        ("--mmproj ../b/Q4/sight.gguf", "", vec![others], true),
        ("--mmproj /models/B/b/Q4/sight.gguf", "", vec![others], true),
        ("--mmproj sight.gguf --draft /models/B/b/Q4/sight.gguf", "", vec![others], true),
        ("--mmproj sight.gguf", others, vec![others], true),
        ("--mmproj top.gguf", "", vec![top], false),
        ("--mmproj $SHELF/top.gguf", "", vec![top], false),
        ("--mmproj /models/top.gguf", "", vec![top], true),
        ("--from ../D", "", vec![deep], false),
        ("--from $SHELF/D/*", "", vec![deep], false),
        ("--from /models/D", "", vec![deep], true),
        ("--from D; cd /models", "", vec![deep], false),
        ("--from E; cd /models", "", vec![last], true),
        ("--from ../Q9", "", vec![last], true),
        // A link to it goes with it.
        ("--mmproj ../Q9/last.gguf", "", vec![last], true),
    ] {
        let (_folder, app) = controller("another-of-the-name");
        let more = ["A/a/Q4/model.gguf", "A/a/top.gguf", "A/D/d/deeper.gguf", "E/e/Q8/last.gguf"];
        let hidden = [".bin/Q4/sight.gguf", ".bin/Q9/last.gguf"];
        for rel in [own, others, top, deep, last].into_iter().chain(more).chain(hidden) {
            put(&app, rel, b"m");
        }
        for (at, to) in [(link, "../../A/a/Q4/sight.gguf"), ("L/l/Q9/last.gguf", "../../../E/e/Q9/last.gguf")] {
            let at = put(&app, at, b"m");
            std::fs::remove_file(&at).unwrap();
            std::os::unix::fs::symlink(to, &at).unwrap();
        }
        let machine = machine(&json!({"ok": true, "pid": 7}));
        let config =
            json!({"RUNNER": "llama-server", "MODEL_FILE": "A/a/Q4/model.gguf", "MMPROJ_FILE": field, "EXTRA_ARGS": words});
        topology(&app, &[("box", 1, config)], json!({"box": {"checksHostId": true, "agentUrl": machine.address()}}));
        assert_eq!(refused(&app, json!(list)).map(|said| said.0), Some(409), "{words} {field}: {list:?}: it is asked of");
        let said = ask(&app, &list, json!(["box:c1"])).unwrap();
        assert_eq!((&said["ok"], &said["deleted"]), (&json!(true), &json!(list)), "{words} {field}: {said}");
        let c1 = json!([{"cellId": "c1", "hostId": "box"}]);
        let (cells, stopped) = if goes { (c1, json!([])) } else { (json!([]), c1) };
        assert_eq!((&said["cells"], &said["stopped"]), (&cells, &stopped), "{words} {field}: {list:?}");
        assert_eq!(saved(&app).is_empty(), goes, "{words} {field}: {list:?}");
        // A record that goes asks its machine once more by itself (`CellOps::delete_answered`): the model may have been started since the file went.
        assert_eq!(stops(&machine), 1 + usize::from(goes), "{words} {field}: the deletion stops it once");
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

/// What the disk refused is told by what is left (#768): files that are gone make it a part, whatever they weighed, and what was not there is no refusal.
#[test]
fn a_refusal_of_the_disk_is_told_by_what_is_left_of_the_folder() {
    let held = |files: usize, size: i64| Held { files: (0..files).map(|at| format!("{at}.bin")).collect(), size, closed: 0 };
    let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    for (before, since, went) in [
        (held(3, 900), held(3, 900), None),
        (held(3, 900), held(1, 100), Some(800)),
        (held(3, 900), held(2, 900), Some(0)),
        (held(3, 900), held(2, 950), Some(0)),
        (held(1, 0), held(0, 0), Some(0)),
    ] {
        let said = match Removed::refused(denied(), before.clone(), since.clone()) {
            Removed::InPart { freed, left, .. } => {
                assert_eq!(left, since.files, "{before:?}: what is still there");
                Some(freed)
            }
            Removed::Nothing(_) => None,
            other => panic!("{other:?}"),
        };
        assert_eq!(said, went, "{before:?}, {since:?}");
    }
    let gone = Removed::refused(std::io::ErrorKind::NotFound.into(), held(1, 5), held(0, 0));
    assert!(matches!(gone, Removed::NotThere), "{gone:?}");
    // What stopped reading is not gone (#793). What did not read before either tells no more now than it did.
    for (before, since, in_part) in [(0, 1, false), (1, 1, true), (1, 0, true)] {
        let of = |files, closed| Held { closed, ..held(files, 0) };
        let said = Removed::refused(denied(), of(3, before), of(1, since));
        assert_eq!(matches!(said, Removed::InPart { .. }), in_part, "{before} folders did not read, now {since}: {said:?}");
    }
    let said = |cells: &str| Deletion::in_part(cells.to_string(), &denied()).answer();
    let (taken, free) = (said("day (Studio), night (gpu)"), said(""));
    let words = (&json!("gcKeptInPartOf"), &json!("day (Studio), night (gpu)"));
    assert_eq!((&taken["key"], &taken["params"]["cells"]), words, "{taken}");
    assert_eq!((&free["key"], free["params"].get("cells")), (&json!("gcKeptInPart"), None), "{free}");
}

/// A model's folder the disk let go in part is no whole model any more (#768): its weights were gone, its assembly stayed and would not start, and the answer
/// said the disk's words alone, with nothing freed. One the disk did not touch says those words, for its model is whole. In which order a folder goes is the
/// system's affair, so the answer is held to what is left on the disk, and names it, a hidden file too: no list of a page shows what is no model (issue #772).
#[test]
fn a_folder_that_went_in_part_says_so_and_names_its_assemblies() {
    let mut in_part = 0;
    for (name, taken_by) in ["sub", "a", "more", "z"].into_iter().flat_map(|name| [(name, true), (name, false)]) {
        let (_folder, app) = controller("in-part");
        let folder = app.models_dir().join("C/a/ckpt");
        let weights: Vec<String> = (1..=9).map(|number| format!("C/a/ckpt/model-0000{number}-of-00009.safetensors")).collect();
        let beside =
            ["config.json".to_string(), ".note".to_string(), format!("{name}/inside.json")].map(|rel| format!("C/a/ckpt/{rel}"));
        let mut files: Vec<PathBuf> = weights.iter().chain(&beside).map(|rel| put(&app, rel, b"{}")).collect();
        files.sort();
        let model = if taken_by { "C/a/ckpt" } else { "N/n.gguf" };
        topology(&app, &[("box", 1, json!({"RUNNER": "vllm", "VLLM_MODEL": model}))], json!({}));
        let shut = Shut::at(&folder.join(name));
        if !shut.holds() {
            return;
        }
        let said = ask(&app, &["C/a/ckpt"], if taken_by { json!(["box:c1"]) } else { json!([]) }).unwrap();
        drop(shut);
        let went = files.iter().filter(|file| !file.exists()).count();
        let row = &said["kept"][0];
        assert_eq!((&said["ok"], &said["deleted"], &row["path"]), (&json!(false), &json!([]), &json!("C/a/ckpt")), "{said}");
        let key = if taken_by { "gcKeptInPartOf" } else { "gcKeptInPart" };
        assert_eq!(row.get("key").and_then(Value::as_str), (went > 0).then_some(key), "{name}: {went} are gone: {said}");
        let still = files.iter().filter(|file| file.exists()).filter_map(|file| Walker::relative(file, &folder));
        assert_eq!(row.get("left"), (went > 0).then(|| json!(still.collect::<Vec<_>>())).as_ref(), "{name}: {said}");
        if went > 0 {
            in_part += 1;
            assert!(row["params"]["why"].as_str().unwrap().contains("denied"), "{said}");
            assert_eq!(row["params"].get("cells"), taken_by.then(|| json!("C (box)")).as_ref(), "{said}");
        }
        assert_eq!(saved(&app), ["c1"], "its assembly stays, with its settings");
    }
    assert!(in_part > 0, "one of them went in part");
}

/// A folder the disk takes nothing out of is whole, and says the disk's own words.
#[test]
fn a_folder_the_disk_took_nothing_from_says_the_disk_s_words() {
    let (_folder, app) = controller("took-nothing");
    let files = ["C/a/ckpt/config.json", "C/a/ckpt/model.safetensors"].map(|rel| put(&app, rel, b"{}"));
    topology(&app, &[("box", 1, json!({"RUNNER": "vllm", "VLLM_MODEL": "C/a/ckpt"}))], json!({}));
    let shut = Shut::at(&app.models_dir().join("C/a/ckpt"));
    if !shut.holds() {
        return;
    }
    let said = ask(&app, &["C/a/ckpt"], json!(["box:c1"])).unwrap();
    drop(shut);
    assert_eq!((said["kept"][0].get("key"), said["kept"][0].get("left"), &said["freedGb"]), (None, None, &json!(0.0)), "{said}");
    assert!(files.iter().all(|file| file.exists()), "{said}");
}

/// A folder that does not read any more is not one that went in part (#793): the page said "only a part of it was deleted" of a model that is whole.
#[test]
fn a_folder_that_stopped_reading_is_not_called_gone_in_part() {
    let (_folder, app) = controller("stopped-reading");
    let files = ["C/a/ckpt/config.json", "C/a/ckpt/model.safetensors"].map(|rel| put(&app, rel, b"{}"));
    let model = app.models_dir().join("C/a/ckpt");
    let shut = Shut::at(&model);
    if !shut.holds() {
        return;
    }
    let closing = model.clone();
    let machine = machine_while(&app, move |_| Shut::put(&closing, 0));
    let hosts = json!({"gpu": {"checksHostId": true, "agentUrl": machine.address()}});
    topology(&app, &[("gpu", 1, json!({"RUNNER": "vllm", "VLLM_MODEL": "C/a/ckpt"}))], hosts);
    let said = ask(&app, &["C/a/ckpt"], json!(["gpu:c1"])).unwrap();
    drop(shut);
    let row = &said["kept"][0];
    assert_eq!((row.get("key"), row.get("left"), &said["freedGb"]), (None, None, &json!(0.0)), "the disk's own words: {said}");
    assert!(row["error"].as_str().unwrap().contains("denied") && files.iter().all(|file| file.exists()), "{said}");
    assert_eq!(saved(&app), ["c1"]);
}

/// The disk with the models leaves its place, and what is left there is `mount`: the empty folder it was mounted at, or nothing.
fn unplug(models: &Path, away: &Path, mount: bool) {
    if std::fs::rename(models, away).is_ok() && mount {
        std::fs::create_dir(models).unwrap();
    }
}

/// The disk with the models may go in the very moment an assembly is being stopped (#793). What is "not found" then is whole on its disk: the assembly was
/// deleted, and the file stayed. The disk may be the whole models folder or one folder in it, and it leaves an empty folder in its place, or none.
#[test]
fn a_disk_that_went_away_meanwhile_keeps_the_file_and_its_assembly() {
    let whole = ["M/a/x.gguf", "M/ckpt/config.json", "M/ckpt/model.safetensors"];
    let cases = [("", true), ("", false), ("M", true), ("M/a", true), ("M/ckpt", true)];
    for ((disk, mount), pick) in cases.into_iter().flat_map(|case| [(case, "M/a/x.gguf"), (case, "M/ckpt")]) {
        if disk.starts_with("M/") && !pick.starts_with(disk) {
            continue;
        }
        let (folder, app) = controller("disk-went");
        whole.iter().chain(&["N/other.gguf"]).for_each(|rel| drop(put(&app, rel, b"{}")));
        let (at, away) = (app.models_dir().join(disk), folder.path.join("away"));
        let (from, to) = (at.clone(), away.clone());
        let machine = machine_while(&app, move |_| unplug(&from, &to, mount));
        let hosts = json!({"gpu": {"checksHostId": true, "agentUrl": machine.address()}});
        topology(&app, &[("gpu", 1, json!({"RUNNER": "vllm", "VLLM_MODEL": pick}))], hosts);
        let said = ask(&app, &[pick], json!(["gpu:c1"])).unwrap();
        let row = &said["kept"][0];
        assert_eq!(
            (&said["ok"], &said["deleted"], &said["cells"]),
            (&json!(false), &json!([]), &json!([])),
            "{disk}, {pick}: {said}"
        );
        assert_eq!((&row["key"], row.get("left")), (&json!("gcKeptNoDisk"), None), "{disk}, {pick}: {said}");
        assert_eq!(said["stopped"], json!([{"cellId": "c1", "hostId": "gpu"}]), "its server was stopped, and it stays: {said}");
        assert_eq!(saved(&app), ["c1"], "{disk}, {pick}");
        let held = whole.iter().filter(|rel| disk.is_empty() || rel.starts_with(&format!("{disk}/")));
        let on_it = |rel: &&str| away.join(rel.strip_prefix(disk).unwrap().trim_start_matches('/'));
        assert!(held.map(on_it).all(|file| file.exists()), "{disk}: the model is whole on its disk");
    }
}

/// A disk that was away before the press (#793): its models are asked about from an old picture, and an empty folder stands in its place, or a link to nowhere,
/// or nothing. Nobody is stopped for a file that cannot go, and what lies on another disk goes.
#[test]
fn a_disk_that_was_away_before_the_press_stops_nobody() {
    let picks = ["M/a/x.gguf", "M/ckpt", "N/free.gguf"];
    for (disk, mount, is_away) in
        [("", true, [true; 3]), ("", false, [true; 3]), ("M", true, [true, true, false]), ("M/ckpt", true, [false, true, false])]
    {
        let (folder, app) = controller("disk-away");
        ["M/a/x.gguf", "M/ckpt/model.safetensors", "N/free.gguf"].iter().for_each(|rel| drop(put(&app, rel, b"{}")));
        unplug(&app.models_dir().join(disk), &folder.path.join("away"), mount);
        let machine = machine(&json!({"ok": true}));
        let hosts = json!({"gpu": {"checksHostId": true, "agentUrl": machine.address()}});
        let names = |model: &str| json!({"RUNNER": "vllm", "VLLM_MODEL": model});
        topology(&app, &[("gpu", 1, names("M/a/x.gguf")), ("gpu", 2, names("M/ckpt"))], hosts);
        let said = ask(&app, &picks, json!(["gpu:c1", "gpu:c2"])).unwrap();
        let of =
            |away: bool| picks.iter().zip(is_away).filter(|(_, is)| *is == away).map(|(pick, _)| json!(pick)).collect::<Vec<_>>();
        let kept: Vec<_> = said["kept"].as_array().unwrap().iter().map(|row| (row["path"].clone(), row["key"].clone())).collect();
        let no_disk: Vec<_> = of(true).into_iter().map(|pick| (pick, json!("gcKeptNoDisk"))).collect();
        assert_eq!((kept, &said["deleted"]), (no_disk, &json!(of(false))), "{disk}: {said}");
        let gone = usize::from(!is_away[0]);
        // The deletion stops it, and a record that goes asks its machine once more by itself.
        assert_eq!((stops(&machine), saved(&app).len()), (2 * gone, 2 - gone), "{disk}: {said}");
    }
}

/// Files that lie under a disk, at the place it is mounted at, are not those that were picked (#793): with the disk gone they stood at the same paths, and went.
#[test]
fn what_lies_under_a_disk_that_went_is_not_taken_for_the_picked() {
    for pick in ["M/a/x.gguf", "M/ckpt"] {
        let (folder, app) = controller("under-the-disk");
        let files = ["M/a/x.gguf", "M/ckpt/config.json", "M/ckpt/model.safetensors"];
        files.iter().for_each(|rel| drop(put(&app, rel, b"{}")));
        let (models, away) = (app.models_dir(), folder.path.join("away"));
        let machine = machine_while(&app, move |_| {
            unplug(&models, &away, true);
            for rel in files {
                let under = models.join(rel);
                std::fs::create_dir_all(under.parent().unwrap()).unwrap();
                std::fs::write(under, b"{}").unwrap();
            }
        });
        let hosts = json!({"gpu": {"checksHostId": true, "agentUrl": machine.address()}});
        topology(&app, &[("gpu", 1, json!({"RUNNER": "vllm", "VLLM_MODEL": pick}))], hosts);
        let said = ask(&app, &[pick], json!(["gpu:c1"])).unwrap();
        assert_eq!((&said["deleted"], &said["kept"][0]["key"]), (&json!([]), &json!("gcKeptNoDisk")), "{pick}: {said}");
        assert!(files.iter().all(|rel| app.models_dir().join(rel).exists()), "{pick}: {said}");
        assert_eq!(saved(&app), ["c1"], "{pick}");
    }
}

/// A file another hand took is gone, with its folders too: the disk is in its place, and its assembly goes as it was agreed (#793). So it is while the assembly
/// is being stopped, and where the file was gone before the press and something else lies in its folder.
#[test]
fn a_file_another_hand_took_from_its_disk_takes_its_assembly() {
    for (took, before) in [("M/a/x.gguf", true), ("M/a/x.gguf", false), ("M/a", false), ("M", false)] {
        let (_folder, app) = controller("hand-took");
        ["M/a/x.gguf", "M/a/beside.gguf", "N/other.gguf"].iter().for_each(|rel| drop(put(&app, rel, b"m")));
        let at = app.models_dir().join(took);
        let take = move || drop(if at.is_dir() { std::fs::remove_dir_all(&at) } else { std::fs::remove_file(&at) });
        if before {
            take();
        }
        let machine = machine_while(&app, move |_| take());
        let hosts = json!({"gpu": {"checksHostId": true, "agentUrl": machine.address()}});
        topology(&app, &[("gpu", 1, json!({"MODEL_FILE": "M/a/x.gguf"}))], hosts);
        let said = ask(&app, &["M/a/x.gguf"], json!(["gpu:c1"])).unwrap();
        assert_eq!(
            (&said["ok"], &said["cells"]),
            (&json!(true), &json!([{"cellId": "c1", "hostId": "gpu"}])),
            "{took}, {before}: {said}"
        );
        assert_eq!(saved(&app), Vec::<String>::new(), "{took}, {before}");
    }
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
    assert_eq!((&kept["params"], &said["cells"]), (&json!({"cells": "second (gpu)"}), &json!([])), "its page names it (#772)");
    assert!(!first.exists() && second.exists());
    assert_eq!(saved(&app), ["c9"]);
}

/// So does the controller's own launch config. It is no assembly, and the page was given an English phrase to put among their names (#772).
#[test]
fn a_file_the_controller_s_own_config_came_to_need_is_said_in_words_of_its_own() {
    let (_folder, app) = controller("own-config-meanwhile");
    put(&app, "M/first.gguf", b"1");
    let second = put(&app, "M/second.gguf", b"2");
    let script = app.paths.start_script.clone();
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    let machine = machine_while(&app, move |_| {
        std::fs::write(&script, "# BEGIN LLAMA CONFIG\nMODEL_FILE=\"M/second.gguf\"\n# END LLAMA CONFIG\n").unwrap();
    });
    let hosts = json!({"box": {"checksHostId":true,"agentUrl": machine.address()}});
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/first.gguf"}))], hosts);
    let said = ask(&app, &["M/first.gguf", "M/second.gguf"], json!(["box:c1"])).unwrap();
    let kept = &said["kept"][0];
    assert_eq!((&said["deleted"], &kept["path"]), (&json!(["M/first.gguf"]), &json!("M/second.gguf")), "{said}");
    assert_eq!((&kept["key"], &kept["params"]), (&json!("diskNeededByConfig"), &json!({})), "{said}");
    let error = kept["error"].as_str().unwrap();
    assert!(error.contains("the controller's own launch config") && !error.contains("legacy"), "{error}");
    assert!(second.exists());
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
            (!goes).then_some((&json!("gcKeptNamed"), &json!({"cells": "m (gpu)"})))
        );
    }
}

/// Who names a file is worked out from a copy of the settings, and they are free meanwhile (#772): an assembly saved after the last look at them and
/// before the file goes names it all the same. The file stays, alone or in a list, and the rest of the list goes.
#[test]
fn a_file_named_after_the_last_look_stays() {
    const FILES: [&str; 3] = ["M/first.gguf", "M/second.gguf", "M/third.gguf"];
    for (list, named) in [(&FILES[..1], 0), (&FILES, 0), (&FILES, 1), (&FILES, 2)] {
        let (_folder, app) = controller("named-last");
        let paths: Vec<PathBuf> = list.iter().map(|rel| put(&app, rel, b"m")).collect();
        topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/other.gguf"}))], json!({}));
        let (board, mut look) = (Arc::clone(&app), 0);
        let _hand = Meanwhile::before_a_change(move || {
            look += 1;
            if look <= named {
                return false;
            }
            board.admin.saving(|doc| Topology::of(doc).slots().insert("c9".to_string(), c9(FILES[named])));
            true
        });
        let said = ask(&app, list, json!([])).unwrap();
        let there: Vec<usize> = (0..list.len()).filter(|at| paths[*at].exists()).collect();
        assert_eq!(there, [named], "{list:?}: {said}");
        let kept = &said["kept"][0];
        assert_eq!((&kept["path"], &kept["key"]), (&json!(FILES[named]), &json!("gcKeptNamed")), "{said}");
        let label = ["first (gpu)", "second (gpu)", "third (gpu)"][named];
        assert_eq!((&kept["params"], saved(&app)), (&json!({"cells": label}), vec!["c1".to_string(), "c9".to_string()]));
    }
}

/// Assemblies saved without a pause do not hold a deletion for ever (#772): after ten looks the file stays, and the answer says so.
#[test]
fn assemblies_that_never_stand_still_end_the_deletion() {
    let (_folder, app) = controller("never-still");
    let file = put(&app, "M/m.gguf", b"m");
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/other.gguf"}))], json!({}));
    let looks = Rc::new(std::cell::Cell::new(0));
    let (board, saves) = (Arc::clone(&app), Rc::clone(&looks));
    let hand = Meanwhile::before_a_change(move || {
        saves.set(saves.get() + 1);
        board
            .admin
            .saving(|doc| Topology::of(doc).slots().insert("c9".to_string(), c9(&format!("M/other-{}.gguf", saves.get()))));
        false
    });
    let said = ask(&app, &["M/m.gguf"], json!([])).unwrap();
    drop(hand);
    assert_eq!((&said["ok"], &said["deleted"], file.exists()), (&json!(false), &json!([]), true), "{said}");
    assert!(said["kept"][0]["error"].as_str().unwrap().contains("Try deleting again"), "{said}");
    assert_eq!(said["kept"][0]["key"], "gcBuildsChanging");
    assert_eq!(looks.get(), Looks::MOST);
    assert_eq!(
        ask(&app, &["M/m.gguf"], json!([])).unwrap()["deleted"],
        json!(["M/m.gguf"]),
        "asked again in a quiet moment, it goes"
    );
}

/// A machine reports every few seconds, and its figures name no file: the builds stand, and one look is enough (#772).
#[test]
fn a_report_of_a_machine_costs_a_deletion_no_other_look() {
    let (_folder, app) = controller("reports");
    let file = put(&app, "M/m.gguf", b"m");
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/other.gguf"}))], json!({"box": {"lastSeen": 0}}));
    let looks = Rc::new(std::cell::Cell::new(0));
    let (board, reports) = (Arc::clone(&app), Rc::clone(&looks));
    let hand = Meanwhile::before_a_change(move || {
        reports.set(reports.get() + 1);
        board.admin.saving(|doc| Topology::of(doc).hosts()["box"]["lastSeen"] = json!(reports.get()));
        false
    });
    let said = ask(&app, &["M/m.gguf"], json!([])).unwrap();
    drop(hand);
    assert_eq!((&said["deleted"], file.exists(), looks.get()), (&json!(["M/m.gguf"]), false, 1), "{said}");
}

/// A change to the model a machine reads matters, even where the settings stay the same.
#[test]
fn a_file_a_run_began_reading_after_the_last_look_stays() {
    let (_folder, app) = controller("run-last");
    let file = put(&app, "M/m.gguf", b"m");
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/next.gguf"}))], json!({"box": {}}));
    let board = Arc::clone(&app);
    let _hand = Meanwhile::before_a_change(move || {
        board.admin.saving(|doc| {
            Topology::of(doc).hosts()["box"]["llamaNodes"] = json!([{"port": 1, "running": true, "modelPath": "M/m.gguf"}]);
        });
        true
    });
    let said = ask(&app, &["M/m.gguf"], json!([])).unwrap();
    assert_eq!(said["kept"][0]["key"], "gcKeptNamed", "{said}");
    assert!(file.exists());
}

/// The stop can precede the report of it. Only the old run loses its file, so the saved settings for the next run stay.
#[test]
fn a_stop_for_a_file_only_the_run_names_keeps_the_saved_model() {
    let (_folder, app) = controller("run-only");
    let file = put(&app, "M/m.gguf", b"m");
    let scout = machine(&json!({"ok": true}));
    let hosts = json!({"box": {"checksHostId": true, "agentUrl": scout.address(), "llamaNodes": [{"id": "c1", "running": true, "modelPath": "M/m.gguf"}]}});
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/next.gguf"}))], hosts);
    let said = ask(&app, &["M/m.gguf"], json!(["box:c1"])).unwrap();
    assert_eq!((stops(&scout), file.exists(), saved(&app)), (1, false, vec!["c1".to_string()]), "{said}");
}

/// The last report of a silent machine is older than the deletion of a build it names running: switched off for good, it would hold the file of that model for
/// ever, and no page has the build to stop. A machine that is heard does run it, and the file waits for the stop.
#[test]
fn a_run_of_a_deleted_build_holds_its_file_only_while_its_machine_is_heard() {
    for (last_heard, is_saved, is_held) in
        [(1, false, false), (0, false, false), (1_000, false, true), (1, true, true), (0, true, true), (1_000, true, true)]
    {
        let (_folder, app) = controller_at("deleted-run", 1_000);
        let file = put(&app, "M/m.gguf", b"m");
        let node = json!({"id": "c1", "running": true, "modelPath": "M/m.gguf"});
        topology(
            &app,
            &[("box", 1, json!({"MODEL_FILE": "M/next.gguf"}))],
            json!({"box": {"lastSeen": last_heard, "llamaNodes": [node]}}),
        );
        if !is_saved {
            app.admin.saving(|doc| Topology::of(doc).drop_slot("c1"));
        }
        let said = ask(&app, &["M/m.gguf"], json!([]));
        assert_eq!((said.is_err(), file.exists()), (is_held, is_held), "heard at {last_heard}, saved: {is_saved}: {said:?}");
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
        (&json!("M/a/x.gguf"), &json!({"cells": "cell-c2 (box)"})),
        "{said}"
    );
}

/// A file may leave the disk by another hand while its assembly is being stopped (#768). It is gone all the same: of two files of one name one is left, the other
/// assembly says it by the name, and it stays.
#[test]
fn a_file_gone_by_another_hand_leaves_the_last_of_its_name() {
    for taken in [true, false] {
        let (_folder, app) = controller("gone-meanwhile");
        let (first, last) = (put(&app, "M/a/x.gguf", b"m"), put(&app, "N/b/x.gguf", b"m"));
        let at = first.clone();
        let machine = machine_while(&app, move |_| {
            if taken {
                drop(std::fs::remove_file(&at));
            }
        });
        let says = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft /home/user/x.gguf"});
        let hosts = json!({"gpu": {"checksHostId": true, "agentUrl": machine.address()}});
        topology(&app, &[("gpu", 1, json!({"MODEL_FILE": "M/a/x.gguf"})), ("box", 2, says)], hosts);
        let said = ask(&app, &["M/a/x.gguf", "N/b/x.gguf"], json!(["gpu:c1"])).unwrap();
        let went = if taken { json!([]) } else { json!(["M/a/x.gguf"]) };
        assert_eq!((&said["deleted"], first.exists()), (&went, false), "taken by another hand: {taken}: {said}");
        assert_eq!(said["kept"][0]["key"], json!("gcKeptLast"), "{taken}: {said}");
        assert!(last.exists(), "{taken}: the one file left of the name");
    }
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
        // Nothing was saved meanwhile, and the reason says none was: it is the last of its name.
        let why = said["kept"].get(0).map(|row| json!([row["key"], row["params"]["cells"]]));
        assert_eq!(why, kept.map(|_| json!(["gcKeptLast", "cell-c1 (box)"])), "{name}: {said}");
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

#[test]
fn check_every_pool_choice_before_the_first_file_and_apply_at_the_last_copy() {
    use crate::cloud::data::CloudData;
    use crate::fleet::machine_models::MachineOutputs;
    let (_folder, app) = controller("files-pools");
    let first = put(&app, "M/rose/a.gguf", b"a");
    let second = put(&app, "M/rose/b.gguf", b"b");
    topology(
        &app,
        &[
            ("box", 1, json!({"MODEL_FILE":"M/rose/a.gguf","MODEL_NAME":"rose"})),
            ("box", 2, json!({"MODEL_FILE":"M/rose/b.gguf","MODEL_NAME":"rose"})),
        ],
        json!({}),
    );
    let output = MachineOutputs::output_id("box", "rose");
    let data = json!({"pools":[{"id":"p","steps":[{"id":"r","output":output}]}]});
    crate::tests::put_down(&app.paths.cloud_providers_file, &data);
    let mut request = json!({"files":["M/rose/a.gguf","M/rose/b.gguf"],"withCells":["box:c1","box:c2"],
        "poolChoices":[{"action":"replace","output":output,"target":{"output":"mm:absent"}}]});
    let desk = crate::cloud::replacements::Replacements::of(&app);
    assert_eq!(desk.question(&["c1".into()])["models"], json!([]));
    assert_eq!(desk.question(&["c1".into(), "c2".into()])["models"].as_array().unwrap().len(), 1);
    let gc = ModelGc::of(&app);
    assert_eq!(gc.delete(&request).unwrap_err().status, 409);
    assert!(first.exists() && second.exists());
    assert_eq!(saved(&app), ["c1", "c2"]);
    request["poolChoices"][0]["action"] = json!("remove");
    gc.delete(&request).unwrap();
    assert!(!first.exists() && !second.exists());
    assert_eq!(CloudData::of(&app).load()["pools"][0]["steps"], json!([]));
}

/// A stop for an old run leaves the saved assembly and its output in the pool.
#[test]
fn a_stop_alone_neither_asks_for_nor_accepts_a_pool_choice() {
    use crate::fleet::machine_models::MachineOutputs;
    let (_folder, app) = controller("pool-stop-only");
    let first = put(&app, "M/rose/a.gguf", b"a");
    put(&app, "M/rose/b.gguf", b"b");
    let scout = machine(&json!({"ok": true}));
    let hosts = json!({"box":{"checksHostId":true,"agentUrl":scout.address(),"llamaNodes":[{"id":"c1","running":true,"modelPath":"M/rose/a.gguf"}]}});
    topology(&app, &[("box", 1, json!({"MODEL_FILE":"M/rose/b.gguf","MODEL_NAME":"rose"}))], hosts);
    let output = MachineOutputs::output_id("box", "rose");
    let data = json!({"pools":[{"id":"p","steps":[{"id":"r","output":output}]}]});
    crate::tests::put_down(&app.paths.cloud_providers_file, &data);
    let desk = Replacements::of(&app);
    let preview = |file: &str| desk.preview(&json!({"cellIds":["c1"],"files":[file]})).unwrap();
    assert_eq!(preview("M/rose/b.gguf")["models"].as_array().unwrap().len(), 1);
    assert_eq!(preview("M/rose/a.gguf")["models"], json!([]));
    let request = json!({"files":["M/rose/a.gguf"],"withCells":["box:c1"],"poolChoices":[{"action":"remove","output":output}]});
    assert_eq!(ModelGc::of(&app).delete(&request).unwrap_err().status, 409);
    assert_eq!(ask(&app, &["M/rose/a.gguf"], json!([])).unwrap_err().status, 409);
    assert!(first.exists());
    assert_eq!(stops(&scout), 0);
    ask(&app, &["M/rose/a.gguf"], json!(["box:c1"])).unwrap();
    assert_eq!((stops(&scout), first.exists(), saved(&app)), (1, false, vec!["c1".to_string()]));
}
