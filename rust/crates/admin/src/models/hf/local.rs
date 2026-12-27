//! What of a repository already lies here.

use super::*;
use crate::fleet::model_cache::ShelfReader;
use crate::models::gc::{Called, ModelGc};
use crate::models::model_tables::ModelTables;
use crate::models::verify::{CheckpointLayout, CopyProofs};
use rules::StorePath;
use std::path::Path;

impl<'app> HubBrowser<'app> {
    /// `<model>/<author>` under the models folder: where this page lays a repository out.
    pub(super) fn scan_root(&self, repo_id: &str) -> (PathBuf, String, String) {
        let author =
            if repo_id.contains('/') { repo_id.split('/').next().unwrap_or_default().to_string() } else { String::new() };
        let model = Self::model_name(repo_id).to_string();
        let root = self.app.models_dir().join(&model);
        (if author.is_empty() { root } else { root.join(&author) }, model, author)
    }

    /// What we have locally from this repository, and in what shape.
    pub fn local_check(&self, repo_id: &str) -> Value {
        let repo_id = Coerce::strip(repo_id).trim_matches('/');
        if repo_id.is_empty() {
            return json!({"ok": false, "error": "missing repo"});
        }
        // The name says the folder, so it is checked before the disk is read (issue #772).
        if repo_id.split('/').any(|part| matches!(part, "." | "..")) {
            return json!({"ok": false, "error": "invalid repo id"});
        }
        let (root, model, author) = self.scan_root(repo_id);
        let own = if author.is_empty() { model } else { format!("{model}/{author}") };
        let models_dir = self.app.models_dir();
        let mut names = BTreeSet::new();
        let mut files = Map::new();
        let (mut checkpoints, mut folders) = (Vec::new(), Vec::new());
        let formats = self.app.runners.weight_formats();
        let mut paths = Vec::new();
        if root.is_dir() {
            checkpoints = Self::checkpoint_folders(&root);
            folders = self.folder_copies(repo_id, &models_dir);
            paths = Walker::ending_in_any(&root, &formats.endings());
            for path in &paths {
                let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                names.insert(name.clone());
                let Ok(meta) = std::fs::metadata(path) else {
                    files.entry(name).or_insert_with(|| json!({}));
                    continue;
                };
                // absent-ok: a row with no time is older than any file.
                let newer = files.get(&name).is_none_or(|row| meta.mtime() > Coerce::i64_or_zero(row.get("mtime")));
                if newer {
                    files.insert(name, json!({"size": meta.size(), "mtime": meta.mtime(), "path": path.to_string_lossy()}));
                }
            }
        }
        if !files.is_empty() {
            let shelves = ShelfReader::of(self.app);
            // A name can exist in several quants. Describe the same path the local row selected.
            for fields in files.values_mut().filter_map(Value::as_object_mut) {
                let path = fields.get("path").and_then(Value::as_str).map(Path::new);
                if let Some(rel) = path.and_then(|path| Walker::relative(path, &models_dir)) {
                    fields.extend(shelves.words_for_path(&rel));
                }
            }
        }
        let mut copies = self.file_copies(&paths, &models_dir);
        if !copies.is_empty() || !folders.is_empty() {
            // Who loses each is told out of one reading of the saved cells.
            ModelGc::of(self.app).name_copies(copies.iter_mut().chain(folders.iter_mut()));
        }
        for (name, row) in &mut files {
            let same = |copy: &&Value| RelPath::name(&Coerce::text(copy.get("path"))) == name;
            let named: Vec<&Value> = copies.iter().filter(same).collect();
            Coerce::put(row, "copies", json!(named));
        }
        // A mark of `referencedBy` is for the request; its reader is told an assembly by its name (issue #772).
        let assemblies = Called::of(self.app).among(copies.iter().chain(&folders)).said();
        let library = Self::library_files(&ModelList::locations(self.app, false), &format!("{own}/"), &formats);
        json!({"ok": true, "localNames": names, "localFiles": files, "libraryFiles": library, "checkpointFolders": checkpoints, "folders": folders, "assemblies": assemblies})
    }

