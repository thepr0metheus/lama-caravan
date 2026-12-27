//! A walk under a folder, as `Path.rglob` makes it: links to folders are not followed.

use rules::StorePath;
use std::path::{Path, PathBuf};

/// What a walk met at a path and does not go into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Met {
    /// A file.
    File,
    /// A link, to a file or to a folder: it is not gone through.
    Link,
    /// A folder that does not read: what lies in it is not known, and that is not nothing (#768).
    Closed,
}

/// The walks.
pub struct Walker;

impl Walker {
    /// Every path under `root` whose name ends in `suffix`, in path order.
    pub fn ending_in(root: &Path, suffix: &str) -> Vec<PathBuf> {
        Self::ending_in_any(root, &[suffix])
    }

    /// Every path under `root` whose name ends in any of `suffixes`, as written, in path order: the endings of the formats of one weight
    /// file (`rules::WeightFormats::endings`) among them.
    pub fn ending_in_any<S: AsRef<str>>(root: &Path, suffixes: &[S]) -> Vec<PathBuf> {
        let mut out = Vec::new();
        Self::walk(root, suffixes, &mut out);
        out.sort();
        out
    }

    fn walk<S: AsRef<str>>(folder: &Path, suffixes: &[S], out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                Self::walk(&path, suffixes, out);
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if suffixes.iter().any(|suffix| name.ends_with(suffix.as_ref())) {
                out.push(path);
            }
        }
    }

    /// Every path under `root` the walk does not go into, in path order, and what it met there.
    pub fn files(root: &Path) -> Vec<(PathBuf, Met)> {
        let mut out = Vec::new();
        Self::files_in(root, &mut out);
        out.sort_by(|one, other| one.0.cmp(&other.0));
        out
    }

    fn files_in(folder: &Path, out: &mut Vec<(PathBuf, Met)>) {
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            // Gone since the folder around it was read, or never there: nothing lies in it.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => return out.push((folder.to_path_buf(), Met::Closed)),
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => Self::files_in(&entry.path(), out),
                Ok(kind) => out.push((entry.path(), if kind.is_symlink() { Met::Link } else { Met::File })),
                // Gone since the folder was read.
                Err(_) => {}
            }
        }
    }

    /// How many files lie under `folder`, in its folders too, hidden ones and the rest of a broken download among them: what a deletion of it erases (#787). A
    /// link is no file. An error where one of the folders does not read: what was counted by then is not the number.
    pub fn count(folder: &Path) -> std::io::Result<usize> {
        let mut files = 0;
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                files += Self::count(&entry.path())?;
            } else if kind.is_file() {
                files += 1;
            }
        }
        Ok(files)
    }

    /// `rel` of a path under `root`, in the one spelling every store speaks.
    pub fn relative(path: &Path, root: &Path) -> Option<String> {
        path.strip_prefix(root).ok().map(|rel| rel.to_string_lossy().into_owned())
    }
}

/// `Path.resolve()`: the real place of what is there, and for what is not, the path with its `..` worked out.
pub struct Resolved;

impl Resolved {
    /// `rel` under `root`, resolving existing ancestors too: a not-yet-created upload can already leave its store through a parent symlink.
    pub fn under(root: &Path, rel: &str) -> PathBuf {
        let wanted = root.join(rel);
        let mut existing = wanted.as_path();
        let mut rest = Vec::new();
        let resolved = loop {
            if let Ok(mut real) = std::fs::canonicalize(existing) {
                for part in rest.iter().rev() {
                    real.push(part);
                }
                break real;
            }
            match (existing.file_name(), existing.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    existing = parent;
                }
                _ => break wanted.clone(),
            }
        };
        Self::by_words(&resolved)
    }

    /// `path` with its `.` and `..` worked out by its words alone: nothing of it is looked at on the disk.
    pub fn by_words(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                std::path::Component::CurDir => {}
                other => out.push(other),
            }
        }
        out
    }
}

/// `pathlib`'s reading of a relative path's text.
pub struct RelPath;

impl RelPath {
    /// `str(Path(rel).parent)`: "." for a name with no folder.
    pub fn parent(rel: &str) -> String {
        rel.rsplit_once('/').map_or_else(|| ".".to_string(), |(head, _)| head.to_string())
    }

    /// `str(Path(rel).parent / name)`.
    pub fn sibling(rel: &str, name: &str) -> String {
        let parent = Self::parent(rel);
        if parent == "." { name.to_string() } else { format!("{parent}/{name}") }
    }

    /// `Path(rel).name`.
    pub fn name(rel: &str) -> &str {
        rel.rsplit('/').next().unwrap_or(rel)
    }

