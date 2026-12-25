//! The Hugging Face browser. Every answer of the hub is kept five minutes: a page asks for the same list many times over.

use super::hub::{HubAccess, HubHash, HubPages};
use super::listing::ModelListing;
use super::locator::Locations;
use super::model_list::ModelList;
use super::walk::{RelPath, Walker};
use crate::app::App;
use crate::common::artifacts::ModelArtifacts;
use crate::common::misc::TtlCache;
use plumbing::HttpError;
use rules::{Coerce, WeightFormats};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::Duration;
use wire::Percent;

mod bundles;
mod local;
mod quant;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
mod weights;

use quant::QuantRule;
use weights::OtherWeights;

/// What the browser remembers and the patterns it reads names with.
pub struct HubMemory {
    cache: TtlCache<String, Value>,
    quant: QuantRule,
    pages: HubPages,
}

impl HubMemory {
    /// The memory. The quant rule is the dictionary's words (`quant.rs`), not a text of its own.
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self { cache: TtlCache::new(300.0), quant: QuantRule::new()?, pages: HubPages::new()? })
    }

    /// Forgets what the hub said: a new token sees other things.
    pub fn clear(&self) {
        self.cache.clear();
    }

    /// The quantization a file's name says, its `-00001-of-00003` tail not counted — the dictionary's rule answers.
    pub fn quant_of(&self, filename: &str) -> String {
        self.quant.of(filename)
    }
}

/// The browser.
pub struct HubBrowser<'app> {
    app: &'app App,
}

