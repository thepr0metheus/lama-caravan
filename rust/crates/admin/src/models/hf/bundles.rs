//! What a repository's listing offers to download as one folder, each by the key /hf's page asks for it: a safetensors checkpoint, and
//! a repository a package's table of models lists (#228, #437) in the folder its runner reads — and the files of the repository read
//! off the hub to say them. Where the rest stands is said here too: the grey list, and the weights of a format the caravan does not read
//! (issue #483).

use super::*;
use crate::domain::runner::RunnerRegistry;
use crate::models::checkpoints::ModelCheckpoints;
use rules::model_table::{ModelTable, TableModel, TablePlace};
use rules::whole_folder::{FolderLook, FoundFile, WholeRule};

/// The folders of a checkpoint its engine reads beside the weights (issue #338): the packages supporting the checkpoint's
/// `model_type` name them (`models.checkpoint_folders`), and the plan takes each whole — a `.pt` or an `.onnx` in one is a part of the
/// model, not a copy of its weights in another format. None for a checkpoint nobody claims, or whose config was not read: then no folder
/// is taken by name, and the plan is what it was before the field.
struct CheckpointFolders {
    names: Vec<&'static str>,
}

impl CheckpointFolders {
    /// The folders the engines read beside the weights of the checkpoint that `config` describes.
    fn of(app: &App, config: Option<&Value>) -> Self {
        // absent-ok: a config not read says no type, and a type nobody claims names no folder.
        let model_type = config.map(|doc| ModelCheckpoints::said(doc).kind).unwrap_or_default();
        Self { names: app.runners.checkpoint_folders_for(&model_type) }
    }

    /// Whether the file at the repository's `path` lies inside one of the folders, at any depth.
    fn hold(&self, row: &Value) -> bool {
        let path = Coerce::text(row.get("path"));
        self.names.iter().any(|name| path.strip_prefix(name).is_some_and(|rest| rest.starts_with('/')))
    }
}

/// A repository's listing on the hub as the rule of a whole folder asks it (`rules::whole_folder`): a file of it whole by the size the
/// hub says, and an index's text read off the hub (`index`) only where the rule asks for one — a sharded checkpoint's.
struct HubListing<'a, F> {
    files: &'a [Value],
    index: F,
}

impl<F> HubListing<'_, F> {
    fn row(&self, name: &str) -> Option<&Value> {
        self.files.iter().find(|row| Coerce::text(row.get("path")) == name)
    }
}

impl<F: Fn(&str) -> Option<String>> FolderLook for HubListing<'_, F> {
    fn file(&self, name: &str) -> FoundFile {
        match self.row(name) {
            None => FoundFile::Absent,
            Some(found) if Coerce::whole(found.get("size")) > 0 => FoundFile::Whole,
            Some(_) => FoundFile::Empty,
        }
    }

    fn bytes(&self, name: &str) -> Option<u64> {
        u64::try_from(Coerce::whole(self.row(name)?.get("size"))).ok()
    }

    fn text(&self, name: &str) -> Option<String> {
        (self.index)(name)
    }
}

/// The rows the packages' tables of models give a repository one of them lists (#228, #437), a table a runner carries beside its package
/// among them (`Runner::library_table`, Strata's Qwen4 builds, #529): the files a row downloads into the folder its runner reads, or —
/// the repository no whole model by the table's rule — the folder and the `error`, which names no file. Each stands once, under the key
/// /hf's page asks for every table (`table`, a row of each table listing it, with the runner and the word of its field): until #438 a row
/// of whisper's or NLLB's table stood again under a key of its rule (`ctranslate2`, `translate`). The rows alone say which files they
/// show: the grey list leaves those out (issue #507), and the answer carries the rows themselves.
struct BundleRows {
    rows: Vec<Value>,
}

impl BundleRows {
    /// The rows of the tables that list `repo`, whose listing is `files`: none for a repository no table lists.
    fn of(registry: &RunnerRegistry, repo: &str, files: &[Value], index: impl Fn(&str) -> Option<String>) -> Self {
        let listing = HubListing { files, index };
        let mut rows = Vec::new();
        for runner in registry.all() {
            let Some(table) = runner.library_table() else { continue };
            for model in &table.rows {
                for place in model.places().filter(|place| place.repo.as_deref() == Some(repo)) {
                    rows.push(Self::row(runner.row().id, table, model, place, &listing));
                }
            }
        }
        Self { rows }
    }

    /// One table's row: the files of the listing the place's folder reads, with their format and their size, or why the repository is
    /// no whole model by the table's rule.
    fn row<F: Fn(&str) -> Option<String>>(
        id: &str,
        table: &ModelTable,
        model: &TableModel,
        place: &TablePlace,
        listing: &HubListing<'_, F>,
    ) -> Value {
        let said = json!({"runner": id, "word": model.word, "folder": place.folder});
        let loads = match table.whole.check(place, listing) {
            Ok(loads) => loads,
            Err(why) => return Self::with(said, json!({"error": Self::refusal(table, place, &why)})),
        };
        let files: Vec<&Value> =
            listing.files.iter().filter(|row| table.whole.reads(place, &Coerce::text(row.get("path")), &loads)).collect();
        // absent-ok: every file kept here was sized above; a size the hub did not say would have made it no whole file.
        let total: i64 = files.iter().map(|row| Coerce::whole(row.get("size"))).sum();
        let format = (place.rule != WholeRule::Files).then(|| table.whole.format(&loads)).flatten();
        Self::with(said, json!({"format": format, "files": files, "totalSize": total}))
    }

