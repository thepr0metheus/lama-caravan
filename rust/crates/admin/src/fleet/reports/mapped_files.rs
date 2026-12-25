//! What a running cell maps of its model files, file by file, as its scout says it and as the machine's record keeps it (#516).

use super::HostReport;
use crate::domain::engine::EngineReport;
use serde_json::{Value, json};

/// The files a running cell maps, as the record keeps a scout's list of them (2.74.0 and newer): each by its path, with what of it
/// is mapped and how much of that lies in memory. `null` where the scout said no list — one before 2.74.0, a cell nobody could look
/// at — never an empty list, which says that the cell maps none of its files.
pub struct MappedFiles;

impl MappedFiles {
    /// The most files a record keeps of one cell. shortcut: a cell maps tens of files — a split GGUF of 40 parts and its projector —
    /// and a longer list is a scout's fault, cut where it would fill the record; raise it when a model comes in more parts.
    const MOST: usize = 256;
    /// The longest path kept: as long as the record keeps a cell's model path (`HostReport::node`).
    const PATH: usize = 300;

    /// The list a scout said, kept; null where it said none.
    pub fn kept(said: Option<&Value>) -> Value {
        let Some(files) = said.and_then(Value::as_array) else {
            return Value::Null;
        };
        Value::Array(files.iter().filter_map(Self::file).take(Self::MOST).collect())
    }

    /// One file of the list, by its path and its two figures; none for an entry that names no path, which is no file a page could
    /// find. A figure that is no size is null — not known, never a nought.
    fn file(said: &Value) -> Option<Value> {
        let path = said.get("path").filter(|path| path.as_str().is_some_and(|path| !path.is_empty()))?;
        Some(json!({
            "path": HostReport::cut_raw(Some(path), Self::PATH),
            "mappedBytes": EngineReport::size(said.get("mappedBytes")),
            "residentBytes": EngineReport::size(said.get("residentBytes")),
        }))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::*;

    /// A scout is a program on somebody's machine, and what it says lands on every drawing of the cell: a file is kept by its path
    /// and two figures, and nothing else of what an entry says.
    #[test]
    fn a_file_is_kept_by_its_path_and_its_figures_as_sizes() {
        let said = json!([
            {"path": "/m/a-00001-of-00002.gguf", "mappedBytes": 4096, "residentBytes": 1024, "pss": 7},
            {"path": "/m/a-00002-of-00002.gguf", "mappedBytes": "a lot", "residentBytes": -1},
            {"path": "", "mappedBytes": 1, "residentBytes": 1},
            {"mappedBytes": 1, "residentBytes": 1},
            {"path": 7, "mappedBytes": 1, "residentBytes": 1},
            "a word",
            null,
        ]);
        assert_eq!(
            MappedFiles::kept(Some(&said)),
            json!([
                {"path": "/m/a-00001-of-00002.gguf", "mappedBytes": 4096, "residentBytes": 1024},
                {"path": "/m/a-00002-of-00002.gguf", "mappedBytes": null, "residentBytes": null},
            ]),
            "a figure that is no size is not known, never a nought; what names no file is no file"
        );
        assert_eq!(MappedFiles::kept(Some(&json!([]))), json!([]), "a cell looked at that maps none of its files says so");
    }

    /// A list longer than any cell maps, and a path longer than the record keeps of a cell's model, are cut where they would fill it.
    #[test]
    fn a_list_or_a_path_too_long_is_cut() {
        let many: Vec<Value> =
            (0..300).map(|n| json!({"path": format!("/m/{n}.gguf"), "mappedBytes": n, "residentBytes": 0})).collect();
        let kept = MappedFiles::kept(Some(&Value::Array(many)));
        assert_eq!(kept.as_array().map(Vec::len), Some(256), "the first 256 files of a scout's list");
        assert_eq!(kept[255]["path"], "/m/255.gguf");
        let long = format!("/m/{}.gguf", "x".repeat(400));
        let one = MappedFiles::kept(Some(&json!([{"path": long, "mappedBytes": 1, "residentBytes": 1}])));
        assert_eq!(one[0]["path"].as_str().map(|path| path.chars().count()), Some(300));
    }
}
