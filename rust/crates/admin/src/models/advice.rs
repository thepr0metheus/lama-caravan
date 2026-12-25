//! A model's advice said as flags (#650 step 4, plan #627 addendum «Таблицы умолчаний: не роли, а флаги»). Two tables advise a new
//! llama.cpp build: the author's numbers by the model's folder (`ModelDefaults`) and its family's settings (`FamilyAdvice`). Both say
//! llama.cpp's flags since #651 (plan B7), so the advice is their words as they are. The build form shows an advice in the alias whose
//! command on the build's engine ID writes the same flag (`static/js/build-values.js`, `ModelAdvicePlaces`), and names the advice no
//! alias takes.

use super::defaults::ModelDefaults;
use super::family_advice::FamilyAdvice;

/// The advice of one model.
pub struct ModelAdvice;

impl ModelAdvice {
    /// The advice of model `rel`, of family advice `family`, with a draft or a head of its own for one or not (`drafts`): each flag with
    /// the words after it, the author's by the model's folder first, then the family's. A flag the author names is the author's: the
    /// family's word for it is left out.
    pub fn words(rel: &str, family: &FamilyAdvice, drafts: bool) -> Vec<Vec<String>> {
        let folder = rel.split('/').find(|part| !part.is_empty()).unwrap_or_default(); // absent-ok: a path with no word has no folder
        Self::joined(ModelDefaults::advice(folder), family.words(drafts))
    }

    /// The author's advice `author`, then each group of the family's `family` whose flag the author does not name.
    fn joined(author: Vec<Vec<String>>, family: Vec<Vec<String>>) -> Vec<Vec<String>> {
        let mut out = author;
        for group in family {
            if !out.iter().any(|said| said.first() == group.first()) {
                out.push(group);
            }
        }
        out
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::*;

    fn said(advice: &[Vec<String>]) -> Vec<String> {
        advice.iter().map(|words| words.join(" ")).collect()
    }

    #[test]
    fn the_author_s_numbers_are_said_as_their_flags() {
        let advice = ModelAdvice::words("Qwen3-Coder-30B-A3B-Instruct-GGUF/m-Q4_K_M.gguf", &FamilyAdvice::Nothing, false);
        assert_eq!(advice, [vec!["--temp", "0.7"], vec!["--top-p", "0.8"], vec!["--top-k", "20"]], "{advice:?}");
    }

    #[test]
    fn a_family_s_switches_and_cache_pair_follow_the_author_s_numbers() {
        let advice =
            said(&ModelAdvice::words("Qwen3-Coder-30B-A3B-Instruct-GGUF/m.gguf", &FamilyAdvice::Chat("qwen3".into()), false));
        assert_eq!(
            advice,
            [
                "--temp 0.7",
                "--top-p 0.8",
                "--top-k 20",
                "--flash-attn on",
                "--jinja",
                "--cache-type-k q8_0",
                "--cache-type-v q8_0"
            ]
        );
    }

    #[test]
    fn a_flag_the_author_names_is_the_author_s() {
        // A model of embeddings whose maker names its window (`ModelDefaults::FLAGS` allows it): the author's stands, the family's goes.
        let author = vec![vec!["--temp".to_string(), "0.7".to_string()], vec!["--ctx-size".to_string(), "4096".to_string()]];
        let joined = said(&ModelAdvice::joined(author, FamilyAdvice::embedding("x", 1, 8192).words(false)));
        assert_eq!(joined, ["--temp 0.7", "--ctx-size 4096", "--embeddings", "--pooling mean"]);
    }

    #[test]
    fn a_draft_is_advised_only_to_a_model_that_has_one() {
        let family = FamilyAdvice::Chat("gemma4".into());
        assert!(
            said(&ModelAdvice::words("gemma-4-31B-it-GGUF/m.gguf", &family, false)).iter().all(|words| !words.contains("spec"))
        );
        let drafted = said(&ModelAdvice::words("gemma-4-31B-it-GGUF/m.gguf", &family, true));
        assert!(drafted.contains(&"--spec-type draft-mtp".to_string()), "{drafted:?}");
        assert!(drafted.contains(&"--spec-draft-n-max 2".to_string()), "{drafted:?}");
    }

    #[test]
    fn a_model_no_table_names_has_no_advice() {
        assert!(ModelAdvice::words("Someone-Unknown-GGUF/m.gguf", &FamilyAdvice::Nothing, true).is_empty());
        assert!(ModelAdvice::words("Someone-Unknown-GGUF/m.gguf", &FamilyAdvice::Chat("llama".into()), true).is_empty());
    }
}
