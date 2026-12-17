//! Which names on a disk are models: the formats of one weight file (`WeightFormats`), the folders that are one model each, and the names
//! no walk looks into. The controller's library walk, its manager and its mover (admin `ModelArtifacts`) and a scout's look at a folder
//! before the operator names it the library (issue #119) count by these rules: a format a package declares is seen by all of them at once.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The rule of the folders that are one model each, and of the names no walk looks into.
pub struct ModelFiles;

impl ModelFiles {
    /// Names no walk looks into: dotfiles, Synology's #recycle and @eaDir, and macOS's "._name" shadows on a share.
    pub fn hidden(name: &str) -> bool {
        matches!(name.chars().next(), Some('.' | '#' | '@'))
    }

    /// The kind of a hub cache: a folder `<top>/models--<author>--<name>` of the library, as the Hugging Face hub lays one out — its blobs,
    /// and snapshots of links into them. It is one model, whole, and no engine's: no start hands it to a cell and no picker offers it; the
    /// clean-up lists it whole and deletes it whole, and a rename keeps out of it (issue #436). Until #436 the library knew a cache only
    /// under `whisper/` and `translate/`, where the cells of those engines downloaded their models by themselves before #228, and read it
    /// while a model's own folder was not there; a cache under any other folder was walked into, and each of its snapshots became a model.
    pub const HUB_CACHE: &'static str = "hf-cache";

    /// The parts of a library path, without the empty ones and `.`.
    fn parts(rel: &str) -> Vec<&str> {
        rel.split('/').filter(|part| !part.is_empty() && *part != ".").collect()
    }

    /// Whether a library path is a hub cache or lies in one: its second part is the hub's folder of a repository,
    /// `models--<author>--<name>`. The name of the folder above it does not matter.
    pub fn in_hub_cache(rel: &str) -> bool {
        Self::parts(rel).get(1).is_some_and(|second| second.starts_with("models--"))
    }

    /// The kind of model a directory is by itself, from its path inside the library and the names of its files: the kind told for a
    /// folder a package's table names (`tables` — a whisper size's CTranslate2 folder, a Moonshine language's, safetensors weights or
    /// not), "safetensors", `HUB_CACHE`, or "" for an ordinary folder.
    pub fn folder_kind<'t>(rel: &str, names: &[String], tables: &'t TableFolders) -> &'t str {
        let parts = Self::parts(rel);
        // The library's own top is a library, not a model: a stray .safetensors lying there would otherwise make the whole library one giant item.
        if parts.is_empty() {
            return "";
        }
        if parts.len() == 2 && Self::in_hub_cache(rel) {
            return Self::HUB_CACHE;
        }
        if let Some(kind) = tables.kind(&parts.join("/")) {
            return kind;
        }
        let checkpoint = |name: &String| name.strip_suffix(WeightFormats::FOLDER).is_some_and(|stem| stem.ends_with('.'));
        if names.iter().any(checkpoint) { WeightFormats::FOLDER } else { "" }
    }
}

/// The folders of the library the packages' tables of models name (#437), each with the kind of its rows: the controller tells `table`
/// for every one (#438), and the row of a listing says whose it is (`runner`, `word`). A walk names
/// such a folder one model whatever it holds — a CTranslate2 folder has no weights file of a format, a recognizer's folder holds `.ort`
/// files. The rules read no package: the controller gathers the folders (admin `ModelTables::folders`) and tells them to the walks that
/// have no packages at hand, the child that looks inside a store among them. A scout's look is told none: it counts by the files alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableFolders {
    kinds: BTreeMap<String, String>,
}

impl TableFolders {
    /// No folder: a walk told none reads every folder by its files (a scout's look, a child of a controller of before).
    pub fn none() -> Self {
        Self::default()
    }

    /// The folders, each `(folder, kind)`; a folder named twice keeps its first kind.
    pub fn of(pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut kinds = BTreeMap::new();
        for (folder, kind) in pairs {
            kinds.entry(folder).or_insert(kind);
        }
        Self { kinds }
    }

    /// The kind of the folder at `rel`, a path from the library's root; none for a folder no table names.
    pub fn kind(&self, rel: &str) -> Option<&str> {
        self.kinds.get(rel).map(String::as_str)
    }

    /// The folders as the child that looks inside a store is told them: `[[folder, kind], …]`.
    pub fn json(&self) -> Value {
        json!(self.kinds.iter().map(|(folder, kind)| [folder, kind]).collect::<Vec<_>>())
    }

    /// The folders as a parent told them (`json`); none from a parent that told none, or told them in another shape.
    pub fn read(said: Option<&Value>) -> Self {
        let pairs = said.and_then(Value::as_array).into_iter().flatten().filter_map(|pair| {
            let [folder, kind] = pair.as_array()?.as_slice() else { return None };
            Some((folder.as_str()?.to_string(), kind.as_str()?.to_string()))
        });
        Self::of(pairs)
    }
}

