//! What the words of a build alone do not say (#768): a file its start reads by a copy elsewhere on the machine. The clean-up offered the table of
//! words of a build whose line names the copy in a home folder.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::super::tests::{controller, put, refused, topology};
use super::super::*;
use crate::common::stale_copy::StaleCopy;
use crate::models::walk::RelPath;

const MODEL: &str = "Loom-7B/weaver/Q4/loom-Q4.gguf";
/// A table that lies beside no model, of a format only the engine ID of its build knows.
const TABLE: &str = "Loom-7B-table/weaver/Q4/Loom-7B-table-Q4.tile";
/// Where the machine keeps its own copy: no folder of this path is the library's.
const COPY: &str = "/home/user/tables/Loom-7B-table-Q4.tile";
/// The other file the same line names, by its path in the library.
const LOOP: &str = "Loom-7B-loop/weaver/default/loop.tile";
/// What nobody names: another quant of the table, a file whose name only holds the table's, another model's table.
const ELSEWHERE: [&str; 3] = [
    "Fern-2B-table/botanist/Q4/Fern-2B-table-Q4.tile",
    "Loom-7B-table/weaver/Q4/old-Loom-7B-table-Q4.tile",
    "Loom-7B-table/weaver/Q8/Loom-7B-table-Q8.tile",
];

/// A controller whose library holds them all, and one build on an engine ID whose line names two files: the table by its copy, the adapter by its path.
fn library(name: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = controller(name);
    for rel in [MODEL, TABLE, LOOP].into_iter().chain(ELSEWHERE) {
        put(&app, rel, b"weights");
    }
    line(&app, &format!("--ngram-table {COPY} --loop-adapter /mnt/models/{LOOP}"));
    topology(&app, &[("box", 1, json!({"RUNNER": "seer", "MODEL_FILE": MODEL}))], json!({}));
    (folder, app)
}

/// The words of the engine ID's line beside its model and its port. Its files end in `.tile`.
fn line(app: &App, words: &str) {
    let launch = json!({"command": format!("serve --model {{model}} --port {{port}} {words}")});
    let row = json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": launch});
    app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]})));
    app.runners.id_formats(vec!["tile".to_string()]);
}

/// The paths of the list somebody needs.
fn needed(app: &App) -> Vec<String> {
    let list = ModelGc::of(app).list_unused();
    let rows = list["files"].as_array().unwrap().iter().filter(|row| row["referencedBy"] != json!([]));
    let mut needed: Vec<String> = rows.map(|row| row["path"].as_str().unwrap().to_string()).collect();
    needed.sort();
    needed
}

/// The line says two files, and the clean-up offers neither: the adapter lies where the line says, and the table is the one file of the name the
/// line says in a home folder. A name that only holds it is another file's.
#[test]
fn a_file_a_line_names_by_its_copy_elsewhere_is_told_by_its_name() {
    let (_folder, app) = library("copy-elsewhere");
    assert_eq!(needed(&app), [LOOP, TABLE, MODEL]);
    assert_eq!(refused(&app, json!([ELSEWHERE[0], TABLE])).map(|said| said.0), Some(409));
    let error = ModelGc::of(&app).delete(&json!({"files": [TABLE], "withCells": []})).unwrap_err();
    assert!(StaleCopy::is(&error) && error.message.contains("box:c1"), "{}", error.message);
    assert!(app.models_dir().join(TABLE).exists() && app.models_dir().join(ELSEWHERE[0]).exists(), "nothing went");
    let name = RelPath::name(TABLE);
    for said in [format!("--ngram-table={COPY}"), format!("--ngram-table \"{COPY}\" -v"), format!("--ngram-table {name}")] {
        line(&app, &said);
        assert_eq!(needed(&app), [TABLE, MODEL], "{said}");
    }
    line(&app, &format!("$TABLES/{name}"));
    assert_eq!(
        needed(&app),
        [TABLE, ELSEWHERE[1], MODEL],
        "nobody says the folder: it may be the library's, with what lies there"
    );
    for alike in
        [format!("{COPY}.old"), format!("{COPY}/part.tile"), COPY.replace("/Loom", "/my-Loom"), COPY.replace("-Q4", "-Q5")]
    {
        line(&app, &format!("--ngram-table {alike}"));
        assert_eq!(needed(&app), [MODEL], "negative: {alike}");
    }
}

