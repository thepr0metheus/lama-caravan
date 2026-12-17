//! The caches outside the library, weighed before a trial and after it (#223). Only a model the engine downloaded by itself fails the
//! trial — the issue's words are «движок, который качает сам»: a cache of models that grew (Hugging Face's, ModelScope's, torch's hub,
//! whisper's, llama.cpp's, sentence-transformers'), or files of model weights that came to any other cache. A compiler's or a package
//! manager's cache that grew — vLLM's torch.compile cache, FlashInfer's and Triton's kernels, torch's extensions, pip's wheels — is no
//! download: the trial says it and passes. Every vLLM-based package builds such kernels at its first start, and a rule that failed it
//! there would take each of them off the form (decided 2026-11-30).
//!
//! Every folder at the top of the user's cache is weighed (`$XDG_CACHE_HOME`, else `~/.cache`), and the caches of models that their tools
//! name by their own variables (`$HF_HOME`, `$HF_HUB_CACHE`, `$TORCH_HOME`, `$MODELSCOPE_CACHE` …) where they lie elsewhere. A cache of
//! models inside another folder (`~/.cache/torch/hub` in `~/.cache/torch`) is weighed as a folder of its own. A growth under `NOISE` — a
//! font's or a shader's cache — is no growth. A folder too big to weigh within `MOST_ENTRIES` is said as not weighed, never as one that
//! did not grow.

use rules::TrialCache;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The caches of one machine's user.
pub struct TrialCaches {
    home: PathBuf,
    /// The base of the user's cache, whose every top folder is weighed.
    base: PathBuf,
    /// Folders weighed whole beside the base: caches of models their variables name outside it.
    roots: Vec<PathBuf>,
    /// The caches of models: a growth in any of them is a download.
    models: Vec<PathBuf>,
    /// Folders that are the caravan's own and no engine's: the model cache, the library. Never weighed.
    skip: Vec<PathBuf>,
}

/// One weighing of the caches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheWeights {
    /// The bytes of each cache, by the folder its growth is told by; none where it could not be weighed.
    folders: BTreeMap<PathBuf, Option<u64>>,
    /// The files of model weights each cache holds, by the cache's folder: their bytes by their paths.
    weights: BTreeMap<PathBuf, BTreeMap<PathBuf, u64>>,
}

impl CacheWeights {
    /// The cache `folder` as one too big to weigh: what a test of a cache past `MOST_ENTRIES` says.
    #[cfg(test)]
    pub fn unweighed(&mut self, folder: &Path) {
        self.folders.insert(folder.to_path_buf(), None);
    }
}

