//! What else is on the models disk: safetensors checkpoints, the folders of the packages' tables of models (#437), chat templates.

use super::model_code::ModelCode;
use super::model_tables::ModelTables;
use super::walk::{RelPath, Walker};
use crate::app::App;
use crate::common::artifacts::ModelArtifacts;
use crate::domain::build_fields::BuildFields;
use rules::whole_folder::WholeRule;
use rules::{Coerce, ModelFiles};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// What each checkpoint's config.json said, by its file's (mtime, size).
#[derive(Default)]
pub struct CheckpointConfigs {
    held: Mutex<HashMap<String, (i64, i64, CheckpointConfig)>>,
}

/// What a checkpoint's config.json says of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckpointConfig {
    /// Its `model_type`, else the first of its architectures.
    pub kind: String,
    /// The window its weights were trained with, or 0.
    pub window: i64,
    /// What a token of KV cache weighs, in bytes, when the file states what that takes.
    pub kv_per_token: Option<i64>,
    /// The experts a layer routes among: 0 for a model with none, which reads all its weights for every token; none when no config.json was read, which says
    /// neither.
    pub experts: Option<i64>,
    /// Whether the model loads with its own Python code, which any of the files `transformers` reads `auto_map` from may name (issue #154: vLLM
    /// refuses such a model unless told to trust it, `domain::own_code`; issue #172: the tokenizer's and the processor's files name it too, and
    /// the answer is `models::model_code`'s, not this file's). None when one of those files gave no answer — not known, which is never "it needs none".
    pub custom_code: Option<bool>,
}

impl CheckpointConfig {
    /// Puts what it states on a row the pages read, each fact only when it is known: a window, the weight of a token of KV cache, the experts, the own code.
    pub fn facts_into(&self, row: &mut Map<String, Value>) {
        if self.window != 0 {
            row.insert("contextLength".to_string(), json!(self.window));
        }
        if let Some(bytes) = self.kv_per_token {
            row.insert("kvPerToken".to_string(), json!(bytes));
        }
        if let Some(experts) = self.experts {
            row.insert("expertCount".to_string(), json!(experts));
        }
        if let Some(code) = self.custom_code {
            row.insert("customCode".to_string(), json!(code));
        }
    }
}

/// The view.
pub struct ModelCheckpoints<'app> {
    pub(super) app: &'app App,
}