    /// The models of the repository that are folders themselves — a checkpoint, a folder of a package's table — each by its path, with `sizeBytes`,
    /// what its deletion frees, and `files`, how many it erases (#787), where the folder reads to the end. The page's row of such a model could only download it: it did not say that the model was here, and had no bin
    /// (issue #772). They come of the walk a deletion takes its folders from (`Picked::all`), so nothing is offered that it would refuse: a folder
    /// behind a link, or one inside another model's folder.
    fn folder_copies(&self, repo_id: &str, models_dir: &Path) -> Vec<Value> {
        let own = CheckpointLayout::repo_folder(repo_id);
        let row = |(rel, kind): (String, String)| {
            let folder = models_dir.join(&rel);
            let (size, _) = ModelArtifacts::folder_weight(&folder);
            let mut row = json!({"path": rel, "kind": kind, "sizeBytes": size});
            if let Ok(files) = Walker::count(&folder) {
                Coerce::put(&mut row, "files", json!(files));
            }
            row
        };
        let folders = ModelTables::new(&self.app.runners).dirs(models_dir).into_iter();
        folders.filter(|(rel, _)| StorePath::lies_in(rel, &own)).map(row).collect()
    }

    /// The copies of the files at `paths`: what the page asks about before it deletes (#762). A name can lie in several quants, and each copy is a
    /// path of its own, with `sizeBytes`, what its deletion frees: a link goes as a link. `size` and `mtime` are the file's own, through a link
    /// too, and `sha256` is what a check read in it as it is now: they tell the copies of two files of one name apart (`Namesakes::origin`,
    /// issue #772). No file at a link's end, no size; no check, no sum.
    fn file_copies(&self, paths: &[PathBuf], models_dir: &Path) -> Vec<Value> {
        let proofs = CopyProofs::of(self.app);
        let copy = |path: &PathBuf| {
            let (rel, freed) = (Walker::relative(path, models_dir)?, std::fs::symlink_metadata(path).ok()?.size());
            let (size, mtime) = std::fs::metadata(path).ok().map(|file| (file.size(), file.mtime())).unzip();
            let read = proofs.read(&rel);
            Some(json!({"path": rel, "sizeBytes": freed, "size": size, "mtime": mtime, "sha256": read}))
        };
        paths.iter().filter_map(copy).collect()
    }

    /// The folders directly under <model>/<author>/ that hold safetensors weights, by name.
    pub(super) fn checkpoint_folders(root: &std::path::Path) -> Vec<String> {
        let labels: BTreeSet<String> = Walker::ending_in(root, ".safetensors")
            .iter()
            .filter_map(|weights| {
                let rel = Walker::relative(weights, root)?;
                let (first, _) = rel.split_once('/')?;
                (!ModelArtifacts::hidden(first)).then(|| first.to_string())
            })
            .collect();
        labels.into_iter().collect()
    }

    /// The weight files under one repository's folder in every usable library, by name: of `formats`, GGUF and those the packages declare.
    pub(super) fn library_files(locations: &Locations, prefix: &str, formats: &WeightFormats) -> Value {
        let mut found: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (rel, store, file) in locations.library_copies().into_iter().map(|copy| (&copy.0, &copy.1, &copy.2)) {
            if rel.starts_with(prefix) && formats.holds(rel) {
                // absent-ok: `int(f.get(...) or 0)`: what the look did not get is no figure.
                let figure = |key: &str| Coerce::whole(file.get(key));
                found.entry(RelPath::name(rel).to_string()).or_default().push(
                    json!({"store": {"id": store.id, "name": store.name}, "path": rel, "size": figure("size"), "mtime": figure("mtime")}),
                );
            }
        }
        json!(found)
    }
}
