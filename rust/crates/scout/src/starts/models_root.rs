//! Where a command cell's line finds the models: the `LLAMA_MODELS_DIR` a start exports, said by this scout at the start (issue #228).
//!
//! The controller's lines name a model of the library under one shell word, `"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}"/`
//! (its `MODELS_ROOT`, issue #214), and leave the root to the start: the controller does not know where the library lies on a machine, its
//! own path is not the machine's. A start with a model file is told the folder that file came to here — the line used to fall back to
//! `~/llama.cpp/models` while the download went to the cache, and the two never met. A start that names no model file — whisper's and
//! translate's when the controller holds no folder of theirs to bring, and every other command whose engine finds its model by itself — is
//! told the library of this machine: this
//! scout's own word on it (`CacheOff::library`, found by its mark or named by the operator), the one its report carries as
//! `modelCache.library`. One rule for every start, by what the start names, and no engine is named in it. Until #228 such a start was told
//! nothing, and whisper kept a copy of its model of its own in the fallback folder, beside the library's (measured in #178: 1.6 GB, the same
//! snapshot as the library's `whisper/`).
//!
//! What is not said, and the line keeps the root it names itself, as before: a library this machine does not know, and one that carries no
//! mark of the caravan now. A share that is not mounted leaves the bare folder it mounts on, and a cache written there would lie on the
//! machine's own disk, hidden under the share once it is back. The scout's log says which. A value the operator set is exported by the
//! start line itself and wins over all of this.
//!
//! Whisper and NLLB start offline and check the folder they open. A start that brings the model's library folder reads it under that
//! folder's root; one that brings none reads the model's folder in the library this rule gives it, or refuses in words. Until #436 such a
//! start read the cache of before there, `whisper/` or `translate/` of the library, while the model's folder was not there.

use rules::Coerce;
use std::path::Path;

/// Where a start's line finds the models, and how this scout came to it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ModelsRoot {
    /// The folder the start's first model file sits under here: the model cache, the SSD cache, the view of the library or the library.
    UnderItsFile(String),
    /// A start that names no model file, told the library of this machine.
    Library(String),
    /// A start that names no model file, on a machine that knows no library.
    NoLibrary,
    /// A start that names no model file, on a machine whose library carries no mark of the caravan now.
    LibraryAway(String),
    /// A model file named by its full path, or held where its path does not end: the line names the file itself.
    NotUnderItsFile,
}

impl ModelsRoot {
    /// The variable it is said in.
    pub(crate) const VARIABLE: &'static str = "LLAMA_MODELS_DIR";

    /// The root of a start that asks for `files` and holds the first of them at `held`, on a machine whose library is `library`; `marked`
    /// looks at the top of a folder for the caravan's mark. A start with a file never reads the library by this: its root is its file's.
    pub(crate) fn of(files: &[String], held: Option<&str>, library: Option<&Path>, marked: impl Fn(&Path) -> bool) -> Self {
        let Some(raw) = files.first() else {
            return match library {
                None => Self::NoLibrary,
                Some(folder) if marked(folder) => Self::Library(folder.display().to_string()),
                Some(folder) => Self::LibraryAway(folder.display().to_string()),
            };
        };
        held.and_then(|held| Self::under(raw, held)).map_or(Self::NotUnderItsFile, Self::UnderItsFile)
    }

    /// The folder `model_abs` lies under, as `model_raw` names the model below it: `/cache` of `a/b.gguf` held at `/cache/a/b.gguf`.
    fn under(model_raw: &str, model_abs: &str) -> Option<String> {
        let raw = Coerce::strip(model_raw).trim_matches('/');
        if raw.is_empty() || model_abs.is_empty() || Path::new(model_raw).is_absolute() {
            return None;
        }
        let path = model_abs.trim_end_matches('/');
        let root = path.strip_suffix(raw)?.strip_suffix('/')?;
        Some(if root.is_empty() { "/".to_string() } else { root.to_string() })
    }

    /// What the start exports as `LLAMA_MODELS_DIR`; none, and the line keeps the root it names itself.
    pub(crate) fn word(&self) -> Option<&str> {
        match self {
            Self::UnderItsFile(root) | Self::Library(root) => Some(root),
            Self::NoLibrary | Self::LibraryAway(_) | Self::NotUnderItsFile => None,
        }
    }