/// A machine asks so of its last copy of a file the library has lost, whatever its ending. The words that say the name may hold no path at all.
#[test]
fn a_file_of_any_ending_is_told_by_its_name_in_words_of_no_path() {
    let (_folder, app) = library("copy-ending");
    topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--vocab words.pack --top-k 40"}))], json!({}));
    let found = ModelGc::of(&app).references();
    let who = |name: &str| Owners::of(&found).of_file(&format!("Loom-7B/weaver/Q4/{name}"));
    assert_eq!(who("words.pack"), ["box:c1"]);
    for name in ["my-words.pack", "words.pack.old", "words", "40"] {
        assert_eq!(who(name), Vec::<String>::new(), "negative: {name}");
    }
}

/// Of two files of one name nobody can say which one was copied, and the name holds neither. What is no other file of the library takes nothing from
/// the name: a link to it, what lies in the bin of the deleted.
#[test]
fn a_name_two_files_bear_tells_neither() {
    let (_folder, app) = library("copy-twice");
    let root = app.models_dir();
    std::os::unix::fs::symlink("Q4", root.join("Loom-7B-table/weaver/latest")).unwrap();
    std::fs::create_dir_all(root.join("links")).unwrap();
    std::os::unix::fs::symlink(root.join(TABLE), root.join("links").join(RelPath::name(TABLE))).unwrap();
    put(&app, &format!("#recycle/{TABLE}"), b"deleted once");
    assert!(needed(&app).contains(&TABLE.to_string()), "one file of the name");
    let twin = TABLE.replace("weaver", "other");
    put(&app, &twin, b"weights");
    assert_eq!(needed(&app), [LOOP, MODEL], "the adapter is told by its path all the same");
    let said = ModelGc::of(&app).delete(&json!({"files": [TABLE, twin], "withCells": []})).unwrap();
    assert_eq!(
        (&said["deleted"], &said["ok"]),
        (&json!([TABLE]), &json!(false)),
        "the last one of the name is told by it again: {said}"
    );
    assert_eq!(said["kept"][0]["path"], json!(twin));
    assert!(root.join(twin).exists());
}

/// The rows of the libraries are asked together: a file of the name in any of them is another file, and the same path in two is one.
#[test]
fn a_library_s_file_is_told_by_its_name_among_the_rows_of_them_all() {
    let (_folder, app) = library("copy-libraries");
    std::fs::remove_file(app.models_dir().join(TABLE)).unwrap();
    let twin = TABLE.replace("weaver", "other");
    let by = |paths: [&[&str]; 2]| {
        let rows = |paths: &[&str]| paths.iter().map(|path| json!({"path": path})).collect::<Vec<Value>>();
        let mut libraries: Vec<Value> = paths.iter().map(|paths| json!({"id": "lib", "files": rows(paths)})).collect();
        ModelGc::of(&app).name_libraries(&mut libraries);
        let rows = libraries.iter().flat_map(|library| library["files"].as_array().unwrap());
        rows.map(|row| row["referencedBy"].clone()).collect::<Vec<_>>()
    };
    let who = json!(["box:c1"]);
    assert_eq!(by([&[TABLE, ELSEWHERE[2]], &[]]), [who.clone(), json!([])]);
    assert_eq!(by([&[TABLE], &[TABLE]]), [who.clone(), who.clone()]);
    assert_eq!(by([&[TABLE], &[&twin, LOOP]]), [json!([]), json!([]), who], "negative: two files of the name");
}

/// A file of a library with links in it. `real` lies there; the links are made in it, each with its target.
fn linked(name: &str, real: &[&str], links: &[(&str, &str)]) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = controller(name);
    for rel in real {
        put(&app, rel, b"weights");
    }
    for (link, to) in links {
        let link = app.models_dir().join(link);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(to.replace("{models}", &app.models_dir().to_string_lossy()), link).unwrap();
    }
    (folder, app)
}

const REAL: &str = "birch/maker/Q4/birch.gguf";
const NEAR: &str = "birch/maker/Q8/birch.gguf";

