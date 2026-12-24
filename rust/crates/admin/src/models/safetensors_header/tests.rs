//! A safetensors file is told as whole only at the one length its header says.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::*;
use crate::tests::TestFolder;
use serde_json::json;

/// The file of this header, with so many bytes after it.
fn file_of(table: &str, data: usize) -> Vec<u8> {
    [(table.len() as u64).to_le_bytes().to_vec(), table.as_bytes().to_vec(), vec![7; data]].concat()
}

/// A header of three tensors that take 24 bytes, the last of the file named between the others.
fn three_tensors() -> String {
    let tensor = |at: u64, to: u64| json!({"dtype": "F32", "shape": [(to - at) / 4], "data_offsets": [at, to]});
    json!({"a": tensor(0, 8), "b": tensor(16, 24), "c": tensor(8, 16), "__metadata__": {"format": "pt"}}).to_string()
}

#[test]
fn a_file_is_whole_at_the_length_its_header_says_and_at_no_other() {
    let folder = TestFolder::new("safetensors-length");
    let at = folder.path.join("model.safetensors");
    let whole = file_of(&three_tensors(), 24);
    let fits = |bytes: &[u8]| {
        std::fs::write(&at, bytes).unwrap();
        SafetensorsHeader::fits(&at)
    };
    assert!(fits(&whole));
    assert!(fits(&file_of(&format!("{}   ", three_tensors()), 24)), "a header may end in spaces");
    for cut in 0..whole.len() {
        assert!(!fits(&whole[..cut]), "cut at {cut} of {}", whole.len());
    }
    assert!(!fits(&[whole.clone(), vec![7]].concat()), "a byte more than its header says");
    assert!(!SafetensorsHeader::fits(&folder.path.join("none.safetensors")), "no file at all");
}

#[test]
fn a_header_that_does_not_read_says_nothing() {
    let folder = TestFolder::new("safetensors-header");
    let at = folder.path.join("model.safetensors");
    let far = json!({"a": {"data_offsets": [0, u64::MAX]}}).to_string();
    let unsaid = json!({"a": {"data_offsets": [0, 24]}, "b": {"dtype": "F32"}}).to_string();
    for (why, table) in [
        ("no header", ""),
        ("no JSON", "words, words and words"),
        ("no table", "[1, 2, 3]"),
        ("no tensor", "{}"),
        ("a tensor of no place", unsaid.as_str()),
        ("a tensor past any file's end", far.as_str()),
    ] {
        std::fs::write(&at, file_of(table, 24)).unwrap();
        assert!(!SafetensorsHeader::fits(&at), "{why}");
    }
    std::fs::write(&at, [&u64::MAX.to_le_bytes()[..], &[b' '; 100]].concat()).unwrap();
    assert!(!SafetensorsHeader::fits(&at), "a header longer than any file");
}
