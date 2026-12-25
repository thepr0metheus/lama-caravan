//! What the caravan has generated, kept past every log (issue #184, the owner: «подсчитывать, хранить и показывать кол-во
//! сгенерированных токенов и выводить на отдельной странице новой. и чтобы можно смотреть было по 1 7 30 дней и за все время»).
//!
//! The proxy's journal answers for 30 days and is trimmed by count as well; the token-rate history lives 14 days and 12 000 rows. Neither
//! can say «за всё время», and recomputing from either would forget whatever it has already pruned. These sums are their own store, kept by
//! day, by who answered and by which model answered; nothing here is rebuilt from a journal, so a new release over the same file cannot
//! uncount a token.
//!
//! Two feeds, and both are counted, because the issue asks for every generation the caravan can measure and not only the proxy's:
//! * every request the proxy reports to the board — the same sample `proxies/token_history.rs` reads, deduped by the record's own id, so a
//!   request the proxy holds across two samples, or across a controller started again, is counted once;
//! * the board's chat with a cell (`fleet/cell_talk.rs`), which passes no proxy and so never reaches the journal at all.
//!
//! Absence is left out, not drawn: a whisper or a TTS request, or an engine that answers with no token words, adds a request and no token
//! figures — what the page turns into «эти токены не измеряются». A zero here always means nought tokens.

use crate::app::App;
use crate::models::walk::RelPath;
use crate::proxies::generated::Generated;
use files::AtomicFile;
use os::LocalTime;
use plumbing::log::Log;
use rules::{Coerce, PythonJson};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

mod answers;
pub use answers::CountersReport;
mod sums;

/// The counters of this controller, in memory: the document read once, written whole.
#[derive(Default)]
pub struct TokenCountersMemory {
    held: Mutex<Option<Map<String, Value>>>,
}

/// One generation as the counters see it: who answered, which model, which day, and what the answer said of tokens.
struct Tally {
    /// The word that remembers this request as already counted, so the next sample of the proxy does not count it again; `None` for a
    /// generation the controller made itself (the board's chat with a cell), which is announced once and by nobody else.
    seen: Option<String>,
    /// `machine`, `cloud`, or empty when the record names nobody.
    kind: String,
    /// The machine's address or the provider's id; empty when neither is named.
    who: String,
    /// The model that answered, folded to its repository so every quant of one model adds into one row.
    model: String,
    /// The day the answer finished, as `YYYY-MM-DD`.
    day: String,
    /// The token words of the answer; none when it said none.
    counts: Option<Generated>,
}

/// The counters of `app`.
pub struct TokenCounters<'app> {
    app: &'app App,
}