/// A build that names its model through a link reads the file it leads to, and that file is its. However the link is made and wherever the build says it:
/// in its field, in its own words, as a folder.
#[test]
fn a_file_a_build_reads_through_a_link_is_its() {
    for (links, said) in [
        (&[("pine", "birch/maker")][..], "pine/Q4/birch.gguf"),
        (&[("pine/maker", "../birch/maker")], "pine/maker/Q4/birch.gguf"),
        (&[("pine", "{models}/birch/maker")], "pine/Q4/birch.gguf"),
        (&[("pine/one.gguf", "../birch/maker/Q4/birch.gguf")], "pine/one.gguf"),
        (&[("elm", "pine"), ("pine", "birch")], "elm/maker/Q4/birch.gguf"),
        (&[("pine", "oak"), ("oak/more", "../birch/maker")], "pine/more/Q4/birch.gguf"),
        (&[("all", ".")], "all/birch/maker/Q4/birch.gguf"),
    ] {
        let (_folder, app) = linked("read-through-links", &[REAL, NEAR], links);
        for config in [
            json!({"RUNNER": "llama-server", "MODEL_FILE": said}),
            json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--model /mnt/models/{said} --top-k 40")}),
            json!({"RUNNER": "llama-server", "MMPROJ_FILE": format!("~/models/{said}")}),
        ] {
            topology(&app, &[("box", 1, config.clone())], json!({}));
            let needed = needed(&app);
            assert!(needed.contains(&REAL.to_string()), "{links:?}, {config}: {needed:?}");
            assert!(!needed.contains(&NEAR.to_string()), "negative: {links:?}, {config}: {needed:?}");
            assert_eq!(refused(&app, json!([REAL])).map(|said| said.0), Some(409), "{links:?}, {config}");
        }
        assert!(app.models_dir().join(REAL).exists());
    }
}

/// Many links may lead to one file, one inside another too, and each build may say it by another of them.
#[test]
fn a_file_of_many_links_is_told_by_any_of_them() {
    let names: Vec<String> = (0..12).map(|number| format!("shelf-{number:02}")).collect();
    let mut links: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "birch/maker")).collect();
    links.extend([("whole", "."), ("elm", "shelf-11")]);
    let (_folder, app) = linked("links-many", &[REAL, NEAR], &links);
    let last = ["elm", "whole/birch/maker", "whole/elm", "whole/shelf-07"].map(str::to_string);
    for name in names.iter().chain(&last) {
        topology(
            &app,
            &[("box", 1, json!({"RUNNER": "llama-server", "MODEL_FILE": format!("{name}/Q4/birch.gguf")}))],
            json!({}),
        );
        assert_eq!(needed(&app), [REAL], "{name}");
    }
}

/// The models folder may be a link itself, to a disk of its own. A link in it says a place of the library by either path of that folder.
#[test]
fn a_link_says_the_library_by_either_of_its_paths() {
    let (folder, app) = controller("links-root");
    let (root, disk) = (app.models_dir(), folder.path.join("disk"));
    drop(std::fs::remove_dir_all(&root));
    std::fs::create_dir_all(&disk).unwrap();
    std::os::unix::fs::symlink(&disk, &root).unwrap();
    for rel in [REAL, NEAR] {
        put(&app, rel, b"weights");
    }
    for (link, to) in [("pine", &root), ("elm", &disk)] {
        std::os::unix::fs::symlink(to.join("birch/maker"), root.join(link)).unwrap();
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": format!("{link}/Q4/birch.gguf")});
        topology(&app, &[("box", 1, config)], json!({}));
        assert_eq!(needed(&app), [REAL], "{link}");
    }
}

/// A model's folder goes whole: with it goes what a link elsewhere leads to in it, and what a build reads beside its model through a link.
#[test]
fn a_folder_is_lost_with_what_links_lead_to_in_it() {
    let folder = "birch/maker/default";
    let real = ["birch/maker/default/config.json", "birch/maker/default/model.safetensors"];
    let (_folder, app) = linked("links-folder", &real, &[("pine/one.safetensors", "../birch/maker/default/model.safetensors")]);
    put(&app, "pine/config.json", b"{}");
    for (config, needs) in [
        (json!({"RUNNER": "vllm", "MODEL_FILE": "pine"}), true),
        (json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--tokenizer /mnt/models/pine/one.safetensors"}), true),
        (json!({"RUNNER": "vllm", "MODEL_FILE": "oak"}), false),
    ] {
        topology(&app, &[("box", 1, config.clone())], json!({}));
        assert_eq!(needed(&app).contains(&folder.to_string()), needs, "{config}");
    }
}

/// A link is another word for a file, and goes as a link: a build that names the file itself loses nothing with it. One that leads out of the library, or
/// nowhere, or round to itself says nothing of any file here, and is asked no further.
#[test]
fn a_link_says_nothing_of_a_file_it_does_not_lead_to() {
    let links = [
        ("pine.gguf", REAL),
        ("out", "../../elsewhere"),
        ("dead.gguf", "nothing-here.gguf"),
        ("ring", "ring"),
        ("birch/round", "../birch"),
    ];
    let (_folder, app) = linked("links-none", &[REAL, NEAR], &links);
    let config = |rel: &str| topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "MODEL_FILE": rel}))], json!({}));
    config(REAL);
    assert_eq!(needed(&app), [REAL], "the link beside it is nobody's");
    config("birch/round/maker/Q4/birch.gguf");
    assert_eq!(needed(&app), [REAL]);
    config("out/maker/Q4/birch.gguf");
    assert_eq!(needed(&app), Vec::<String>::new());
    ModelGc::of(&app).delete(&json!({"files": ["pine.gguf"]})).unwrap();
    assert!(app.models_dir().join(REAL).exists() && !app.models_dir().join("pine.gguf").exists(), "a link goes as a link");
}