    /// Whether `name` ends as a file's does, in a dot and a word: `x.gguf`, `x.bin`. The name of a model's folder does not, though it may say a number:
    /// `Q4_K_M`, `4.0bpw`.
    pub fn ends_as_a_file(name: &str) -> bool {
        StorePath::ending(name).strip_prefix('.').is_some_and(|word| word.starts_with(char::is_alphabetic))
    }

    /// The hub repository a library-relative model path came from: `<model>/<author>/…` on the disk is `<author>/<model>` on the hub.
    /// Empty when the path names no repository: a file of the library's root, a path outside it, a Hugging Face cache folder
    /// (`models--author--repo`, which is a download's folders and not a model's), or an author folder of `default` — the hub's word for a
    /// revision, not an author. The freshness watcher asks the hub by this word (`models/watch.rs`), and the token counters fold every
    /// quant of one model into one row by it (issue #184): both are sums over the same disk, and two answers to that question is how one
    /// fleet gets two sums for one file. The board's link under a model's name (`static/js/library-path.js`, `LibraryPath.hfRepo`) asks
    /// the same shape for one path to address /hf with; it stays there, since a page whose answer is a query has nothing to prune.
    pub fn repository(rel: &str) -> String {
        if rel.is_empty() || rel.starts_with('/') {
            return String::new();
        }
        let parts: Vec<&str> = rel.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        let (Some(model), Some(author), true) = (parts.first(), parts.get(1), parts.len() >= 3) else {
            return String::new();
        };
        if *author == "default" || model.starts_with("models--") || author.starts_with("models--") {
            return String::new();
        }
        format!("{author}/{model}")
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_finds_by_the_name_as_written_in_path_order_and_a_link_is_not_gone_through() {
        let folder = crate::tests::TestFolder::new("walk-rules");
        let root = &folder.path;
        std::fs::create_dir_all(root.join("b/deep")).unwrap();
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(root.join("dir.gguf")).unwrap();
        for file in
            ["b/deep/x.gguf", "a/y.gguf", "a/UPPER.GGUF", "a/z.gguf.part", "a/.gguf", "dir.gguf/inner.gguf", "a/notes.txt"]
        {
            std::fs::write(root.join(file), b"x").unwrap();
        }
        std::os::unix::fs::symlink("b", root.join("linked")).unwrap();
        std::os::unix::fs::symlink("a/y.gguf", root.join("file-link.gguf")).unwrap();
        std::os::unix::fs::symlink("nowhere", root.join("dead.gguf")).unwrap();
        let found: Vec<String> =
            Walker::ending_in(root, ".gguf").iter().map(|path| Walker::relative(path, root).unwrap()).collect();
        assert_eq!(
            found,
            ["a/.gguf", "a/y.gguf", "b/deep/x.gguf", "dead.gguf", "dir.gguf", "dir.gguf/inner.gguf", "file-link.gguf"],
            "a link to a folder is not walked; a link to a file and a dead one are found, and the reader looks at them; the upper case is another name"
        );
        assert_eq!(Walker::ending_in(&root.join("nothing-here"), ".gguf"), Vec::<std::path::PathBuf>::new());
        let files: Vec<(String, Met)> =
            Walker::files(root).iter().map(|(path, met)| (Walker::relative(path, root).unwrap(), *met)).collect();
        let links: Vec<&str> = files.iter().filter(|(_, met)| *met == Met::Link).map(|(path, _)| path.as_str()).collect();
        assert_eq!(links, ["dead.gguf", "file-link.gguf", "linked"], "every link, and none is gone through");
        assert_eq!(files.len(), 3 + 7, "and every file of any ending: no folder, though its name ends as a file's");
    }

    #[test]
    fn the_files_of_a_folder_are_counted_to_the_last_or_not_at_all() {
        use std::os::unix::fs::PermissionsExt;
        let folder = crate::tests::TestFolder::new("walk-count");
        let root = &folder.path;
        for file in ["model/config.json", "model/.marks", "model/a/b/x.bin", "model/a/y.gguf.part", "model/.cut/z", "beside.gguf"]
        {
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join(file), b"x").unwrap();
        }
        std::fs::create_dir_all(root.join("model/a/empty")).unwrap();
        std::os::unix::fs::symlink("config.json", root.join("model/file-link.json")).unwrap();
        std::os::unix::fs::symlink("..", root.join("model/up")).unwrap();
        std::os::unix::fs::symlink("nowhere", root.join("model/dead")).unwrap();
        let count = |rel: &str| Walker::count(&root.join(rel)).ok();
        assert_eq!(count("model"), Some(5), "in its folders, hidden and broken off too; no link, and nothing beside the folder");
        assert_eq!(count("model/a/empty"), Some(0), "nothing lies in it, and that is known");
        assert_eq!(count("gone"), None, "not there");
        assert_eq!(count("beside.gguf"), None, "a file is no folder");
        let may = |mode: u32| std::fs::set_permissions(root.join("model/a/b"), std::fs::Permissions::from_mode(mode)).unwrap();
        may(0o000);
        // The system's own account reads a closed folder too.
        let (is_closed, said) = (std::fs::read_dir(root.join("model/a/b")).is_err(), count("model"));
        may(0o755);
        assert!(!is_closed || said.is_none(), "a folder in it does not read: {said:?} is what was counted, and not the number");
    }

