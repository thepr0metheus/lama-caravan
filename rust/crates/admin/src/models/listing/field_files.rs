//! The models a runner's table names by a file of their folder, as rows of the listing (#554): a Qwen4-35B-A3B build by its `.strata`
//! file (#546). Its ending is no package's, so the walk of the library's files never finds it; the table says it, and only whole.

use super::*;
use crate::common::artifacts::ModelArtifacts;
use crate::models::model_tables::FieldFile;

/// The rows of the models of the tables named by the file their runner's field names, whole in the library at `root`
/// (`ModelTables::field_files`), each with the path the listing orders it by.
pub(super) struct FieldFileRows<'a> {
    root: &'a Path,
    fresh: &'a BTreeMap<String, String>,
}

impl<'a> FieldFileRows<'a> {
    /// The rows of the library at `root`, each saying its freshness by `fresh`.
    pub(super) fn new(root: &'a Path, fresh: &'a BTreeMap<String, String>) -> Self {
        Self { root, fresh }
    }

    /// Every such model's row by its path, read by `tables`.
    pub(super) fn rows(&self, tables: &ModelTables<'_>) -> Vec<(String, Value)> {
        tables.field_files(self.root).iter().map(|file| (file.path.clone(), self.row(file))).collect()
    }

    /// The row of one: its runner and its word, as a row of a table's folder says them; its format, its file's ending, as every row's
    /// (#435); its size and its time, its folder's, which a start brings whole. What it does goes by its name, as for a GGUF whose
    /// header no one read. Nothing goes with it: no projector, no draft — a start of a build refuses a draft layer — and no llama.cpp
    /// settings of its family. It is no GGUF and says no header (`ggufMeta`). A trial takes none (`ModelKinds::of_row`): its format is
    /// no package's (epic #527).
    fn row(&self, file: &FieldFile) -> Value {
        let (size, mtime) = ModelArtifacts::folder_weight(&self.root.join(file.folder));
        let mut family = ModelListing::detect_family(&file.path);
        let (capability, _) = ModelListing::what_it_does(&file.path, &json!({}), false, &mut family);
        // A name with no ending says no format: null, not a word.
        let format = Path::new(&file.path).extension().map(|ending| ending.to_string_lossy().to_lowercase());
        json!({
            "path": file.path, "name": RelPath::name(&file.path), "kind": "model", "format": format,
            "runner": file.runner, "word": file.word,
            "size": size, "sizeGb": ModelListing::size_gb(size), "mtime": mtime,
            // absent-ok: a file with no time reads as old.
            "fresh": self.fresh.get(&file.path).cloned().unwrap_or_default(),
            "capability": capability, "compatibleMmprojs": [], "suggestedMmproj": "", "compatibleDrafts": [], "suggestedDraft": "",
            "hasMtpBuiltin": false, "detectedFamily": family,
        })
    }
}
