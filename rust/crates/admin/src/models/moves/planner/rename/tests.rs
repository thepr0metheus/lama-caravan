//! A rename planned through the real listing of real folders, by the word it refuses with (issue #216): one path, inside its model's folder,
//! to a place nothing takes, that no other move, download, running cell or other store has a hand in.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::*;
use crate::models::moves::tests::{LIBRARY, Rig, blob};

/// A rig whose library holds a split model and two siblings in one model's folder and a hub's cache, and whose models disk holds another
/// model with a file beside it that is no model, and a link.
fn rig(name: &str) -> Rig {
    let rig = Rig::new(name);
    rig.put_library("M/a/UD-IQ4_XS/x-00001-of-00002.gguf", &blob(8, 1));
    rig.put_library("M/a/UD-IQ4_XS/x-00002-of-00002.gguf", &blob(9, 2));
    rig.put_library("M/a/IQ4_XS/y.gguf", &blob(7, 3));
    rig.put_library("M/a/Q4_K_M-extra/z.gguf", &blob(6, 4));
    rig.put_library("whisper/models--openai--w/blobs/one", &blob(5, 5));
    rig.put_local("L/a/Q8_0/q.gguf", &blob(4, 6));
    rig.put_local("L/a/Q8_0/notes.txt", b"not a model");
    rig.put_local("L/a/target.bin", &blob(3, 7));
    std::os::unix::fs::symlink("target.bin", rig.local.join("L/a/l.gguf")).unwrap();
    assert!(StoreRegistry::of(&rig.app).add(&rig.lib.to_string_lossy(), "", false).is_ok());
    rig
}

fn plan(rig: &Rig, paths: &[&str], store: &str, to: &str, busy: &[&str]) -> Result<MoveJob, MoveRefused> {
    let paths: Vec<Value> = paths.iter().map(|path| json!(path)).collect();
    let busy: BTreeSet<String> = busy.iter().map(|path| (*path).to_string()).collect();
    MovePlanner::of(&rig.app).plan(&paths, store, &busy, Some(store), Some(to))
}

fn refusal(rig: &Rig, paths: &[&str], store: &str, to: &str, busy: &[&str]) -> String {
    plan(rig, paths, store, to, busy).err().map_or_else(|| "planned".to_string(), |refused| refused.code)
}

/// The negative self-check of the issue: a move inside one library that is refused goes red here.
#[test]
fn a_folder_renamed_inside_a_library_is_planned_with_its_weight_and_holds_both_of_its_paths() {
    let rig = rig("rename-folder");
    let job = plan(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]).map_err(|refused| refused.code).unwrap();
    assert_eq!(job.source, job.target, "one store at both ends");
    assert_eq!(job.source, json!({"id": LIBRARY, "name": "NAS", "root": rig.lib.to_string_lossy(), "kind": "library"}));
    let item = &job.items[0];
    assert_eq!(
        (item.key.as_str(), item.to.as_str(), item.folder.as_str(), item.size, item.files.len()),
        ("M/a/UD-IQ4_XS", "M/a/UD-IQ4_XS-3", "M/a/UD-IQ4_XS", 17, 0),
        "a folder whole, weighed by the listing: both parts"
    );
    assert_eq!(job.paths(), ["M/a/UD-IQ4_XS", "M/a/UD-IQ4_XS-3"], "where it is and where it goes, both held");
    assert_eq!(rig.library_files().len(), 5, "a plan changes nothing on the disk");
}

#[test]
fn a_file_renamed_on_the_models_disk_is_one_file_held_by_its_path() {
    let rig = rig("rename-file");
    let job = plan(&rig, &["/L/a/Q8_0/q.gguf "], "local", "L/a/Q8_0-old/q.gguf", &[]).map_err(|refused| refused.code).unwrap();
    assert_eq!(job.source["root"], json!(rig.local.to_string_lossy()));
    let item = &job.items[0];
    assert_eq!((item.folder.as_str(), item.size, item.to.as_str()), ("", 4, "L/a/Q8_0-old/q.gguf"));
    assert_eq!(item.files.iter().map(|file| file.rel.as_str()).collect::<Vec<_>>(), ["L/a/Q8_0/q.gguf"]);
}

