//! Upload receipts are durable; only complete, explicitly named files enter the library.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where its assertion fails")]

use super::*;
use crate::tests::{TestApp, TestFolder};

fn batch() -> Value {
    json!({"model":"Example", "author":"owner", "quant":"Q8", "files":[{"name":"model.gguf", "size":7}]})
}

fn append(desk: &ModelImport<'_>, id: &str, offset: u64, data: &[u8]) -> Result<Value, AppError> {
    desk.chunk(&json!({"jobId":id,"index":0,"offset":offset,"data":Base64Std::encode(data)}))
}

#[test]
fn uploads_stay_hidden_until_complete_and_resume_after_controller_restart() {
    let folder = TestFolder::new("import-resume");
    let app = TestApp::over(&folder.path, &[]);
    let desk = ModelImport::of(&app);
    let begun = desk.begin(&batch()).unwrap();
    let id = begun["jobId"].as_str().unwrap();
    append(&desk, id, 0, b"GGU").unwrap();
    let target = app.models_dir().join("Example/owner/Q8/model.gguf");
    assert!(!target.exists());
    assert_eq!(desk.status(id).unwrap()["files"][0]["offset"], 3);
    assert_eq!(desk.finish(id).unwrap_err().status, 409);
    let restarted = TestApp::over(&folder.path, &[]);
    let desk = ModelImport::of(&restarted);
    append(&desk, id, 3, b"Fabc").unwrap();
    desk.finish(id).unwrap();
    assert_eq!(fs::read(target).unwrap(), b"GGUFabc");
    assert_eq!(desk.status(id).unwrap_err().status, 404);
}

#[test]
fn stale_offsets_bad_encoding_and_path_escape_never_modify_the_staged_file() {
    let folder = TestFolder::new("import-refusals");
    let app = TestApp::over(&folder.path, &[]);
    let desk = ModelImport::of(&app);
    let begun = desk.begin(&batch()).unwrap();
    let id = begun["jobId"].as_str().unwrap();
    append(&desk, id, 0, b"GGU").unwrap();
    assert!(append(&desk, id, 0, b"bad").is_err());
    assert!(append(&desk, id, 3, b"12345678").is_err());
    assert!(desk.chunk(&json!({"jobId":id,"index":0,"offset":3,"data":"bad encoding"})).is_err());
    assert_eq!(desk.status(id).unwrap()["files"][0]["offset"], 3);
    for name in ["..", ".secret", "../outside", "a/b", "a\\b", ""] {
        let mut asked = batch();
        asked["model"] = json!(name);
        assert!(desk.begin(&asked).is_err(), "{name}");
    }
    assert!(desk.cancel("../../outside").is_err());
    desk.cancel(id).unwrap();
    desk.cancel(id).unwrap();
}

#[test]
fn existing_files_and_symlink_destinations_are_not_overwritten() {
    let folder = TestFolder::new("import-collision");
    let app = TestApp::over(&folder.path, &[]);
    let desk = ModelImport::of(&app);
    let begun = desk.begin(&batch()).unwrap();
    let id = begun["jobId"].as_str().unwrap();
    append(&desk, id, 0, b"GGUFabc").unwrap();
    let target = app.models_dir().join("Example/owner/Q8/model.gguf");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"working copy").unwrap();
    assert_eq!(desk.finish(id).unwrap_err().status, 409);
    assert_eq!(fs::read(&target).unwrap(), b"working copy");
    assert_eq!(desk.begin(&batch()).unwrap_err().status, 409);
    let outside = folder.path.join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, app.models_dir().join("Other")).unwrap();
    let mut asked = batch();
    asked["model"] = json!("Other");
    assert!(desk.begin(&asked).is_err());
    assert!(fs::read_dir(outside).unwrap().next().is_none());
}

#[test]
fn direct_sources_are_explicit_http_urls_and_not_local_paths_or_embedded_credentials() {
    for url in ["https://example.org/model.basalt", "http://127.0.0.1:8000/model.gguf"] {
        assert!(ModelImport::source_url(url).is_ok());
    }
    for url in ["file:///etc/passwd", "https://user:secret@example.org/a", "/tmp/model", "http:///a", "https://example.org/\n"] {
        assert!(ModelImport::source_url(url).is_err());
    }
}