/// The formats of one weight file a library holds, by the ending of the file's name (#435): GGUF, the library's own, the formats
/// the engines' packages declare their engines read (`models.formats`, docs/engine-packages.md), and the endings the operator added
/// (#722), each word an ending without its dot. The program writes no format but the library's own: the controller gathers the declared
/// ones and the added ones in one place (admin `RunnerRegistry::weight_formats`, the words it is told by `domain::WeightEndings`) and
/// tells them to what walks a folder without the packages at hand — the child that looks inside a store, a scout's look at a folder. A
/// walk told none counts by GGUF alone; a format once gathered is seen by every walk at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightFormats {
    /// The formats besides the library's own: those the packages declare and those the operator added (#722), in small letters, each
    /// once, in the order said: never the library's own, never `*`.
    declared: Vec<String>,
}

impl WeightFormats {
    /// GGUF: one file of it is one model of the library, whatever a package says — seven packages of the catalog name it.
    pub const OWN: &'static str = "gguf";
    /// A checkpoint's weights: the library reads them as a folder, one model (`ModelFiles::folder_kind`), never a file at a time. A
    /// package's word for it declares no format of one file: its shards would be models of their own.
    pub const FOLDER: &'static str = "safetensors";
    /// A package's word for any file at all, the default row's: it names no ending, so it declares no format.
    pub const ANY: &'static str = "*";