#[test]
fn a_rename_refuses_by_the_word_the_page_acts_on() {
    let rig = rig("rename-words");
    for (paths, store, to, busy, want) in [
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M/a/UD-IQ4_XS/", &[][..], "same-store"),
        (&["M/a/UD-IQ4_XS", "M/a/IQ4_XS"][..], LIBRARY, "M/a/X", &[][..], "one-path"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M/a/../b", &[][..], "bad-path"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M/a/.hidden", &[][..], "bad-path"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M/a/UD-IQ4_XS/inner", &[][..], "into-itself"),
        (&["M"][..], LIBRARY, "M2", &[][..], "other-model"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "N/a/UD-IQ4_XS", &[][..], "other-model"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M2", &[][..], "other-model"),
        (&["whisper/models--openai--w"][..], LIBRARY, "whisper/models--openai--v", &[][..], "hub-cache"),
        (&["faster-whisper-large-v3/Systran/default"][..], LIBRARY, "faster-whisper-large-v3/Systran/alt", &[][..], "table-path"),
        (&["nllb-200-3.3B/facebook/default"][..], LIBRARY, "nllb-200-3.3B/facebook/old", &[][..], "table-path"),
        (&["nllb-200-3.3B/facebook/BF16"][..], LIBRARY, "nllb-200-3.3B/facebook/default", &[][..], "table-path"),
        (&["tiny-ko/moonshine-ai/quantized"][..], LIBRARY, "tiny-ko/moonshine-ai/old", &[][..], "table-path"),
        (&["M/a/nope"][..], LIBRARY, "M/a/nope2", &[][..], "unknown-file"),
        (&["M/a/UD-IQ4_X"][..], LIBRARY, "M/a/X", &[][..], "unknown-file"),
        (&["M/a/UD-IQ4_XS/x-00002-of-00002.gguf"][..], LIBRARY, "M/a/UD-IQ4_XS/w-00002-of-00002.gguf", &[][..], "split-part"),
        (&["M/a/IQ4_XS/y.gguf"][..], LIBRARY, "M/a/IQ4_XS/y", &[][..], "other-ending"),
        (&["M/a/IQ4_XS/y.gguf"][..], LIBRARY, "M/a/IQ4_XS/y.GGUF", &[][..], "other-ending"),
        (&["L/a/Q8_0/q.gguf"][..], "local", "L/a/Q8_0/q.gguf.old", &[][..], "other-ending"),
        (&["M/a/IQ4_XS/y.gguf"][..], LIBRARY, "M/a/IQ4_XS/y2.gguf", &[][..], "planned"),
        (&["M/a/IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS.v2", &[][..], "planned"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS", &[][..], "name-taken"),
        (&["M/a/UD-IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS/y.gguf/inner", &[][..], "name-taken"),
        (&["L/a/Q8_0/q.gguf"][..], "local", "L/a/Q8_0/notes.txt", &[][..], "name-taken"),
        (&["L/a/l.gguf"][..], "local", "L/a/m.gguf", &[][..], "link"),
        (&["M/a/IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS-new", &["M/a/IQ4_XS/y.gguf"][..], "busy"),
        (&["M/a/IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS-new", &["M/a"][..], "busy"),
        (&["M/a/IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS-new", &["M/a/IQ4_XS-new"][..], "busy"),
        (&["M/a/IQ4_XS"][..], LIBRARY, "M/a/IQ4_XS-new", &["M/a/IQ4_XS-new-2"][..], "planned"),
        (&["M/a/IQ4_XS"][..], "lib-z", "M/a/IQ4_XS-new", &[][..], "no-source"),
    ] {
        assert_eq!(refusal(&rig, paths, store, to, busy), want, "{paths:?} in {store} as {to}, busy {busy:?}");
    }
}

/// Issue #436: the library keeps a hub cache whole under any folder of its top, not only under the whisper/ and translate/ of before —
/// nothing in it is renamed, and no folder is renamed into the name of one.
#[test]
fn a_hub_cache_under_any_top_folder_is_kept_whole_and_no_folder_becomes_one() {
    let rig = rig("rename-hub-cache");
    rig.put_library("hub/models--Qwen--q/blobs/one", &blob(5, 8));
    for (paths, to) in [
        (&["hub/models--Qwen--q"][..], "hub/models--Qwen--r"),
        (&["hub/models--Qwen--q/blobs/one"][..], "hub/models--Qwen--q/blobs/two"),
        (&["M/a/IQ4_XS"][..], "M/models--a--b"),
    ] {
        assert_eq!(refusal(&rig, paths, LIBRARY, to, &[]), "hub-cache", "{paths:?} as {to}");
    }
    assert_eq!(
        refusal(&rig, &["M/a/IQ4_XS"], LIBRARY, "M/a/models--a--b", &[]),
        "planned",
        "negative: a deeper folder is no cache"
    );
}

#[test]
fn a_move_between_two_stores_takes_no_new_path_and_one_store_without_one_is_where_they_are() {
    let rig = rig("rename-between");
    let refused =
        MovePlanner::of(&rig.app).plan(&[json!("L/a/Q8_0/q.gguf")], LIBRARY, &BTreeSet::new(), None, Some("L/b/q.gguf"));
    assert_eq!(refused.err().map(|refused| refused.code).as_deref(), Some("rename-between"));
    let refused = MovePlanner::of(&rig.app).plan(&[json!("M/a/IQ4_XS")], LIBRARY, &BTreeSet::new(), Some(LIBRARY), Some("  "));
    assert_eq!(refused.err().map(|refused| refused.code).as_deref(), Some("same-store"), "no new path: they are where they are");
}

#[test]
fn a_running_cell_that_reads_anything_in_the_folder_holds_it_and_a_stopped_one_does_not() {
    let rig = rig("rename-in-use");
    rig.a_cell_names("M/a/UD-IQ4_XS/x-00001-of-00002.gguf");
    let refused = plan(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]).err().unwrap();
    assert_eq!(refused.code, "in-use");
    assert!(refused.error.message.contains("box:c22001"), "{}", refused.error.message);
    rig.a_cell_names("M/a/IQ4_XS/y.gguf");
    assert_eq!(
        refusal(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]),
        "planned",
        "a cell of another folder holds nothing here"
    );
    rig.a_cell_names("M/a");
    assert_eq!(
        refusal(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]),
        "in-use",
        "a folder a cell reads whole holds what is in it"
    );
}

/// Issue #237, the negative self-check of a rename: a running cell of today — no port in its slot, reported by its id with the port its
/// scout leased — holds the folder it reads in, and the rename is refused `in-use`; stopped, it holds nothing, and the rename is planned.
#[test]
fn a_running_cell_with_no_port_in_its_slot_holds_the_folder_it_reads_in() {
    let rig = rig("rename-in-use-by-id");
    rig.a_running_cell_reads("M/a/UD-IQ4_XS/x-00001-of-00002.gguf");
    let refused = plan(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]).err().unwrap();
    assert_eq!(refused.code, "in-use");
    assert!(refused.error.message.contains("box:c3f9a02b1"), "{}", refused.error.message);
    assert_eq!(refusal(&rig, &["M/a/IQ4_XS"], LIBRARY, "M/a/IQ4_XS-new", &[]), "planned", "a folder it does not read in");
    rig.a_stopped_cell_names("M/a/UD-IQ4_XS/x-00001-of-00002.gguf");
    assert_eq!(
        refusal(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]),
        "planned",
        "stopped: its start goes by the new path"
    );
}

/// Issue #758: a rename writes no path into a text somebody typed, for which folder of its machine the text means is not known here. A stopped
/// build that names something there in one would start from a file that is not there: the rename is refused, and names the build. The path it
/// says in a field follows, whatever else its texts say, and what no text names is renamed as before.
#[test]
fn a_build_that_names_it_in_a_text_refuses_the_rename_and_is_named() {
    let rig = rig("rename-own-words");
    let (folder, file) = ("M/a/IQ4_XS", "M/a/IQ4_XS/y.gguf");
    for config in [
        json!({"EXTRA_ARGS": format!("--mmproj /mnt/models/{file} --top-k 40")}),
        json!({"MMPROJ_FILE": format!("/mnt/models/{file}")}),
        json!({"MMPROJ_FILE": file, "EXTRA_ARGS": format!("--mmproj /home/user/llama-model-cache/{file}")}),
    ] {
        rig.a_stopped_cell_with(config.clone());
        for (from, to) in [(folder, "M/a/IQ4_XS-b"), (file, "M/a/IQ4_XS/y2.gguf")] {
            let refused = plan(&rig, &[from], LIBRARY, to, &[]).err().unwrap();
            assert_eq!((refused.code.as_str(), refused.error.status), ("own-words", 409), "{from}: {config}");
            assert_eq!(refused.cells, ["box:c3f9a02b1"], "{from}: {config}");
            assert!(refused.error.message.contains("box:c3f9a02b1"), "{}", refused.error.message);
        }
        assert_eq!(refusal(&rig, &["M/a/UD-IQ4_XS"], LIBRARY, "M/a/UD-IQ4_XS-3", &[]), "planned", "negative: a folder beside it");
    }
    for config in [
        json!({"MMPROJ_FILE": file, "EXTRA_ARGS": "--top-k 40"}),
        json!({"MMPROJ_FILE": format!("/{file}")}),
        json!({"EXTRA_ARGS": "--mmproj /mnt/models/M/a/IQ4_XS-old/y.gguf"}),
    ] {
        rig.a_stopped_cell_with(config.clone());
        assert_eq!(refusal(&rig, &[folder], LIBRARY, "M/a/IQ4_XS-b", &[]), "planned", "negative: {config}");
    }
    rig.a_running_cell_with(json!({"EXTRA_ARGS": format!("--mmproj /mnt/models/{file}")}));
    assert_eq!(refusal(&rig, &[folder], LIBRARY, "M/a/IQ4_XS-b", &[]), "in-use", "running, it is stopped first, as any other");
}

/// Issue #768: words that say a file by its name alone, with no folder before it, stay true of it in a folder of another name, and the rename of the folder is
/// planned; it was refused. The rename of the file itself is refused as before, and so is that of a folder the words say or leave open: a variable before the
/// name, or one the start goes to work in.
#[test]
fn words_that_say_the_name_alone_hold_the_name_and_not_the_folder() {
    let (alone, twice) = (rig("rename-name-alone"), rig("rename-name-twice"));
    // Two files of the name: the words may mean either.
    twice.put_library("N/b/Q8/y.gguf", &blob(4, 1));
    let (folder, file) = ("M/a/IQ4_XS", "M/a/IQ4_XS/y.gguf");
    let renames = [(folder, "M/a/IQ4_XS-b"), (file, "M/a/IQ4_XS-b/y.gguf"), ("M/a", "M/b"), (file, "M/a/IQ4_XS/y2.gguf")];
    let refused = ["own-words"; 4];
    for (words, works_in, want) in [
        ("--mmproj y.gguf", "", ["planned", "planned", "planned", "own-words"]),
        ("--mmproj=y.gguf --top-k 40", "/home/user", ["planned", "planned", "planned", "own-words"]),
        ("--mmproj y.gguf", "$SIGHT", refused),
        ("--mmproj y.gguf", "/mnt/models/M/a/IQ4_XS", refused),
        ("--mmproj $SIGHT/y.gguf", "", refused),
        ("--mmproj ../IQ4_XS/y.gguf", "", refused),
        ("--mmproj IQ4_XS/y.gguf", "", refused),
        ("--mmproj y.gguf --draft /mnt/models/M/a/IQ4_XS/y.gguf", "", refused),
    ] {
        for rig in [&alone, &twice] {
            rig.a_stopped_cell_with(json!({"RUNNER": "llama-server", "EXTRA_ARGS": words, "WORKDIR": works_in}));
            let said = renames.map(|(from, to)| refusal(rig, &[from], LIBRARY, to, &[]));
            assert_eq!(said, want, "{words}, in {works_in:?}");
        }
    }
}

/// Issue #762: the start line of an engine's package may say a folder itself for a field the build leaves empty, and no rename writes into a line.
/// A stopped GR00T build with no word of its own for the backbone would look for it at the old place: the rename is refused, and names it. Said in
/// the field, the path follows.
#[test]
fn a_build_that_leaves_a_folder_to_the_line_of_its_engine_refuses_its_rename_and_is_named() {
    let rig = rig("rename-line-words");
    let backbone = "Cosmos-Reason2-2B/nvidia/BF16";
    for name in ["config.json", "model.safetensors"] {
        rig.put_library(&format!("{backbone}/{name}"), &blob(6, 9));
    }
    let build = |said: Value| json!({"RUNNER": "gr00t", "MODEL_FILE": "Policy/author/BF16", "GR00T_BACKBONE": said});
    for config in [build(json!("")), json!({"RUNNER": "gr00t", "MODEL_FILE": "Policy/author/BF16"})] {
        rig.a_stopped_cell_with(config.clone());
        let refused = plan(&rig, &[backbone], LIBRARY, "Cosmos-Reason2-2B/nvidia/BF16-b", &[]).err().unwrap();
        assert_eq!((refused.code.as_str(), refused.error.status), ("own-words", 409), "{config}");
        assert_eq!(refused.cells, ["box:c3f9a02b1"], "{config}");
        assert_eq!(refusal(&rig, &["M/a/IQ4_XS"], LIBRARY, "M/a/IQ4_XS-b", &[]), "planned", "negative: another folder, {config}");
    }
    rig.a_stopped_cell_with(build(json!(backbone)));
    assert_eq!(
        refusal(&rig, &[backbone], LIBRARY, "Cosmos-Reason2-2B/nvidia/BF16-b", &[]),
        "planned",
        "said in the field, it follows"
    );
}

/// A link of the models disk at `at`, by its own `words`.
fn link(rig: &Rig, at: &str, words: &str) {
    let at = rig.local.join(at);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(words.replace("{models}", &rig.local.to_string_lossy()), at).unwrap();
}

/// Issue #768: a stopped build may name its model through a link of the library, and a rename takes from under the link what it leads to. The build would
/// find nothing at its next start, and the model would be nobody's, for the clean-up to offer. The rename is refused, and names the build, however the
/// link is made and wherever the build says it. What the link does not lead to is renamed, and so is what a build names by its own path beside a link.
#[test]
fn a_build_that_finds_it_through_a_link_refuses_the_rename_and_is_named() {
    let rig = rig("rename-by-link");
    let (folder, file, near) = ("birch/maker/Q4", "birch/maker/Q4/birch.gguf", "birch/maker/Q8");
    rig.put_local(file, &blob(4, 1));
    rig.put_local(&format!("{near}/birch.gguf"), &blob(5, 2));
    for (at, words) in [
        ("pine", "birch/maker"),
        ("elm", "pine"),
        ("fir/one.gguf", "../birch/maker/Q4/birch.gguf"),
        ("oak", "{models}/birch"),
        ("all", "."),
    ] {
        link(&rig, at, words);
    }
    let renames = [("birch/maker", "birch/keeper"), (folder, "birch/maker/Q4_K_M"), (file, "birch/maker/Q4/birch-2.gguf")];
    for (said, by_a_text) in [
        ("pine/Q4/birch.gguf", "by-link"),
        ("elm/Q4/birch.gguf", "by-link"),
        ("fir/one.gguf", "by-link"),
        ("oak/maker/Q4/birch.gguf", "by-link"),
        // Behind a link to the library itself a text says the old path whole.
        ("all/birch/maker/Q4/birch.gguf", "own-words"),
    ] {
        for (config, why) in [
            (json!({"MODEL_FILE": said}), "by-link"),
            (json!({"MMPROJ_FILE": format!("~/models/{said}")}), by_a_text),
            (json!({"EXTRA_ARGS": format!("--model /mnt/models/{said} --top-k 40")}), by_a_text),
        ] {
            rig.a_stopped_cell_with(config.clone());
            for (from, to) in renames {
                let refused = plan(&rig, &[from], "local", to, &[]).err().map(|refused| (refused.code, refused.cells));
                assert_eq!(refused, Some((why.to_string(), vec!["box:c3f9a02b1".to_string()])), "{from}: {config}");
            }
            assert_eq!(
                refusal(&rig, &[near], "local", "birch/maker/Q8_0", &[]),
                "planned",
                "negative: a folder beside it: {config}"
            );
        }
    }
    rig.a_stopped_cell_names(file);
    for (from, to) in renames {
        assert_eq!(refusal(&rig, &[from], "local", to, &[]), "planned", "negative: named by its own path, it follows: {from}");
    }
}

/// A link inside the renamed folder goes with it, and its words stay as they were. One that leads to what lies beside it leads there from the new path too; one
/// whose steps up count the folders above it, or that says the old path from the root, leads nowhere, and the build that reads through it is named (#768).
#[test]
fn a_link_that_goes_with_the_folder_is_asked_where_it_leads_from_the_new_path() {
    let rig = rig("rename-link-inside");
    rig.put_local("birch/maker/Q4/birch.gguf", &blob(4, 1));
    rig.put_local("fir/far.gguf", &blob(5, 2));
    link(&rig, "birch/maker/latest", "Q4");
    link(&rig, "birch/maker/away/far.gguf", "../../../fir/far.gguf");
    link(&rig, "birch/maker/rooted", "{models}/birch/maker/Q4");
    for (said, from, to, want) in [
        ("birch/maker/latest/birch.gguf", "birch/maker", "birch/keeper", "planned"),
        ("birch/maker/latest/birch.gguf", "birch/maker", "birch/deep/keeper", "planned"),
        ("birch/maker/away/far.gguf", "birch/maker/away", "birch/maker/off", "planned"),
        ("birch/maker/away/far.gguf", "birch/maker/away", "birch/maker/deep/away", "by-link"),
        ("birch/maker/away/far.gguf", "birch/maker", "birch/deep/keeper", "by-link"),
        ("birch/maker/rooted/birch.gguf", "birch/maker", "birch/keeper", "by-link"),
        ("birch/maker/Q4/birch.gguf", "birch/maker", "birch/keeper", "planned"),
    ] {
        rig.a_stopped_cell_names(said);
        assert_eq!(refusal(&rig, &[from], "local", to, &[]), want, "{said}: {from} as {to}");
    }
}

/// The engine ID a build of the engine `seer` starts by: a line of its own, which hands the model to a program nobody here knows.
fn own_line(rig: &Rig) {
    let launch = json!({"command": "serve --model {model} {extra} --port {port}"});
    let row = json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": launch});
    rig.app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]})));
}