impl<'app> ModelCheckpoints<'app> {
    /// The words a quantization's folder is told by.
    pub const FORMAT_HINTS: [&'static str; 12] =
        ["NVFP4", "MXFP4", "AWQ", "GPTQ", "AUTOROUND", "FP8", "INT4", "W4A16", "BNB", "BF16", "FP16", "FP32"];
    /// How big a file the config reader will take for a config: a folder's `config.json` is small, and a file of another kind that found its way
    /// under that name is not read at all (`models::model_code` caps its files by this same figure).
    pub(crate) const CONFIG_MOST_BYTES: i64 = 16 * 1024 * 1024;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The trained window a parsed config.json states, or 0.
    fn window_of(doc: &Value) -> i64 {
        const PATHS: [&[&str]; 5] = [
            &["max_position_embeddings"],
            &["text_config", "max_position_embeddings"],
            &["thinker_config", "text_config", "max_position_embeddings"],
            &["llm_config", "max_position_embeddings"],
            &["language_config", "max_position_embeddings"],
        ];
        for keys in PATHS {
            let said = keys.iter().try_fold(doc, |value, key| value.get(*key));
            if let Some(window) = said.and_then(Value::as_i64).filter(|window| *window > 0) {
                return window;
            }
        }
        0
    }

    /// The part of a config.json that describes the language model: a multimodal checkpoint nests it.
    fn text_of(doc: &Value) -> &Value {
        const TEXT: [&[&str]; 4] = [&["text_config"], &["thinker_config", "text_config"], &["llm_config"], &["language_config"]];
        // absent-ok: a checkpoint of a language model alone states it at the top.
        TEXT.iter().find_map(|keys| keys.iter().try_fold(doc, |value, key| value.get(*key))).unwrap_or(doc)
    }

    /// The experts a layer routes among, by the names the makers give the figure; 0 when the file names none: a model of experts says so, and one that does not reads all its
    /// weights for every token (the board's estimate of the speed reads this).
    fn experts_of(doc: &Value) -> i64 {
        const NAMES: [&str; 4] = ["num_experts", "n_routed_experts", "num_local_experts", "moe_num_experts"];
        let text = Self::text_of(doc);
        NAMES
            .iter()
            .find_map(|name| text.get(*name).or_else(|| doc.get(*name)).and_then(Value::as_i64).filter(|said| *said > 1))
            // absent-ok: a config that names no experts is a model of none: the makers state the figure for a model of experts.
            .unwrap_or(0)
    }

    /// The bytes of KV cache one token takes, as vLLM counts them: a key and a value on each layer, each `kv_heads × head_dim` numbers. It refuses to start when one request of
    /// the longest length does not fit what the weights leave (the owner's check, 2026-11-01: 0.88 GiB at a length of 8192 on a card the form called enough). Any figure the
    /// file does not state leaves this unknown.
    fn kv_per_token(doc: &Value) -> Option<i64> {
        let text = Self::text_of(doc);
        let whole = |key: &str| text.get(key).and_then(Value::as_i64).filter(|said| *said > 0);
        let layers = whole("num_hidden_layers")?;
        let heads = whole("num_attention_heads")?;
        let head = whole("head_dim").or_else(|| Some(whole("hidden_size")? / heads)).filter(|said| *said > 0)?;
        let kv_heads = whole("num_key_value_heads").unwrap_or(heads);
        let word =
            ["dtype", "torch_dtype"].iter().find_map(|key| text.get(*key).or_else(|| doc.get(*key)).and_then(Value::as_str));
        let bytes = match word {
            Some("float32" | "float") => 4,
            Some("float64" | "double") => 8,
            _ => 2,
        };
        Some(2 * layers * kv_heads * head * bytes)
    }

    /// What a parsed config.json says of its checkpoint. Its own Python code is not among what this one file states: the classes may be named
    /// by the tokenizer's or the processor's file instead, so the answer comes from the folder (`models::model_code`), and `config_of` puts it
    /// on the config it returns (issue #172).
    pub fn said(doc: &Value) -> CheckpointConfig {
        let first_arch = doc.get("architectures").and_then(Value::as_array).and_then(|list| list.first());
        let kind =
            if Coerce::truthy(doc.get("model_type")) { Coerce::text(doc.get("model_type")) } else { Coerce::text(first_arch) };
        CheckpointConfig {
            kind,
            window: Self::window_of(doc),
            kv_per_token: Self::kv_per_token(doc),
            experts: Some(Self::experts_of(doc)),
            ..CheckpointConfig::default()
        }
    }

    /// What a checkpoint's folder says of it: what its config.json states, and whether the model loads with code of its own, which the
    /// folder's files answer together (`models::model_code`, issue #172).
    pub fn config_of(&self, directory: &Path) -> CheckpointConfig {
        let mut config = self.config_json(directory);
        config.custom_code = ModelCode::of(self.app).need(directory);
        config
    }

    /// What a checkpoint's config.json says of it, kept by its (mtime, size).
    fn config_json(&self, directory: &Path) -> CheckpointConfig {
        let file = directory.join("config.json");
        let Ok(meta) = std::fs::metadata(&file) else {
            return CheckpointConfig::default();
        };
        let (key, mtime, size) = (file.to_string_lossy().into_owned(), meta.mtime(), meta.size() as i64);
        let mut held = self.app.checkpoint_configs.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, _, config)) = held.get(&key).filter(|(at, weight, _)| *at == mtime && *weight == size) {
            return config.clone();
        }
        let hit = Self::read_config(&file, size);
        held.insert(key, (mtime, size, hit.clone()));
        hit
    }

    fn read_config(file: &Path, size: i64) -> CheckpointConfig {
        if size > Self::CONFIG_MOST_BYTES {
            return CheckpointConfig::default();
        }
        let Some(doc) =
            std::fs::read(file).ok().and_then(|raw| serde_json::from_str::<Value>(&String::from_utf8_lossy(&raw)).ok())
        else {
            return CheckpointConfig::default();
        };
        Self::said(&doc)
    }

    /// The snapshot an HF cache's `refs/main` names, or none.
    fn snapshot_of(directory: &Path) -> Option<PathBuf> {
        let reference = std::fs::read_to_string(directory.join("refs/main")).ok()?;
        let reference = Coerce::strip(&reference);
        if reference.is_empty() || reference.contains('/') || matches!(reference, "." | "..") {
            return None;
        }
        let snapshot = directory.join("snapshots").join(reference);
        snapshot.is_dir().then_some(snapshot)
    }

    /// What a model folder's config.json says: the folder's own, or that of the snapshot an HF cache's `refs/main` names.
    pub fn checkpoint(&self, directory: &Path) -> CheckpointConfig {
        match Self::snapshot_of(directory) {
            Some(snapshot) => self.config_of(&snapshot),
            None => self.config_of(directory),
        }
    }

    /// What a model folder's config.json says, for the rows that list it.
    pub fn facts(&self, directory: &Path) -> Map<String, Value> {
        let config = self.checkpoint(directory);
        let mut out = Map::new();
        if !config.kind.is_empty() {
            out.insert("arch".to_string(), json!(config.kind));
        }
        config.facts_into(&mut out);
        out
    }

    /// A label for a cell's model, from the path the config stores.
    pub fn display_name(model_path: &str) -> String {
        let raw = Coerce::strip(model_path);
        let path = raw.trim_matches('/');
        if path.is_empty() {
            return String::new();
        }
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        // absent-ok: an empty path has no last word.
        let last = parts.last().copied().unwrap_or_default();
        if path.to_lowercase().ends_with(".gguf") {
            // absent-ok: an empty path has no last word.
            return path.rsplit('/').next().unwrap_or_default().to_string();
        }
        if raw.starts_with('/') || raw.starts_with('~') {
            if let Some(third) = parts
                .len()
                .checked_sub(3)
                .and_then(|at| parts.get(at))
                .filter(|_| Self::FORMAT_HINTS.contains(&last.to_uppercase().as_str()))
            {
                return (*third).to_string();
            }
            return last.to_string();
        }
        if parts.len() == 2 {
            return last.to_string();
        }
        // absent-ok: an empty path has no first word.
        parts.first().copied().unwrap_or_default().to_string()
    }

    /// Safetensors checkpoints and the folders of the packages' tables of models in the models tree: a row per model folder a start can
    /// hand a cell, outermost first (`ModelArtifacts::dirs` — the rule the mover, the collector and the library's look read by, where a cache and the
    /// snapshots inside it are ONE model). Until issue #168 this was a walk of its own, grouping by every folder naming a `.safetensors`: each
    /// snapshot of a cache became a row of its own, and so did the empty marker files of `.no_exist` — the shelf of the machine page offered
    /// both as quants of the model ("snapshots", ".no_exist"), the carrier assembled a launch of them, and the start died in the loader. A hub
    /// cache is no row here since #436 (`ModelFiles::HUB_CACHE`): no start hands one to a cell, so the model picker does not offer it; the
    /// clean-up lists it whole (`ModelGc::list_unused`). What a row weighs is what the folder would weigh as a copy (`folder_weight`).
    ///
    /// A folder a table names says its runner and the word of its field that reads it (`runner`, `word`, #437); its kind is `table`
    /// (`ModelTables::KIND`, #438), not the runner's id it was until then. A folder of a table of listed files is no row here (Moonshine's languages, the voice clone's engines,
    /// Strata's Qwen4 builds): a page knows a table's folder only by the `table` of its runner's row (#440), and the table of Strata's
    /// builds, the one its runner carries beside its package's (#529), is in no row — listed, such a build would be offered to vLLM as a
    /// safetensors checkpoint. The clean-up lists those folders (`ModelGc::list_unused`).
    pub fn st_artifacts(&self, config: &BuildFields) -> Vec<Value> {
        let models_dir = self.app.models_dir_of(config);
        if !models_dir.exists() {
            return Vec::new();
        }
        let mut rows = Vec::new();
        let tables = ModelTables::new(&self.app.runners);
        for (rel, kind) in tables.dirs(&models_dir) {
            let table = tables.at(&rel);
            if kind == ModelFiles::HUB_CACHE || table.as_ref().is_some_and(|table| table.rule() == WholeRule::Files) {
                continue;
            }
            let folder = models_dir.join(&rel);
            let parts: Vec<&str> = rel.split('/').filter(|part| !part.is_empty()).collect();
            let (size, mtime) = ModelArtifacts::folder_weight(&folder);
            let mut row = self.facts(&folder);
            row.insert("path".to_string(), json!(rel));
            // absent-ok: the name is the folder's first part; a model that IS the models folder has no part and no name of its own.
            row.insert("name".to_string(), json!(parts.first().copied().unwrap_or_default()));
            row.insert("kind".to_string(), json!(kind));
            if let Some(table) = &table {
                row.insert("runner".to_string(), json!(table.row.id));
                row.insert("word".to_string(), json!(table.word()));
            }
            let format = table.and_then(|table| table.format(&models_dir)).unwrap_or_else(|| Self::format_of(&rel, &parts));
            row.insert("format".to_string(), json!(format));
            row.insert("size".to_string(), json!(size));
            row.insert("sizeGb".to_string(), json!(Coerce::rounded(size as f64 / 1_073_741_824.0, 2)));
            row.insert("mtime".to_string(), json!(mtime));
            rows.push(Value::Object(row));
        }
        rows
    }

    fn format_of(rel: &str, parts: &[&str]) -> String {
        if let Some(segment) = parts.iter().rev().find(|segment| Self::FORMAT_HINTS.contains(&segment.to_uppercase().as_str())) {
            return segment.to_uppercase();
        }
        let upper = rel.to_uppercase();
        Self::FORMAT_HINTS.iter().find(|hint| upper.contains(**hint)).map_or_else(|| "ST".to_string(), |hint| (*hint).to_string())
    }

    /// The chat templates of `llama.cpp`'s folder and of the models folder.
    pub fn chat_templates(&self, config: &BuildFields) -> Vec<Value> {
        let roots = [self.app.paths.llama_home.join("templates"), self.app.models_dir_of(config).join("templates")];
        let mut rows: Vec<Value> = Vec::new();
        for root in roots {
            for suffix in [".jinja", ".jinja2"] {
                let mut names: Vec<PathBuf> = std::fs::read_dir(&root)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_file() && path.to_string_lossy().ends_with(suffix))
                    .collect();
                names.sort();
                for path in names {
                    let value = path.to_string_lossy().into_owned();
                    if !rows.iter().any(|row| row.get("path").and_then(Value::as_str) == Some(&value)) {
                        rows.push(json!({"path": value, "name": RelPath::name(&value)}));
                    }
                }
            }
        }
        rows
    }

    /// GGUF model files of the configured models folder.
    pub fn gguf_models(&self) -> Value {
        let models_dir = self.app.models_dir();
        if !models_dir.is_dir() {
            return json!({"ok": false, "error": format!("models dir not found: {}", models_dir.display()), "models": []});
        }
        let mut files = Vec::new();
        for path in Walker::ending_in(&models_dir, ".gguf") {
            let name = RelPath::name(&path.to_string_lossy()).to_string();
            let lower = name.to_lowercase();
            if ["mmproj", "vocab", "projector"].iter().any(|word| lower.contains(word)) {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if meta.size() < 1024 {
                continue;
            }
            // absent-ok: what lies outside the folder has no path from it, and is left out by the name.
            let rel = Walker::relative(&path, &models_dir).unwrap_or_default();
            files.push(json!({"path": rel, "name": name, "sizeMiB": (meta.size() as f64 / 1_048_576.0).round_ties_even() as i64, "dir": RelPath::parent(&rel)}));
        }
        json!({"ok": true, "models": files, "modelsDir": models_dir.to_string_lossy()})
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
pub(super) mod tests;
