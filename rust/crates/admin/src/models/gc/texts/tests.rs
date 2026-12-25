//! A file a build names in a text, and not in a field that holds a path of the library (#758). The clean-up read the fields alone, and offered
//! to delete the file under the build that reads it.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::super::tests::{controller, controller_at, put, refused, topology};
use super::*;
use crate::domain::runner::MODELS_ROOT;
use crate::store::topology::Topology;

/// A model's reader of pictures, as most makers name one.
const SIGHT: &str = "Talk-2B-GGUF/maker/default/mmproj-F16.gguf";
/// Another model's, of the same name.
const OTHER: &str = "Other-9B-GGUF/maker/default/mmproj-F16.gguf";
/// A path with spaces in it.
const SPACED: &str = "Small Talk/maker/default/see me.gguf";
/// A model in two parts.
const HALVES: [&str; 2] =
    ["Talk-2B-GGUF/maker/Q4_K_M/talk-00001-of-00002.gguf", "Talk-2B-GGUF/maker/Q4_K_M/talk-00002-of-00002.gguf"];
/// A model that is a folder.
const FOLDER: &str = "Talk-2B/maker/default";

/// A controller whose models folder holds them all.
fn library(name: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = controller(name);
    for rel in [SIGHT, OTHER, SPACED, HALVES[0], HALVES[1]] {
        put(&app, rel, b"weights");
    }
    put(&app, &format!("{FOLDER}/config.json"), br#"{"architectures": ["TalkForCausalLM"]}"#);
    put(&app, &format!("{FOLDER}/model.safetensors"), b"weights");
    (folder, app)
}

/// What the clean-up does not offer: the paths it says a build needs.
fn needed(app: &App) -> Vec<String> {
    let said = ModelGc::of(app).list_unused();
    let rows = said["files"].as_array().unwrap();
    let mut held: Vec<String> =
        rows.iter().filter(|row| row["referenced"] == true).map(|row| row["path"].as_str().unwrap().to_string()).collect();
    for row in rows {
        let named = !row["referencedBy"].as_array().unwrap().is_empty();
        assert_eq!(row["referenced"], named, "what is needed says who needs it: {row}");
    }
    held.sort();
    held
}

/// What one build of `config` on a machine nobody heard of needs.
fn needed_by(app: &App, config: Value) -> Vec<String> {
    topology(app, &[("box", 1, config)], json!({}));
    needed(app)
}

/// Own words name their file however they write its path: from the root of the machine, whatever folder it reads the library under, after a
/// space or a `=`, in quotes, on the fast disk, from the library's root, in a list. A part of a split model names every part.
#[test]
fn own_words_name_their_file_however_they_write_its_path() {
    let (_folder, app) = library("texts-own-words");
    for (words, want) in [
        (format!("--mmproj /mnt/models/{SIGHT}"), &[SIGHT][..]),
        (format!("--mmproj /mnt/models/{SIGHT} --top-k 40"), &[SIGHT]),
        (format!("--mmproj=/mnt/models/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj \"/mnt/models/{SIGHT}\""), &[SIGHT]),
        (format!("--mmproj='/mnt/models/{SIGHT}'"), &[SIGHT]),
        (format!("--mmproj \"/mnt/my models/{SPACED}\""), &[SPACED]),
        (format!("--mmproj /mnt/models/{}", SPACED.replace(' ', "\\ ")), &[SPACED]),
        (format!("--mmproj {SIGHT}"), &[SIGHT]),
        (format!("--mmproj=./{SIGHT}"), &[SIGHT]),
        (format!("--mmproj /{SIGHT}"), &[SIGHT]),
        (format!("--mmproj /home/user/llama-model-cache/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj ~/llama-model-cache/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj $HOME/llama-model-cache/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj {MODELS_ROOT}/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj /mnt//models/./{}", SIGHT.replace("/maker/", "/./maker//")), &[SIGHT]),
        (format!("--mmproj {}", SIGHT.replace("/maker/", "/./maker//")), &[SIGHT]),
        (format!("--mmproj /mnt/models/{SIGHT} --lora /mnt/models/{OTHER}"), &[OTHER, SIGHT]),
        (format!("--lora-scaled /mnt/models/{SIGHT}:0.5,/mnt/models/{OTHER}:1"), &[OTHER, SIGHT]),
        (format!("--model-draft /mnt/models/{}", HALVES[0]), &HALVES),
        (format!("--model-draft /mnt/models/{}", HALVES[1]), &HALVES),
        (format!("--mmproj '/mnt/models/{SIGHT}"), &[SIGHT]),
        (format!("--tokenizer {FOLDER}"), &[FOLDER]),
        (format!("--tokenizer /mnt/models/{FOLDER}"), &[FOLDER]),
        (format!("--tokenizer /mnt/models/{FOLDER}/"), &[FOLDER]),
        (format!("--tokenizer /mnt/models/{FOLDER}/tokenizer.json"), &[FOLDER]),
    ] {
        assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), want, "{words}");
    }
}