/// Issue #768: a build whose start nobody here reads needs what lies beside its model. A stopped one's model could be renamed into another folder: what lay
/// beside it stayed, the program would not find it, and the clean-up offered it. So could what lies beside the model, from under the name the program looks
/// for. The rename is refused, and names the build. Renamed where it lies, with its folder, or where nothing else lies, the model loses nothing.
#[test]
fn a_model_does_not_leave_what_its_build_takes_from_beside_it() {
    let rig = rig("rename-own-line");
    own_line(&rig);
    let (folder, model, voice) = ("birch/maker/Q4", "birch/maker/Q4/birch.gguf", "birch/maker/Q4/voice.gguf");
    for rel in [model, voice, "birch/maker/Q4/parts/sight.gguf", "birch/maker/Q8/birch.gguf", "birch/maker/Q2/alone.gguf"] {
        rig.put_local(rel, &blob(4, 1));
    }
    rig.put_local("birch/maker/Q3/birch.gguf", &blob(4, 1));
    rig.put_local("birch/maker/Q3/words.pack", b"what no list shows");
    rig.put_library("M/a/Q4/m.gguf", &blob(4, 1));
    rig.put_library("M/a/Q4/voice.gguf", &blob(4, 1));
    let of = |runner: &str, store: &str, said: &str, from: &str, to: &str| {
        rig.a_stopped_cell_with(json!({"RUNNER": runner, "MODEL_FILE": said}));
        let refused = plan(&rig, &[from], store, to, &[]).err();
        refused.map_or_else(|| "planned".to_string(), |refused| format!("{} {}", refused.code, refused.cells.join(" ")))
    };
    for (store, said, from, to, want) in [
        ("local", model, model, "birch/maker/Q5/birch.gguf", "whole-folder box:c3f9a02b1"),
        ("local", model, model, "birch/maker/Q8/birch-4.gguf", "whole-folder box:c3f9a02b1"),
        ("local", model, model, "birch/birch.gguf", "whole-folder box:c3f9a02b1"),
        (
            "local",
            "birch/maker/Q3/birch.gguf",
            "birch/maker/Q3/birch.gguf",
            "birch/maker/Q5/b.gguf",
            "whole-folder box:c3f9a02b1",
        ),
        (LIBRARY, "M/a/Q4/m.gguf", "M/a/Q4/m.gguf", "M/a/Q5/m.gguf", "whole-folder box:c3f9a02b1"),
        ("local", model, voice, "birch/maker/Q4/sound.gguf", "whole-folder box:c3f9a02b1"),
        ("local", model, "birch/maker/Q4/parts", "birch/maker/Q4/pieces", "whole-folder box:c3f9a02b1"),
        ("local", model, "birch/maker/Q4/parts/sight.gguf", "birch/maker/Q4/parts/eye.gguf", "whole-folder box:c3f9a02b1"),
        ("local", model, model, "birch/maker/Q4/birch-4.gguf", "planned"),
        ("local", model, folder, "birch/maker/Q5", "planned"),
        ("local", model, "birch/maker", "birch/keeper", "planned"),
        ("local", "birch/maker/Q2/alone.gguf", "birch/maker/Q2/alone.gguf", "birch/maker/Q8/alone.gguf", "planned"),
        ("local", model, "birch/maker/Q8/birch.gguf", "birch/maker/Q9/birch.gguf", "planned"),
    ] {
        assert_eq!(of("seer", store, said, from, to), want, "{said}: {from} as {to}");
        assert_eq!(
            of("llama-server", store, said, from, to),
            "planned",
            "negative: an engine that says what it reads: {from} as {to}"
        );
    }
    // The words of a build may say its model, by the model's own path, by the end of it, or by a link.
    link(&rig, "hazel/birch.gguf", "../birch/maker/Q4/birch.gguf");
    for words in [&format!("-m /mnt/models/{model}")[..], "-m ../Q4/birch.gguf", "-m /mnt/models/hazel/birch.gguf"] {
        let of = |runner: &str, from: &str, to: &str| {
            rig.a_stopped_cell_with(json!({"RUNNER": runner, "EXTRA_ARGS": words}));
            refusal(&rig, &[from], "local", to, &[])
        };
        assert_eq!(of("seer", voice, "birch/maker/Q4/sound.gguf"), "whole-folder", "{words}");
        assert_eq!(of("seer", "birch/maker/Q8/birch.gguf", "birch/maker/Q9/birch.gguf"), "planned", "negative: {words}");
        assert_eq!(of("llama-server", voice, "birch/maker/Q4/sound.gguf"), "planned", "negative: {words}");
    }
}

