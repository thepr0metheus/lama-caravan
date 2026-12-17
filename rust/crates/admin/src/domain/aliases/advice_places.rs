//! The one rule of where an advice in llama.cpp's flags goes on a build (#651, plan B7): to the alias whose command on the build's engine
//! ID writes the same flags, its value read where the command has its `{v}` — on or off for a switch. An advice no alias writes, two
//! aliases write, or the alias's template does not take is not written, and is named, never dropped in silence. The advice of a model
//! and of its family, its maker's set, the YaRN of a window and the depth of a draft all go by it. Its twin on the page is
//! `ModelAdvicePlaces` of `static/js/build-values.js`: both answer the cases of `contract/build_values.json` (`advice`), and a twin that
//! answers otherwise turns `rust/crates/admin/tests/contract.rs` or `scripts/test_js_build_values.py` red.

use super::AliasRecord;
use super::values::BuildValue;
use serde_json::{Map, Value, json};

/// Why an advice is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unplaced {
    /// No alias with a command on the engine ID writes its flag.
    NoAlias,
    /// Two aliases or more write it: which one takes it would be a guess.
    Many,
    /// The alias that writes it does not take the value its words say.
    Template,
}

impl Unplaced {
    /// The word an answer says it by.
    pub fn word(self) -> &'static str {
        match self {
            Self::NoAlias => "none",
            Self::Many => "many",
            Self::Template => "template",
        }
    }
}

/// An advice not written, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnplacedAdvice {
    /// The advice's words: one flag with its words, or the groups an alias took together.
    pub words: Vec<String>,
    /// Why.
    pub why: Unplaced,
    /// The names of the aliases that write it, or of the one whose template refuses it; none for an advice no alias writes.
    pub aliases: Vec<String>,
    /// Where it stands among the advice: the answer names them in the advice's order.
    at: usize,
}

impl UnplacedAdvice {
    /// As an answer says it: an advice no alias writes names its flag.
    pub fn json(&self) -> Value {
        match self.why {
            Unplaced::NoAlias => json!({"words": self.words, "why": self.why.word(), "flag": self.words.first()}),
            Unplaced::Many | Unplaced::Template => json!({"words": self.words, "why": self.why.word(), "aliases": self.aliases}),
        }
    }
}

/// An alias's claim on the advice: the value its command reads out of the groups it takes.
struct Claim<'alias> {
    alias: &'alias AliasRecord,
    choices: Option<&'alias [String]>,
    value: BuildValue,
    taken: Vec<usize>,
}

/// An advice placed on the aliases of one engine ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvicePlaces {
    /// The value each alias takes, by alias ID, in the aliases' order.
    placed: Vec<(String, BuildValue)>,
    /// The advice not written, in the advice's order.
    unplaced: Vec<UnplacedAdvice>,
}

impl AdvicePlaces {
    /// The placeholder of a command's value.
    const V: &'static str = "{v}";

    /// Advice `advice` — groups of words, each a flag and the words after it — placed on the aliases of `aliases` with a command on
    /// engine ID `engine_id`, in their order.
    pub fn new(aliases: &[AliasRecord], engine_id: &str, advice: &[Vec<String>]) -> Self {
        let advice: Vec<&Vec<String>> = advice.iter().filter(|words| !words.is_empty()).collect();
        let mut claims: Vec<Claim> = Vec::new();
        for alias in aliases {
            let Some(command) = alias.commands.get(engine_id) else { continue };
            for (pattern, switched) in command.base_patterns() {
                if pattern.is_empty() {
                    continue;
                }
                if let Some((value, taken)) = Self::claim(pattern, &advice) {
                    let value = match switched {
                        Some(on) => BuildValue::Switch(on),
                        None => BuildValue::Word(value.unwrap_or_default()), // absent-ok: a pattern with no `{v}` reads no word
                    };
                    claims.push(Claim { alias, choices: command.choices(), value, taken });
                    break;
                }
            }
        }
        let holders: Vec<Vec<usize>> = (0..advice.len())
            .map(|at| claims.iter().enumerate().filter(|(_, claim)| claim.taken.contains(&at)).map(|(index, _)| index).collect())
            .collect();
        let mut placed = Vec::new();
        let mut unplaced = Vec::new();
        for claim in &claims {
            if claim.taken.iter().any(|at| holders.get(*at).is_some_and(|held| held.len() > 1)) {
                continue;
            }
            if claim.alias.template.check_value(&claim.value.json(), claim.choices).is_err() {
                unplaced.push(UnplacedAdvice {
                    words: claim
                        .taken
                        .iter()
                        .flat_map(|at| advice.get(*at).into_iter().flat_map(|words| words.iter().cloned()))
                        .collect(),
                    why: Unplaced::Template,
                    aliases: vec![claim.alias.name.clone()],
                    at: claim.taken.iter().copied().min().unwrap_or_default(), // absent-ok: a claim takes one group at least
                });
                continue;
            }
            placed.push((claim.alias.id.clone(), claim.value.clone()));
        }
        for (at, words) in advice.iter().enumerate() {
            let held = holders.get(at).map_or(&[][..], Vec::as_slice);
            let why = match held.len() {
                0 => Unplaced::NoAlias,
                1 => continue,
                _ => Unplaced::Many,
            };
            let aliases = held.iter().filter_map(|claim| claims.get(*claim)).map(|claim| claim.alias.name.clone()).collect();
            unplaced.push(UnplacedAdvice { words: (*words).clone(), why, aliases, at });
        }
        unplaced.sort_by_key(|one| one.at);
        Self { placed, unplaced }
    }