impl<'app> HubBrowser<'app> {
    pub(crate) const SKIP_REPO_FILES: [&'static str; 5] = [".gitattributes", "readme.md", "license", "license.txt", "notice.txt"];
    pub(crate) const NOT_WEIGHTS: [&'static str; 7] = [".md", ".png", ".jpg", ".jpeg", ".gif", ".pdf", ".svg"];
    /// What holds a question about the hub's models to GGUF repositories.
    const GGUF_ALONE: &'static str = "&filter=gguf";
    const ST_NAME_HINTS: [&'static str; 9] = ["NVFP4", "MXFP4", "AWQ", "GPTQ", "AUTOROUND", "FP8", "INT4", "W4A16", "BNB"];
    /// The endings of the formats the frameworks write weights in besides the caravan's own. Beside a safetensors checkpoint a file of
    /// one is a copy of its weights, which the plan leaves grey; in a repository with no checkpoint it is a weight of a format the
    /// caravan does not read, offered as it is (`OtherWeights`, issue #483). #722 asks the same list of a word the operator adds.
    pub(crate) const DUPLICATE_WEIGHTS: [&'static str; 8] =
        [".pt", ".pth", ".bin", ".h5", ".msgpack", ".onnx", ".ckpt", ".tflite"];

    /// Whether `ending`, a word of a file's name with its dot and in small letters, is a repository's own paper and never a weight: the
    /// endings `list_files` hides behind `otherFiles` (#722 asks these of an ending the operator adds, so a warning and the grey list
    /// cannot say different things about the same word).
    pub(crate) fn service(ending: &str) -> bool {
        Self::NOT_WEIGHTS.contains(&ending) || Self::SKIP_REPO_FILES.iter().any(|paper| paper.ends_with(ending))
    }

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn get(&self, url: &str, timeout: Duration) -> Result<(Value, String), HttpError> {
        let fields = HubAccess::fields(&self.app.hf_token());
        // Following: a renamed repository answers at its new name, with a 307.
        let answer = self.app.http.following_with(url, &fields, timeout)?;
        let link = answer.head.headers.text_of("Link");
        let raw = answer.text(64 << 20)?;
        let parsed = serde_json::from_slice(&raw)
            .map_err(|error| HttpError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error)))?;
        Ok((parsed, link))
    }

    /// The hub's answer to `path`, or `{"_error": words}`.
    pub fn request(&self, path: &str, all_pages: bool) -> Value {
        const TIMEOUT: Duration = Duration::from_secs(12);
        let url = format!("{}/api/{path}", self.app.hub());
        let authorized = if self.app.hf_token().is_empty() { "" } else { "?auth=1" };
        let key = format!("{url}{authorized}{}", if all_pages { " pages" } else { "" });
        let memory = &self.app.hub_memory;
        if let Some(hit) = memory.cache.get(&key, self.app.now(), None) {
            return hit;
        }
        let answer = if all_pages {
            memory.pages.read(self.app.hub(), &url, |page| self.get(page, TIMEOUT).map_err(|error| error.to_string()))
        } else {
            self.get(&url, TIMEOUT).map(|(data, _)| data).map_err(|error| error.to_string())
        };
        match answer {
            Ok(data) => {
                memory.cache.put(key, data.clone(), self.app.now());
                data
            }
            Err(words) => json!({"_error": words}),
        }
    }

    /// A GGUF's kind as the /hf page words it: the library's rule answers (`ModelListing::gguf_kind`), so the two pages cannot disagree
    /// about what a file is (#169: this page had a copy of its own, reading names alone, and it had drifted — the tokenizer of
    /// LFM2.5-Audio, hidden in the library since #146, stood here as a model with a Q8_0 badge). Two differences are said out loud: the hub
    /// sends no GGUF header, so the architecture the rule may ask for is empty — the one file it hides by header, a projector whose header
    /// says another architecture, cannot appear here, and `None` answers with a companion's word, since a model's badge is the one answer
    /// not to give by guess; and what the library hides as no model of its own this page shows — the operator is browsing a repository,
    /// and its vocabulary, its tokenizer, its vocoder, the Engram table a Strata set reads beside its parts (#272) are part of it — each by
    /// what it is, never as a quant of a model. A draft head keeps
    /// the board's word, `mtp`: it is the word the ⚡ chip says everywhere else.
    fn classify_gguf(path: &str) -> &'static str {
        match ModelListing::gguf_kind(path, "") {
            Some("draft") => "mtp",
            Some(kind) => kind,
            None => "vocab",
        }
    }

    /// `^[\w.\-]+$`: a supplier's name, or a model's.
    fn is_name(word: &str) -> bool {
        !word.is_empty() && word.chars().all(|letter| letter.is_alphanumeric() || matches!(letter, '_' | '.' | '-'))
    }

    /// `^[\w.\-]+/[\w.\-]+$`.
    pub fn is_repo_id(repo_id: &str) -> bool {
        repo_id.split_once('/').is_some_and(|(author, name)| Self::is_name(author) && Self::is_name(name))
    }

    /// A repository's files: GGUFs, a checkpoint's parts, the weights of a format the caravan does not read (issue #483), and the rest.
    pub fn list_files(&self, repo_id: &str) -> Value {
        let repo_id = Coerce::strip(repo_id).trim_matches('/').to_string();
        if !Self::is_repo_id(&repo_id) {
            return json!({"ok": false, "error": "invalid repo id"});
        }
        let raw = self.request(&format!("models/{}/tree/main?recursive=true&expand=true", Percent::encode_path(&repo_id)), true);
        let Some(items) = raw.as_array() else {
            let said = raw
                .get("_error")
                .filter(|said| Coerce::truthy(Some(*said)))
                .or_else(|| raw.get("error").filter(|said| Coerce::truthy(Some(*said))));
            return json!({"ok": false, "error": said.cloned().unwrap_or_else(|| json!("unexpected response"))});
        };
        let (mut last_modified, mut files, mut st_files, mut other_files) = (String::new(), Vec::new(), Vec::new(), Vec::new());
        let formats = self.app.runners.weight_formats();
        for item in items.iter().filter(|item| item.get("type").and_then(Value::as_str) == Some("file")) {
            let path = Coerce::str_of(item.get("path"));
            let name = RelPath::name(&path).to_string();
            let date = Coerce::text(item.get("lastCommit").and_then(|commit| commit.get("date")));
            if !date.is_empty() && (last_modified.is_empty() || date > last_modified) {
                last_modified = date.clone();
            }
            let lfs_size = item.get("lfs").and_then(|lfs| lfs.get("size")).filter(|size| Coerce::truthy(Some(*size)));
            let size = lfs_size
                .or_else(|| item.get("size").filter(|size| Coerce::truthy(Some(*size))))
                .cloned()
                .unwrap_or_else(|| json!(0));
            let digest = HubHash::from_tree_item(item).fields();
            let lower = name.to_lowercase();
            if let Some(format) = formats.of_name(&name) {
                // A file of a format a package declares (#435) is a model of its own; a GGUF is what the library's rule names it.
                let kind = if format == WeightFormats::OWN { Self::classify_gguf(&path) } else { "model" };
                let mut row = json!({"path": path, "name": name, "kind": kind, "quant": if kind == "model" { self.app.hub_memory.quant_of(&name) } else { String::new() }, "size": size, "date": date});
                if let Value::Object(fields) = &mut row {
                    fields.extend(digest);
                }
                files.push(row);
                continue;
            }
            let mut row = json!({"path": path, "name": name, "size": size});
            if let Value::Object(fields) = &mut row {
                fields.extend(digest);
            }
            if Self::SKIP_REPO_FILES.contains(&lower.as_str()) || Self::NOT_WEIGHTS.iter().any(|end| lower.ends_with(end)) {
                other_files.push(row);
            } else {
                st_files.push(row);
            }
        }
        self.listing_of(&repo_id, files, st_files, other_files, &last_modified, &OtherWeights::of(&formats))
    }

    /// The format badge of a model-tree entry.
    fn tree_item_format(item: &Value) -> String {
        let tags: Vec<String> = item
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|tag| Coerce::str_of(Some(tag)).to_lowercase())
            .collect();
        let has = |word: &str| tags.iter().any(|tag| tag == word);
        let library = Coerce::text(item.get("library_name")).to_lowercase();
        if has("gguf") || library == "llama.cpp" {
            return "GGUF".to_string();
        }
        if has("mlx") || library == "mlx" {
            return "MLX".to_string();
        }
        if has("onnx") || library == "onnx" {
            return "ONNX".to_string();
        }
        if let Some(word) =
            ["nvfp4", "mxfp4", "awq", "gptq", "autoround", "fp8", "exl2", "exl3", "bnb"].iter().find(|word| has(word))
        {
            return word.to_uppercase();
        }
        let upper = Coerce::text(item.get("id")).to_uppercase();
        if let Some(hint) = Self::ST_NAME_HINTS.iter().find(|hint| upper.contains(**hint)) {
            return (*hint).to_string();
        }
        if upper.ends_with("-GGUF") || upper.contains("-GGUF-") {
            return "GGUF".to_string();
        }
        if has("safetensors") { "SAFETENSORS".to_string() } else { String::new() }
    }