/// Issue #768: a start may take a folder of the library whole and find what it needs there by the names of its files: a MiniCPM-o build picks one of ten and its
/// start is handed their folder, a checkpoint is its folder. No field of a stopped build says those names, none followed, and the next start did not find a file
/// that was renamed. The rename is refused, and names the build; the folder itself is renamed, for its path is in the field.
#[test]
fn what_lies_in_a_folder_a_build_takes_whole_keeps_its_name() {
    let rig = rig("rename-whole-folder");
    let (omni, picked, audio) = ("mini/openbmb", "mini/openbmb/F16/llm.gguf", "mini/openbmb/audio/audio.gguf");
    let (kept, draft) = ("elm/maker/default", "elm/maker/default/more/draft.gguf");
    for rel in [picked, audio, draft, "elm/maker/default/model.safetensors", "mini/other/audio/audio.gguf"] {
        rig.put_local(rel, &blob(4, 1));
    }
    rig.put_local("elm/maker/default/config.json", b"{}");
    link(&rig, "oak", "elm/maker/default");
    for (config, from, to, want) in [
        (json!({"RUNNER": "minicpm-omni", "MODEL_FILE": picked}), audio, "mini/openbmb/audio/audio2.gguf", "whole-folder"),
        (json!({"RUNNER": "minicpm-omni", "MODEL_FILE": picked}), picked, "mini/openbmb/F16/llm-2.gguf", "whole-folder"),
        (json!({"RUNNER": "minicpm-omni", "MODEL_FILE": picked}), omni, "mini/keeper", "planned"),
        (json!({"RUNNER": "minicpm-omni", "MODEL_FILE": picked}), "mini/other/audio", "mini/other/sound", "planned"),
        (json!({"RUNNER": "vllm", "MODEL_FILE": kept}), draft, "elm/maker/default/more/d.gguf", "whole-folder"),
        (json!({"RUNNER": "vllm", "MODEL_FILE": kept}), "elm/maker/default/more", "elm/maker/default/less", "whole-folder"),
        (json!({"RUNNER": "vllm", "MODEL_FILE": "oak"}), draft, "elm/maker/default/more/d.gguf", "whole-folder"),
        (json!({"RUNNER": "vllm", "MODEL_FILE": kept}), kept, "elm/maker/BF16", "planned"),
        (json!({"RUNNER": "vllm", "MODEL_FILE": kept}), "elm/maker", "elm/keeper", "planned"),
    ] {
        rig.a_stopped_cell_with(config.clone());
        let refused = plan(&rig, &[from], "local", to, &[]).err();
        let said = refused.as_ref().map_or("planned", |refused| refused.code.as_str());
        assert_eq!(said, want, "{config}: {from} as {to}");
        let cells = refused.map(|refused| refused.cells).unwrap_or_default();
        assert_eq!(cells.len(), usize::from(want != "planned"), "it names the build: {config}");
    }
}

