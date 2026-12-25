//! How a package's engine takes its model of the library (`models.give`, docs/engine-packages.md, issue #228): a file or a folder. Every
//! engine whose package says its way is kept off the network: the engine never downloads, only the caravan does (/hf).
//!
//! A third way, `hf-cache`, pointed the hub at the engine's folder of the library, `<library>/<id>`, where the cells of whisper and NLLB
//! had downloaded their models by themselves before #228. No package of the catalog said it, and the library reads no such folder since
//! #436: the format takes the word no more, and a package that says it is refused as for any word the field does not take.

use super::{MODELS_ROOT, RunnerRow};

/// How an engine takes its model: what a start hands it of the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelGive {
    /// One file: a GGUF (the first part of a split one) or a .basalt pack.
    File,
    /// A folder: a checkpoint's, a CTranslate2 model's, or a model of several files the engine finds in it.
    Folder,
}

impl ModelGive {
    /// Every way, in the order the format names their words (contract/engine_package.json, `models.give`): a test holds the two alike.
    pub const ALL: [Self; 2] = [Self::File, Self::Folder];

    /// Its word in a package. A `match`, so a way added without its word does not compile.
    pub fn word(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Folder => "folder",
        }
    }

    /// The way `word` names; none for a word that names none.
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|give| give.word() == word)
    }
}

/// What a start of an engine of a package exports of the hub (#228): for every engine whose package says how it takes its model, the hub
/// and transformers offline. One table, which every line of a cell's start reads (`LaunchScript`). Its name is of before #436, when it
/// pointed the hub's places at the engine's folder of hub caches as well; with them went `kept_for`, `folder` and `PLACES`.
pub struct HubCache;

impl HubCache {
    /// The switches that keep the hub and transformers off the network: a model the library lacks is the engine's refusal, never a
    /// download.
    pub const OFFLINE: [&'static str; 2] = ["HF_HUB_OFFLINE", "TRANSFORMERS_OFFLINE"];

    /// The library's root as the inside of a double-quoted shell word, which an exported value is (`LaunchScript::export_lines`):
    /// `MODELS_ROOT` without its quotes and its last `/`. A variable of a package's start line that names the model names it (`StartLine`,
    /// #398); until #436 the hub's places named it too, as the engine's folder of hub caches.
    pub fn root() -> &'static str {
        MODELS_ROOT.trim_end_matches('/').trim_matches('"')
    }

    /// What a start of `row` exports: the switches off the network, for every engine whose package says its way. Until 30.11.2026 only an
    /// engine of a hub cache was kept offline, and two engines of a folder still fetched from the hub: vLLM a model named by its
    /// repository, Step-Audio 2 its `token2wav/` (#228). A model, or a piece of one, the library lacks is the engine's refusal now.
    /// Nothing for an engine whose package says nothing of its model: no way is guessed.
    pub fn env(row: &RunnerRow) -> Vec<(String, String)> {
        if row.give.is_none() {
            return Vec::new();
        }
        Self::OFFLINE.iter().map(|name| ((*name).to_string(), "1".to_string())).collect()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::runner::PackageShelf;
    use crate::domain::runner::package::Why;

    /// The row of the package `id` that says `give` in its `[models]`, or says nothing there when `give` is none.
    fn row(id: &str, give: Option<&str>) -> RunnerRow {
        let models = give.map_or_else(String::new, |word| format!("\n[models]\ngive = \"{word}\"\n"));
        let text = format!("format = 1\n\n[engine]\nid = \"{id}\"\n{models}");
        PackageShelf::of(&[(id, text.as_str())]).unwrap().take(id).unwrap()
    }

    #[test]
    fn a_way_is_read_by_its_word_and_says_it_back() {
        for give in ModelGive::ALL {
            assert_eq!(ModelGive::of(give.word()), Some(give), "{}", give.word());
        }
        for word in ["archive", "File", "hf_cache", "hf-cache", ""] {
            assert_eq!(ModelGive::of(word), None, "negative: {word:?} names no way");
        }
    }

    #[test]
    fn a_package_s_way_is_read_into_its_row_and_one_unsaid_stays_unsaid() {
        assert_eq!(row("sample", Some("file")).give, Some(ModelGive::File));
        assert_eq!(row("sample", Some("folder")).give, Some(ModelGive::Folder));
        assert_eq!(row("sample", None).give, None, "a package that says nothing is not read as one of the ways");
    }

    /// Issue #436: the hub cache of before is no way the format takes, whatever the engine's id — the engines whose folders of the library
    /// it named among them.
    #[test]
    fn a_package_that_says_it_takes_a_hub_cache_is_refused() {
        for id in ["sample", "translate", "whisper"] {
            let text = format!("format = 1\n\n[engine]\nid = \"{id}\"\n\n[models]\ngive = \"hf-cache\"\n");
            let refused = PackageShelf::of(&[(id, text.as_str())]).err().unwrap_or_else(|| panic!("{id}: read"));
            assert_eq!((refused.at.as_str(), refused.why), ("models.give", Why::Choice), "{id}: {}", refused.detail);
        }
    }

    #[test]
    fn every_engine_that_says_its_way_is_kept_offline() {
        let offline: Vec<(String, String)> =
            HubCache::OFFLINE.iter().map(|name| ((*name).to_string(), "1".to_string())).collect();
        for give in ["file", "folder"] {
            assert_eq!(HubCache::env(&row("sample", Some(give))), offline, "an engine of a {give}");
        }
        assert!(HubCache::env(&row("sample", None)).is_empty(), "negative: an engine whose package says nothing of its model");
        assert!(HubCache::env(&RunnerRow::BASE).is_empty(), "negative: a runner of the program, which says nothing");
    }
}
