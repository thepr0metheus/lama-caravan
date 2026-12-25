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
    for said in [
        format!("--ngram-table={COPY}"),
        format!("--ngram-table \"{COPY}\" -v"),
        format!("$TABLES/{name}"),
        format!("--ngram-table {name}"),
    ] {
        line(&app, &said);
        assert_eq!(needed(&app), [TABLE, MODEL], "{said}");
    }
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
        let (_folder, app) = linked("links", &[REAL, NEAR], links);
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