/// Issue #768: a line may name a copy of a library's file elsewhere on its machine, and the name tells the file where no other bears it. The rows of a library
/// count the names of them all and said that nobody needs either of two; a rename and a move counted those of the models folder alone, and said of the same file
/// that a running build reads it. Each asks as the list the file stands in does: a file of the models folder is told among its own.
#[test]
fn a_file_told_by_its_name_is_told_to_a_rename_as_its_own_list_tells_it() {
    let rig = rig("rename-by-name");
    let (one, two, lone) = ("M/a/one/twin.gguf", "M/b/two/twin.gguf", "M/a/only/lone.gguf");
    for rel in [one, two, lone, "M/a/far/solo.gguf"] {
        rig.put_library(rel, &blob(4, 1));
    }
    rig.put_local("L/a/near/solo.gguf", &blob(4, 1));
    let words = "--draft /home/user/twin.gguf --lora /home/user/lone.gguf --more /home/user/solo.gguf";
    rig.a_running_cell_with(json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}));
    let mut rows = StoreRegistry::of(&rig.app).library_files(true, true);
    ModelGc::of(&rig.app).name_libraries(&mut rows);
    let needed = |rel: &str| {
        let rows = rows.iter().flat_map(|library| library["files"].as_array().unwrap());
        rows.filter(|row| row["path"] == rel).any(|row| row["referencedBy"] == json!(["box:c3f9a02b1"]))
    };
    for (rel, to, want) in [
        (one, "M/a/one/t.gguf", "planned"),
        (two, "M/b/two/t.gguf", "planned"),
        ("M/a/far/solo.gguf", "M/a/far/s.gguf", "planned"),
        (lone, "M/a/only/l.gguf", "in-use"),
    ] {
        assert_eq!(needed(rel), want == "in-use", "the row of {rel}");
        assert_eq!(refusal(&rig, &[rel], LIBRARY, to, &[]), want, "a rename of {rel}");
        let moved = MovePlanner::of(&rig.app).plan(&[json!(rel)], "local", &BTreeSet::new(), Some(LIBRARY), None);
        assert_eq!(moved.err().is_some_and(|refused| refused.code == "in-use"), want == "in-use", "a move of {rel}");
    }
    let list = ModelGc::of(&rig.app).list_unused();
    let row = list["files"].as_array().unwrap().iter().find(|row| row["path"] == "L/a/near/solo.gguf").unwrap();
    assert_eq!(row["referencedBy"], json!(["box:c3f9a02b1"]), "one of its name in the models folder, as before");
    assert_eq!(refusal(&rig, &["L/a/near/solo.gguf"], "local", "L/a/near/s.gguf", &[]), "in-use");
}