    /// Why a repository is no whole model by the rule of its place, as /hf's page says it.
    fn refusal(table: &ModelTable, place: &TablePlace, why: &str) -> String {
        match place.rule {
            WholeRule::CTranslate2 => "Incomplete or conflicting CTranslate2 files".to_string(),
            WholeRule::Transformers => format!("Not one whole {} checkpoint: {why}", table.name),
            WholeRule::Files => format!("Not the files {} lists for its folder: {why}", table.name),
        }
    }

    fn with(mut said: Value, more: Value) -> Value {
        if let (Some(said), Value::Object(more)) = (said.as_object_mut(), more) {
            said.extend(more);
        }
        said
    }

    /// Whether a bundle's table lists the repository: then a row stands on its card, whole or with the reason it is not.
    fn listed(&self) -> bool {
        !self.rows.is_empty()
    }

    /// The files of a format the caravan reads (a GGUF, a package's, #435) as the card stands them: those offered one by one, and the
    /// grey. Where no table lists the repository, each is offered. Where one does, none is (#483): a file a row downloads stands in
    /// that row (issue #507), and the rest is grey — the other PLE table of the Qwen4 builds reads like a quant of a model by its name,
    /// and is none (#529).
    fn offered(&self, files: Vec<Value>) -> (Vec<Value>, Vec<Value>) {
        if !self.listed() {
            return (files, Vec::new());
        }
        (Vec::new(), files.into_iter().filter(|row| !self.shows(row)).collect())
    }

    /// Whether a row downloads the repository's file `row`, by its path: a file of the same name in another folder is not the row's.
    fn shows(&self, row: &Value) -> bool {
        let path = Coerce::text(row.get("path"));
        self.rows
            .iter()
            // absent-ok: a row with an `error` names no file, and takes none out of the grey list.
            .filter_map(|bundle| bundle.get("files").and_then(Value::as_array))
            .flatten()
            .any(|file| Coerce::text(file.get("path")) == path)
    }

    /// The rows into the answer, under `table`: each with its folder, and the files and their format or the error. No key for a
    /// repository no table lists.
    fn answer(self, fields: &mut Map<String, Value>) {
        if !self.rows.is_empty() {
            fields.insert("table".to_string(), json!(self.rows));
        }
    }
}

impl<'app> HubBrowser<'app> {
    /// A human badge for a safetensors checkpoint.
    pub(super) fn safetensors_format(repo_id: &str, config: Option<&Value>) -> String {
        let upper = repo_id.to_uppercase();
        if let Some(hint) = Self::ST_NAME_HINTS.iter().find(|hint| upper.contains(**hint)) {
            return (*hint).to_string();
        }
        let field = |path: &[&str]| path.iter().try_fold(config?, |value, key| value.get(*key));
        let method = Coerce::text(field(&["quantization_config", "quant_method"])).to_lowercase();
        if !method.is_empty() {
            return match method.as_str() {
                "modelopt" => "NVFP4".to_string(),
                "fp8" => "FP8".to_string(),
                "awq" => "AWQ".to_string(),
                "gptq" => "GPTQ".to_string(),
                "autoround" => "AUTOROUND".to_string(),
                "bitsandbytes" => "BNB".to_string(),
                other => other.to_uppercase(),
            };
        }
        let said = field(&["torch_dtype"]).filter(|said| Coerce::truthy(Some(*said))).or_else(|| field(&["dtype"]));
        match Coerce::text(said).to_lowercase().as_str() {
            "bfloat16" => "BF16".to_string(),
            "float16" => "FP16".to_string(),
            "float32" => "FP32".to_string(),
            _ => "SAFETENSORS".to_string(),
        }
    }

    /// The repository's config.json as the hub gives it.
    fn repo_config(&self, repo_id: &str) -> Option<Value> {
        serde_json::from_slice(&self.repo_file(repo_id, "config.json")?).ok()
    }

    /// A file of the repository as the hub gives it, up to 16 MiB: its config, the index of a sharded checkpoint.
    fn repo_file(&self, repo_id: &str, path: &str) -> Option<Vec<u8>> {
        let url = format!("{}/{}/resolve/main/{}", self.app.hub(), Percent::encode_path(repo_id), Percent::encode_path(path));
        let fields = HubAccess::fields(&self.app.hf_token());
        let answer = self.app.http.following_with(&url, &fields, Duration::from_secs(8)).ok()?;
        answer.text(16 << 20).ok()
    }