impl TrialCaches {
    /// Less than this is no growth: a MiB, in bytes.
    pub const NOISE: u64 = 1 << 20;
    /// A file of weights of this much or more is a model: smaller ones are a tokenizer's or a compiler's.
    pub const WEIGHTS_BYTES: u64 = 4 << 20;
    /// The most entries one folder's weighing reads.
    const MOST_ENTRIES: usize = 500_000;
    /// What files of model weights are called.
    const WEIGHTS: [&'static str; 7] = ["safetensors", "gguf", "bin", "pt", "pth", "onnx", "ckpt"];
    /// The caches of models in the user's cache, by their place in it: what their tools download to by default.
    const MODEL_CACHES: [&'static str; 8] = [
        "huggingface",
        "modelscope",
        "torch/hub",
        "torch/sentence_transformers",
        "sentence_transformers",
        "whisper",
        "llama.cpp",
        "lm-studio",
    ];
    /// The variables by which tools name a cache of models of their own.
    const MODEL_VARIABLES: [&'static str; 6] = [
        "HF_HOME",
        "HF_HUB_CACHE",
        "HUGGINGFACE_HUB_CACHE",
        "TRANSFORMERS_CACHE",
        "MODELSCOPE_CACHE",
        "SENTENCE_TRANSFORMERS_HOME",
    ];
    /// Caches a compiler fills with kernels and graphs at an engine's first start, by their names.
    const COMPILERS: [&'static str; 11] = [
        "vllm",
        "flashinfer",
        "triton",
        "torch",
        "torch_extensions",
        "torchinductor",
        "nv",
        "ComputeCache",
        "cupy",
        "numba",
        "deep_gemm",
    ];
    /// Caches a package manager fills, by their names.
    const PACKAGES: [&'static str; 3] = ["pip", "uv", "pypoetry"];

    /// The caches of the user whose home is `home`, by the environment the engine runs with (`environment`), the folders in `skip` left out.
    pub fn new(home: &Path, environment: &BTreeMap<String, String>, skip: Vec<PathBuf>) -> Self {
        let said = |name: &str| environment.get(name).filter(|value| !value.trim().is_empty()).map(PathBuf::from);
        let base = said("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache"));
        let mut models: Vec<PathBuf> = Self::MODEL_CACHES.iter().map(|place| base.join(place)).collect();
        models.extend(Self::MODEL_VARIABLES.iter().filter_map(|name| said(name)));
        models.extend(said("TORCH_HOME").map(|torch| torch.join("hub")));
        let mut roots: Vec<PathBuf> = Vec::new();
        for own in Self::MODEL_VARIABLES.iter().chain(["TORCH_HOME"].iter()).filter_map(|name| said(name)) {
            if !own.starts_with(&base) && !roots.iter().any(|root| own.starts_with(root)) {
                roots.retain(|root| !root.starts_with(&own));
                roots.push(own);
            }
        }
        Self { home: home.to_path_buf(), base, roots, models, skip }
    }

    /// Each cache, weighed now: the folders at the top of the user's cache, and the others where they lie.
    pub fn weigh(&self) -> CacheWeights {
        let mut out = CacheWeights::default();
        let tops = std::fs::read_dir(&self.base).into_iter().flatten().flatten().map(|entry| entry.path());
        for top in tops.chain(self.roots.iter().cloned()).filter(|top| !self.skipped(top)) {
            self.weigh_top(&top, &mut out);
        }
        out
    }

    /// One top folder weighed, the caches of models inside it each apart: their bytes, and the files of weights in each.
    fn weigh_top(&self, top: &Path, out: &mut CacheWeights) {
        let inside: Vec<&PathBuf> = self.models.iter().filter(|model| model.starts_with(top) && model.as_path() != top).collect();
        let mut bytes: BTreeMap<PathBuf, u64> = BTreeMap::new();
        let mut weights: BTreeMap<PathBuf, BTreeMap<PathBuf, u64>> = BTreeMap::new();
        let (mut seen, mut waiting) = (0usize, vec![top.to_path_buf()]);
        while let Some(path) = waiting.pop() {
            seen += 1;
            if seen > Self::MOST_ENTRIES {
                out.folders.extend(inside.iter().map(|model| ((*model).clone(), None)));
                out.folders.insert(top.to_path_buf(), None);
                return;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                let entries = std::fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path());
                waiting.extend(entries.filter(|entry| !self.skipped(entry)));
            } else if meta.is_file() {
                let cache = inside.iter().filter(|model| path.starts_with(model)).max_by_key(|model| model.as_os_str().len());
                let cache = cache.map_or_else(|| top.to_path_buf(), |model| (*model).clone());
                *bytes.entry(cache.clone()).or_default() += meta.len();
                if Self::is_weights(&path, meta.len()) {
                    weights.entry(cache).or_default().insert(path, meta.len());
                }
            }
        }
        for cache in inside.into_iter().cloned().chain([top.to_path_buf()]) {
            // absent-ok: a cache that holds no file weighs nothing, and is weighed.
            let weighed = bytes.get(&cache).copied().unwrap_or(0);
            out.folders.insert(cache, Some(weighed));
        }
        out.weights.extend(weights);
    }

    fn skipped(&self, path: &Path) -> bool {
        self.skip.iter().any(|skip| path.starts_with(skip))
    }

