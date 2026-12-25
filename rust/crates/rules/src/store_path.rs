//! A model's place in a store, and the place of a machine's copy of it: the path from the store's root, as a cell names it. The one fact
//! of what keys a copy (issue #216): a machine's model cache and its SSD cache keep a store's file under that very path, so a copy belongs to
//! the file whose path it carries, and follows it when the file's path changes. The controller's rename of a path inside one store, its
//! deletion of the copies a library deletion takes, and a scout's renaming of its copies all read it here: a second reading of "lies in"
//! would let one side follow a rename the other side never sees.

use crate::model_files::ModelFiles;

/// The rule.
pub struct StorePath;

impl StorePath {
    /// `raw` as a path inside a store: its parts joined by one slash, with the slashes at its ends and the spaces around it gone; `None` when a
    /// part is empty, `.`, `..` or hidden (`ModelFiles::hidden`: the store's own files and the system's), or nothing is left: what climbs
    /// out of a store, or names its mark, is no place of a model.
    pub fn clean(raw: &str) -> Option<String> {
        let trimmed = raw.trim().trim_matches('/');
        if trimmed.is_empty() {
            return None;
        }
        let parts: Vec<&str> = trimmed.split('/').collect();
        let sound = parts.iter().all(|part| !part.is_empty() && *part != "." && *part != ".." && !ModelFiles::hidden(part));
        sound.then(|| parts.join("/"))
    }

    /// `raw` with nothing in it that leads nowhere: no empty part, no `.`, no folder it steps out of again. `./M/x`, `M//x` and `M/a/../x` are
    /// `M/x`: a start reads that file by each of them, and its copy is kept under the plain one (issue #763). Two paths are compared in this form.
    /// A step above the beginning stays, so what climbs out of a store is no place in it; a root (`/`) stays too. Only a whole part is a step:
    /// `x..` and `.x` are names, and no letter changes.
    pub fn plain(raw: &str) -> String {
        let mut parts: Vec<&str> = Vec::new();
        for part in raw.split('/') {
            match part {
                "" | "." => {}
                ".." if parts.last().is_some_and(|last| *last != "..") => drop(parts.pop()),
                part => parts.push(part),
            }
        }
        let root = if raw.starts_with('/') { "/" } else { "" };
        format!("{root}{}", parts.join("/"))
    }

