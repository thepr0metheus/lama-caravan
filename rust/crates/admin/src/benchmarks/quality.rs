//! The two outside tables: the Artificial Analysis index, read from its list (`quality/list.rs`), and the Open LLM Leaderboard, read whole in
//! the background.

use super::Benchmarks;
use super::attempt::Attempt;
use super::naming::Naming;
use super::tables::BenchTables;
use crate::app::App;
use crate::common::misc::TtlCache;
use files::AtomicFile;
use plumbing::Log;
use regex::Regex;
use rules::{Coerce, PythonJson};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use list::Listed;

mod list;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The index's scores as known.
#[derive(Default)]
struct IndexMap {
    /// Those the site's list gave, by the names they are looked up by. A number written here is no word of the list, and is none of them.
    scores: Map<String, Value>,
    misses: HashMap<String, f64>,
    /// Whether the file they are kept in was read.
    read: bool,
    /// The site's list as it last came.
    list: Vec<Listed>,
    columns: Map<String, Value>,
    /// The last time it was asked for.
    tried: Attempt,
    /// What it said when it did not come the last time; "" when it did.
    failure: String,
}

impl IndexMap {
    /// The score of `slug`: the list's, or else the one written here of a reference model.
    fn score(&self, slug: &str) -> Option<Value> {
        self.scores
            .get(Naming::at_site(QualityIndex::ID, slug))
            .cloned()
            .or_else(|| BenchTables::reference(slug).map(|score| json!(score)))
    }

    /// Whether `slug` was looked for on the list lately, and had no score there.
    fn missed(&self, slug: &str, now: f64) -> bool {
        self.misses.get(slug).is_some_and(|when| (0.0..QualityIndex::MISS_TTL).contains(&(now - when)))
    }
}

/// The leaderboard as read.
#[derive(Default)]
struct Leaderboard {
    rows: HashMap<String, Map<String, Value>>,
    loaded_at: f64,
    loading: bool,
}

/// What these readings keep, and the rules they read by.
pub struct BenchMemory {
    pub(super) json_cache: TtlCache<String, Value>,
    frontier: Mutex<Option<(Vec<Value>, f64)>>,
    index: Mutex<IndexMap>,
    /// The turn of whoever reads the index's list. Never taken under `index`.
    reading: Mutex<()>,
    board: Mutex<Leaderboard>,
    pub(super) dash_run: Regex,
    pub(super) repo_tail: Regex,
    pub(super) gguf_tail: Regex,
    pub(super) author_hints: Vec<(Regex, &'static str)>,
    tag: Regex,
    dots: Regex,
    kind_tail: Regex,
    version_tail: Regex,
    dashes: Regex,
    parens: Regex,
    brackets: Regex,
}

impl BenchMemory {
    const URL_TTL: f64 = 3600.0;

    /// Empty, the rules compiled.
    pub fn new() -> Result<Self, regex::Error> {
        let mut author_hints = Vec::with_capacity(BenchTables::AUTHOR_HINTS.len());
        for (pattern, author) in BenchTables::AUTHOR_HINTS {
            author_hints.push((Regex::new(pattern)?, author));
        }
        Ok(Self {
            json_cache: TtlCache::new(Self::URL_TTL),
            frontier: Mutex::new(None),
            index: Mutex::default(),
            reading: Mutex::default(),
            board: Mutex::default(),
            dash_run: Regex::new(r"[-_]+")?,
            repo_tail: Regex::new(r"(?i)[-_](gguf|q[\d]+|imatrix|exl2)$")?,
            gguf_tail: Regex::new(r"(?i)[-_]gguf$")?,
            author_hints,
            tag: Regex::new(r":.*$")?,
            dots: Regex::new(r"[._]")?,
            kind_tail: Regex::new(r"[-_](it|instruct|chat|hf|tulu)$")?,
            version_tail: Regex::new(r"-v\d+(-\d+)*$")?,
            dashes: Regex::new(r"-+")?,
            parens: Regex::new(r"\([^)]*\)")?,
            brackets: Regex::new(r"\[[^\]]*\]")?,
        })
    }

    /// A model's name as the benchmarks page matches it: the reasoning/variant qualifiers in
    /// parentheses or brackets dropped («Claude Opus 5.5 (High)» is the same model as «(Low)»,
    /// «claude-fable-5[1m]» as «claude-fable-5»), then the one slug rule the quality readers
    /// already use. The variant a value came from travels with it.
    pub(super) fn page_slug(&self, name: &str) -> String {
        let bare = self.parens.replace_all(name, "");
        let bare = self.brackets.replace_all(&bare, "");
        // A local folder names its quant or its GGUF pack at the end; the model is what stands before it.
        let cut = self.repo_tail.replace(&bare, "");
        let spaced = cut.trim().replace(' ', "-");
        self.slug(&spaced, true)
    }

