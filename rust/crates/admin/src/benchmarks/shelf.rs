//! The readings the benchmarks lookup cached, looked through by a model's name. One listing of the folder serves every name a
//! page asks for at once: a machine's page asked once per model, 29 requests at a time when it opened (issue #94).

use super::naming::BenchName;
use super::quality::BenchMemory;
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

/// The scores of the shelf, by the model each reading took them from: what a row of the benchmarks page bears of them (#776). `first` finds a
/// reading by a part of its file's name, which is a hint beside a model; the numbers of a row are taken from a reading of its very model alone.
pub(super) struct KeptScores {
    /// The model the scores were read from, and the scores; the newest reading first.
    readings: Vec<(String, Map<String, Value>)>,
}

impl KeptScores {
    /// Every reading of the shelf that has scores.
    pub(super) fn on(shelf: Option<&BenchShelf<'_>>) -> Self {
        let mut found: Vec<(f64, String, Map<String, Value>)> = Vec::new();
        for path in shelf.map_or(&[][..], |shelf| shelf.files.as_slice()) {
            let Some(parsed) = std::fs::read(path).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()) else {
                continue;
            };
            let data = parsed.get("data");
            let scores = Coerce::fields(data.and_then(|data| data.get("scores")).unwrap_or(&Value::Null));
            let from = Coerce::text(data.and_then(|data| data.get("data_from")));
            if !scores.is_empty() && !from.is_empty() {
                // absent-ok: a reading that does not say when it was made is as old as can be.
                found.push((Coerce::float_or_zero(parsed.get("cached_at")), from, scores));
            }
        }
        found.sort_by(|one, other| other.0.total_cmp(&one.0));
        Self { readings: found.into_iter().map(|(_, from, scores)| (from, scores)).collect() }
    }

    /// The newest reading of the model `name` is of, and the model it was read from: the very repository where one is known, and else a model
    /// of the same name.
    pub(super) fn of(&self, name: &BenchName, memory: &BenchMemory) -> Option<&(String, Map<String, Value>)> {
        let BenchName::Of { slug, base } = name else {
            return None;
        };
        self.readings.iter().find(|(from, _)| match base {
            Some(base) => from.eq_ignore_ascii_case(base),
            None => memory.page_slug(from) == *slug,
        })
    }
}
