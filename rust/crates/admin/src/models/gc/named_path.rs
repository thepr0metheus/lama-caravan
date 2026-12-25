//! One place a saved slot names a model's path at, read and written back the way the cell wrote it: the clean-up counts by it, and a
//! rename inside a store rewrites by it (`ModelGc::named_paths`).

use rules::{Coerce, StorePath};
use serde_json::{Value, json};

/// One place a saved slot names a model's path at: the slot's own `model` (`field` none), or a field of its config. `head` and `tail` are
/// what stands around the path in its words — the leading slashes a reference is read past, the models folder's root before the model
/// its runner's field names and the slashes after it — so that a path that follows a rename is written back the way the cell wrote it. The path
/// itself is read plain (`StorePath::plain`, #763), here and nowhere else: a build that writes `./M/x` or `M/a/../x` starts by the file `M/x`, and
/// is asked about by that name.
pub(super) struct NamedPath {
    pub(super) field: Option<&'static str>,
    head: String,
    pub(super) rel: String,
    tail: String,
}

impl NamedPath {
    /// `path`, said with `head` before it and `tail` after it; none when nothing is left of it.
    fn of(field: Option<&'static str>, head: &str, path: &str, tail: &str) -> Option<Self> {
        let rel = StorePath::plain(path.trim_start_matches('/'));
        (!rel.is_empty()).then(|| Self { field, head: head.to_string(), rel, tail: tail.to_string() })
    }

    /// A path as a reference is read (`References::add`): the words, the slashes at their ends aside.
    pub(super) fn read(field: Option<&'static str>, value: Option<&Value>) -> Option<Self> {
        let said = Coerce::stripped(value);
        let path = said.trim_matches('/');
        let (head, tail) = said.split_once(path)?;
        Self::of(field, head, path, tail)
    }

    /// The model a runner's field names (`RunnerRow::model_field`, any package's, #437): a path of the models folder, or a place in it as
    /// the form says it; a repository's id of that shape names nothing there, and keeps nothing. A path elsewhere on the disk is none of
    /// the store's.
    pub(super) fn model_field(field: &'static str, value: Option<&Value>, models_root: &str) -> Option<Self> {
        let said = Coerce::stripped(value);
        let path = said.trim_end_matches('/');
        let tail = said.strip_prefix(path)?;
        let root = format!("{models_root}/");
        let (head, rel) = match path.strip_prefix(&root) {
            Some(rel) => (root.as_str(), rel),
            None if !path.starts_with('/') => ("", path),
            None => return None,
        };
        Self::of(Some(field), head, rel, tail)
    }

    /// Its words with `rel` for the path.
    pub(super) fn words(&self, rel: &str) -> Value {
        json!(format!("{}{rel}{}", self.head, self.tail))
    }
}