/// A build whose field names one file and whose own words name another needs both: its server reads the one its words say last, and the
/// words may go tomorrow. One file named twice is named by one build once.
#[test]
fn a_file_of_the_field_is_kept_beside_another_of_the_own_words() {
    let (_folder, app) = library("texts-both");
    let both = |words: &str| {
        let config = json!({"RUNNER": "llama-server", "MMPROJ_FILE": SIGHT, "OFFLOAD_MMPROJ": "1", "EXTRA_ARGS": words});
        needed_by(&app, config)
    };
    assert_eq!(both(&format!("--mmproj /mnt/models/{OTHER}")), [OTHER, SIGHT]);
    assert_eq!(both("--no-mmproj-offload"), [SIGHT], "a word of its place names no other file");
    assert_eq!(both(&format!("--mmproj /mnt/models/{SIGHT}")), [SIGHT]);
    let found = ModelGc::of(&app).references();
    assert_eq!(Owners::of(&found).of_file(SIGHT), [format!("box:{}", CellId::of_port(1))]);
}

/// A path is told by whole folders from its end: one that is another file of the machine holds nothing, however much of it is alike, and
/// a name that is no path holds nothing.
#[test]
fn a_path_that_only_looks_like_the_library_s_holds_nothing() {
    let (_folder, app) = library("texts-alike");
    for words in [
        "--mmproj /mnt/models/Talk-2B-GGUF/maker/defaults/mmproj-F16.gguf",
        "--mmproj /mnt/models/Big-Talk-2B-GGUF/maker/default/mmproj-F16.gguf",
        "--mmproj /mnt/models/Talk-2B-GGUF/maker/default/mmproj-F16.gguf.old",
        "--mmproj /mnt/models/Talk-2B-GGUF/maker/default/x-mmproj-F16.gguf",
        "--mmproj /home/user/maker/default/mmproj-F16.gguf",
        "--mmproj /home/user/mmproj-F16.gguf",
        "--model-draft /mnt/models/Talk-2B-GGUF/maker/Q4_K_M/talk-00001-of-00003.gguf",
        "--chat-template-file /mnt/models/Talk-2B-GGUF/maker/default/template.jinja",
        "--alias Talk-2B-GGUF",
        "--hf-repo maker/Talk-2B-GGUF --alias maker/Talk-2B",
        "-hf maker/Talk-2B-GGUF:Q4_K_M --rope-scaling default",
        "--jinja --top-k 40 --tensor-split 1,2,3",
        "",
    ] {
        assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), Vec::<String>::new(), "{words}");
    }
}

