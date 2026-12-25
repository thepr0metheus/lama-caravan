//! Which folders are models in their own right. A model is not always one file: a hub cache is a directory of blobs with a tree of links over it; a checkpoint is a directory of shards; a folder a package's table of models names is one model of its runner (#437). The manager, the mover and the library walk all have to agree on where such a folder starts, otherwise the page offers to move half of one. Nothing here opens a file.
//!
//! A model of one file is of a format the packages declare (`RunnerRegistry::weight_formats`, the rule `rules::WeightFormats`, #435) or of
//! an ending the operator added (#722): the program writes none of them but GGUF, the library's own, and a scout's look at a folder counts
//! by the same words.

use rules::{ModelFiles, TableFolders};
use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The rule.
pub struct ModelArtifacts;

impl ModelArtifacts {
    /// Names no walk here looks into (`rules::ModelFiles`): dotfiles, Synology's #recycle and @eaDir, and macOS's "._name" shadows on a share.
    pub fn hidden(name: &str) -> bool {
        ModelFiles::hidden(name)
    }

    /// The kind of model a directory is by itself (`rules::ModelFiles`): the kind the controller tells for a folder a package's table
    /// names (`tables`, #437: `table` since #438), "safetensors", "hf-cache" (`ModelFiles::HUB_CACHE`), or "" for an ordinary folder.
    pub fn kind<'t>(rel: &str, names: &[String], tables: &'t TableFolders) -> &'t str {
        ModelFiles::folder_kind(rel, names, tables)
    }

    fn listed(folder: &Path) -> (Vec<String>, Vec<String>) {
        let (mut folders, mut files) = (Vec::new(), Vec::new());
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(name);
            } else {
                files.push(name);
            }
        }
        (folders, files)
    }

    /// Every model folder under `root`, outermost first, as (relpath, kind), a folder the packages' tables name (`tables`, #437) one model
    /// of its runner whatever it holds. Outermost only: a hub cache holds snapshot directories full of .safetensors links, and a voice's
    /// folder of weights folders of its own; naming them too would put a part of a model beside the model.
    pub fn dirs(root: &Path, tables: &TableFolders) -> Vec<(String, String)> {
        let mut found = Vec::new();
        Self::walk_dirs(root, "", tables, &mut found);
        found
    }

    fn walk_dirs(folder: &Path, rel: &str, tables: &TableFolders, found: &mut Vec<(String, String)>) {
        let (mut folders, files) = Self::listed(folder);
        let shown: Vec<String> = files.into_iter().filter(|name| !Self::hidden(name)).collect();
        let kind = Self::kind(rel, &shown, tables);
        if !kind.is_empty() {
            found.push((rel.to_string(), kind.to_string()));
            return;
        }
        folders.retain(|name| !Self::hidden(name));
        folders.sort();
        for name in folders {
            let inner = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            Self::walk_dirs(&folder.join(&name), &inner, tables, found);
        }
    }

    /// What a folder weighs and when it last changed, as a copy of it would weigh, so links count for nothing: a hub cache keeps every blob twice, once as a link under snapshots/.
    pub fn folder_weight(root: &Path) -> (i64, i64) {
        let (mut size, mut mtime) = (0, 0);
        Self::weigh(root, &mut size, &mut mtime);
        (size, mtime)
    }

    fn weigh(folder: &Path, size: &mut i64, mtime: &mut i64) {
        let (folders, files) = Self::listed(folder);
        for name in files.iter().filter(|name| !Self::hidden(name)) {
            let Ok(meta) = std::fs::symlink_metadata(folder.join(name)) else {
                continue;
            };
            if meta.file_type().is_file() {
                *size += meta.size() as i64;
                *mtime = (*mtime).max(meta.mtime());
            }
        }
        for name in folders.iter().filter(|name| !Self::hidden(name)) {
            Self::weigh(&folder.join(name), size, mtime);
        }
    }

    /// The set of a walk's folders, for a caller that asks "is this inside one".
    pub fn inside(rel: &str, dirs: &BTreeSet<String>) -> bool {
        dirs.iter().any(|dir| rel == dir || rel.strip_prefix(dir.as_str()).is_some_and(|rest| rest.starts_with('/')))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cache_is_one_model_and_a_root_is_none() {
        let names = |list: &[&str]| list.iter().map(|name| (*name).to_string()).collect::<Vec<_>>();
        let none = TableFolders::none();
        assert_eq!(ModelArtifacts::kind("", &names(&["a.safetensors"]), &none), "");
        assert_eq!(ModelArtifacts::kind("whisper/models--a--b", &names(&[]), &none), "hf-cache");
        assert_eq!(ModelArtifacts::kind("hub/models--a--b", &names(&[]), &none), "hf-cache");
        assert_eq!(ModelArtifacts::kind("m/a/b", &names(&["x.safetensors"]), &none), "safetensors");
        assert_eq!(ModelArtifacts::kind("m/a/b", &names(&["x.gguf"]), &none), "");
    }

    #[test]
    fn only_the_outermost_folder_is_named_and_links_weigh_nothing() {
        let root = std::env::temp_dir().join(format!("artifacts-{}", std::process::id()));
        let snap = root.join("whisper/models--a--b/snapshots/s");
        std::fs::create_dir_all(&snap).unwrap();
        std::fs::write(root.join("whisper/models--a--b/blob"), b"12345").unwrap();
        std::os::unix::fs::symlink(root.join("whisper/models--a--b/blob"), snap.join("model.safetensors")).unwrap();
        std::fs::create_dir_all(root.join(".hidden/m")).unwrap();
        std::fs::write(root.join(".hidden/m/x.safetensors"), b"1").unwrap();
        assert_eq!(
            ModelArtifacts::dirs(&root, &TableFolders::none()),
            [("whisper/models--a--b".to_string(), "hf-cache".to_string())]
        );
        assert_eq!(ModelArtifacts::folder_weight(&root.join("whisper")).0, 5);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
