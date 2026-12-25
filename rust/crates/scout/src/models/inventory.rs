//! The fast disk's downloaded quants, including interrupted split models. The download ledger is the authority: foreign files and cell scratch never become deletion candidates.

use super::fetcher::ModelFetcher;
use super::files::Resolved;
use super::keeper::CacheKeeper;
use super::last_copy::{Pair, Round};
use super::leaving::Aside;
use super::uses::ModelUses;
use crate::errors::AppError;
use crate::state::ScoutState;
use rules::{KeptCopies, StorePath};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::PoisonError;

/// Content lengths measured by the downloader, independent of a caller's transient activity record.
pub(super) struct DownloadSizes {
    state: Arc<ScoutState>,
    key: String,
}

impl DownloadSizes {
    pub(super) fn new(state: Arc<ScoutState>, shelf: &str) -> Self {
        Self { state, key: format!("{shelf}DownloadSizes") }
    }

    pub(super) fn remember(&self, root: &Path, path: &Path, bytes: u64) {
        let Ok(relative) = path.strip_prefix(root) else { return };
        if bytes == 0 {
            return;
        }
        self.state.change(|doc| {
            let sizes = doc.entry(self.key.clone()).or_insert_with(|| json!({}));
            if let Some(sizes) = sizes.as_object_mut() {
                sizes.insert(relative.display().to_string(), json!(bytes));
            }
        });
    }

    fn get(&self, root: &Path, path: &Path) -> Option<u64> {
        let relative = path.strip_prefix(root).ok()?.display().to_string();
        self.state.get(&self.key)?.get(&relative)?.as_u64().filter(|bytes| *bytes > 0)
    }

    /// The lengths measured of what lay at `from`, kept under the paths it has at `to` (issue #216).
    pub(super) fn follow(&self, from: &str, to: &str) {
        self.state.change(|doc| {
            if let Some(Value::Object(sizes)) = doc.get_mut(&self.key) {
                let moved: Vec<(String, String)> =
                    sizes.keys().filter_map(|name| StorePath::moved(name, from, to).map(|new| (name.clone(), new))).collect();
                for (old, new) in moved {
                    if let Some(bytes) = sizes.shift_remove(&old) {
                        sizes.insert(new, bytes);
                    }
                }
            }
        });
    }
}

/// One quant: actual owned files and the complete split names they imply.
#[derive(Default)]
struct CachedQuant {
    files: BTreeSet<PathBuf>,
    expected: BTreeSet<PathBuf>,
}

impl CacheKeeper {
    /// How long the library is asked about the quant of a window, in seconds: a person waits for it to open.
    const WINDOW_ASKS: f64 = 5.0;

    /// Stable relative group names; the library is model / author / quant / files. Older, shallower layouts keep their parent as a group.
    fn quant_name(relative: &Path) -> Option<String> {
        let parts: Vec<_> = relative.components().collect();
        if parts.iter().any(|part| !matches!(part, Component::Normal(_))) {
            return None;
        }
        let count = 3.min(parts.len().saturating_sub(1));
        let path: PathBuf = parts.iter().take(count).collect();
        (!path.as_os_str().is_empty()).then(|| path.display().to_string())
    }

    fn quant_files(&self) -> BTreeMap<String, CachedQuant> {
        let root = Resolved::of(&self.models.cache_dir());
        let mut groups: BTreeMap<String, CachedQuant> = BTreeMap::new();
        for path in self.models.downloaded.paths() {
            let Ok(meta) = path.symlink_metadata() else { continue };
            if meta.file_type().is_symlink() || !Resolved::of(&path).starts_with(&root) {
                continue;
            }
            let Ok(relative) = path.strip_prefix(&root) else { continue };
            let Some(name) = Self::quant_name(relative) else { continue };
            let group = groups.entry(name).or_default();
            group.files.insert(path.clone());
            // A partial uses .tmp instead of .gguf; it must not count as a completed part.
            let model = if path.extension().is_some_and(|suffix| suffix == "tmp") { path.with_extension("gguf") } else { path };
            group.expected.extend(self.files_of(&[model.display().to_string()]));
        }
        groups
    }

    /// The latest confirmed start of each exact path, including shared parts. Only older
    /// successful entries lack lastRun. An explicit null never falls back to a later attempt.
    pub(super) fn last_runs(&self, uses: &[Value]) -> BTreeMap<PathBuf, i64> {
        let mut runs = BTreeMap::new();
        for entry in uses.iter().filter(|entry| entry.get("ok") == Some(&Value::Bool(true))) {
            let Some(at) = entry.get("lastRun").or_else(|| entry.get("at")).and_then(Value::as_i64) else { continue };
            for path in self.files_of_entry(entry) {
                runs.entry(path).and_modify(|last: &mut i64| *last = (*last).max(at)).or_insert(at);
            }
        }
        runs
    }

