//! Who names a listed model (issue #238): a library's file and model folder are named by the cells that name them, as a file of this disk is —
//! one reading of the saved cells for every row, a part of a split model named for the whole model, nobody for what no cell names.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::*;

/// What the saved cells of the tests below name: the first part of a split model, a checkpoint folder, and one file by two cells.
fn found() -> References {
    let mut found = References::default();
    found.add(Some(&json!("M/a/Q4/x-00001-of-00002.gguf")), "box:c3f9a02b1");
    found.add(Some(&json!("M/a/ckpt")), "box:c22002");
    found.add(Some(&json!("N/a/Q8/n.gguf")), "box:c22002");
    found.add(Some(&json!("/N/a/Q8/n.gguf")), "gpu:c0aa11bb2");
    found
}

#[test]
fn a_file_is_named_by_its_cells_and_a_part_by_the_cells_of_its_model() {
    let found = found();
    let owners = Owners::of(&found);
    assert_eq!(owners.of_file("N/a/Q8/n.gguf"), ["box:c22002", "gpu:c0aa11bb2"], "two cells name one file");
    assert_eq!(owners.of_file("M/a/Q4/x-00001-of-00002.gguf"), ["box:c3f9a02b1"]);
    assert_eq!(
        owners.of_file("M/a/Q4/x-00002-of-00002.gguf"),
        ["box:c3f9a02b1"],
        "the second part: the cell names the first for the model"
    );
    assert!(owners.of_file("M/a/Q4/x-00002-of-00003.gguf").is_empty(), "a part of another model of the same stem");
    assert!(owners.of_file("M/b/y.gguf").is_empty(), "a file no cell names");
    assert_eq!(owners.of_folder("M/a/ckpt"), ["box:c22002"]);
    assert!(owners.of_folder("M/a").is_empty(), "the folder a named folder lies in is not named by it");
    assert!(owners.named("M/a/ckpt") && !owners.named("M/a/Q4/x-00002-of-00002.gguf"), "named: the path itself");
}

#[test]
fn every_row_of_every_library_says_who_names_it_and_an_empty_list_is_nobody() {
    let found = found();
    let mut libraries = vec![
        json!({"id": "lib-a", "files": [
            {"path": "M/a/Q4/x-00002-of-00002.gguf", "size": 7},
            {"path": "M/a/ckpt", "kind": "safetensors", "size": 9},
            {"path": "M/b/y.gguf", "size": 3},
        ]}),
        json!({"id": "lib-b", "state": "not-mounted", "files": []}),
        json!({"id": "lib-c"}),
    ];
    Owners::of(&found).name_libraries(&mut libraries);
    let said: Vec<(&Value, &Value)> =
        libraries[0]["files"].as_array().unwrap().iter().map(|row| (&row["path"], &row["referencedBy"])).collect();
    assert_eq!(
        said,
        [
            (&json!("M/a/Q4/x-00002-of-00002.gguf"), &json!(["box:c3f9a02b1"])),
            (&json!("M/a/ckpt"), &json!(["box:c22002"])),
            (&json!("M/b/y.gguf"), &json!([])),
        ]
    );
    assert_eq!(libraries[0]["files"][0]["size"], json!(7), "the row keeps what it said");
    assert_eq!(
        (&libraries[1], &libraries[2]),
        (&json!({"id": "lib-b", "state": "not-mounted", "files": []}), &json!({"id": "lib-c"}))
    );
}

/// The negative self-check of the issue: the libraries' answer names the saved cells by the same reading as this disk's listing — a cell
/// that names a library's file is in that file's row, and the old answer, which said nothing of it, goes red here.
#[test]
fn a_library_file_a_saved_cell_names_carries_the_cell() {
    let folder = crate::tests::TestFolder::new("gc-owners-library");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    app.admin.saving(|doc| {
        doc.insert(
            "topology".to_string(),
            json!({"serverSlots": {"c3f9a02b1": {"id": "c3f9a02b1", "hostId": "box", "config": {"MODEL_FILE": "M/a/Q4/x-00001-of-00002.gguf"}}},
                   "hosts": {}}),
        );
    });
    let mut libraries = vec![json!({"id": "lib-a", "files": [{"path": "M/a/Q4/x-00002-of-00002.gguf"}, {"path": "M/b/y.gguf"}]})];
    ModelGc::of(&app).name_libraries(&mut libraries);
    assert_eq!(libraries[0]["files"][0]["referencedBy"], json!(["box:c3f9a02b1"]));
    assert_eq!(libraries[0]["files"][1]["referencedBy"], json!([]));
}