/// Issue #768: a stopped build that finds a file by its copy elsewhere is asked too. Under another name the file would be nobody's, for the clean-up to offer; in
/// another folder it is told by the same name. Of two files of one name neither is told, and both are renamed.
#[test]
fn a_file_a_stopped_build_is_told_by_the_name_of_keeps_that_name() {
    let rig = rig("rename-name-stopped");
    let (lone, twins) = ("M/a/only/lone.gguf", ["M/a/one/twin.gguf", "M/b/two/twin.gguf"]);
    for rel in twins.into_iter().chain([lone]) {
        rig.put_library(rel, &blob(4, 1));
    }
    let words = "--draft /home/user/twin.gguf --lora /home/user/lone.gguf";
    rig.a_stopped_cell_with(json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}));
    for (from, to, want) in [
        (lone, "M/a/only/l.gguf", "own-words"),
        (lone, "M/a/other/lone.gguf", "planned"),
        ("M/a/only", "M/a/other", "planned"),
        (twins[0], "M/a/one/t.gguf", "planned"),
    ] {
        assert_eq!(refusal(&rig, &[from], LIBRARY, to, &[]), want, "{from} as {to}");
    }
}

#[test]
fn a_download_still_writing_into_either_path_holds_it_and_one_that_ended_does_not() {
    let rig = rig("rename-download");
    let downloads = Downloads::of(&rig.app);
    downloads.put_job("writing", json!({"done": false, "filePaths": ["L/a/Q8_0/q2.gguf"]}));
    assert_eq!(refusal(&rig, &["L/a/Q8_0"], "local", "L/a/Q8_0-b", &[]), "busy");
    assert_eq!(refusal(&rig, &["L/a/Q8_0/q.gguf"], "local", "L/a/Q8_0/q3.gguf", &[]), "planned", "another file of the folder");
    downloads.put_job("writing", json!({"done": false, "filePaths": ["L/a/Q8_0-b/q2.gguf"]}));
    assert_eq!(refusal(&rig, &["L/a/Q8_0"], "local", "L/a/Q8_0-b", &[]), "busy", "and into where it would go");
    downloads.put_job("writing", json!({"done": true, "filePaths": ["L/a/Q8_0/q2.gguf"]}));
    assert_eq!(refusal(&rig, &["L/a/Q8_0"], "local", "L/a/Q8_0-b", &[]), "planned");
}