    /// What follows `place` in `path`: "" for the place itself, "/…" for what lies under it; `None` when `path` lies elsewhere, a name that
    /// only starts the same among it (`Q4_K_M-extra` is not in `Q4_K_M`).
    fn rest<'path>(path: &'path str, place: &str) -> Option<&'path str> {
        path.strip_prefix(place).filter(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// Whether `path` is `place` or lies under it: a folder holds what is under it, and a name that only starts the same is another place.
    /// What the machines say of their copies of a path is counted by this (issue #240: `ModelCache::copies_at`), and so is what a rename takes
    /// along — one reading, so the question and the rename cannot part.
    pub fn lies_in(path: &str, place: &str) -> bool {
        Self::rest(path, place).is_some()
    }

    /// Where `path` is once `from` became `to`; `None` when it does not lie in `from`, and stays where it was.
    pub fn moved(path: &str, from: &str, to: &str) -> Option<String> {
        Self::rest(path, from).map(|rest| format!("{to}{rest}"))
    }

    /// The ending of the name `path` ends in: from the last dot of its last part (".gguf"), "" for a name with no dot. A listing knows a
    /// model file by its ending, byte for byte (`.gguf`, `.basalt`): every store's listing and the models list read it so.
    pub fn ending(path: &str) -> &str {
        let name = path.rsplit('/').next().unwrap_or(path);
        name.rfind('.').and_then(|dot| name.get(dot..)).unwrap_or("")
    }

    /// Whether a file renamed from `from` to `to` keeps its ending, byte for byte (issue #238). A model file renamed out of it drops out of
    /// every listing — `x.gguf` that became `x`, or `x.GGUF` — while the cells that named it follow it to a name no page shows. The
    /// browser asks the same before it sends a rename (`static/js/model-rename.js`): both are held to `contract/store_rename.json`.
    pub fn keeps_ending(from: &str, to: &str) -> bool {
        Self::ending(from) == Self::ending(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_inside_a_store_is_its_parts_and_nothing_that_climbs_out_or_hides() {
        for (raw, want) in [
            ("M/a/Q4_K_M", Some("M/a/Q4_K_M")),
            (" /M/a/Q4_K_M/ ", Some("M/a/Q4_K_M")),
            ("M/a/x.gguf", Some("M/a/x.gguf")),
            ("M", Some("M")),
            ("M//a", None),
            ("M/./a", None),
            ("M/../a", None),
            ("..", None),
            ("M/.caravan-store.json", None),
            (".caravan-imports/x", None),
            ("M/@eaDir/x", None),
            ("M/#recycle", None),
            ("", None),
            (" / ", None),
        ] {
            assert_eq!(StorePath::clean(raw).as_deref(), want, "{raw:?}");
        }
    }

    #[test]
    fn a_path_is_plain_without_what_leads_nowhere_in_it() {
        for (raw, want) in [
            ("M/a/x.gguf", "M/a/x.gguf"),
            ("./M/a/x.gguf", "M/a/x.gguf"),
            ("M//a///x.gguf", "M/a/x.gguf"),
            ("M/./a/./x.gguf", "M/a/x.gguf"),
            ("M/b/../a/x.gguf", "M/a/x.gguf"),
            ("M/b/c/../../a/x.gguf", "M/a/x.gguf"),
            ("M/a/Q4/", "M/a/Q4"),
            ("/mnt//models/M/b/..", "/mnt/models/M"),
            ("../M/x.gguf", "../M/x.gguf"),
            ("M/../../x.gguf", "../x.gguf"),
            ("../../x.gguf", "../../x.gguf"),
            ("Qwen..x/.hidden/a../..b/...", "Qwen..x/.hidden/a../..b/..."),
            ("m/A x/ ё.gguf", "m/A x/ ё.gguf"),
            ("M/..", ""),
            ("", ""),
        ] {
            assert_eq!(StorePath::plain(raw), want, "{raw:?}");
            assert_eq!(StorePath::plain(want), want, "said twice: {raw:?}");
        }
    }

    #[test]
    fn a_folder_holds_what_is_under_it_and_a_longer_name_is_another_place() {
        assert!(StorePath::lies_in("M/a/Q4_K_M", "M/a/Q4_K_M"), "a place lies in itself");
        assert!(StorePath::lies_in("M/a/Q4_K_M/x.gguf", "M/a/Q4_K_M"));
        assert!(StorePath::lies_in("M/a/Q4_K_M/sub/x.gguf", "M/a"));
        assert!(!StorePath::lies_in("M/a/Q4_K_M-extra/x.gguf", "M/a/Q4_K_M"), "a name that only starts the same");
        assert!(!StorePath::lies_in("M/a", "M/a/Q4_K_M"), "a folder does not lie in what it holds");
        assert!(!StorePath::lies_in("N/a/Q4_K_M/x.gguf", "M/a/Q4_K_M"));
    }

    #[test]
    fn a_copy_follows_its_file_to_the_new_path_and_what_lay_elsewhere_stays() {
        let (from, to) = ("M/a/UD-IQ4_XS", "M/a/UD-IQ4_XS-3");
        assert_eq!(StorePath::moved("M/a/UD-IQ4_XS", from, to).as_deref(), Some("M/a/UD-IQ4_XS-3"), "the folder itself");
        assert_eq!(
            StorePath::moved("M/a/UD-IQ4_XS/x-00002-of-00003.gguf", from, to).as_deref(),
            Some("M/a/UD-IQ4_XS-3/x-00002-of-00003.gguf"),
            "every part under it"
        );
        assert_eq!(StorePath::moved("M/a/UD-IQ4_XS-3/x.gguf", from, to), None, "what only starts the same stays");
        assert_eq!(StorePath::moved("M/a/IQ4_XS/x.gguf", from, to), None, "a sibling stays");
        assert_eq!(StorePath::moved("M/a/x.gguf", "M/a/x.gguf", "M/b/x.gguf").as_deref(), Some("M/b/x.gguf"), "a file by itself");
    }

    #[test]
    fn the_ending_is_the_last_name_from_its_last_dot() {
        for (path, want) in [
            ("M/a/Q4/x.gguf", ".gguf"),
            ("M/a/Q4/x.tar.gguf", ".gguf"),
            ("x.basalt", ".basalt"),
            ("M/a.b/x", ""),
            ("M/a/Q4", ""),
            ("", ""),
        ] {
            assert_eq!(StorePath::ending(path), want, "{path:?}");
        }
    }
}