    /// The formats `words` declare, as packages say them: the library's own formats and `*` declare none, and a word said twice is one.
    pub fn of<'w>(words: impl IntoIterator<Item = &'w str>) -> Self {
        let mut declared: Vec<String> = Vec::new();
        for word in words {
            let word = word.trim().to_lowercase();
            if !word.is_empty() && ![Self::OWN, Self::FOLDER, Self::ANY].contains(&word.as_str()) && !declared.contains(&word) {
                declared.push(word);
            }
        }
        Self { declared }
    }

    /// GGUF alone: what a walk counts by when nobody told it what the packages declare — a scout asked by a controller of before #435.
    pub fn own() -> Self {
        Self { declared: Vec::new() }
    }

    /// The format of a file by the ending of its name, read in any case: the library's own word, a declared one, or none for a file of
    /// no format of one weight file.
    pub fn of_name(&self, name: &str) -> Option<&str> {
        let lower = name.to_lowercase();
        let ends = |word: &str| lower.strip_suffix(word).is_some_and(|stem| stem.ends_with('.'));
        if ends(Self::OWN) {
            return Some(Self::OWN);
        }
        self.declared.iter().map(String::as_str).find(|word| ends(word))
    }

    /// Whether a file's name is of one of these formats, in any case.
    pub fn holds(&self, name: &str) -> bool {
        self.of_name(name).is_some()
    }

    /// The endings a walk of a disk looks for, each with its dot, the library's own first: in small letters, as the words are written.
    pub fn endings(&self) -> Vec<String> {
        std::iter::once(Self::OWN).chain(self.declared.iter().map(String::as_str)).map(|word| format!(".{word}")).collect()
    }

    /// Whether a walk of a disk takes a file of this name: its name ends in one of `endings` as written. A walk reads a name as it is
    /// written, in small letters; `of_name` reads one in any case.
    pub fn walked(&self, name: &str) -> bool {
        self.endings().iter().any(|ending| name.ends_with(ending.as_str()))
    }

    /// The declared formats, in their order: the words a walk without the packages at hand is told.
    pub fn declared(&self) -> &[String] {
        &self.declared
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_string()).collect()
    }

    /// Issue #435: the program writes no format but GGUF; a format of one weight file is the word a package declares, and only it.
    #[test]
    fn a_weight_file_is_of_the_library_s_own_format_or_of_one_a_package_declares() {
        let formats = WeightFormats::of(["gguf", "pack", "*", "safetensors", "PACK", " ", "tile"]);
        assert_eq!(
            formats.declared(),
            ["pack", "tile"],
            "the library's own, `*`, a word twice and an empty word declare nothing"
        );
        assert_eq!(formats.of_name("a/b/Q4_K_M.gguf"), Some("gguf"));
        assert_eq!(formats.of_name("X.PACK"), Some("pack"), "a name is read in any case");
        assert_eq!(formats.of_name("m/a/q/x.tile"), Some("tile"));
        for name in ["x.safetensors", "x.gguf.part", "x.pack.part", "notes.txt", "gguf", "xpack", "x.basalt"] {
            assert_eq!(formats.of_name(name), None, "negative: {name} is of no format of one weight file");
        }
        assert_eq!(formats.endings(), [".gguf", ".pack", ".tile"], "the library's own first");
        assert!(formats.walked("m/x.pack") && !formats.walked("m/x.PACK"), "a walk reads a name as it is written");
        let own = WeightFormats::own();
        assert_eq!((own.of_name("x.gguf"), own.of_name("x.pack")), (Some("gguf"), None), "told none: GGUF alone");
        assert_eq!(own.endings(), [".gguf"]);
        assert_eq!(WeightFormats::of(["gguf", "*"]), own, "the words of the catalog's GGUF engines declare nothing new");
    }

    #[test]
    fn hidden_names_are_the_system_s_and_the_share_s() {
        for name in [".caravan-store.json", "#recycle", "@eaDir", "._model.gguf"] {
            assert!(ModelFiles::hidden(name), "{name}");
        }
        for name in ["model.gguf", "Qwen3", "", "a.b"] {
            assert!(!ModelFiles::hidden(name), "{name}");
        }
    }

    fn kind<'t>(rel: &str, files: &[&str], tables: &'t TableFolders) -> &'t str {
        ModelFiles::folder_kind(rel, &names(files), tables)
    }

    #[test]
    fn a_cache_is_one_model_and_the_top_is_none() {
        let none = TableFolders::default();
        assert_eq!(kind("", &["a.safetensors"], &none), "");
        assert_eq!(kind("m/a/b", &["x.safetensors"], &none), "safetensors");
        assert_eq!(kind("m/a/b", &["x.gguf"], &none), "");
    }

    /// Issue #436: a hub cache is one model of the kind `hf-cache` under any folder of the library's top, whisper/ and translate/ of before
    /// among them — no engine's kind; a folder of that name elsewhere is no cache.
    #[test]
    fn a_hub_cache_under_any_top_folder_is_one_model_of_no_engine() {
        for rel in ["whisper/models--a--b", "translate/models--a--b", "hub/models--Qwen--Qwen3-8B", "other/models--a--b/"] {
            assert_eq!(kind(rel, &["x.safetensors"], &TableFolders::default()), ModelFiles::HUB_CACHE, "{rel}");
            assert!(ModelFiles::in_hub_cache(rel), "{rel}");
        }
        assert_eq!(ModelFiles::HUB_CACHE, "hf-cache");
        for rel in ["models--a--b", "m/a/models--b--c", "whisper/model--a--b", "whisper"] {
            assert_ne!(kind(rel, &[], &TableFolders::default()), ModelFiles::HUB_CACHE, "negative: {rel}");
        }
        for rel in ["whisper/models--a--b/blobs/x", "hub/models--a--b/snapshots/s/model.safetensors"] {
            assert!(ModelFiles::in_hub_cache(rel), "inside one: {rel}");
        }
        for rel in ["", "models--a--b", "m/a/models--b--c", "M/a/UD-IQ4_XS", "whisper"] {
            assert!(!ModelFiles::in_hub_cache(rel), "negative: {rel:?}");
        }
    }

    /// Issue #437: a folder a package's table names is its runner's model, whatever files it holds — CTranslate2's, safetensors, a
    /// recognizer's `.ort` —, by the kind the controller told the walk; a hub cache stays a cache, and a folder no table names is read
    /// by its files. A walk told no folders (a scout's look) reads every folder by its files.
    #[test]
    fn a_folder_a_table_names_is_its_runner_s_model_whatever_it_holds() {
        let tables = TableFolders::of([
            ("faster-whisper-small/Systran/default".to_string(), "whisper".to_string()),
            ("nllb-200-3.3B/facebook/default".to_string(), "translate".to_string()),
            ("tiny-ko/moonshine-ai/quantized".to_string(), "moonshine".to_string()),
        ]);
        assert_eq!(kind("faster-whisper-small/Systran/default", &["config.json", "model.bin"], &tables), "whisper");
        assert_eq!(kind("nllb-200-3.3B/facebook/default", &["model.safetensors"], &tables), "translate", "not a vLLM checkpoint");
        assert_eq!(kind("tiny-ko/moonshine-ai/quantized/", &["encoder_model.ort"], &tables), "moonshine");
        assert_eq!(kind("translate/models--facebook--nllb-200-3.3B", &[], &tables), ModelFiles::HUB_CACHE, "a cache stays one");
        for rel in ["nllb-200-3.3B/facebook/BF16", "nllb-200-3.3B/facebook", "tiny-ko/moonshine-ai/quantized/inner"] {
            assert_eq!(kind(rel, &["config.json"], &tables), "", "negative: {rel} is no folder of a table");
        }
        let none = TableFolders::default();
        assert_eq!(
            kind("faster-whisper-small/Systran/default", &["model.bin"], &none),
            "",
            "negative: told none, read by its files"
        );
        let told = TableFolders::read(Some(&tables.json()));
        assert_eq!(told, tables, "a child reads the folders as its parent told them");
        assert_eq!(
            TableFolders::read(Some(&json!([["a/b/c"], 7, ["a/b/d", "x"]]))),
            TableFolders::of([("a/b/d".into(), "x".into())])
        );
        assert_eq!(TableFolders::read(None), none, "negative: a parent of before tells none");
    }
}
