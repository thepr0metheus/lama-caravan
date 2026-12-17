//! The readings the benchmarks lookup cached, looked through by a model's name. One listing of the folder serves every name a
//! page asks for at once: a machine's page asked once per model, 29 requests at a time when it opened (issue #94).

use regex::Regex;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The cached readings, listed once, in the order of their names.
pub(super) struct BenchShelf<'run> {
    files: Vec<PathBuf>,
    run: &'run Regex,
}

impl<'run> BenchShelf<'run> {
    /// The fewest letters a name is looked up by: fewer would match half the folder.
    pub(super) const LEAST: usize = 3;
    /// The most names one look takes. The page asks for its models in pieces smaller than this; a name past it is not looked up.
    pub(super) const MOST: usize = 100;

    /// The folder's readings, or None when the folder cannot be read: nothing was cached there. `run` is a run of dashes and
    /// underscores, squeezed to one dash on both sides of a comparison.
    pub(super) fn of(folder: &Path, run: &'run Regex) -> Option<Self> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
            .collect();
        files.sort();
        Some(Self { files, run })
    }

    /// `re.sub(r'[-_]+', '-', s)`.
    fn squeezed(&self, text: &str) -> String {
        self.run.replace_all(text, "-").into_owned()
    }

    /// The first reading whose file name holds `wanted` (lowercase), its dashes and underscores squeezed or as they are, and that has
    /// scores: its data, with `ok`. None when no reading does: the model has no cached scores.
    pub(super) fn first(&self, wanted: &str) -> Option<Value> {
        let squeezed = self.squeezed(wanted);
        for path in &self.files {
            let stem = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().to_lowercase());
            if !stem.contains(wanted) && !self.squeezed(&stem).contains(&squeezed) {
                continue;
            }
            let Some(parsed) = std::fs::read(path).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()) else {
                continue;
            };
            let data = parsed.get("data");
            if Coerce::truthy(data.and_then(|data| data.get("scores"))) {
                let mut out = Map::new();
                out.insert("ok".to_string(), json!(true));
                for (key, said) in Coerce::fields(data.unwrap_or(&Value::Null)) {
                    out.insert(key, said);
                }
                return Some(Value::Object(out));
            }
        }
        None
    }
}
