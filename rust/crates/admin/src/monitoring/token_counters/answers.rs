//! What the token counters answer with (issue #184): the sums of the stored rows over a period and over all
//! time, in the shape the `/tokens` page draws. This half only reads; the counters themselves, and what lays
//! a finished request into them, stand in `../token_counters.rs`.
//!
//! A figure a row never held is left out of the answer rather than answered with a nought
//! (`token_counters/sums.rs`), which is what lets the page say «эти токены не измеряются» instead of lying
//! about a day nothing was asked of that model.

use super::TokenCounters;
use super::sums::Sums;
use crate::app::App;
use crate::fleet::reports::FleetReads;
use os::LocalTime;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Who answered, as the file files it: `machine` or `cloud`, and whose address or id.
type Owner = (String, String);

/// The counters' answer, read of the document `TokenCounters` keeps.
pub struct CountersReport<'app> {
    app: &'app App,
}

impl<'app> CountersReport<'app> {
    /// The answer of `app`'s counters.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The sums as the page wants them, read of `doc` under the counters' lock.
    pub fn answer(&self, doc: &Map<String, Value>, period: &str, naming: &BTreeMap<String, String>) -> Value {
        let days = doc.get("days").and_then(Value::as_object);
        let today = TokenCounters::today(self.app);
        let from = Self::first_day(self.app, period, &today);
        let kept: Vec<&String> =
            days.map_or_else(Vec::new, |days| days.keys().filter(|day| Self::keeps(day, period, &from)).collect());
        let period_rows = Self::gather(days, Some(&kept));
        let lifetime_rows = Self::gather(days, None);
        let mut out = Map::new();
        out.insert("period".to_string(), json!(period));
        out.insert("from".to_string(), json!(from));
        out.insert("to".to_string(), json!(today));
        out.insert("dayCount".to_string(), json!(kept.len()));
        out.insert("totals".to_string(), Self::total_of(&period_rows).json());
        // The same sums over every day the file holds: the page prints them under each figure of the period, so a quiet week does not
        // read as a model that never worked.
        out.insert("lifetime".to_string(), Self::total_of(&lifetime_rows).json());
        // The same sums one period back (issue #273: «Видно, как окно изменилось относительно такого же прошлого окна»). `all` has no
        // window of its own to step back from, so the answer says no previous then either.
        if let Some(previous) = self.previous(days, period, &from) {
            out.insert("previous".to_string(), previous);
        }
        // The sums by day inside the window (issue #273: «Суммы по дням видны на странице») — the page draws the line of the window
        // from these and adds nothing up: the counters keep each day's own row, and here it is, in day order.
        out.insert("days".to_string(), Self::by_day(days, &kept));
        out.insert("providers".to_string(), Self::providers(&period_rows, &lifetime_rows, naming));
        Value::Object(out)
    }

    /// Each kept day as its own figure: the window's shape, oldest day first. A day the file holds no row for is no entry — the page
    /// draws the line it is given, and the window line above already says how many days the counters have. The document remembers its
    /// days in the order they were first counted, so the words are sorted before the line is drawn: a day counted later must not jump
    /// the days before it.
    fn by_day(days: Option<&Map<String, Value>>, kept: &[&String]) -> Value {
        let mut words: Vec<&String> = kept.to_vec();
        words.sort();
        let rows: Vec<Value> = days.map_or_else(Vec::new, |days| {
            words
                .iter()
                .filter_map(|day| {
                    let sums = days.get(*day).and_then(Value::as_object).map(|rows| {
                        let mut sums = Sums::default();
                        for kind in rows.values().filter_map(Value::as_object) {
                            for owners in kind.values().filter_map(Value::as_object) {
                                for row in owners.values().filter_map(Value::as_object) {
                                    sums.add(row);
                                }
                            }
                        }
                        sums
                    })?;
                    let mut row = sums.map();
                    row.insert("day".to_string(), json!(day));
                    Some(Value::Object(row))
                })
                .collect()
        });
        Value::Array(rows)
    }

    /// What the same span ending the day before this window began adds up to; `None` for `all` — there is no such thing as the window
    /// before all time, and a nought there would be an absence drawn as a number. A clock no calendar reads names no window at all,
    /// current or previous, so it answers with nothing rather than guessing the shape of it.
    fn previous(&self, days: Option<&Map<String, Value>>, period: &str, from: &str) -> Option<Value> {
        let span = TokenCounters::PERIODS.iter().find(|(word, _)| *word == period).and_then(|(_, span)| *span)?;
        if from.is_empty() {
            return None;
        }
        let previous_to = LocalTime::of(self.app.now_whole() - span * 86_400).map(|moment| moment.date())?;
        let previous_from = LocalTime::of(self.app.now_whole() - (2 * span - 1) * 86_400).map(|moment| moment.date())?;
        let kept: Vec<&String> = days.map_or_else(Vec::new, |days| {
            days.keys().filter(|day| day.as_str() >= previous_from.as_str() && day.as_str() <= previous_to.as_str()).collect()
        });
        Some(Self::total_of(&Self::gather(days, Some(&kept))).json())
    }

