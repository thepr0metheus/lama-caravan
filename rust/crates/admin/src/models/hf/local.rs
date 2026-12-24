//! What of a repository already lies here.

use super::*;
use crate::fleet::model_cache::ShelfReader;
use crate::models::gc::ModelGc;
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
        let (root, model, author) = self.scan_root(repo_id);
        let mut names = BTreeSet::new();
        let mut files = Map::new();
        let mut folders = Vec::new();
        let formats = self.app.runners.weight_formats();
        let mut paths = Vec::new();
        if root.is_dir() {
            folders = Self::checkpoint_folders(&root);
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
            let models_dir = self.app.models_dir();
            let shelves = ShelfReader::of(self.app);
            // A name can exist in several quants. Describe the same path the local row selected.
            for fields in files.values_mut().filter_map(Value::as_object_mut) {
                let path = fields.get("path").and_then(Value::as_str).map(Path::new);
                if let Some(rel) = path.and_then(|path| Walker::relative(path, &models_dir)) {
                    fields.extend(shelves.words_for_path(&rel));
                }
            }
            self.add_copies(&mut files, &paths, &models_dir);
        }
        let prefix = if author.is_empty() { format!("{model}/") } else { format!("{model}/{author}/") };
        let library = Self::library_files(&ModelList::locations(self.app, false), &prefix, &formats);
        json!({"ok": true, "localNames": names, "localFiles": files, "libraryFiles": library, "checkpointFolders": folders})
    }

    /// The copies of each name of `files` among `paths`, as `copies`: what the page asks about before it deletes (#762). A name can lie in
    /// several quants, and each copy is a path of its own, with what its deletion frees — a link goes as a link — and who loses it
    /// (`ModelGc::name_copies`).
    fn add_copies(&self, files: &mut Map<String, Value>, paths: &[PathBuf], models_dir: &Path) {
        let copy = |path: &PathBuf| {
            let (rel, meta) = (Walker::relative(path, models_dir)?, std::fs::symlink_metadata(path).ok()?);
            Some(json!({"path": rel, "sizeBytes": meta.size()}))
        };
        let mut copies: Vec<Value> = paths.iter().filter_map(copy).collect();
        ModelGc::of(self.app).name_copies(copies.iter_mut());
        for (name, row) in files.iter_mut() {
            let same = |copy: &&Value| RelPath::name(&Coerce::text(copy.get("path"))) == name;
            let named: Vec<&Value> = copies.iter().filter(same).collect();
            Coerce::put(row, "copies", json!(named));
        }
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
                    json!({"store": {"id": store.id, "name": store.name}, "size": figure("size"), "mtime": figure("mtime")}),
                );
            }
        }
        json!(found)
    }
}
