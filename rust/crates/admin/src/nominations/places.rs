//! Who is first, second and third in a category (#792). It is counted once, over the page a person reads: /benchmarks draws these places, and the list of builds is told them by itself.
use super::Book;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// Whom a category compares, and by what.
struct Compared<'page> {
    row: &'page Value,
    /// By our own tasks. A category without them goes by the numbers of its site, which knows models and not our builds of them.
    own: bool,
    count: usize,
    /// Those who may have a place, the best first, each with what it came to. At our tasks these are the ones who passed.
    best: Vec<(&'page str, Value)>,
}

impl<'page> Compared<'page> {
    const PLACES: usize = 3;

    fn of(page: &'page Value, row: &'page Value) -> Self {
        let scores = row["id"].as_str().map_or(&Value::Null, |id| &page["scores"][id]);
        if [&scores["total"], &scores["fresh"]].iter().all(|tasks| tasks.as_u64().is_none_or(|n| n == 0)) {
            let best: Vec<_> = Places::site(page, row).into_iter().map(|(id, number)| (id, json!({"number": number}))).collect();
            return Self { row, own: false, count: best.len(), best };
        }
        let passed = Places::list(&scores["scores"]).filter(|score| score["state"] == "yes");
        let came = |score: &Value| {
            let mut came = json!({"solved": score["solved"], "asked": score["asked"]});
            if let Some(mean) = score.get("mean") {
                came["mean"] = mean.clone();
            }
            came
        };
        let best = passed.filter_map(|score| Some((score["participant"].as_str()?, came(score)))).collect();
        // absent-ok: a category whose tasks are scored always says how many were tried.
        let count = scores["tried"].as_u64().map_or(0, |n| n as usize);
        Self { row, own: true, count, best }
    }

    /// The first, the second and the third. The last of those compared has no place: of two one is the best, and one alone is better than nobody.
    fn places(&self) -> impl Iterator<Item = (usize, &(&'page str, Value))> {
        (1..self.count.min(Self::PLACES + 1)).zip(&self.best)
    }
}

/// The places of a page (`Book::page`) with the numbers of the sites in it (`Benchmarks::nominations`), its categories in their order.
pub(crate) struct Places<'page> {
    page: &'page Value,
    categories: Vec<Compared<'page>>,
}

impl<'page> Places<'page> {
    pub(crate) fn of(page: &'page Value) -> Self {
        let mut rows: Vec<_> = Book::rows(&page["nominations"]).collect();
        rows.sort_by_key(|row| row["order"].as_u64());
        Self { page, categories: rows.into_iter().map(|row| Compared::of(page, row)).collect() }
    }

    fn list(rows: &Value) -> impl Iterator<Item = &Value> {
        rows.as_array().into_iter().flatten()
    }

    /// The participants the site of the category `row` has numbers of, the best first. A site knows a model, and one build of it stands for all: one that is still here, and of
    /// those the one that is higher at our own tasks. Models with one number go the same way.
    fn site(page: &'page Value, row: &Value) -> Vec<(&'page str, f64)> {
        let asked: Vec<_> = Self::list(&page["scores"]["all"]["scores"]).filter(|score| score["asked"] != 0).collect();
        let rank = |id: &str| {
            let at = asked.iter().position(|score| score["participant"] == id).unwrap_or(asked.len());
            (page["participants"][id]["buildGone"] == true, at)
        };
        let numbers = row["source"].as_str().and_then(|key| page["sources"][key]["numbers"].as_object());
        let mut rows: Vec<_> = numbers
            .into_iter()
            .flatten()
            .filter_map(|(id, number)| Some((id.as_str(), page["models"][id].as_u64()?, number.as_f64()?)))
            .collect();
        rows.sort_by_key(|(id, ..)| (rank(id), *id));
        let mut models = HashSet::new();
        rows.retain(|(_, model, _)| models.insert(*model));
        rows.sort_by(|a, b| b.2.total_cmp(&a.2));
        rows.into_iter().map(|(id, _, number)| (id, number)).collect()
    }

    /// What the list of builds is told: the categories that have an emoji, and by its cell the places each build has there. Of the tasks, the marks and the judges it says nothing.
    pub(crate) fn answer(&self) -> Value {
        let told = || self.categories.iter().filter(|one| one.row["hidden"] != true && one.row["emoji"].as_str() > Some(""));
        let mut builds = BTreeMap::<&str, Vec<Value>>::new();
        for one in told() {
            for (place, (id, came)) in one.places() {
                let who = &self.page["participants"][*id];
                // The cell of a build that is gone may be another build's by now.
                let Some(cell) = who["cell"].as_str().filter(|_| who["buildGone"] != true) else { continue };
                let own = builds.entry(cell).or_default();
                // Plain and with a loop it is one build here, and the better place came first.
                if own.iter().all(|row| row["nomination"] != one.row["id"]) {
                    let mut row =
                        json!({"nomination": one.row["id"], "place": place, "passes": who["passes"], "builtIn": who["builtIn"]});
                    row.as_object_mut().into_iter().for_each(|row| row.extend(came.as_object().cloned().into_iter().flatten()));
                    own.push(row);
                }
            }
        }
        for own in builds.values_mut() {
            own.sort_by_key(|row| row["place"].as_u64());
        }
        let nominations: Vec<_> = told()
            .map(|one| {
                let mut row = json!({"id": one.row["id"], "emoji": one.row["emoji"], "own": one.own, "compared": one.count});
                if one.row["name"].is_string() {
                    row["name"] = one.row["name"].clone();
                }
                row
            })
            .collect();
        json!({"ok": true, "nominations": nominations, "builds": builds})
    }

    /// Writes into `page` what /benchmarks draws the places by: the place beside each score at our tasks, and beside the numbers of each site the order they go in.
    pub(crate) fn mark(page: &mut Value) {
        let (mut scores, mut sources) = (page["scores"].clone(), page["sources"].clone());
        for one in &Places::of(page).categories {
            if let Some(rows) = one.row["id"].as_str().filter(|_| one.own).and_then(|id| scores[id]["scores"].as_array_mut()) {
                for (place, (id, _)) in one.places() {
                    rows.iter_mut().filter(|row| row["participant"] == *id).for_each(|row| row["place"] = json!(place));
                }
            }
            if let Some(site) = one.row["source"].as_str().and_then(|key| sources.get_mut(key)) {
                let order: Vec<_> = Places::site(page, one.row).into_iter().map(|(id, _)| id).collect();
                site["order"] = json!(order);
            }
        }
        page["scores"] = scores;
        page["sources"] = sources;
    }
}