/// A text that leaves the place of its file open holds every file it may be: one named without its folder, for the process works in a folder
/// nobody says; one in a folder a variable or a pattern stands for; one whose whole path another's ends with, for where the library begins in
/// a path is not known either. A file too many is kept, one too few is a live one deleted.
#[test]
fn a_text_that_leaves_the_place_open_holds_every_file_it_may_be() {
    let (_folder, app) = library("texts-open");
    for (words, want) in [
        ("--mmproj mmproj-F16.gguf", &[OTHER, SIGHT][..]),
        ("--mmproj ./mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj default/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj $SIGHT_DIR/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj /mnt/models/Talk-2B-GGUF/maker/Q4_K_M/../default/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj $MODELS/Talk-2B-GGUF/maker/$KIND/mmproj-F16.gguf", &[OTHER, HALVES[0], HALVES[1], SIGHT]),
        ("--mmproj /mnt/models/Talk-2B-GGUF/maker/default/mmproj-*.gguf", &[SIGHT]),
        ("--models-dir /mnt/models/Talk-2B-GGUF", &[HALVES[0], HALVES[1], SIGHT]),
    ] {
        assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), want, "{words}");
    }
    let shallow = "maker/default/mmproj-F16.gguf";
    put(&app, shallow, b"weights");
    let words = format!("--mmproj /mnt/models/{SIGHT}");
    assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), [SIGHT, shallow]);
}

/// Every mark that parts one word of a text from the next parts a path from its neighbours: the space, a flag's `=`, those of a list, the
/// shell's own. Any other letter is a part of the name.
#[test]
fn a_path_is_parted_from_its_neighbours_by_a_mark_and_by_no_other_letter() {
    let (_folder, app) = library("texts-marks");
    let between =
        |mark: char| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--x{mark}{SIGHT}{mark}y")}));
    for mark in " \t\n=,;:|&(<>".chars() {
        assert_eq!(between(mark), [SIGHT], "{mark:?}");
    }
    for mark in "){}`".chars() {
        assert_eq!(between(mark), [OTHER, SIGHT], "{mark:?}: what the shell may put before a folder's name leaves the name open");
    }
    for letter in "-_+@%#~.".chars() {
        assert_eq!(between(letter), Vec::<String>::new(), "negative: {letter:?}");
    }
}

/// A folder the shell fills in may be any folder: a variable, a command, a pattern, `.` and `..`. A folder said by its name is that one.
#[test]
fn a_folder_the_shell_fills_in_may_be_any() {
    let (_folder, app) = library("texts-filled");
    let within = |folder: &str| {
        needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{folder}/mmproj-F16.gguf")}))
    };
    for folder in ["$KIND", "${KIND}", "`kind`", "$(cat kind)", "k*", "kin?", "[kq]ind", "{kind,quant}", "kind/..", "../."] {
        assert_eq!(within(folder), [OTHER, SIGHT], "{folder}");
    }
    assert_eq!(within("kind"), Vec::<String>::new(), "negative: a folder of that name, and no such file is the library's");
}