    /// The value an advice group gives a group of a command's pattern: `Some("")` for a pattern without `{v}`; none where they differ.
    fn fit(pattern: &[String], words: &[String]) -> Option<String> {
        if pattern.len() != words.len() {
            return None;
        }
        let mut value = String::new();
        for (part, word) in pattern.iter().zip(words) {
            let Some((head, tail)) = part.split_once(Self::V) else {
                if part != word {
                    return None;
                }
                continue;
            };
            // The words after the first `{v}` are read as they stand, a second `{v}` too, as the page's twin reads them.
            let said = word.strip_prefix(head).and_then(|rest| rest.strip_suffix(tail))?;
            if !value.is_empty() && value != said {
                return None;
            }
            value = said.to_string();
        }
        Some(value)
    }

    /// Each group of command pattern `pattern` against an advice group not yet taken: the value they read (none where no group has
    /// a `{v}`) and the groups taken; none where one group finds no advice or two read different values.
    fn claim(pattern: &[String], advice: &[&Vec<String>]) -> Option<(Option<String>, Vec<usize>)> {
        let mut taken: Vec<usize> = Vec::new();
        let mut value: Option<String> = None;
        for group in Self::groups(pattern) {
            let at = (0..advice.len())
                .find(|at| !taken.contains(at) && advice.get(*at).is_some_and(|words| Self::fit(&group, words).is_some()))?;
            let said = advice.get(at).and_then(|words| Self::fit(&group, words)).unwrap_or_default(); // absent-ok: found above
            if !said.is_empty() {
                if value.as_ref().is_some_and(|value| *value != said) {
                    return None;
                }
                value = Some(said);
            }
            taken.push(at);
        }
        (!taken.is_empty()).then_some((value, taken))
    }

    /// Words cut into groups, each a flag and the words after it: a dash and no figure or point after it begins a flag, so `-1` stays
    /// a value.
    fn groups(words: &[String]) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = Vec::new();
        for word in words {
            let flag =
                word.starts_with('-') && word.chars().nth(1).is_some_and(|second| !second.is_ascii_digit() && second != '.');
            match out.last_mut() {
                Some(group) if !flag => group.push(word.clone()),
                _ => out.push(vec![word.clone()]),
            }
        }
        out
    }

    /// The value alias `id` takes from the advice; none where the advice writes nothing in it.
    pub fn of(&self, id: &str) -> Option<&BuildValue> {
        self.placed.iter().find(|(alias, _)| alias == id).map(|(_, value)| value)
    }

    /// The values the aliases take, by alias ID, in the aliases' order.
    pub fn placed(&self) -> &[(String, BuildValue)] {
        &self.placed
    }

    /// The advice not written, in the advice's order.
    pub fn unplaced(&self) -> &[UnplacedAdvice] {
        &self.unplaced
    }

    /// As an answer says it: `placed` by alias ID, and `unplaced`.
    pub fn json(&self) -> Value {
        let placed: Map<String, Value> = self.placed.iter().map(|(id, value)| (id.clone(), value.json())).collect();
        json!({"placed": placed, "unplaced": self.unplaced.iter().map(UnplacedAdvice::json).collect::<Vec<_>>()})
    }
}
