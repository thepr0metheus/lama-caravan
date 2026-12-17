//! The quant a file's name says — the dictionary's rule, in one place (issue #217).

use crate::models::locator::SplitParts;
use regex::{Regex, RegexBuilder};
use serde_json::Value;

/// The quant vocabulary, embedded: the dictionary IS the rule. `contract/hf_quant.json` holds the base schemes (`quants`) and the
/// vendor prefixes (`prefixes`); the pattern is built from them below, and the browser builds its own from word-for-word mirrors of
/// the same two lists (static/js/hf-repo-view.js, held equal to the file by scripts/check_quant_rule.py). The pattern used to stand
/// as its own text beside the dictionary, and it knew no UD- while the dictionary's names did: `…-UD-Q4_K_XL-…` and `…-Q4_K_XL-…`
/// read as one label, though they are different quants until a hash proves otherwise (#178, the owner: «Хочу видеть их отдельными»,
/// «Всегда сравнивай хэши»), and the operator could not tell the two folders apart. A form the dictionary does not know is an
/// absence (""), never a guess.
const QUANT_TABLE: &str = include_str!("../../../../../../contract/hf_quant.json");

/// The reading rule: the pattern the dictionary's words make, compiled once. A class, not a function: the compiled pattern is its
/// state, and the rule's words have one home — the dictionary — so nothing here is written twice.
pub struct QuantRule {
    pattern: Regex,
}

impl QuantRule {
    /// The rule. A broken embedded vocabulary is a startup error that names the file, not a panic and not a guess: the contract
    /// tests pin its shape before a release ships.
    pub fn new() -> Result<Self, regex::Error> {
        let broken = |why: String| regex::Error::Syntax(format!("contract/hf_quant.json: {why}"));
        let table: Value = serde_json::from_str(QUANT_TABLE).map_err(|error| broken(error.to_string()))?;
        let words = |key: &str| -> Result<Vec<String>, regex::Error> {
            let list = table
                .get(key)
                .and_then(Value::as_array)
                .ok_or_else(|| broken(format!("`{key}` is the vocabulary's list of words")))?;
            list.iter()
                .map(|word| word.as_str().map(str::to_string).ok_or_else(|| broken("a vocabulary word is a string".to_string())))
                .collect()
        };
        let mut bases = words("quants")?;
        if bases.is_empty() {
            return Err(broken("`quants` is empty: every name would read as no quant".to_string()));
        }
        // Longest base first, every word escaped, case aside — the browser's copy is built the same way from the same lists, and
        // both run the dictionary's cases (`a_file_name_says_its_quant`, scripts/test_js_hf_repo_view.py).
        bases.sort_by_key(|base| std::cmp::Reverse(base.len()));
        let alternation = bases.iter().map(|base| regex::escape(base)).collect::<Vec<_>>().join("|");
        let prefixes = words("prefixes")?;
        let prefix = if prefixes.is_empty() {
            String::new()
        } else {
            format!("(?:{}-)?", prefixes.iter().map(|prefix| regex::escape(prefix)).collect::<Vec<_>>().join("|"))
        };
        let pattern = RegexBuilder::new(&format!(r"\b({prefix}(?:{alternation}))\b")).case_insensitive(true).build()?;
        Ok(Self { pattern })
    }

    /// The quantization a file's name says, its `-00001-of-00003` tail not counted: the tail is no part of a quant (until 1.3.565
    /// every Q… quant read it in, and each part of a split model was a row of its own and a folder of its own).
    pub fn of(&self, filename: &str) -> String {
        let name = SplitParts::stem_of(filename).unwrap_or(filename);
        self.pattern.find(name).map_or_else(String::new, |found| found.as_str().to_uppercase())
    }
}