/// A model's folder said to its end is all that lies in it, under whatever root. A name with no root before it is a repository's or a word.
#[test]
fn a_folder_said_to_its_end_names_all_that_lies_in_it() {
    let (_folder, app) = library("texts-roots");
    let told = |words: &str| {
        needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--models-dir {words} --top-k 40")}))
    };
    for root in ["/", "/mnt/models/", "~/models/", "$LIB/", "${LIB}/models/"] {
        for end in ["", "/", "/.", "/*", "/$KIND"] {
            assert_eq!(told(&format!("{root}Talk-2B-GGUF{end}")), [HALVES[0], HALVES[1], SIGHT], "{root}…{end}");
        }
    }
    assert_eq!(told("Talk-2B-GGUF/maker"), [HALVES[0], HALVES[1], SIGHT], "a path from the library's root");
    for (up, want) in [
        ("/mnt/models/Talk-2B-GGUF/maker/..", &[HALVES[0], HALVES[1], SIGHT][..]),
        ("/mnt/models/Talk-2B-GGUF/maker/Q4_K_M/../..", &[HALVES[0], HALVES[1], SIGHT]),
        ("/mnt/models/Talk-2B-GGUF/other/../maker/default/", &[SIGHT, FOLDER]),
        ("Talk-2B-GGUF/other/../maker/default", &[SIGHT, FOLDER]),
        ("~/models/Talk-2B-GGUF/a/b/../../maker/Q4_K_M/$KIND", &HALVES),
        ("\"/mnt/my models/Small Talk/old one/../maker\"", &[SPACED]),
        ("/mnt/models/Small\\ Talk/maker/..", &[SPACED]),
        ("/mnt/models/Talk-2B/other/../maker/default", &[FOLDER]),
        ("own/../words --dir /mnt/models/Talk-2B-GGUF/maker/..", &[HALVES[0], HALVES[1], SIGHT]),
        ("/mnt/models/Talk-2B-GGUF/other/../maker --log ../../own/x", &[HALVES[0], HALVES[1], SIGHT]),
    ] {
        assert_eq!(told(up), want, "a step up on the way (#763), and a folder behind it is known by its end too: {up}");
    }
    let last = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--models-dir /mnt/models/Talk-2B-GGUF/"});
    assert_eq!(needed_by(&app, last), [HALVES[0], HALVES[1], SIGHT], "the last word of the text");
    for alike in
        ["/mnt/models/Big-Talk-2B-GGUF", "/mnt/models/Talk-2B-GGUF-old", "/mnt/models/Talk-2B-GGUF/other", "maker/Talk-2B-GGUF"]
            .into_iter()
            .chain(["/mnt/models/Talk-2B-GGUF/..x", "/mnt/models/Talk-2B-GGUF/x..", "/mnt/models/Talk-2B-GGUF/../other"])
    {
        assert_eq!(told(alike), Vec::<String>::new(), "negative: {alike}");
    }
}

/// Every step up taken is one more copy of the text, and a saved text is read at every look at the library: one of nothing but steps is not to fill the
/// memory. So a text of more steps than that is not read, and what it names is not known: its build needs every file (#763).
#[test]
fn a_text_of_more_steps_up_than_are_taken_names_every_file() {
    let (_folder, app) = library("texts-steps");
    let deep =
        |steps: usize| format!("--models-dir /mnt/models/Talk-2B-GGUF{}{}/maker/Q4_K_M", "/x".repeat(steps), "/..".repeat(steps));
    let reads = |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}));
    assert_eq!(reads(&deep(256)), HALVES, "read to its end");
    let mut every = vec![SIGHT, OTHER, SPACED, HALVES[0], HALVES[1], FOLDER];
    every.sort_unstable();
    assert_eq!(reads(&deep(257)), every);
    let words = deep(5000);
    let texts = BuildTexts::of(["--top-k 40 --log /a", words.as_str()], app.runners.weight_formats()).unwrap();
    assert!(texts.said.len() < words.len() * 2, "{} bytes are kept of a text of {}", texts.said.len(), words.len());
    assert!(
        texts.name(OTHER) && texts.name("engines/llama-server/b9999"),
        "a rename and the removal of an engine ask the same texts"
    );
}

/// A build that is a command names its files in the command, in its variables, and by the folder it works in.
#[test]
fn a_command_its_variables_and_its_folder_name_files_too() {
    let (_folder, app) = library("texts-command");
    let command = |fields: Value| {
        let mut config = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "bash ~/serve.sh $PORT"});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        needed_by(&app, config)
    };
    assert_eq!(command(json!({"COMMAND": format!("./serve --port $PORT -m /mnt/models/{SIGHT}")})), [SIGHT]);
    assert_eq!(command(json!({"COMMAND": format!("bash -c \"./serve -m '/mnt/models/{SPACED}'; true\"")})), [SPACED]);
    assert_eq!(command(json!({"COMMAND": format!("cd /mnt/models/{FOLDER}; python3 -m serve .")})), [FOLDER]);
    assert_eq!(command(json!({"COMMAND": format!("(serve /mnt/models/{SIGHT})|tee log")})), [SIGHT]);
    assert_eq!(command(json!({"ENV": format!("A=1\nLLAMA_ARG_MMPROJ=/mnt/models/{SPACED}")})), [SPACED], "a value is one word");
    assert_eq!(command(json!({"WORKDIR": format!("/mnt/models/{FOLDER}")})), [FOLDER]);
    assert_eq!(command(json!({})), Vec::<String>::new(), "negative: a script of the home folder names no model");
}