/// A build names one part of a split model through a link, and reads them all: every part is its, as where it names the file itself.
#[test]
fn every_part_of_a_model_read_through_a_link_is_the_build_s() {
    let parts = ["birch/maker/Q4/birch-00001-of-00002.gguf", "birch/maker/Q4/birch-00002-of-00002.gguf"];
    let (_folder, app) = linked("links-parts", &[parts[0], parts[1], REAL], &[("pine", "birch/maker")]);
    for said in ["pine/Q4/birch-00001-of-00002.gguf", "pine/Q4/birch-00002-of-00002.gguf"] {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "MODEL_FILE": said}))], json!({}));
        assert_eq!(needed(&app), parts, "{said}");
    }
}

/// A link may say its place by a path of another machine, `/mnt/models/M/x.gguf`, and this controller keeps the library under a folder of its own (#768): on the
/// machine it leads to the model, here to nothing, and the model was nobody's. It leads to the longest end of its path that lies here.
#[test]
fn a_link_by_a_path_of_another_machine_leads_to_the_end_of_it_that_lies_here() {
    let links = [
        ("pine.gguf", "/mnt/models/birch/maker/Q4/birch.gguf"),
        ("elm", "/mnt/models/birch/maker"),
        ("whole", "/mnt/models/birch"),
        ("fir/Q6", "/srv/disk/fir/Q6"),
        ("rowan/holly.gguf", "/srv/disk/rowan/holly.gguf"),
        ("oak.gguf", "/srv/other/oak-9.gguf"),
        ("ash.gguf", "../../birch/maker/Q4/birch.gguf"),
    ];
    let (_folder, app) = linked("links-machine", &[REAL, NEAR, "Q4/birch.gguf", "maker/near.gguf", "holly.gguf"], &links);
    let needs = |said: &str| {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "MODEL_FILE": said}))], json!({}));
        needed(&app)
    };
    for said in ["pine.gguf", "elm/Q4/birch.gguf", "whole/maker/Q4/birch.gguf"] {
        assert_eq!(needs(said), [REAL], "{said}: and no file at a shorter end of the path");
        assert_eq!(refused(&app, json!([REAL])).map(|said| said.0), Some(409), "{said}");
    }
    assert_eq!(needs("rowan/holly.gguf"), ["holly.gguf"], "a longer end of the path is the link itself");
    for said in ["fir/Q6/birch.gguf", "oak.gguf", "ash.gguf"] {
        assert_eq!(
            needs(said),
            Vec::<String>::new(),
            "negative: {said}: to itself, to no path here, and by the folders from its own place"
        );
    }
}

/// A rename leaves the words of a link as they are (#768). One that says a path from the root leads where it did, wherever it stands itself: it is torn only when
/// that place goes. One that counts the folders above it is torn when their number changes.
#[test]
fn a_link_by_a_path_from_the_root_is_torn_only_with_its_place() {
    let links =
        [("pine/by-root", "/mnt/models/birch/maker"), ("pine/here", "{models}/birch/maker"), ("pine/by-steps", "../birch/maker")];
    let (_folder, app) = linked("links-torn", &[REAL, NEAR], &links);
    let torn = |from: &str, to: &str| {
        let mut torn = ModelGc::of(&app).shelf().torn(from, to);
        torn.sort();
        torn
    };
    assert_eq!(torn("pine", "oak"), Vec::<String>::new(), "each leads where it did");
    assert_eq!(torn("pine", "oak/deep"), ["pine/by-steps"], "one step up more is there now");
    assert_eq!(torn("birch/maker", "birch/keeper"), ["pine/by-root", "pine/by-steps", "pine/here"], "their place goes");
    assert_eq!(torn("birch/maker/Q8", "birch/maker/Q9"), ["pine/by-root/Q8", "pine/by-steps/Q8", "pine/here/Q8"]);
}

