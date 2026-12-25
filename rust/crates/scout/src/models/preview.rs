//! A read-only estimate for an actual request. Never reserve, touch settings, or pass a
//! preview back to admission: the latter always takes a fresh reading and finds its own copies.
use super::member::Goes;
use super::parts::Model;
use super::{CacheKeeper, ModelFetcher, Patience, Space};
use crate::errors::AppError;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// The copies that do not match the library, and how many the list of them cannot tell of: a list without those would read as whole.
struct Mismatched {
    rows: Vec<Value>,
    /// Read by their beginning only, which is the library's: each may still differ further on.
    alike: usize,
    /// Nobody can tell anything of them.
    unknown: usize,
}

impl CacheKeeper {
    fn preview_disk(&self, mount: &str) -> Result<Space, AppError> {
        self.models.relocation.refuse_while_moving()?;
        if self.models.book.try_lock().map_or(true, |mut book| book.busy()) {
            return Err(AppError::with_status("a model transfer is in progress", 409));
        }
        let disk = self.shelf_disk(&self.models.cache_dir());
        disk.filter(|d| mount.starts_with('/') && d.mount.as_deref() == Some(mount))
            .ok_or_else(|| AppError::with_status("model disk unknown or changed", 409))
    }

    /// The caller knows the extra bytes and names every file required, including existing parts.
    pub fn preview(&self, work: &Self, asked: &Map<String, Value>) -> Result<Value, AppError> {
        let target = match asked.get("shelf").and_then(Value::as_str) {
            Some("work") if work.models.folder_chosen() => work,
            Some("cache") if !self.models.off.is_off() => self,
            _ => return Err(AppError::with_status("model folder unavailable", 409)),
        };
        let mount = asked.get("path").and_then(Value::as_str).ok_or_else(|| AppError::new("mount required"))?;
        let bytes = asked.get("needBytes").and_then(Value::as_u64).ok_or_else(|| AppError::new("needBytes required"))?;
        let files: Vec<String> = asked
            .get("files")
            .and_then(Value::as_array)
            .and_then(|names| names.iter().map(|name| name.as_str().map(str::to_string)).collect())
            .ok_or_else(|| AppError::new("files required"))?;
        if files.is_empty()
            || files.iter().any(|f| f.is_empty() || Path::new(f).components().any(|p| !matches!(p, Component::Normal(_))))
        {
            return Err(AppError::new("relative model files required"));
        }
        let disk = target.preview_disk(mount)?;
        let pins = target.files_of(&files);
        for path in &pins {
            if !path.starts_with(super::Resolved::of(&target.models.cache_dir()))
                || Space::same(Some(&disk), target.shelf_disk(path).as_ref()) != Some(true)
            {
                return Err(AppError::with_status("model destination changed", 409));
            }
        }
        let shelves = &[self, work];
        let patience = Patience { until: target.models.clock.monotonic() + super::comparison::Comparison::RPC, go_on: &|| true };
        let refused = |words: String| AppError::with_status(words, 409);
        let models = self.looked_at(shelves, &disk, &BTreeSet::new(), &patience).map_err(refused)?;
        let required = Self::required(bytes, &disk);
        // A model that does not fit whatever they turn out to be is told so at once, as its start is.
        let read_by = (Self::most(&models, shelves, &disk, &pins) >= required).then_some(&patience);
        let (going, staying) = Self::going(models, shelves, &disk, &pins, required, read_by).map_err(refused)?;
        let now = target.preview_disk(mount)?;
        if Space::same(Some(&disk), Some(&now)) != Some(true) || (required == 0 && Self::required(bytes, &now) > 0) {
            return Err(AppError::with_status("disk space changed, check again", 409));
        }
        let others = Self::unpaired(going.iter().chain(&staying), &disk, &Self::pins(shelves, &pins));
        Self::estimate(bytes, &now, &going, others)
    }

    /// The room that lacks for `bytes`: none for a model that is here already.
    fn required(bytes: u64, disk: &Space) -> u128 {
        if bytes == 0 { 0 } else { ModelFetcher::missing(bytes, disk.free) }
    }

    /// Every copy found without a pair in the library, whatever may become of it (issue #763): what lies there in its place, the controller's word on
    /// it, and the assemblies it stays for.
    fn unpaired<'m, 'a: 'm>(models: impl Iterator<Item = &'m Model<'a>>, disk: &Space, pins: &BTreeSet<PathBuf>) -> Mismatched {
        let by_name = models.flat_map(|model| model.parts().iter().map(move |copy| (&copy.path, (copy, model))));
        let copies: BTreeMap<_, _> = by_name.collect();
        let rows = copies.values().filter_map(|(copy, model)| {
            let instead = copy.alone()?.instead.as_ref();
            let (word, needed_by) = model.word_on(copy)?;
            Some(json!({"shelf": copy.shelf.models.shelf.word, "file": copy.file(), "bytes": copy.bytes,
                "library": if instead.is_some() { "other" } else { "none" }, "word": word.word(),
                "neededBy": needed_by, "inUse": !model.still_safe(disk, pins)}))
        });
        Mismatched {
            rows: rows.collect(),
            alike: copies.values().filter(|(copy, _)| copy.only_begun()).count(),
            unknown: copies.values().filter(|(copy, _)| copy.goes().is_none() && copy.alone().is_none()).count(),
        }
    }

    fn estimate(bytes: u64, disk: &Space, models: &[Model<'_>], others: Mismatched) -> Result<Value, AppError> {
        let required = Self::required(bytes, disk);
        let mut rows = Vec::new();
        let mut freed = 0_u128;
        for model in models {
            if freed >= required {
                break;
            }
            rows.extend(model.parts().iter().map(|copy| {
                json!({"shelf":copy.shelf.models.shelf.word,"file":copy.file(),"bytes":copy.bytes,"lastRun":copy.last,
                    "why":copy.goes().and_then(Goes::word)})
            }));
            freed += model.bytes();
        }
        let missing = required.saturating_sub(freed);
        let possible = missing == 0;
        let left = (u128::from(disk.free) + freed).checked_sub(u128::from(bytes)).filter(|_| possible);
        if required > u128::from(u64::MAX) || freed > u128::from(u64::MAX) || left.is_some_and(|n| n > u128::from(u64::MAX)) {
            return Err(AppError::new("model sizes overflow"));
        }
        Ok(json!({"ok":true,"possible":possible,"disk":disk.reported(),"reserveBytes":ModelFetcher::LEFT_FREE,
            "needBytes":bytes,"requiredBytes":required,"candidates":rows,"removeCount":if possible {rows.len()}else{0},
            "candidateBytes":freed,"missingBytes":missing,"remainingBytes":left,
            "unpaired":others.rows,"alike":others.alike,"unknown":others.unknown}))
    }
}