#[test]
fn another_store_that_holds_either_path_too_is_a_refusal_and_one_that_cannot_be_read_is_one_too() {
    let rig = rig("rename-two-stores");
    rig.put_local("M/a/IQ4_XS/y.gguf", &blob(7, 3));
    let refused = plan(&rig, &["M/a/IQ4_XS"], LIBRARY, "M/a/IQ4_XS-b", &[]).err().unwrap();
    assert_eq!(refused.code, "other-store");
    assert!(refused.error.message.contains("the models disk holds M/a/IQ4_XS/y.gguf"), "{}", refused.error.message);
    rig.put_local("M/a/IQ4_XS-c/w.gguf", &blob(2, 8));
    assert_eq!(refusal(&rig, &["M/a/Q4_K_M-extra"], LIBRARY, "M/a/IQ4_XS-c", &[]), "other-store", "where it would go, too");
    assert_eq!(refusal(&rig, &["M/a/Q4_K_M-extra"], LIBRARY, "M/a/Q4_K_M", &[]), "planned");
    std::fs::remove_file(rig.mark()).unwrap();
    assert_eq!(
        refusal(&rig, &["L/a/Q8_0"], "local", "L/a/Q8_0-b", &[]),
        "other-store",
        "a library that does not read now may hold it: not known is no"
    );
}
