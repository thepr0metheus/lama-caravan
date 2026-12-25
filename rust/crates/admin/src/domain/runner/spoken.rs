//! The weight endings the operator says (issue #722): the third source of the one rule, beside the packages of the catalog and those
//! added by link (#435, #224). The registry is built once and reads no document, so the controller tells it the words its own document
//! holds — at the start and after every save, the way it tells the packages added by link (`linked.rs`): the registry keeps what it was
//! last told, and every look at `weight_formats` answers from one list, so no page, walk or scout counts by another.

use std::sync::{Arc, Mutex, PoisonError};

use super::RunnerRegistry;

/// The registry's memory of the operator's words: the list last told.
#[derive(Default)]
pub(super) struct SpokenMemory {
    held: Mutex<Arc<Vec<String>>>,
}

impl SpokenMemory {
    /// The words to count by from now on: an empty list is the rule of before #722, GGUF and the packages alone.
    fn tell(&self, words: Vec<String>) {
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(words);
    }

    /// The words last told: none before the controller first read its document.
    pub(super) fn last(&self) -> Arc<Vec<String>> {
        Arc::clone(&self.held.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl RunnerRegistry {
    /// The endings the operator added in the caravan's own words (`domain::WeightEndings`): told once at the start and again after every
    /// save. Words of a shape the page cannot write are refused before they are told, so what is kept is what the rule can read.
    pub fn spoken(&self, words: Vec<String>) {
        self.spoken.tell(words);
    }

    /// The weight file formats declared by engine IDs (`domain::EngineIds`, #719 step 4): told once at startup and again after every
    /// engine ID write (`put`, `remove`), joining packages and operator endings in `weight_formats`.
    pub fn id_formats(&self, words: Vec<String>) {
        self.id_formats.tell(words);
    }

    /// The formats of the packages alone, the catalog's and those added by link, without the operator's words: what a word the operator
    /// adds would repeat (#722: the warning that says so asks this, never `weight_formats`, or the word's own list answers it).
    pub fn package_formats(&self) -> rules::WeightFormats {
        let linked = self.linked.last();
        rules::WeightFormats::of(self.rows_with(&linked).flat_map(|row| row.formats.iter().copied()))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::super::{RunnerDefaults, RunnerRegistry};

    /// The registry the controller runs: the catalog's packages, nothing told by the operator yet.
    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
    }

    /// Issue #722: the operator's words are a third source of the one rule, and an empty list is exactly the rule of before: every
    /// package's format stays, GGUF stays the library's own, and nothing else is a weight file.
    #[test]
    fn the_operator_s_words_join_the_packages_and_none_are_the_rule_of_before() {
        let registry = registry();
        let before = registry.weight_formats();
        assert_eq!(before.declared(), ["basalt"], "the catalog's own words");
        registry.spoken(vec!["strata".to_string(), "md".to_string()]);
        assert_eq!(registry.weight_formats().declared(), ["basalt", "strata", "md"], "the packages first, then what was said");
        assert_eq!(registry.weight_formats().of_name("m/Hy4.strata"), Some("strata"));
        assert_eq!(registry.weight_formats().endings(), [".gguf", ".basalt", ".strata", ".md"]);
        registry.spoken(Vec::new());
        assert_eq!(registry.weight_formats(), before, "negative: told none, the rule is the one of before #722");
        assert_eq!(
            registry.weight_formats().endings(),
            [".gguf", ".basalt"],
            "negative: the word taken away is gone from the rule"
        );
    }

    /// A word the operator says that a package already declares changes nothing and stays once: the rule has one entry per ending.
    #[test]
    fn a_word_a_package_already_declares_is_one_format() {
        let registry: RunnerRegistry = registry();
        registry.spoken(vec!["basalt".to_string(), "BASALT".to_string()]);
        assert_eq!(
            registry.weight_formats().declared(),
            ["basalt"],
            "a word said twice, by a package or by the operator, is one"
        );
        assert_eq!(registry.package_formats().declared(), ["basalt"], "and the packages' list does not grow by it");
    }

    /// Issue #719 step 4: engine IDs provide a fourth source in `weight_formats`, independent of packages and operator endings.
    #[test]
    fn engine_id_formats_join_weight_formats_independently() {
        let registry = registry();
        registry.spoken(vec!["spoken1".to_string()]);
        registry.id_formats(vec!["strata".to_string(), "basalt".to_string()]);
        assert_eq!(registry.weight_formats().declared(), ["basalt", "spoken1", "strata"]);
        assert_eq!(registry.package_formats().declared(), ["basalt"]);
        registry.id_formats(Vec::new());
        assert_eq!(registry.weight_formats().declared(), ["basalt", "spoken1"]);
    }
}