    /// What the scout's log says of it for the cell `id`: a start that names no model file says where its line reads, or why its line
    /// keeps its own root. A start with a file says nothing new: its root has always followed its file.
    pub(super) fn said(&self, id: &str) -> Option<String> {
        let words = match self {
            Self::Library(root) => {
                format!("names no model file: its line reads the library of this machine, {}={root}", Self::VARIABLE)
            }
            Self::NoLibrary => {
                "names no model file, and this machine knows no library: its line keeps the root it names itself".to_string()
            }
            Self::LibraryAway(root) => format!(
                "names no model file, and the library named here, {root}, carries no mark of the caravan now (not mounted?): its line keeps the root it names itself"
            ),
            Self::UnderItsFile(_) | Self::NotUnderItsFile => return None,
        };
        Some(format!("[llama-node] {id} {words}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const LIBRARY: &str = "/mnt/library";

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    /// The library of the tests, found with its mark or without it.
    fn library_marked(marked: bool) -> impl Fn(&Path) -> bool {
        move |folder: &Path| marked && folder == Path::new(LIBRARY)
    }

    #[test]
    fn a_start_with_a_file_reads_under_the_folder_its_file_came_to() {
        let root = |raw: &str, held: &str| ModelsRoot::of(&files(&[raw]), Some(held), None, library_marked(false));
        assert_eq!(root("a/b.gguf", "/cache/a/b.gguf"), ModelsRoot::UnderItsFile("/cache".to_string()));
        assert_eq!(root("a/b.gguf", "/a/b.gguf"), ModelsRoot::UnderItsFile("/".to_string()));
        assert_eq!(root("a/b.gguf", "/cache/a/b.gguf/"), ModelsRoot::UnderItsFile("/cache".to_string()), "a folder model");
        assert_eq!(root("/abs/b.gguf", "/abs/b.gguf"), ModelsRoot::NotUnderItsFile, "named by its full path");
        assert_eq!(root("a/b.gguf", "/elsewhere/c.gguf"), ModelsRoot::NotUnderItsFile, "held where its path does not end");
        assert_eq!(root("a/b.gguf", ""), ModelsRoot::NotUnderItsFile);
        assert_eq!(ModelsRoot::of(&files(&["a/b.gguf"]), None, None, library_marked(false)), ModelsRoot::NotUnderItsFile);
        assert_eq!(root("a/b.gguf", "/cache/a/b.gguf").word(), Some("/cache"));
        assert_eq!(root("a/b.gguf", "/cache/a/b.gguf").said("c1"), None, "a start with a file says nothing new");
    }

    /// Issue #228: a start of whisper or translate that brings no folder names no model file, and its line reads the model's folder under
    /// its root. The library of the machine is that root, said the same for every start that names no file: the rule names no engine.
    #[test]
    fn a_start_that_names_no_model_file_reads_the_library_of_its_machine() {
        let library = PathBuf::from(LIBRARY);
        let root = ModelsRoot::of(&[], None, Some(&library), library_marked(true));
        assert_eq!(root, ModelsRoot::Library(LIBRARY.to_string()));
        assert_eq!(root.word(), Some(LIBRARY), "negative: a start of no file is not left to the folder its line falls back to");
        assert_eq!(
            root.said("c22005").as_deref(),
            Some(
                "[llama-node] c22005 names no model file: its line reads the library of this machine, LLAMA_MODELS_DIR=/mnt/library"
            )
        );
    }

    #[test]
    fn a_start_with_a_file_is_never_given_the_library_for_it() {
        let library = PathBuf::from(LIBRARY);
        let of = |raw: &str, held: &str| ModelsRoot::of(&files(&[raw]), Some(held), Some(&library), library_marked(true));
        assert_eq!(
            of("a/b.gguf", "/cache/a/b.gguf"),
            ModelsRoot::UnderItsFile("/cache".to_string()),
            "its file's folder, not the library"
        );
        assert_eq!(of("/abs/b.gguf", "/abs/b.gguf"), ModelsRoot::NotUnderItsFile, "a root nobody can tell is not guessed at");
    }

    #[test]
    fn no_library_or_one_without_its_mark_leaves_the_line_its_own_root_and_says_so() {
        let none = ModelsRoot::of(&[], None, None, library_marked(true));
        assert_eq!((&none, none.word()), (&ModelsRoot::NoLibrary, None), "no library known here: the line keeps its fallback");
        assert!(none.said("c1").is_some_and(|words| words.contains("this machine knows no library")), "{none:?}");
        let library = PathBuf::from(LIBRARY);
        let away = ModelsRoot::of(&[], None, Some(&library), library_marked(false));
        assert_eq!(away, ModelsRoot::LibraryAway(LIBRARY.to_string()));
        assert_eq!(away.word(), None, "a share not mounted is not a root: a cache written there would hide under the share");
        assert!(away.said("c1").is_some_and(|words| words.contains("/mnt/library, carries no mark")), "{away:?}");
    }
}