    #[test]
    fn a_path_left_out_of_a_walk_has_no_relative_name() {
        assert_eq!(Walker::relative(Path::new("/a/b/c"), Path::new("/a")), Some("b/c".to_string()));
        assert_eq!(Walker::relative(Path::new("/x/c"), Path::new("/a")), None);
    }

    #[test]
    fn a_path_is_resolved_with_its_steps_back_worked_out_where_it_is_not_there() {
        let folder = crate::tests::TestFolder::new("walk-resolved");
        std::fs::create_dir(folder.path.join("real")).unwrap();
        std::os::unix::fs::symlink("real", folder.path.join("link")).unwrap();
        assert_eq!(Resolved::under(&folder.path, "link"), folder.path.join("real"), "the real place of what is there");
        assert_eq!(Resolved::under(&folder.path, "a/../b/c"), folder.path.join("b/c"), "what is not there");
        assert_eq!(
            Resolved::under(&folder.path, "../x"),
            folder.path.parent().unwrap().join("x"),
            "and a step out stays a step out, for the caller to refuse"
        );
    }

    #[test]
    fn a_relative_path_reads_as_pathlib_has_it() {
        assert_eq!(RelPath::parent("a.gguf"), ".");
        assert_eq!(RelPath::parent("a/b/c.gguf"), "a/b");
        assert_eq!(RelPath::sibling("a", "default"), "default");
        assert_eq!(RelPath::sibling("a/b", "default"), "a/default");
        assert_eq!(RelPath::name("a/b.gguf"), "b.gguf");
    }

    #[test]
    fn a_name_that_ends_in_a_dot_and_a_word_is_a_file_s() {
        for file in ["x.gguf", "x-Q4_K_M.gguf", "x.bin", "a.b.X", "4.0bpw.pack"] {
            assert!(RelPath::ends_as_a_file(file), "{file}");
        }
        for folder in ["default", "Q4_K_M", "4.0bpw", "v1.5", "x.", ""] {
            assert!(!RelPath::ends_as_a_file(folder), "negative: {folder:?}");
        }
    }

    #[test]
    fn a_walk_by_several_endings_merges_them_in_path_order() {
        let folder = crate::tests::TestFolder::new("walk-any");
        let root = &folder.path;
        for file in ["b/x.basalt", "a/y.gguf", "a/z.txt", "a/w.BASALT"] {
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join(file), b"x").unwrap();
        }
        let found: Vec<String> =
            Walker::ending_in_any(root, &[".gguf", ".basalt"]).iter().map(|p| Walker::relative(p, root).unwrap()).collect();
        assert_eq!(found, ["a/y.gguf", "b/x.basalt"], "case stays as written; other endings are not walked");
        assert_eq!(Walker::ending_in(root, ".gguf").len(), 1, "the single-ending walk is the same rule");
    }

    #[test]
    fn a_repository_is_the_hub_word_of_a_model_folder_and_nothing_else() {
        let cases = [
            // The shape the library keeps: `<model>/<author>/<quant>/<file>` on the disk is `<author>/<model>` on the hub.
            ("DeepSeek-V4.1-Flash-1017-GGUF/mrfakename/Q8_0/x-00001-of-00010.gguf", "mrfakename/DeepSeek-V4.1-Flash-1017-GGUF"),
            ("Qwen3.8-Flash-Next-GGUF/ISTA-DASLab/IQ3_XXS/", "ISTA-DASLab/Qwen3.8-Flash-Next-GGUF"),
            // A quant folder of `default` is the hub's word for a revision: the author above it still names the repository.
            ("gemma-4-31B-it-GGUF/unsloth/default/mmproj-BF16.gguf", "unsloth/gemma-4-31B-it-GGUF"),
            // No repository: the library's root, a file of it, a path outside it, a cache folder, an author of `default`.
            ("", ""),
            ("x.gguf", ""),
            ("/mnt/models/a/b/x.gguf", ""),
            ("whisper/models--Systran--faster-whisper-small/snapshots/abc/model.bin", ""),
            ("Kimi-K3.1-Pro/default/Q4_K_M/x.gguf", ""),
            ("Kimi-K3.1-Pro/moonshotai", ""),
        ];
        for (path, wanted) in cases {
            assert_eq!(RelPath::repository(path), wanted.to_string(), "of {path:?}");
        }
    }
}