    pub(super) fn listing_of(
        &self,
        repo_id: &str,
        files: Vec<Value>,
        st_files: Vec<Value>,
        mut other_files: Vec<Value>,
        last_modified: &str,
        weights: &OtherWeights,
    ) -> Value {
        // A checkpoint's index is read off the hub only for a repository a table lists, and only when it has one (issue #228). A table
        // reads every file of the listing, a GGUF of a set among them: a Qwen4 build's PLE table lies beside its `.strata` file (#529).
        let index = |path: &str| self.repo_file(repo_id, path).and_then(|raw| String::from_utf8(raw).ok());
        let listed: Vec<Value> = files.iter().chain(&st_files).cloned().collect();
        let bundles = BundleRows::of(&self.app.runners, repo_id, &listed, index);
        let (files, grey) = bundles.offered(files);
        other_files.extend(grey);
        let is_weights = Self::checkpoint_weights;
        // Read before the plan is drawn: its `model_type` says which folders the engine reads beside the weights (issue #338).
        let config = if Self::plans_checkpoint(&st_files, &bundles) { self.repo_config(repo_id) } else { None };
        let (st_files, other_files, mut other_weights) = self.sort_out(st_files, other_files, config.as_ref(), &bundles, weights);
        let mut files = files;
        Namesakes::mark(files.iter_mut().chain(&mut other_weights));
        let mut result = json!({"ok": true, "repo": repo_id, "files": files, "lastModified": last_modified});
        let Value::Object(fields) = &mut result else {
            return result;
        };
        // An empty list is no key: the page draws no group for it, as it drew none for an empty grey list before.
        for (key, rows) in [("otherFiles", other_files), ("otherWeights", other_weights)] {
            if !rows.is_empty() {
                fields.insert(key.to_string(), json!(rows));
            }
        }
        bundles.answer(fields);
        if st_files.iter().any(is_weights) {
            // absent-ok: `int(f.get("size") or 0)`: what the hub did not size adds nothing.
            let total: i64 = st_files.iter().map(|row| Coerce::whole(row.get("size"))).sum();
            fields.insert(
                "safetensors".to_string(),
                json!({"format": Self::safetensors_format(repo_id, config.as_ref()), "files": st_files, "totalSize": total}),
            );
        }
        result
    }

    /// Whether a file of a repository is a safetensors checkpoint's weights: one of them makes the repository's other files a plan.
    fn checkpoint_weights(row: &Value) -> bool {
        Coerce::text(row.get("name")).to_lowercase().ends_with(".safetensors")
    }

    /// Whether a repository's files are a safetensors checkpoint's plan: weights of one, in a repository no table lists. A repository a
    /// table lists goes by its table, weights or not (#507): a Qwen4 build's Loop file is a `.safetensors` of its row (#529), and the
    /// plan would lay every build of the repository into one folder the library reads as a checkpoint's.
    fn plans_checkpoint(st_files: &[Value], bundles: &BundleRows) -> bool {
        !bundles.listed() && st_files.iter().any(Self::checkpoint_weights)
    }

    /// Where the files no format the caravan reads names stand on a repository's card, answered as the plan, the grey list and the
    /// weights of another format, the last two by the name's lower case. Beside safetensors weights in a repository no table lists
    /// (`plans_checkpoint`) the plan takes the rest, the copies of the weights in another format grey and the folders the engine reads
    /// beside them whole (#338). In a repository a bundle's table lists, a file the bundle's row downloads stands in that row alone
    /// (issue #507), and the rest stays grey, as before — never offered alone: one of them downloaded alone would lay a part of the
    /// checkpoint in the folder the library reads as its engine's (`ModelFiles::folder_kind`). In a repository with neither, the weights
    /// of a format the caravan does not read are offered as they are (`OtherWeights`, issue #483), and the rest is grey.
    fn sort_out(
        &self,
        mut st_files: Vec<Value>,
        mut other_files: Vec<Value>,
        config: Option<&Value>,
        bundles: &BundleRows,
        weights: &OtherWeights,
    ) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
        let mut other_weights = Vec::new();
        if Self::plans_checkpoint(&st_files, bundles) {
            let folders = CheckpointFolders::of(self.app, config);
            let (kept, doubles): (Vec<Value>, Vec<Value>) = st_files.into_iter().partition(|row| {
                let lower = Coerce::text(row.get("name")).to_lowercase();
                folders.hold(row) || !Self::DUPLICATE_WEIGHTS.iter().any(|end| lower.ends_with(end))
            });
            let (inside, outside): (Vec<Value>, Vec<Value>) = other_files.into_iter().partition(|row| folders.hold(row));
            other_files = outside;
            other_files.extend(doubles);
            st_files = kept;
            st_files.extend(inside);
        } else if bundles.listed() {
            other_files.extend(std::mem::take(&mut st_files).into_iter().filter(|row| !bundles.shows(row)));
        } else {
            let (found, rest) = weights.split(std::mem::take(&mut st_files));
            other_weights = found;
            other_files.extend(rest);
        }
        let grey_order = |row: &Value| Coerce::text(row.get("name")).to_lowercase();
        other_files.sort_by_key(grey_order);
        other_weights.sort_by_key(grey_order);
        (st_files, other_files, other_weights)
    }
}