/// The value of an alias is a path as it is typed: the one of a kind «File», and any other. A value with a place keeps its word beside it.
#[test]
fn the_value_of_an_alias_names_its_file() {
    let (_folder, app) = library("texts-values");
    for (value, want) in [
        (json!(SIGHT), &[SIGHT][..]),
        (json!(format!("/mnt/models/{SPACED}")), &[SPACED]),
        (json!({"place": "card", "card": 0, "value": SIGHT}), &[SIGHT]),
        (json!({"place": "ram", "value": HALVES[0]}), &HALVES),
        (json!("Talk-2B-GGUF"), &[]),
        (json!(true), &[]),
        (json!({"place": "ram"}), &[]),
    ] {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server"}))], json!({}));
        app.admin.saving(|doc| doc["topology"]["serverSlots"]["c1"]["values"] = json!({"A1": value}));
        assert_eq!(needed(&app), want, "{value}");
    }
}

/// A field that says the path from the root of its machine, or from a home folder there, names the file as well: the page writes the path
/// from the library's root, an agent or a person may write the other, and the scout takes it.
#[test]
fn a_field_that_says_the_machine_s_own_root_names_its_file() {
    let (_folder, app) = library("texts-fields");
    let sight = format!("/mnt/models/{SIGHT}");
    assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "MMPROJ_FILE": sight})), [SIGHT]);
    assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "MMPROJ_FILE": format!("~/models/{SIGHT}")})), [SIGHT]);
    assert_eq!(needed_by(&app, json!({"RUNNER": "vllm", "VLLM_MODEL": format!("/mnt/models/{FOLDER}")})), [FOLDER]);
    for (none, why) in [
        (json!({"RUNNER": "transcribe", "MODEL_FILE": "", "MMPROJ_FILE": sight}), "a field its engine never reads"),
        (json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/Talk-2B"}), "the name of a repository"),
        (
            json!({"RUNNER": "llama-server", "MMPROJ_FILE": "mmproj-F16.gguf"}),
            "a field says the path from the library's root: no other",
        ),
    ] {
        assert_eq!(needed_by(&app, none), Vec::<String>::new(), "negative: {why}");
    }
}

/// The words of an alias's command, and the line of an engine ID, are the start's as much as the build's own: a build that gives the alias a
/// value, and one kept on the engine ID, need the files they name. An alias and an engine ID no build uses hold nothing.
#[test]
fn the_words_of_an_alias_and_the_line_of_an_engine_id_name_files_too() {
    let (_folder, app) = library("texts-lines");
    let sight = format!("/mnt/models/{SIGHT}");
    let line = format!("{{home}}/serve --port {{port}} --model {{model}} --sight /mnt/models/{OTHER}");
    app.admin.saving(|doc| {
        doc.insert("paramEntries".to_string(), json!({"A1": {"commands": {"E1": {"words": ["--mmproj", sight]}}}}));
        let row = json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": {"command": line}});
        doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]}));
    });
    let build = |fields: Value| {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server"}))], json!({}));
        app.admin.saving(|doc| {
            let slot = doc["topology"]["serverSlots"]["c1"].as_object_mut().unwrap();
            slot.extend(fields.as_object().unwrap().clone());
        });
        needed(&app)
    };
    assert_eq!(build(json!({})), Vec::<String>::new(), "negative: no build uses either");
    assert_eq!(build(json!({"values": {"A1": true}})), [SIGHT]);
    assert_eq!(build(json!({"engineId": "E1"})), [OTHER]);
}