    fn slug(&self, model_id: &str, drop_tag: bool) -> String {
        let name = model_id.rsplit('/').next().unwrap_or(model_id).to_lowercase();
        let name = if drop_tag { self.tag.replace(&name, "").into_owned() } else { name };
        let name = self.dots.replace_all(&name, "-").into_owned();
        let name = self.kind_tail.replace(&name, "").into_owned();
        let name = self.version_tail.replace(&name, "").into_owned();
        self.dashes.replace_all(&name, "-").trim_matches('-').to_string()
    }
}

/// The Artificial Analysis Intelligence Index.
pub struct QualityIndex<'app> {
    app: &'app App,
}

impl<'app> QualityIndex<'app> {
    /// The source's id in the catalogue.
    pub(super) const ID: &'static str = "aa";
    const FRONTIER_TTL: f64 = 12.0 * 3600.0;
    const MAP_TTL: f64 = 7.0 * 86400.0;
    const MISS_TTL: f64 = 86400.0;
    /// The misses in the file the scores are kept in. Until #776 they stood there under `neg` and were of each model's own page: no word of
    /// the list, they are not read any more.
    const MISSES: &'static str = "unlisted";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn memory(&self) -> &'app BenchMemory {
        &self.app.bench
    }

    /// The index of a model of the hub, as the site's list has it now.
    pub(super) fn score_of(&self, model_id: &str) -> Option<f64> {
        let list = self.listed().ok()?;
        Listed::scores(&list).get(Naming::at_site(Self::ID, &self.memory().slug(model_id, false))).and_then(Value::as_f64)
    }

    /// The same as the list last had it, and the site is not asked. None where nobody knows: the list did not come yet, or has no index of the model.
    pub(super) fn known(&self, model_id: &str) -> Option<f64> {
        let slug = self.memory().slug(model_id, false);
        self.held().scores.get(Naming::at_site(Self::ID, &slug)).and_then(Value::as_f64)
    }

    fn frontier_held(&self) -> MutexGuard<'app, Option<(Vec<Value>, f64)>> {
        self.memory().frontier.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The scores of the curated frontier models: `force` has the site's list read now and waits, else what was read, else what is written
    /// here. So it is with a model the list has no index of, and with all of them when the list does not come.
    pub fn reference_models(&self, force: bool) -> Value {
        if force && let Ok(list) = self.listed() {
            let results: Vec<Value> = BenchTables::FRONTIER
                .iter()
                .map(|model| {
                    let found = list.iter().find(|listed| listed.slug == model.slug).and_then(|listed| listed.index);
                    let score = found.map_or(model.aa, |index| Coerce::rounded(index, 1));
                    json!({"name": model.name, "org": model.org, "slug": model.slug, "aa": score})
                })
                .collect();
            *self.frontier_held() = Some((results.clone(), self.app.now()));
            return json!({"ok": true, "models": results, "source": "aa"});
        }
        if let Some((models, when)) = self.frontier_held().as_ref()
            && (0.0..Self::FRONTIER_TTL).contains(&(self.app.now() - when))
        {
            return json!({"ok": true, "models": models, "source": "cache"});
        }
        let defaults: Vec<Value> = BenchTables::FRONTIER
            .iter()
            .map(|model| json!({"name": model.name, "org": model.org, "slug": model.slug, "aa": model.aa}))
            .collect();
        json!({"ok": true, "models": defaults, "source": "default"})
    }

    /// The scores as known, their file read at the first look. Held for a look, or while a page's scores are put down; never while a page
    /// is read.
    fn held(&self) -> MutexGuard<'app, IndexMap> {
        let mut held = self.memory().index.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.read {
            self.load_map(&mut held);
            held.read = true;
        }
        held
    }

    fn load_map(&self, held: &mut IndexMap) {
        let raw = std::fs::read(&self.app.paths.aa_scores_cache).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        let Some(raw) = raw else {
            return;
        };
        // The page's columns bear dates of their own: they are shown however old they are, and read again (#783).
        held.columns = Coerce::fields(raw.get("columns").unwrap_or(&Value::Null));
        // absent-ok: `raw.get("cached_at", 0)`: a file that does not say when is as old as can be.
        let cached_at = Coerce::float_or_zero(raw.get("cached_at"));
        if !(0.0..Self::MAP_TTL).contains(&(self.app.now() - cached_at)) {
            return;
        }
        // Until #776 the numbers written here were kept in the file among the others: of a reference model that file has no word of the list.
        let misses = raw.get(Self::MISSES);
        let mut scores = Coerce::fields(raw.get("scores").unwrap_or(&Value::Null));
        scores.retain(|slug, _| misses.is_some() || BenchTables::reference(slug).is_none());
        held.scores = scores;
        for (slug, when) in Coerce::fields(misses.unwrap_or(&Value::Null)) {
            if let Some(when) = Coerce::float(&when) {
                held.misses.entry(slug).or_insert(when);
            }
        }
    }

    fn save_map(&self, held: &IndexMap) {
        let misses: Map<String, Value> = held.misses.iter().map(|(slug, when)| (slug.clone(), json!(when))).collect();
        let body = PythonJson::spaced_letters(
            &json!({"cached_at": self.app.now(), "scores": held.scores,"columns":held.columns, Self::MISSES: misses}),
        );
        let path = &self.app.paths.aa_scores_cache;
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(error) = made.and_then(|()| AtomicFile::write(path, body.as_bytes())) {
            Log::line(&format!("benchmarks: the index's scores not kept: {error}"));
        }
    }

    /// The index of the given model ids, as known. `fetch` has the site's list read first when one of them is not known: a model with no score
    /// after that is a miss, whether the list has none of it or did not come, and nobody is to ask for it again and again.
    pub fn scores(&self, model_ids: &[String], fetch: bool) -> Value {
        let named = model_ids.iter().filter(|model| !Coerce::strip(model).is_empty());
        let asked: Vec<(&String, String)> = named.map(|model| (model, self.memory().slug(model, true))).collect();
        if fetch {
            self.read(asked.iter().map(|(_, slug)| slug.as_str()));
        }
        let (held, now) = (self.held(), self.app.now());
        let mut result = Map::new();
        let mut bad = Vec::new();
        for (model, slug) in &asked {
            match held.score(slug) {
                Some(score) => {
                    result.insert((*model).clone(), score);
                }
                None if fetch || held.missed(slug, now) => bad.push(model),
                None => {}
            }
        }
        json!({"ok": true, "scores": result, "misses": bad})
    }
}

