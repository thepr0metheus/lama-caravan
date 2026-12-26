//! The list of Artificial Analysis: one page with the index of every model the site measured. Until #776 each model's own page was read, by a
//! pattern the site's pages no longer have: the index was read of no model, and nothing said so.

use super::super::aa_page::AaPage;
use super::super::attempt::Attempt;
use super::super::sources::Values;
use super::{BenchMemory, IndexMap, QualityIndex};
use plumbing::Log;
use regex::Regex;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::sync::PoisonError;
use std::time::Duration;

/// One model of the list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Listed {
    /// The site's word for it in its addresses.
    pub slug: String,
    /// The site's name of it, written as every name here is looked up by (`BenchMemory::page_slug`).
    name: String,
    /// The index of its best variant; `None` when the site has none of it.
    pub index: Option<f64>,
}

impl Listed {
    /// Where a row of the list starts.
    const ROW: &'static str = r#"\{"id":"[^"]+","release":\{"#;

    /// The models of the page, each once: the list has a row for each way a model was run. A page with no index on it is no list: the site
    /// writes it otherwise now, and that is a failure to be told.
    fn on(html: &str, memory: &BenchMemory) -> Result<Vec<Self>, String> {
        let row = Regex::new(Self::ROW).map_err(|error| error.to_string())?;
        let mut list: Vec<Self> = Vec::new();
        for found in AaPage::objects(&AaPage::payload(html)?, &row) {
            let release = found.get("release");
            let said = |key: &str| Coerce::stripped(release.and_then(|release| release.get(key)));
            let (slug, name) = (said("slug"), said("name"));
            if slug.is_empty() || name.is_empty() {
                continue;
            }
            let index = Values::number(found.get("intelligenceIndex"));
            match list.iter_mut().find(|listed| listed.slug == slug) {
                Some(listed) => listed.index = listed.index.into_iter().chain(index).reduce(f64::max),
                None => list.push(Self { slug, name: memory.page_slug(&name), index }),
            }
        }
        if list.iter().all(|listed| listed.index.is_none()) {
            return Err("no model has an index on the site's list: the page is written otherwise now".to_string());
        }
        Ok(list)
    }

    /// The scores of the list by the names they are looked up by. A name two models of the list share gives none: it does not say whose the
    /// number would be.
    pub fn scores(list: &[Self]) -> Map<String, Value> {
        let alone = |listed: &&Self| list.iter().filter(|other| other.name == listed.name).count() == 1;
        let scored = list.iter().filter(alone).filter_map(|listed| Some((listed.name.clone(), listed.index?)));
        scored.map(|(name, index)| (name, json!(Coerce::rounded(index, 1)))).collect()
    }
}

impl IndexMap {
    /// Whether the site is asked for its list again: one that came stands for an hour, and after a failure the site is left alone for a while
    /// (`Attempt::PAUSE`).
    fn asks(&self, now: f64) -> bool {
        match self.tried {
            Attempt::Came(at) => now - at >= BenchMemory::URL_TTL,
            tried => tried.due(now),
        }
    }

    /// What came of asking for the list the last time.
    fn last(&self) -> Result<Vec<Listed>, String> {
        if self.failure.is_empty() { Ok(self.list.clone()) } else { Err(self.failure.clone()) }
    }

    /// Those of `slugs` whose score is not known, and that were not looked for on the list lately.
    fn unknown<'slug>(&self, slugs: impl Iterator<Item = &'slug str>, now: f64) -> Vec<&'slug str> {
        slugs.filter(|slug| self.score(slug).is_none() && !self.missed(slug, now)).collect()
    }

    /// Puts down what came of asking for the list, `now`, the score of every model on it with it; gives what the log is to say of it. A list
    /// that did not come takes no score away. A failure that lasts is said once.
    pub(super) fn came(&mut self, came: &Result<Vec<Listed>, String>, now: f64) -> Option<String> {
        let before = std::mem::take(&mut self.failure);
        match came {
            Ok(list) => {
                self.list.clone_from(list);
                self.scores.extend(Listed::scores(list));
                self.tried = Attempt::Came(now);
                None
            }
            Err(words) => {
                self.failure.clone_from(words);
                self.tried = Attempt::Failed(now);
                (before != *words).then(|| format!("benchmarks: the index of Artificial Analysis was not read: {words}"))
            }
        }
    }
}

impl QualityIndex<'_> {
    const LIST: &'static str = "https://artificialanalysis.ai/leaderboards/models";
    const PAGE_TIMEOUT: u64 = 20;
    const BROWSER: &'static str =
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36";

    fn page(&self) -> Result<String, String> {
        let fields = [("User-Agent", Self::BROWSER.to_string())];
        let fetched = self.app.http.following_with(Self::LIST, &fields, Duration::from_secs(Self::PAGE_TIMEOUT));
        let raw = fetched.map_err(|error| error.to_string())?.text(64 << 20).map_err(|error| error.to_string())?;
        Ok(String::from_utf8_lossy(&raw).into_owned())
    }

    /// The list as the site has it, its scores kept whoever asked. One reads it at a time: whoever asks meanwhile finds what the first one
    /// brought.
    pub(super) fn listed(&self) -> Result<Vec<Listed>, String> {
        let _turn = self.memory().reading.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.app.now();
        {
            let held = self.held();
            if !held.asks(now) {
                return held.last();
            }
        }
        let came = self.page().and_then(|html| Listed::on(&html, self.memory()));
        let mut held = self.held();
        let news = held.came(&came, now);
        if came.is_ok() {
            self.save_map(&held);
        }
        drop(held);
        if let Some(line) = news {
            Log::line(&line);
        }
        came
    }

    /// Whether looking for `slugs` would have the site asked.
    pub(in crate::benchmarks) fn due<'slug>(&self, slugs: impl Iterator<Item = &'slug str>) -> bool {
        let (held, now) = (self.held(), self.app.now());
        held.asks(now) && !held.unknown(slugs, now).is_empty()
    }

    /// Has the list read when one of `slugs` is unknown, and notes those it has no score of. A list that did not come is no word of any model:
    /// whoever asks later has it read again. Whoever only looks at what is known waits for none of this.
    pub(in crate::benchmarks) fn read<'slug>(&self, slugs: impl Iterator<Item = &'slug str>) {
        let now = self.app.now();
        let unknown = self.held().unknown(slugs, now);
        if unknown.is_empty() {
            return;
        }
        // The failure is kept, and said, where the list is read.
        if self.listed().is_err() {
            return;
        }
        let mut held = self.held();
        for slug in unknown {
            if !held.scores.contains_key(slug) {
                held.misses.insert(slug.to_string(), now);
            }
        }
        self.save_map(&held);
    }
}