/// A folder of the library may be closed to the controller (#768). What lies in it is not known, and that is not nothing: a build that says a file in it by the
/// end of its path may mean that one, and the model's other files went.
#[test]
fn a_folder_the_controller_may_not_read_may_have_what_a_build_says_in_it() {
    use std::os::unix::fs::PermissionsExt;
    let (_folder, app) = controller("closed-folder");
    let folder = "birch/maker/default";
    for file in ["config.json", "model.safetensors", "sight/sight.onnx"] {
        put(&app, &format!("{folder}/{file}"), b"{}");
    }
    let closed = app.models_dir().join(folder).join("sight");
    let may = |mode: u32| std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
    let needs = |words: &str| {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}))], json!({}));
        needed(&app)
    };
    may(0o000);
    let is_closed = std::fs::read_dir(&closed).is_err();
    let said = [needs("--draft $SHELF/default/sight/other.onnx"), needs("--draft $SHELF/default/other/sight.onnx")];
    may(0o755);
    if is_closed {
        assert_eq!(
            said,
            [vec![folder.to_string()], Vec::new()],
            "a file in the closed folder, and one in a folder that is not there"
        );
    }
    assert_eq!(needs("--draft $SHELF/default/sight/other.onnx"), Vec::<String>::new(), "negative: the same folder open");
    assert_eq!(needs("--draft $SHELF/default/sight/sight.onnx"), [folder]);
}

/// A model that is a folder is told by a copy of any file in it, as a model that is a file is by its own (#768): a line said `/home/user/only-here.pack`, the
/// one file of that name lay in a model's folder, and the folder was nobody's. A name two models bear tells neither, nor does one every such folder has.
#[test]
fn a_model_s_folder_is_told_by_a_copy_of_the_one_file_of_a_name() {
    let (kept, twin) = ("birch/maker/default", "hazel/maker/default");
    let (cache, other) = ("hub/models--maker--oak", "hub/models--maker--elm");
    let real = [
        format!("{kept}/config.json"),
        format!("{kept}/model.safetensors"),
        format!("{kept}/only-here.pack"),
        format!("{kept}/more/sight.onnx"),
        format!("{twin}/model.safetensors"),
        format!("{cache}/blobs/0a1b2c"),
        format!("{other}/blobs/3d4e5f"),
    ];
    let of = |folder: &str, name: &str, blob: &str| (format!("{folder}/snapshots/abc/{name}"), format!("../../blobs/{blob}"));
    let links = [of(cache, "words.pack", "0a1b2c"), of(cache, "both.pack", "0a1b2c"), of(other, "both.pack", "3d4e5f")];
    let links: Vec<(&str, &str)> = links.iter().map(|(link, to)| (link.as_str(), to.as_str())).collect();
    let real: Vec<&str> = real.iter().map(String::as_str).collect();
    let (_folder, app) = linked("copy-in-a-folder", &real, &links);
    let needs = |words: &str| {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}))], json!({}));
        needed(&app)
    };
    for (words, folder) in [
        ("--pack /home/user/only-here.pack", kept),
        ("--pack=~/only-here.pack --top-k 40", kept),
        ("--pack only-here.pack", kept),
        ("--sight /home/user/copies/sight.onnx", kept),
        ("--pack /home/user/words.pack", cache),
    ] {
        assert_eq!(needs(words), [folder], "{words}");
        assert_eq!(refused(&app, json!([folder])).map(|said| said.0), Some(409), "{words}");
    }
    for words in [
        "--config /home/user/config.json",
        "--draft /home/user/model.safetensors",
        "--pack /home/user/only-here.pack.old",
        "--pack /home/user/my-only-here.pack",
        "--pack /home/user/0a1b2c",
        "--pack /home/user/both.pack",
    ] {
        assert_eq!(needs(words), Vec::<String>::new(), "negative: {words}");
    }
    std::fs::remove_dir_all(app.models_dir().join(twin)).unwrap();
    assert_eq!(needs("--draft /home/user/model.safetensors"), [kept], "the one file of its name now");
}
