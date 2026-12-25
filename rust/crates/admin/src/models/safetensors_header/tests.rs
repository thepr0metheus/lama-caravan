//! A safetensors file is told as whole only at the one length its header says.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::*;
use crate::tests::TestFolder;
use serde_json::json;
use std::path::Path;

/// What the reader says of the file that lies there.
fn is_whole(at: &Path) -> bool {
    SafetensorsHeader::fits(&File::open(at).unwrap())
}

/// The file of this header, with so many bytes after it.
fn file_of(table: &str, data: usize) -> Vec<u8> {
    [(table.len() as u64).to_le_bytes().to_vec(), table.as_bytes().to_vec(), vec![7; data]].concat()
}

/// A tensor of bytes that lies from one place to another.
fn tensor(from: u64, to: u64) -> Value {
    json!({"dtype": "U8", "shape": [to.saturating_sub(from)], "data_offsets": [from, to]})
}

/// A header of three tensors that take 24 bytes, the last of the file named between the others.
fn three_tensors() -> String {
    json!({"a": tensor(0, 8), "b": tensor(16, 24), "c": tensor(8, 16), "__metadata__": {"format": "pt"}}).to_string()
}

#[test]
fn a_file_is_whole_at_the_length_its_header_says_and_at_no_other() {
    let folder = TestFolder::new("safetensors-length");
    let at = folder.path.join("model.safetensors");
    let whole = file_of(&three_tensors(), 24);
    let fits = |bytes: &[u8]| {
        std::fs::write(&at, bytes).unwrap();
        is_whole(&at)
    };
    assert!(fits(&whole));
    assert!(fits(&file_of(&format!("{}   ", three_tensors()), 24)), "a header may end in spaces");
    for cut in 0..whole.len() {
        assert!(!fits(&whole[..cut]), "cut at {cut} of {}", whole.len());
    }
    assert!(!fits(&[whole.clone(), vec![7]].concat()), "a byte more than its header says");
}

/// The format leaves no byte of the file out: a header with a place nobody has, or that two have, is not of a whole file, whatever its length.
#[test]
fn a_file_is_whole_only_where_its_tensors_lie_one_after_another() {
    let folder = TestFolder::new("safetensors-places");
    let at = folder.path.join("model.safetensors");
    let fits = |places: &[(u64, u64)], data: usize| {
        let table: serde_json::Map<String, Value> =
            places.iter().enumerate().map(|(n, (from, to))| (format!("t{n}"), tensor(*from, *to))).collect();
        std::fs::write(&at, file_of(&Value::from(table).to_string(), data)).unwrap();
        is_whole(&at)
    };
    for (why, places) in [
        ("one after another", &[(0, 8), (8, 16), (16, 24)][..]),
        ("named in another order", &[(16, 24), (0, 8), (8, 16)]),
        ("a tensor of no bytes between two, and one at the end", &[(8, 24), (8, 8), (0, 8), (24, 24)]),
    ] {
        assert!(fits(places, 24), "{why}");
    }
    for (why, places) in [
        ("a hole between two", &[(0, 8), (16, 24)][..]),
        ("a hole before the first", &[(8, 16), (16, 24)]),
        ("two over one place", &[(0, 16), (8, 24)]),
        ("one within another", &[(0, 24), (8, 16)]),
        ("one twice", &[(0, 24), (0, 24)]),
        ("one that ends before it begins", &[(0, 24), (24, 8), (8, 24)]),
    ] {
        assert!(!fits(places, 24), "{why}");
    }
    assert!(!fits(&[(0, 24), (24, 8)], 8), "one that ends before it begins, in a file cut where it ends");
    assert!(!fits(&[], 0), "no tensor, and nothing after the header");
}

/// What a reader of the format asks of every header: of each tensor its type, its shape and two places, and of the words beside them that they are words.
#[test]
fn a_file_is_whole_only_where_its_header_says_all_that_the_format_asks() {
    let folder = TestFolder::new("safetensors-fields");
    let at = folder.path.join("model.safetensors");
    let fits = |table: &Value| {
        std::fs::write(&at, file_of(&table.to_string(), 24)).unwrap();
        is_whole(&at)
    };
    let with = |field: &str, value: Option<Value>| {
        let mut one = tensor(8, 24);
        let fields = one.as_object_mut().unwrap();
        fields.remove(field);
        fields.extend(value.map(|value| (field.to_string(), value)));
        json!({"whole": tensor(0, 8), "one": one})
    };
    assert!(fits(&with("dtype", Some(json!("a type of tomorrow")))), "negative: which types there are is not asked");
    for (why, field, value) in [
        ("no type", "dtype", None),
        ("a type that is no word", "dtype", Some(json!(7))),
        ("no shape", "shape", None),
        ("a shape that is no list", "shape", Some(json!(16))),
        ("a shape of words", "shape", Some(json!(["16"]))),
        ("no places", "data_offsets", None),
        ("one place", "data_offsets", Some(json!([8]))),
        ("three places", "data_offsets", Some(json!([8, 24, 24]))),
        ("places by name", "data_offsets", Some(json!({"0": 8, "1": 24}))),
    ] {
        assert!(!fits(&with(field, value)), "{why}");
    }
    let beside = |words: Value| json!({"whole": tensor(0, 24), "__metadata__": words});
    assert!(fits(&beside(json!({"format": "pt"}))) && fits(&beside(json!({}))), "negative: words beside the tensors, and none");
    for words in [json!(7), json!(["pt"]), json!({"format": 7}), json!({"format": {"name": "pt"}})] {
        assert!(!fits(&beside(words.clone())), "what is no words: {words}");
    }
}

#[test]
fn a_header_that_does_not_read_says_nothing() {
    let folder = TestFolder::new("safetensors-header");
    let at = folder.path.join("model.safetensors");
    let far = json!({"a": tensor(0, u64::MAX)}).to_string();
    for (why, table) in [
        ("no header", ""),
        ("no JSON", "words, words and words"),
        ("no table", "[1, 2, 3]"),
        ("no tensor", "{}"),
        ("a tensor that is no table", r#"{"a": [0, 24]}"#),
        ("a tensor past any file's end", far.as_str()),
    ] {
        std::fs::write(&at, file_of(table, 24)).unwrap();
        assert!(!is_whole(&at), "{why}");
    }
    std::fs::write(&at, [&u64::MAX.to_le_bytes()[..], &[b' '; 100]].concat()).unwrap();
    assert!(!is_whole(&at), "a header longer than any file");
    let table = three_tensors();
    for (bytes, read) in [(SafetensorsHeader::LONGEST, true), (SafetensorsHeader::LONGEST + 1, false)] {
        let header = table.clone() + &" ".repeat(bytes as usize - table.len());
        std::fs::write(&at, file_of(&header, 24)).unwrap();
        assert_eq!(is_whole(&at), read, "right in all but its {bytes} bytes: no longer header is read into memory");
    }
}