    /// Whether a file is model weights: by what it is called, and big enough to be a model.
    fn is_weights(path: &Path, bytes: u64) -> bool {
        let called = path.extension().map(|extension| extension.to_string_lossy().to_lowercase());
        bytes >= Self::WEIGHTS_BYTES && called.is_some_and(|called| Self::WEIGHTS.contains(&called.as_str()))
    }

    /// The caches that grew from `before` to `after` by `NOISE` or more or took new model weights, and those either weighing could not
    /// weigh, each said as what it is: a download, or a growth allowed. A cache that came to be grew from nothing.
    pub fn grown(&self, before: &CacheWeights, after: &CacheWeights) -> Vec<TrialCache> {
        let mut folders: Vec<&PathBuf> = before.folders.keys().chain(after.folders.keys()).collect();
        folders.sort();
        folders.dedup();
        folders.into_iter().filter_map(|folder| self.change(folder, before, after)).collect()
    }

    /// How one cache changed, if it did.
    fn change(&self, folder: &Path, before: &CacheWeights, after: &CacheWeights) -> Option<TrialCache> {
        let was = before.folders.get(folder).copied().unwrap_or(Some(0)); // absent-ok: a cache not there before held nothing.
        let is = after.folders.get(folder).copied().unwrap_or(Some(0)); // absent-ok: a cache gone after holds nothing.
        let shown = self.shown(folder);
        let (Some(was), Some(is)) = (was, is) else {
            let said = format!("not weighed: more than {} entries", Self::MOST_ENTRIES);
            return Some(TrialCache { folder: shown, grew_bytes: None, download: false, said });
        };
        let grew = is.saturating_sub(was);
        let came = Self::came(before.weights.get(folder), after.weights.get(folder));
        let grew_bytes = Some(i64::try_from(grew).unwrap_or(i64::MAX)); // absent-ok: no cache grows past i64; the most is said.
        if !came.is_empty() {
            return Some(TrialCache {
                folder: shown,
                grew_bytes,
                download: true,
                said: format!("model weights: {}", came.join(", ")),
            });
        }
        if grew < Self::NOISE {
            return None;
        }
        if self.models.iter().any(|model| model == folder) {
            return Some(TrialCache { folder: shown, grew_bytes, download: true, said: "a cache of models".to_string() });
        }
        Some(TrialCache { folder: shown, grew_bytes, download: false, said: format!("{}, allowed", Self::kind(folder)) })
    }

    /// The files of weights that came to a cache or grew in it, in words: the first three by name with their size, and how many more.
    fn came(before: Option<&BTreeMap<PathBuf, u64>>, after: Option<&BTreeMap<PathBuf, u64>>) -> Vec<String> {
        let had = |path: &PathBuf| before.and_then(|files| files.get(path)).copied();
        let new: Vec<(&PathBuf, &u64)> =
            after.into_iter().flatten().filter(|(path, bytes)| had(path).is_none_or(|was| was < **bytes)).collect();
        let mut words: Vec<String> = new
            .iter()
            .take(3)
            .map(|(path, bytes)| {
                let name =
                    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
                format!("{name} ({:.1} MiB)", **bytes as f64 / 1_048_576.0)
            })
            .collect();
        if new.len() > 3 {
            words.push(format!("{} more", new.len() - 3));
        }
        words
    }

    /// What a cache that grew and took no model is, by its name: a compiler's, a package manager's, or another's.
    fn kind(folder: &Path) -> &'static str {
        let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(); // absent-ok: a root has no name, and is another's.
        if Self::COMPILERS.contains(&name.as_str()) {
            "compile cache"
        } else if Self::PACKAGES.contains(&name.as_str()) {
            "package cache"
        } else {
            "no model weights"
        }
    }

    /// A folder as the words say it: from the home, `~/.cache/huggingface`.
    fn shown(&self, folder: &Path) -> String {
        match folder.strip_prefix(&self.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => folder.display().to_string(),
        }
    }
}