    fn tree_items(raw: &Value, exclude: &str) -> Vec<Value> {
        let exclude = exclude.to_lowercase();
        let rows = raw.as_array().into_iter().flatten();
        let named = rows.filter(|row| {
            let id = Coerce::text(row.get("id"));
            !id.is_empty() && id.to_lowercase() != exclude
        });
        let count =
            |row: &Value, key: &str| row.get(key).filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!(0));
        named.map(|row| json!({"id": Coerce::text(row.get("id")), "downloads": count(row, "downloads"), "likes": count(row, "likes"), "format": Self::tree_item_format(row)})).collect()
    }

    /// The model tree, the part the caravan can act on: this model's quantizations, its base, and the base's other quantizations.
    pub fn model_tree(&self, repo_id: &str) -> Value {
        let repo_id = Coerce::strip(repo_id).trim_matches('/').to_string();
        if !Self::is_repo_id(&repo_id) {
            return json!({"ok": false, "error": "invalid repo id"});
        }
        let filter = |base: &str| {
            format!(
                "models?filter={}&sort=downloads&direction=-1&limit=30",
                Percent::encode_path(&format!("base_model:quantized:{base}"))
            )
        };
        let quants = Self::tree_items(&self.request(&filter(&repo_id), false), &repo_id);
        let info = self.request(&format!("models/{}", Percent::encode_path(&repo_id)), false);
        let mut base = String::new();
        if info.is_object() && !Coerce::truthy(info.get("_error")) {
            let tags = info.get("tags").and_then(Value::as_array).into_iter().flatten();
            let found =
                tags.filter_map(|tag| Coerce::str_of(Some(tag)).strip_prefix("base_model:quantized:").map(str::to_string)).next();
            base = found.map_or_else(String::new, |word| Coerce::strip(&word).to_string());
        }
        let siblings = if !base.is_empty() && base.to_lowercase() != repo_id.to_lowercase() {
            Self::tree_items(&self.request(&filter(&base), false), &repo_id)
        } else {
            Vec::new()
        };
        json!({"ok": true, "repo": repo_id, "quantizations": quants, "base": base, "siblings": siblings})
    }

    /// One repository as the /hf page reads it.
    fn repo_record(row: &Value) -> Value {
        let or = |key: &str, otherwise: Value| row.get(key).cloned().unwrap_or(otherwise);
        let tags: Vec<&Value> =
            row.get("tags").and_then(Value::as_array).into_iter().flatten().filter(|tag| tag.is_string()).take(40).collect();
        json!({"id": or("id", json!("")), "downloads": or("downloads", json!(0)), "likes": or("likes", json!(0)), "createdAt": or("createdAt", json!("")), "pipelineTag": Coerce::text(row.get("pipeline_tag")), "tags": tags})
    }

    /// What the hub says to one question about its models, most downloaded first, `limit` at most; its refusal in its words.
    fn listed(&self, question: &str, limit: usize) -> Result<Vec<Value>, Value> {
        match self.request(&format!("models?{question}&limit={limit}&sort=downloads&direction=-1"), false) {
            Value::Array(rows) => Ok(rows),
            said => Err(said.get("_error").cloned().unwrap_or_else(|| json!("search failed"))),
        }
    }

    /// Whether a model's id starts with `start`, whatever its capitals.
    fn starts(row: &Value, start: &str) -> bool {
        Coerce::text(row.get("id")).to_lowercase().starts_with(&start.to_lowercase())
    }

    /// The `limit` most downloaded models whose id starts with `start`: a supplier's name and its `/`, and after it the beginning of a
    /// model's name or nothing. `filter` holds them to a format, or is empty.
    ///
    /// `author=` tells capitals apart, and `qwen` is nobody there; `search=` does not, and finds the supplier's models among others' that
    /// bear its word. A hundred hold enough of them for most names, in one question. Where others' models crowd them out (`intel`,
    /// 2026-12-22: 5 of the hundred), the supplier is asked for by the name its own model bears.
    fn starting(&self, start: &str, filter: &str, limit: usize) -> Result<Vec<Value>, Value> {
        const PAGE: usize = 100;
        let own =
            |rows: Vec<Value>| -> Vec<Value> { rows.into_iter().filter(|row| Self::starts(row, start)).take(limit).collect() };
        let rows = self.listed(&format!("search={}{filter}", Percent::encode_path(start.trim_end_matches('/'))), PAGE)?;
        let every = rows.len() < PAGE;
        let found = own(rows);
        if every || found.len() == limit {
            return Ok(found);
        }
        let first = found.first().map(|row| Coerce::text(row.get("id")));
        let Some((author, _)) = first.as_deref().and_then(|id| id.split_once('/')) else {
            return Ok(found);
        };
        let name = match start.split_once('/') {
            Some((_, name)) if !name.is_empty() => format!("&search={}", Percent::encode_path(name)),
            _ => String::new(),
        };
        self.listed(&format!("author={}{name}{filter}", Percent::encode_path(author)), limit).map(own)
    }

    /// A search. A query that looks like a repository's id is that repository. A `%` is a wildcard for any ending (issue #63, the owner:
    /// «хотелось бы добавить бы возможность чтобы как то можно было искать и не точные совпадения. А к примеру любое окончание после %»):
    /// such a query is a prefix to search — `qwen/qwen%` asks for every repository starting `qwen/qwen` — never an id to open.
    ///
    /// Anything else is two lists, asked for at once: the GGUF repositories the word finds, and the models of the supplier it names, of any
    /// format (issue #745, the owner: «хочу чтобы можно было в строке искать … и по поставщикам»). `limit` is each list's. A list the hub
    /// refused is said in `partial` beside what the other found, and is the search's refusal when that is nothing.
    pub fn search(&self, query: &str, limit: i64) -> Value {
        let query = Coerce::strip(query).trim_matches('/');
        if query.is_empty() {
            return json!({"ok": false, "error": "missing query"});
        }
        let wildcard = query.contains('%');
        if query.contains('/') && !wildcard {
            let info = self.request(&format!("models/{}", Percent::encode_path(query)), false);
            if info.is_object() && !Coerce::truthy(info.get("_error")) && Coerce::truthy(info.get("id")) {
                return json!({"ok": true, "repos": [Self::repo_record(&info)]});
            }
            return json!({"ok": true, "repos": [{"id": query}]});
        }
        let limit = limit.clamp(5, 100) as usize;
        // What a wildcard searches is the part before the first `%`; a plain query is itself.
        let word = query.split('%').next().unwrap_or("").trim_matches('/');
        let named = word.contains('/');
        // What the ids of the supplier's list start with; none for words no supplier is called by.
        let supplier = if named { Some(word.to_string()) } else { Self::is_name(word).then(|| format!("{word}/")) };
        let (found, supplied) = std::thread::scope(|scope| {
            let supplied = scope.spawn(|| supplier.map_or_else(|| Ok(Vec::new()), |start| self.starting(&start, "", limit)));
            let found = if named {
                self.starting(word, Self::GGUF_ALONE, limit)
            } else {
                self.listed(&format!("search={}{}", Percent::encode_path(word), Self::GGUF_ALONE), limit)
            };
            (found, supplied.join().unwrap_or_else(|_| Err(json!("the supplier's question failed"))))
        });
        let refused = found.as_ref().err().or(supplied.as_ref().err()).cloned();
        let mut seen = BTreeSet::new();
        let mut repos: Vec<Value> = [found, supplied]
            .into_iter()
            .flatten()
            .flatten()
            .filter(|row| Coerce::truthy(row.get("id")) && (!wildcard || Self::starts(row, word)))
            .filter(|row| seen.insert(Coerce::text(row.get("id"))))
            .map(|row| Self::repo_record(&row))
            .collect();
        repos.sort_by_key(|repo| std::cmp::Reverse(Coerce::whole(repo.get("downloads"))));
        match refused {
            Some(words) if repos.is_empty() => json!({"ok": false, "error": words}),
            Some(words) => json!({"ok": true, "repos": repos, "partial": words}),
            None => json!({"ok": true, "repos": repos}),
        }
    }

    fn model_name(repo_id: &str) -> &str {
        repo_id.rsplit('/').next().unwrap_or(repo_id)
    }
}