/// The Open LLM Leaderboard v2, read whole in the background.
pub struct OpenLeaderboard<'app> {
    app: &'app App,
}

impl<'app> OpenLeaderboard<'app> {
    const TTL: f64 = 86400.0;
    const PAGE: i64 = 100;
    const PATIENCE: Duration = Duration::from_secs(30);

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn held(&self) -> MutexGuard<'app, Leaderboard> {
        self.app.bench.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self) {
        let token = self.app.hf_token();
        let reader = Benchmarks::of(self.app);
        let mut rows = HashMap::new();
        let mut offset = 0i64;
        let mut total = None;
        loop {
            let url = format!(
                "https://datasets-server.huggingface.co/rows?dataset=open-llm-leaderboard%2Fcontents&config=default&split=train&offset={offset}&limit={}",
                Self::PAGE
            );
            let data = reader.fetch_json(&url, Self::PATIENCE, &token);
            if !data.is_object() || Coerce::truthy(data.get("_error")) {
                break;
            }
            // absent-ok: `data.get("num_rows_total") or 0`: a page that does not say how many ends with the first empty page.
            let all = *total.get_or_insert_with(|| Coerce::whole(data.get("num_rows_total")));
            let page: &[Value] = data.get("rows").and_then(Value::as_array).map_or(&[], Vec::as_slice);
            for found in page {
                let row = found.get("row");
                let name = Coerce::stripped(row.and_then(|row| row.get("fullname"))).to_lowercase();
                if name.is_empty() {
                    continue;
                }
                let mut scores = Map::new();
                for (field, key) in BenchTables::OPEN_LLM {
                    if let Some(score) = Benchmarks::normalize_score(row.and_then(|row| row.get(field))) {
                        scores.insert(key.to_string(), json!(score));
                    }
                }
                if !scores.is_empty() {
                    rows.insert(name, scores);
                }
            }
            offset += i64::try_from(page.len()).unwrap_or(i64::MAX);
            if page.is_empty() || (all != 0 && offset >= all) {
                break;
            }
        }
        let mut held = self.held();
        if !rows.is_empty() {
            held.rows = rows;
            held.loaded_at = self.app.now();
        }
        held.loading = false;
    }

    /// Starts the read when the table is empty or older than a day.
    pub fn ensure(&self) {
        {
            let mut held = self.held();
            let stands = (0.0..Self::TTL).contains(&(self.app.now() - held.loaded_at));
            if held.loading || (!held.rows.is_empty() && stands) {
                return;
            }
            held.loading = true;
        }
        let Some(app) = self.app.shared() else {
            self.held().loading = false;
            return;
        };
        let started =
            std::thread::Builder::new().name("open-llm-board".to_string()).spawn(move || OpenLeaderboard::of(&app).load());
        if let Err(error) = started {
            Log::line(&format!("benchmarks: the leaderboard's read did not start: {error}"));
            self.held().loading = false;
        }
    }

    /// The scores of a base model, as far as they are read.
    pub(super) fn scores(&self, model_id: &str) -> Map<String, Value> {
        self.ensure();
        // absent-ok: a model the leaderboard does not list has no scores from it.
        self.held().rows.get(&model_id.to_lowercase()).cloned().unwrap_or_default()
    }

    /// How far the read is.
    pub fn status(&self) -> Value {
        let held = self.held();
        let age = (held.loaded_at != 0.0).then(|| Coerce::rounded((self.app.now() - held.loaded_at) / 3600.0, 1));
        json!({"loaded": !held.rows.is_empty(), "count": held.rows.len(), "loading": held.loading, "age_hours": age})
    }
}
