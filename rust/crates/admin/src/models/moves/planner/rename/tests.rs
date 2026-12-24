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
        json!({"EXTRA_ARGS": "--mmproj y.gguf"}),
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
