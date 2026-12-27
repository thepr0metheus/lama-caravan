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
    extra: Map<String, Value>,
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
            if let Some(listed) = list.iter_mut().find(|listed| listed.slug == slug) {
                // Two variants without an index give no basis for choosing one. Keep every column of the winning row together.
                if listed.index.is_none() && index.is_none() {
                    listed.extra.clear();
                } else if index > listed.index {
                    listed.index = index;
                    listed.extra.clear();
                    listed.add(&found);
                }
            } else {
                let mut listed = Self { slug, name: memory.page_slug(&name), index, extra: Map::new() };
                listed.add(&found);
                list.push(listed);
            }
        }
        if list.iter().all(|listed| listed.index.is_none()) {
            return Err("no model has an index on the site's list: the page is written otherwise now".to_string());
        }
        Ok(list)
    }

    const COLUMNS: [(&'static str, &'static str); 5] = [
        ("aa_index", "intelligenceIndex"),
        ("omniscience", "omniscience-non-hallucination"),
        ("terminal41", "terminalbench-4-1"),
        ("critpt", "critpt-v2-hard"),
        ("automation", "automationbench-aa"),
    ];

    fn add(&mut self, row: &Value) {
        for (key, column) in Self::COLUMNS {
            let number = if key == "aa_index" {
                Values::number(row.get(column))
            } else {
                Values::number(row.get("scores").and_then(|scores| scores.get(column))).map(|v| v * 100.0)
            };
            if let Some(n) = number {
                self.extra.insert(key.into(), json!(Coerce::rounded(n, 2)));
            }
        }
    }

    fn columns(list: &[Self], out: &mut Map<String, Value>, now: f64) {
        let unique: Vec<_> = list.iter().filter(|m| list.iter().filter(|t| t.name == m.name).count() == 1).collect();
        for (key, _) in Self::COLUMNS {
            let numbers: Map<String, Value> =
                unique.iter().filter_map(|m| Some((m.name.clone(), m.extra.get(key)?.clone()))).collect();
            if numbers.is_empty() {
                let mut column = out.get(key).cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
                Coerce::put(&mut column, "error", json!("missing_column"));
                out.insert(key.into(), column);
            } else {
                out.insert(key.into(), json!({"at":now,"numbers":numbers}));
            }
        }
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
            Attempt::Came(at) => !(0.0..BenchMemory::URL_TTL).contains(&(now - at)),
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
                Listed::columns(list, &mut self.columns, now);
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
    pub(in crate::benchmarks) fn columns(&self) -> (Map<String, Value>, bool) {
        let held = self.held();
        (held.columns.clone(), !held.failure.is_empty())
    }

    /// Scores from an earlier release can outlive the list, or predate its columns entirely.
    /// Every successful list has an index. Missing measurements keep their own earlier dates.
    pub(in crate::benchmarks) fn columns_due(&self) -> bool {
        let held = self.held();
        let now = self.app.now();
        let last = held.columns.get("aa_index").and_then(|v| v.get("at")).and_then(Value::as_f64);
        held.asks(now)
            && (last.is_none_or(|at| Attempt::Came(at).due(now))
                || Listed::COLUMNS.iter().any(|(key, _)| !held.columns.contains_key(*key)))
    }

    pub(in crate::benchmarks) fn read_columns(&self) {
        // listed records a failed attempt without discarding earlier numbers.
        let _attempt = self.listed();
    }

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
            if held.score(slug).is_none() {
                held.misses.insert(slug.to_string(), now);
            }
        }
        self.save_map(&held);
    }
}
