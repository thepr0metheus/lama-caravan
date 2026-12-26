//! Whose scores a model of the library bears (#776). The sources the page reads, the index of Artificial Analysis, the readings the /hf page
//! kept and the links to the sources are looked up by one name, and this is the one place that gives it. A model packed otherwise bears the
//! scores of the model it is a copy of. A model changed out of another bears none, nor does one a part was taken out of: nobody measured it.
//! A copy of a changed model bears that model's own, and none when it only goes by the name of the model it was made out of.
//!
//! The rule asks nobody. What the cards say is given to it (`cards.rs`), and it says which cards it looked for.

use super::quality::BenchMemory;
use crate::models::hf::{CardBase, HubBrowser};
use std::collections::{BTreeSet, HashMap};

/// Whose scores a model bears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BenchName {
    /// Those the sources give under this name.
    Of {
        /// The name, as `BenchMemory::page_slug` writes the sources' own.
        slug: String,
        /// The repository of the model measured, where a card or the table below named it. `None`: the folder is looked up by its own name.
        base: Option<String>,
    },
    /// Nobody's: no source measured this model.
    Nobodys,
}

/// How a name was come by.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Way {
    /// The name.
    pub name: BenchName,
    /// The repositories whose cards it was read from, those that have not come among them.
    pub cards: Vec<String>,
}

/// The rule, over the cards as far as they came.
pub(super) struct Naming<'page> {
    /// How a name is written for the look-up.
    pub memory: &'page BenchMemory,
    /// What each repository's card said.
    pub cards: &'page HashMap<String, CardBase>,
}