    /// The board's word for each machine's address. The counters store the address a generation came from — a fact, which the board can
    /// rename — so a machine is named here, at the read, and not in the file. A machine the board has no word of its own for keeps its
    /// address on the page, which is at least a true one (issue #184).
    pub fn board_names(app: &App) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = BTreeMap::new();
        for host in FleetReads::of(app).hosts() {
            let address = Coerce::text(host.get("ip"));
            let word = Self::host_word(&host);
            if !address.is_empty() && !word.is_empty() {
                out.insert(address, word);
            }
        }
        out
    }

    /// What a machine's row on the board calls it.
    fn host_word(host: &Value) -> String {
        // absent-ok: a machine whose row states no word of its own is named by its address, which is what the counters hold anyway.
        TokenCounters::first_word(host, &["name", "hostname"])
    }

    /// The sums of every row of `rows`: the same adding a row of a page is made of.
    fn total_of(rows: &BTreeMap<Owner, BTreeMap<String, Sums>>) -> Sums {
        rows.values().flat_map(|models| models.values()).fold(Sums::default(), |mut held, sums| {
            held.merge(sums);
            held
        })
    }

    /// The first day a period counts back to; empty for `all`, which counts back nowhere.
    fn first_day(app: &App, period: &str, today: &str) -> String {
        match TokenCounters::PERIODS.iter().find(|(word, _)| *word == period).and_then(|(_, span)| *span) {
            // absent-ok: whole days are stepped back off the clock's now, so the window sits in the same zone the day words were written
            // in; a clock no calendar reads leaves no first day, and then every day the file holds is kept.
            Some(span) => {
                LocalTime::of(app.now_whole() - (span - 1) * 86_400).map_or_else(|| today.to_string(), |moment| moment.date())
            }
            None => String::new(),
        }
    }

    /// Whether a day of the file falls in the period. Day words sort as dates, so a whole-day window is a word comparison.
    fn keeps(day: &str, period: &str, from: &str) -> bool {
        period == "all" || from.is_empty() || day >= from
    }

    /// Every row of the file, of one owner and one model, added together — over `kept` days, or over every day when `kept` is `None`.
    fn gather(days: Option<&Map<String, Value>>, kept: Option<&[&String]>) -> BTreeMap<Owner, BTreeMap<String, Sums>> {
        let mut out: BTreeMap<Owner, BTreeMap<String, Sums>> = BTreeMap::new();
        let Some(days) = days else { return out };
        let wanted: Vec<&String> = kept.map_or_else(|| days.keys().collect(), |kept| kept.to_vec());
        for day in wanted.iter().filter_map(|day| days.get(*day).and_then(Value::as_object)) {
            for (kind, group) in day {
                for (who, models) in group.as_object().into_iter().flatten() {
                    for (model, row) in models.as_object().into_iter().flatten() {
                        if let Some(row) = row.as_object() {
                            out.entry((kind.clone(), who.clone())).or_default().entry(model.clone()).or_default().add(row);
                        }
                    }
                }
            }
        }
        out
    }

    /// The owners who answered, each with its models: what the period saw and what the whole file holds. An owner or a model the period
    /// saw nothing of stays on the list when it has sums over all time — the period figure of it is a true nought, not an absence.
    fn providers(
        period: &BTreeMap<Owner, BTreeMap<String, Sums>>,
        lifetime: &BTreeMap<Owner, BTreeMap<String, Sums>>,
        naming: &BTreeMap<String, String>,
    ) -> Value {
        let owners: BTreeSet<&Owner> = period.keys().chain(lifetime.keys()).collect();
        let mut rows: Vec<(i64, String, Value)> =
            owners.into_iter().map(|owner| Self::provider_row(owner, period, lifetime, naming)).collect();
        // What was written orders the owners, so the machines and providers that worked stand first.
        rows.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
        Value::Array(rows.into_iter().map(|(_, _, row)| row).collect())
    }

    /// One owner as a row of the page, beside the weight it sorts by and the word that breaks a tie of equal weights.
    fn provider_row(
        owner: &Owner,
        period: &BTreeMap<Owner, BTreeMap<String, Sums>>,
        lifetime: &BTreeMap<Owner, BTreeMap<String, Sums>>,
        naming: &BTreeMap<String, String>,
    ) -> (i64, String, Value) {
        let empty: BTreeMap<String, Sums> = BTreeMap::new();
        let mine = period.get(owner).unwrap_or(&empty);
        let ever = lifetime.get(owner).unwrap_or(&empty);
        let models: BTreeSet<&String> = mine.keys().chain(ever.keys()).collect();
        let mut rows: Vec<(i64, Value)> = models
            .into_iter()
            .map(|model| {
                let held = Self::sums_of(mine, model);
                let all = Self::sums_of(ever, model);
                (held.weight(), json!({"repository": model, "period": held.json(), "lifetime": all.json()}))
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.0));
        let written = mine.values().fold(Sums::default(), |mut held, sums| {
            held.merge(sums);
            held
        });
        // absent-ok: a machine the board has no word of its own for is named by the address its answers came from, which is what the counters stored.
        let named = naming.get(&owner.1).cloned().unwrap_or_else(|| owner.1.clone());
        let models = rows.into_iter().map(|(_, row)| row).collect::<Vec<Value>>();
        (
            written.weight(),
            owner.1.clone(),
            json!({"kind": owner.0, "id": owner.1, "name": named,
                                                   "period": written.json(), "models": models}),
        )
    }

    /// Where one model of an owner stands in `rows`. A model the period saw nothing of is a true nought of the period and not an absence:
    /// its owner still keeps it among the all-time rows, and the page says «за всё время» beside the empty figure of the period.
    fn sums_of(rows: &BTreeMap<String, Sums>, model: &str) -> Sums {
        // absent-ok: an owner that names this model nowhere has generated nothing of it that anyone measured.
        rows.get(model).cloned().unwrap_or_default()
    }
}