/// The controller's own launch config has words of its own too, and is no build to delete with the file.
#[test]
fn the_own_words_of_the_controllers_own_config_name_their_file() {
    let (_folder, app) = library("texts-legacy");
    std::fs::create_dir_all(app.paths.start_script.parent().unwrap()).unwrap();
    let block = format!("# BEGIN LLAMA CONFIG\nEXTRA_ARGS=\"--mmproj /mnt/models/{SIGHT}\"\n# END LLAMA CONFIG\n");
    std::fs::write(&app.paths.start_script, block).unwrap();
    assert_eq!(needed(&app), [SIGHT]);
    assert_eq!(Owners::of(&ModelGc::of(&app).references()).of_file(SIGHT), ["legacy"]);
}

/// A move and a rename wait for no running build, whichever way it names its file: one that names it in its own words reads it as well.
#[test]
fn a_running_build_holds_the_file_of_its_own_words() {
    let (_folder, app) = controller_at("texts-running", 100_000);
    for rel in [SIGHT, OTHER] {
        put(&app, rel, b"weights");
    }
    let words = |rel: &str| json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{rel}")});
    let reports = json!([{"port": 1, "running": true}, {"port": 2, "running": false}]);
    topology(
        &app,
        &[("box", 1, words(SIGHT)), ("box", 2, words(OTHER))],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": reports}}),
    );
    let gc = ModelGc::of(&app);
    assert_eq!(gc.holders(&[SIGHT.to_string(), OTHER.to_string()]), ["box:c1"], "the other one does not run");
    let list = gc.list_unused();
    let said: Vec<_> =
        list["files"].as_array().unwrap().iter().map(|row| (&row["path"], &row["referencedBy"], &row["readBy"])).collect();
    let (one, two, none) = (json!(["box:c1"]), json!(["box:c2"]), json!([]));
    assert_eq!(said, [(&json!(OTHER), &two, &none), (&json!(SIGHT), &one, &one)], "the list says who reads each");
    assert_eq!(gc.holders_in(SIGHT), ["box:c1"]);
    assert_eq!(gc.holders_in("Talk-2B-GGUF/maker/default"), ["box:c1"], "the folder it lies in");
    assert_eq!(gc.holders_in("Talk-2B-GGUF/maker/Q4_K_M"), Vec::<String>::new(), "negative: the folder beside it");
    assert_eq!(gc.holders_in("Other-9B-GGUF/maker/default"), Vec::<String>::new(), "negative: of the build that does not run");
}

/// The file goes with the build that names it in its own words, as with one that names it in a field: the deletion names the build, stops
/// without a word for it, and once the build is gone the file is offered again. The build of a machine that does not answer counts too.
#[test]
fn a_file_of_the_own_words_goes_with_its_build() {
    let (_folder, app) = library("texts-delete");
    let id = CellId::of_port(1);
    let words = json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{SIGHT}")});
    topology(&app, &[("box", 1, words)], json!({"box": {"lastSeen": 1}}));
    assert_eq!(refused(&app, json!([SIGHT])).map(|said| said.0), Some(409));
    let found = ModelGc::of(&app).references();
    assert_eq!(Owners::of(&found).of_file(SIGHT), [format!("box:{id}")]);
    assert_eq!(Owners::of(&found).of_file(OTHER), Vec::<String>::new());
    let mut libraries = vec![json!({"id": "lib-a", "files": [{"path": SIGHT}, {"path": OTHER}]})];
    ModelGc::of(&app).name_libraries(&mut libraries);
    let said: Vec<&Value> = libraries[0]["files"].as_array().unwrap().iter().map(|row| &row["referencedBy"]).collect();
    assert_eq!(said, [&json!([format!("box:{id}")]), &json!([])], "a library's file says who needs it, as this disk's does");
    app.admin.saving(|doc| Topology::of(doc).slots().clear());
    assert_eq!(needed(&app), Vec::<String>::new(), "the build is gone: nobody needs it");
    topology(
        &app,
        &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{SIGHT}")}))],
        json!({}),
    );
    let said = ModelGc::of(&app).delete(&json!({"files": [SIGHT], "withCells": true})).unwrap();
    assert_eq!((&said["deleted"], &said["cells"]), (&json!([SIGHT]), &json!([{"cellId": id, "hostId": "box"}])));
    assert!(!app.models_dir().join(SIGHT).exists());
}