impl Naming<'_> {
    /// Only after the folder has been attributed. An alias on one site has no effect on any other.
    pub(super) const SITE_NAMES: [(&'static str, &'static str, &'static str); 3] = [
        ("aa", "hy4-flash", "tencent-hy4-flash"),
        ("aa", "north-mini-code-1-0", "north-mini-code"),
        ("lmarena", "deepseek-v4-1-flash-1214", "deepseek-v4-1-flash-20261214"),
    ];
    fn at<'s>(site: &str, slug: &'s str, names: &[(&str, &str, &'s str)]) -> &'s str {
        names.iter().find(|(s, ours, _)| *s == site && *ours == slug).map_or(slug, |(_, _, there)| *there)
    }
    pub(super) fn at_site<'s>(site: &str, slug: &'s str) -> &'s str {
        Self::at(site, slug, &Self::SITE_NAMES)
    }

    /// How far a copy of a copy is followed.
    const STEPS: usize = 2;
    /// The repositories the cards would name wrongly: what the sources call the model, or nothing where no source measured what is in it.
    /// Capitals make no difference: a company is written as it writes itself, and not by the id of its engine's package.
    pub(super) const EXCEPTIONS: [(&'static str, Option<&'static str>); 7] = [
        // The sources write the name it was released under.
        ("mistralai/NemoChonk-Nano-95B-A7B-Preview", Some("mistral-5-nano")),
        // The sources leave the size out of these two names.
        ("meta-models/Muse-Glimmer-1.5-30B", Some("muse-glimmer-1-5")),
        ("meta-models/Muse-Glimmer-30B", Some("muse-glimmer")),
        // The model as it was released, packed. Its card names two packed copies and does not say they are that, and the hub takes it for tuned.
        ("Shockem/Qwen3.8-Flash-Next-UD-IQ3_XXS-Q8PLE-Basalt", Some("qwen3-8-flash-next")),
        // Ternary weights: another model than the one its card calls packed.
        ("Prism-ML/Ternary-Bonsai-2.5-27B-GGUF", None),
        // A table read beside a model, and no model.
        ("WaveCut/Qwen3.8-Flash-Next-ngram-table-NInfer-all", None),
        // Two models in one folder.
        ("jesdga/Gemma-4-Basalt", None),
    ];
    /// The words of a repository's name that say the model was changed, whatever its card calls it; `loop` with a figure is one more.
    const CHANGED: [&'static str; 3] = ["uncensored", "abliterated", "heretic"];

    /// Whether the name of `repo` has such a word. Its author's name says nothing of the model.
    pub(super) fn changed(repo: &str) -> bool {
        let name = repo.rsplit_once('/').map_or(repo, |(_, name)| name).to_lowercase();
        super::Benchmarks::has_loop(&name) || Self::CHANGED.iter().any(|word| name.contains(word))
    }

    /// What the table says of `repo`, where it has it.
    fn excepted(repo: &str) -> Option<Option<&'static str>> {
        Self::EXCEPTIONS.iter().find(|(excepted, _)| excepted.eq_ignore_ascii_case(repo)).map(|(_, slug)| *slug)
    }

    /// Whether `repo`, a model made out of `bases`, goes by the name of one that is another author's: the scores under that name are of that
    /// one. An author's own two models may share a name here, since `-it` is no part of it, and the sources measured the finished one.
    fn borrows(&self, repo: &str, bases: &BTreeSet<String>) -> bool {
        let author = |repo: &str| repo.split_once('/').map(|(author, _)| author.to_lowercase());
        let slug = |base: &str| Self::excepted(base).flatten().map_or_else(|| self.memory.page_slug(base), str::to_string);
        let (whose, name) = (author(repo), self.memory.page_slug(repo));
        bases.iter().any(|base| author(base) != whose && slug(base) == name)
    }

    fn named(&self, name: &str, base: Option<&str>) -> BenchName {
        BenchName::Of { slug: self.memory.page_slug(name), base: base.map(str::to_string) }
    }

    /// The name of what one repository holds. Every repository on the way is held to the table, to the words of its name and to its card, so
    /// that a copy of an excepted one is excepted with it. A model made out of another is at the end of the way: its copies bear its own
    /// scores, unless its name is not its own.
    fn of_repo(&self, repo: &str) -> Way {
        let mut cards = Vec::new();
        let mut at = repo;
        loop {
            let base = (!cards.is_empty()).then_some(at);
            if let Some(slug) = Self::excepted(at) {
                let named = |slug: &str| BenchName::Of { slug: slug.to_string(), base: Some(at.to_string()) };
                return Way { name: slug.map_or(BenchName::Nobodys, named), cards };
            }
            if Self::changed(at) {
                return Way { name: BenchName::Nobodys, cards };
            }
            if !HubBrowser::is_repo_id(at) {
                return Way { name: self.named(at, base), cards };
            }
            let last = cards.len() == Self::STEPS;
            cards.push(at.to_string());
            match self.cards.get(at) {
                Some(CardBase::Pruned | CardBase::Several) => return Way { name: BenchName::Nobodys, cards },
                Some(CardBase::Changed(bases)) if base.is_none() || self.borrows(at, bases) => {
                    return Way { name: BenchName::Nobodys, cards };
                }
                Some(CardBase::Packed(packed)) if !last => at = packed,
                // The last card leads no further, whatever it was packed out of.
                Some(CardBase::Packed(_) | CardBase::Changed(_) | CardBase::Unsaid) | None => {
                    return Way { name: self.named(at, base), cards };
                }
            }
        }
    }

    /// The name of a folder of the library. `repos` are the repositories its files came from, one for each author; a folder that names none is
    /// looked up by its own name. The page has one row for a folder: authors whose files bear different names leave it with none.
    pub fn of_folder(&self, folder: &str, repos: &[String]) -> Way {
        let mut ways = repos.iter().map(|repo| self.of_repo(repo));
        let Some(first) = ways.next() else {
            let name = if Self::changed(folder) { BenchName::Nobodys } else { self.named(folder, None) };
            return Way { name, cards: Vec::new() };
        };
        ways.fold(first, |mut all, way| {
            all.cards.extend(way.cards);
            Way { name: all.name.and(way.name), cards: all.cards }
        })
    }
}

impl BenchName {
    /// The name two authors' files agree on, with the repository that is known of it. Two repositories hold two models, though they go by one
    /// name; a repository that is not known speaks against none.
    fn and(self, other: Self) -> Self {
        let (Self::Of { slug, base }, Self::Of { slug: same, base: also }) = (self, other) else {
            return Self::Nobodys;
        };
        let one = base.as_deref().zip(also.as_deref()).is_none_or(|(base, also)| base.eq_ignore_ascii_case(also));
        if one && slug == same { Self::Of { slug, base: base.or(also) } } else { Self::Nobodys }
    }

    /// The name to look up by; `None` when nobody measured the model.
    pub fn slug(&self) -> Option<&str> {
        match self {
            Self::Of { slug, .. } => Some(slug),
            Self::Nobodys => None,
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

impl super::Benchmarks<'_> {
    /// The label of the local model. Keep a changed model's own name even if its scores cannot be attributed.
    pub(crate) fn model_label(file: &str) -> &str {
        let folder = file.split('/').next().filter(|f| !f.is_empty()).unwrap_or(file);
        let repo = crate::models::walk::RelPath::repository(file);
        Naming::excepted(&repo).flatten().unwrap_or(folder)
    }

    /// A model with repeated layers in the file, even when the command says nothing.
    pub(crate) fn has_loop(file: &str) -> bool {
        let name = file.to_lowercase();
        name.contains("looped") || name.contains("varloop") || (0..10).any(|n| name.contains(&format!("loop{n}")))
    }
}