impl<'app> TokenCounters<'app> {
    /// The periods the page switches between: its word and the days it spans. `all` spans every day the file holds.
    pub const PERIODS: [(&'static str, Option<i64>); 4] =
        [("day", Some(1)), ("week", Some(7)), ("month", Some(30)), ("all", None)];

    /// Whether `period` is one the counters answer for.
    pub fn knows(period: &str) -> bool {
        Self::PERIODS.iter().any(|(word, _)| *word == period)
    }

    /// How many finished requests are remembered as counted. The proxy keeps 20 finished requests per route and the sampler reads them
    /// every few seconds, so one request arrives a handful of times; this is that horizon with room, and it also covers a controller
    /// restart, which re-reads whatever the proxy still holds.
    const SEEN_MAX: usize = 2000;

    /// The counters of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn load(&self) -> Map<String, Value> {
        let read = std::fs::read(&self.app.paths.token_counters_file).ok();
        let said = read.and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        // absent-ok: a file that is no document is no counters yet, and the first tally writes one.
        said.and_then(|said| said.as_object().cloned()).unwrap_or_default()
    }

    fn save(&self, doc: &Map<String, Value>) {
        let mut text = PythonJson::spaced_letters(&Value::Object(doc.clone()));
        text.push('\n');
        if let Err(error) = AtomicFile::write(&self.app.paths.token_counters_file, text.as_bytes()) {
            Log::line(&format!("token counters: not written: {error}"));
        }
    }

    /// Counts every finished request of the board's sample of the proxies — the feed the token-rate history reads too.
    pub fn record_proxy(&self, sample: &Value) {
        let agents = sample.get("agentProxies").and_then(|part| part.get("agents")).and_then(Value::as_object);
        let now = self.app.now_whole();
        let tallies: Vec<Tally> = agents
            .into_iter()
            .flatten()
            .flat_map(|(_, row)| row.get("recent").and_then(Value::as_array).into_iter().flatten())
            .filter_map(|item| Self::tally_of(item, now))
            .collect();
        if !tallies.is_empty() {
            self.add(tallies);
        }
    }

    /// Counts one answer of the board's chat with a cell, which passes no proxy. `tokens` are the numbers the chat window was given
    /// (`TalkMode::counts`: `{read, written}`), so the page and the window cannot say two things about one answer.
    pub fn record_chat(&self, host: &str, model: &str, tokens: Option<&Value>) {
        let counts = tokens.and_then(Generated::of_chat);
        let tally = Tally {
            seen: None,
            kind: "machine".into(),
            who: host.into(),
            model: Self::folded(model),
            day: Self::today(self.app),
            counts,
        };
        self.add(vec![tally]);
    }

    /// Whose tokens a finished record states, and which model answered. `None` for a row of the sample that is no request.
    fn tally_of(record: &Value, now: i64) -> Option<Tally> {
        if !record.is_object() {
            return None;
        }
        let machine = Coerce::text(record.get("upstreamType")) == "machine";
        let (kind, who) = if machine {
            ("machine".to_string(), Self::first_word(record, &["upstreamHost", "upstream"]))
        } else {
            ("cloud".to_string(), Self::first_word(record, &["providerId", "cloudPoolId"]))
        };
        // absent-ok: a record that names no model is a generation of an unnamed model; the row keeps it under no repository rather than
        // guessing one, and the page says so in words.
        let model = Self::first_word(record, &["model", "cloudModel"]);
        // absent-ok: a record with no `finishedAt` finished now, since the proxy reports it in the sample taken just after it ended.
        let at = record.get("finishedAt").and_then(Value::as_i64).unwrap_or(now);
        // absent-ok: a clock no calendar reads files the request under no day, which `Self::place` names rather than filing by guess.
        let day = LocalTime::of(at).map_or_else(String::new, |moment| moment.date());
        Some(Tally {
            seen: Some(Self::word_of(record, &day, &kind, &who, &model)),
            kind,
            who,
            model: Self::folded(&model),
            day,
            counts: Generated::of(record),
        })
    }

    /// The word a finished record is remembered by: its own id, which the proxy gives every request it finishes. A record of some other
    /// make says nothing that tells one request from another, and its day, owner, model and figures stand in — two such records of one
    /// model on one day that read the same then count once, which is the price of a record with no id and why the proxy's ids are used
    /// first. This is not the token-rate history's word (`proxies/token_history.rs`), which says the speed apart as well because its rows
    /// are speeds; what both agree on is that a finished request carries its id and that is what names it.
    fn word_of(record: &Value, day: &str, kind: &str, who: &str, model: &str) -> String {
        let id = Coerce::text(record.get("id"));
        if !id.is_empty() {
            return id;
        }
        // absent-ok: a record that states no figures has none to sign with, which is a figure like any other.
        let said =
            Generated::of(record).map_or_else(|| "-/-".to_string(), |counts| format!("{}/{}", counts.prompt, counts.written));
        format!("{day}/{kind}/{who}/{model}/{said}")
    }

    /// The model word the counters key by: the repository its path names, so `…/mrfakename/Q8_0/x.gguf` and `…/mrfakename/Q4_K_M/y.gguf`
    /// add into one row (issue #184: «внутри разные кванты — обьединяем по ним инфу»). A model no library path describes — a cloud model
    /// id, an Ollama tag — is keyed by its own word, which is what the caravan calls it everywhere else.
    fn folded(model: &str) -> String {
        let repository = RelPath::repository(model);
        if repository.is_empty() { model.to_string() } else { repository }
    }

    /// The first of these words the record states.
    pub(crate) fn first_word(record: &Value, words: &[&str]) -> String {
        // absent-ok: a record that states none of them names nobody, which the row keeps as an empty owner, not as a made-up one.
        words.iter().map(|word| Coerce::text(record.get(word))).find(|said| !said.is_empty()).unwrap_or_default()
    }

    /// Today's day word, as the counters key their days.
    pub(crate) fn today(app: &App) -> String {
        // absent-ok: a clock no calendar reads has no day word; `Self::place` says so about such a tally rather than filing it yesterday.
        LocalTime::of(app.now_whole()).map_or_else(String::new, |moment| moment.date())
    }

    /// Adds tallies to the document, counting one the document already remembers no second time, and writes once when anything came in.
    fn add(&self, tallies: Vec<Tally>) {
        let mut held = self.app.token_counters.held.lock().unwrap_or_else(PoisonError::into_inner);
        let doc = held.get_or_insert_with(|| self.load());
        let mut changed = false;
        for tally in tallies {
            if tally.seen.as_deref().is_some_and(|word| Self::remembered(doc, word)) {
                continue;
            }
            if !Self::place(doc, &tally) {
                continue;
            }
            changed = true;
        }
        if changed {
            self.save(doc);
        }
    }

    /// Whether the document already remembers `word` as counted, and remembers it from now on when it did not — the answer to the proxy
    /// holding a finished request across two samples, and to a controller restart that re-reads whatever the proxy still holds.
    fn remembered(doc: &mut Map<String, Value>, word: &str) -> bool {
        let Some(seen) = Self::list(doc, "seen") else {
            return false;
        };
        if seen.iter().any(|kept| kept.as_str() == Some(word)) {
            return true;
        }
        seen.push(json!(word));
        let extra = seen.len().saturating_sub(Self::SEEN_MAX);
        seen.drain(..extra);
        false
    }

    /// Lays one tally into the day it belongs to: `days` → day → who answered → model → its row. `false` when the tally cannot be filed.
    fn place(doc: &mut Map<String, Value>, tally: &Tally) -> bool {
        let kind = if tally.kind.is_empty() { "none" } else { tally.kind.as_str() };
        if tally.day.is_empty() {
            Log::line("token counters: a request arrived with no day it could be filed by; not counted");
            return false;
        }
        let placed = Self::object(doc, "days")
            .and_then(|days| Self::object(days, &tally.day))
            .and_then(|day| Self::object(day, kind))
            .and_then(|group| Self::object(group, &tally.who))
            .and_then(|models| Self::object(models, &tally.model))
            .map(|row| {
                // absent-ok: a row of its own that names no requests has counted none of them yet.
                let held = row.get("requests").and_then(Value::as_i64).unwrap_or_default();
                row.insert("requests".to_string(), json!(held + 1));
                for (word, value) in tally.counts.map_or_else(Vec::new, |counts| counts.row()) {
                    // absent-ok: a figure the row has not held yet has held none of them.
                    let before = row.get(&word).and_then(Value::as_i64).unwrap_or_default();
                    row.insert(word, json!(before + value));
                }
            });
        if placed.is_none() {
            Log::line(&format!(
                "token counters: the file holds something that is no row of sums under {}; left as it is",
                tally.day
            ));
        }
        placed.is_some()
    }

    /// The object under `word`, made when it is missing; `None` when the file holds something else there, which is not rewritten by a guess.
    fn object<'doc>(map: &'doc mut Map<String, Value>, word: &str) -> Option<&'doc mut Map<String, Value>> {
        let entry = map.entry(word.to_string()).or_insert_with(|| json!({}));
        if !entry.is_object() {
            return None;
        }
        entry.as_object_mut()
    }

    /// The list under `word`, made when it is missing; `None` when the file holds something else there.
    fn list<'doc>(map: &'doc mut Map<String, Value>, word: &str) -> Option<&'doc mut Vec<Value>> {
        let entry = map.entry(word.to_string()).or_insert_with(|| json!([]));
        if !entry.is_array() {
            return None;
        }
        entry.as_array_mut()
    }

    /// The counters as the page wants them: the totals and the breakdown over the period, the sums by day and the same span one
    /// window back, and each model's own sums over all the file holds. `naming` is the board's word for a machine's address — the
    /// counters store addresses, the page shows machines. The reading
    /// itself stands in `token_counters/answers.rs`; this holds the lock it reads under, and nothing else.
    pub fn report(&self, period: &str, naming: &BTreeMap<String, String>) -> Value {
        let mut held = self.app.token_counters.held.lock().unwrap_or_else(PoisonError::into_inner);
        let doc = held.get_or_insert_with(|| self.load());
        CountersReport::of(self.app).answer(doc, period, naming)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