    /// Every quant, with exact bytes on disk and progress by completed parts. A byte total nobody measured is never guessed from equally sized parts.
    pub fn work_inventory(&self) -> Vec<Value> {
        let root = self.models.cache_dir();
        let uses = self.uses.entries();
        let (active, protected) = self.inventory_use(&uses);
        let runs = self.last_runs(&uses);
        let held = self.held_of_groups();
        self.quant_files().into_iter().map(|(name, group)| {
            let complete = group.expected.iter().filter(|file| group.files.contains(*file)).count();
            let loading = group.files.iter().any(|file| self.models.is_flying(file));
            let used = group.expected.iter().any(|file| protected.contains(file));
            // Whose copy this is when no cell of this machine runs it: the shelf was asked to hold it for an assembly of a group (issue #303).
            let for_group = group.expected.iter().any(|file| held.contains(file));
            let mut progress = complete as f64;
            let mut bytes = 0_u64;
            let mut files = Vec::new();
            let mut facts = Vec::new();
            for file in &group.files {
                let size = ModelFetcher::size_of(file);
                bytes += size;
                if file.extension().is_some_and(|suffix| suffix == "tmp")
                    && let Some(total) = self.models.download_sizes.get(&root, file)
                {
                    progress += (size as f64 / total as f64).min(1.0);
                }
                // One that stands aside for a moment is told by its own name.
                let file = &Aside::name_of(file).unwrap_or_else(|| file.clone());
                if let Ok(relative) = file.strip_prefix(&root) {
                    let name = relative.display().to_string();
                    let path = Resolved::of(file);
                    facts.push(json!({"file":name, "bytes":size, "inUse":active.contains(&path), "lastRun":runs.get(&path)}));
                    files.push(name);
                }
            }
            let partial = group.files.iter().any(|file| file.extension().is_some_and(|suffix| suffix == "tmp" || suffix == "part"));
            json!({"name": name, "bytes": bytes, "files": files, "fileFacts": facts, "completeFiles": complete,
                "totalFiles": group.expected.len(), "progressParts": progress, "complete": !partial && complete == group.expected.len(), "loading": loading, "inUse": used, "held": for_group})
        }).collect()
    }

    /// The live cells that hold or bring these very files, named for the operator (issue #261): a deletion of one quant refuses for the cells
    /// that touch that quant, not for every start on the machine. Empty when no live cell's start names them — a held file with no start of
    /// its own, or a copy still flying — and the refusal then speaks without a name rather than guessing one.
    fn holding_cells(&self, files: &BTreeSet<PathBuf>) -> Vec<String> {
        let live = self.cells.live_cells();
        let mut ids = BTreeSet::new();
        for entry in self.uses.entries() {
            if let Some(cell) = ModelUses::cell_of(&entry)
                && live.contains(cell)
                && !self.files_of_entry(&entry).is_disjoint(files)
            {
                ids.insert(cell.to_string());
            }
        }
        self.cells.called(&ids)
    }

    fn no_such_quant() -> AppError {
        AppError::with_status("this quant is no longer in the cache; refresh it", 409)
    }

    /// What the library has for the quant `name`, by the worst of its files, for the window that is about to delete it: `{name, pair}`, the words of `KeptCopies`.
    /// The last copy of a model goes by a person's word, and they are told first that it is the last. `pair` is null where nothing of it came whole: there is no
    /// copy to lose.
    pub fn pair_of_quant(&self, name: &str) -> Result<Value, AppError> {
        let quant = self.quant_files().remove(name).ok_or_else(Self::no_such_quant)?;
        let copies: Vec<PathBuf> = quant.files.into_iter().filter(|file| ModelFetcher::holds_a_model(file)).collect();
        let pairs = Round::new(&self.models, Self::WINDOW_ASKS, &|| true).pairs(copies.clone());
        let pair = copies.iter().map(|copy| pairs.of(&self.models, copy)).max();
        Ok(json!({"name": name, KeptCopies::PAIR: pair.map(Pair::word)}))
    }

    /// Delete exactly the quant and file snapshot the operator confirmed. Rechecked on the machine; live readers, a start bringing this very
    /// quant, stale snapshots and arbitrary paths are refused. A start bringing a DIFFERENT model does not refuse this one (issue #261): the
    /// guard is per quant — the files a live cell holds or brings — and not a blanket over every start on the machine.
    pub fn delete_work_quant(&self, asked: &Value) -> Result<Value, AppError> {
        let _one = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.models.relocation.refuse_while_moving()?;
        let name = asked.get("name").and_then(Value::as_str).ok_or_else(|| AppError::new("name is required"))?;
        let row = self
            .work_inventory()
            .into_iter()
            .find(|row| row.get("name").and_then(Value::as_str) == Some(name))
            .ok_or_else(Self::no_such_quant)?;
        if row.get("held") == Some(&Value::Bool(true)) {
            return Err(AppError::with_status(
                "this quant belongs to an on-demand group; remove its assemblies from the group first",
                409,
            ));
        }
        if row.get("inUse") == Some(&Value::Bool(true)) || row.get("loading") == Some(&Value::Bool(true)) {
            let named = self.holding_cells(&self.files_of_entry(&row));
            let words = if named.is_empty() {
                "this quant is in use; stop its cells before deleting it".to_string()
            } else {
                format!("this quant is in use by {}; stop them before deleting it", named.join(", "))
            };
            return Err(AppError::with_status(words, 409));
        }
        if asked.get("expectBytes") != row.get("bytes") || asked.get("expectFiles") != row.get("files") {
            return Err(AppError::with_status("the cached quant changed; refresh and confirm its files again", 409));
        }
        let group = self.quant_files().remove(name).ok_or_else(|| AppError::with_status("the cached quant disappeared", 409))?;
        let files: Vec<String> = group.files.iter().map(|file| file.display().to_string()).collect();
        let result = self.models.evict(&files, &[]);
        self.forget_figures();
        Ok(result)
    }
}
