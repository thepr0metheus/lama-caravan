//! What a model's family advises a new llama.cpp build of it, said as llama.cpp's flags (#651, plan B7): the settings the caravan found to
//! work for a family, beside its maker's numbers (`ModelDefaults`). The build form shows an advice in the alias whose command on the
//! build's engine ID writes the same flag (`AdvicePlaces`, and `ModelAdvicePlaces` of `static/js/build-values.js`), and names an advice no
//! alias takes.
//!
//! Until #651 the family said fields of a cell. Two of them said no flag and are not here. A field the family cleared (the draft, the
//! cache's types and the template engine beside an embedding model) is no advice in flags: a build says nothing for what it does not
//! say. And the draft's layers on the cards (999) never made a word of the line: llama.cpp puts a draft on the cards by itself.

/// What a model's family advises a new llama.cpp build of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyAdvice {
    /// A family of models that chat, by its name (`ModelListing::detect_family`); a family the table does not name advises nothing.
    Chat(String),
    /// A model of embeddings: the pooling it says or its name suggests, and the window it was trained for (0: its header says none).
    Embedding {
        /// llama.cpp's word for the pooling.
        pooling: &'static str,
        /// The window, in tokens.
        window: i64,
    },
    /// No family advice: a recognizer of speech.
    Nothing,
}

impl FamilyAdvice {
    /// The families whose builds run with flash attention and llama.cpp's own template engine, and keep their cache in eight bits.
    const KEEP_CACHE: [&'static str; 4] = ["qwen3", "qwen2.5", "gemma4", "qwen3.6"];
    /// What those families are advised.
    const KEEP_CACHE_WORDS: [&'static [&'static str]; 4] =
        [&["--flash-attn", "on"], &["--jinja"], &["--cache-type-k", "q8_0"], &["--cache-type-v", "q8_0"]];
    /// The families whose models draft with a head of their own, two tokens a pass.
    const OWN_HEAD: [&'static str; 2] = ["gemma4", "qwen3.6"];
    /// What they are advised: only a model that has a draft or a head of its own for one is, as the form decided before (#650).
    const DRAFT_WORDS: [&'static [&'static str]; 2] = [&["--spec-type", "draft-mtp"], &["--spec-draft-n-max", "2"]];
    /// The words of llama.cpp's pooling, by the number a GGUF header keeps it as.
    const POOLINGS: [&'static str; 5] = ["none", "mean", "cls", "last", "rank"];
    /// The words in a model's name that say it pools by the mean of its tokens.
    const MEAN_WORDS: [&'static str; 5] = ["e5", "gte", "nomic", "minilm", "mpnet"];

    /// The advice for a model of embeddings: the pooling its header says (`pooling_type`, -1 where it says none), else the one its name
    /// `haystack` suggests; the window it was trained for (`context_length`).
    pub fn embedding(haystack: &str, pooling_type: i64, context_length: i64) -> Self {
        let said = usize::try_from(pooling_type).ok().and_then(|at| Self::POOLINGS.get(at).copied());
        let pooling = match said {
            Some(word) => word,
            None if haystack.contains("bge") => "cls",
            None if Self::MEAN_WORDS.iter().any(|word| haystack.contains(word)) => "mean",
            None => "last",
        };
        Self::Embedding { pooling, window: context_length }
    }

    /// The advice, each flag with the words after it, for a model that has a draft or a head of its own for one (`drafts`) or not.
    pub fn words(&self, drafts: bool) -> Vec<Vec<String>> {
        let said = |groups: &[&[&str]]| -> Vec<Vec<String>> {
            groups.iter().map(|group| group.iter().map(|word| word.to_string()).collect()).collect()
        };
        match self {
            Self::Chat(family) => {
                let mut out = Vec::new();
                if Self::KEEP_CACHE.contains(&family.as_str()) {
                    out.extend(said(&Self::KEEP_CACHE_WORDS));
                }
                if drafts && Self::OWN_HEAD.contains(&family.as_str()) {
                    out.extend(said(&Self::DRAFT_WORDS));
                }
                out
            }
            Self::Embedding { pooling, window } => {
                let mut out = vec![vec!["--embeddings".to_string()], vec!["--pooling".to_string(), pooling.to_string()]];
                if *window > 0 {
                    out.push(vec!["--ctx-size".to_string(), window.to_string()]);
                }
                out
            }
            Self::Nothing => Vec::new(),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn said(advice: &FamilyAdvice, drafts: bool) -> Vec<String> {
        advice.words(drafts).iter().map(|words| words.join(" ")).collect()
    }

    #[test]
    fn a_family_that_keeps_its_cache_is_advised_the_switches_and_the_pair_of_types() {
        let advice = FamilyAdvice::Chat("qwen3".to_string());
        assert_eq!(said(&advice, true), ["--flash-attn on", "--jinja", "--cache-type-k q8_0", "--cache-type-v q8_0"]);
        assert!(said(&FamilyAdvice::Chat("llama".to_string()), true).is_empty(), "a family the table does not name: nothing");
    }

    #[test]
    fn a_head_of_its_own_is_advised_only_to_a_model_that_drafts_in_two_flags() {
        let advice = FamilyAdvice::Chat("gemma4".to_string());
        let drafted = said(&advice, true);
        assert_eq!(drafted[4..], ["--spec-type draft-mtp", "--spec-draft-n-max 2"], "two flags, two aliases: {drafted:?}");
        assert!(said(&advice, false).iter().all(|words| !words.contains("spec")), "negative: no draft, no draft's advice");
    }

    #[test]
    fn an_embedding_model_says_its_pooling_and_its_window() {
        let pooling = |haystack: &str, kind: i64| said(&FamilyAdvice::embedding(haystack, kind, 0), false)[1].clone();
        assert_eq!(pooling("x", 1), "--pooling mean", "the header's word stands");
        assert_eq!(pooling("bge m3", -1), "--pooling cls");
        assert_eq!(pooling("nomic", -1), "--pooling mean");
        assert_eq!(pooling("qwen3 embedding", -1), "--pooling last");
        assert_eq!(pooling("bge", 7), "--pooling cls", "a number llama.cpp has no word for is no word: the name speaks");
        assert_eq!(said(&FamilyAdvice::embedding("x", -1, 10), false), ["--embeddings", "--pooling last", "--ctx-size 10"]);
        assert_eq!(said(&FamilyAdvice::embedding("x", 0, 0), false), ["--embeddings", "--pooling none"], "no window: not said");
    }

    #[test]
    fn a_recognizer_of_speech_is_advised_nothing() {
        assert!(FamilyAdvice::Nothing.words(true).is_empty());
    }
}
