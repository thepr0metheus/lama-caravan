//! What a subscription's limits make of its row, and how they are learned: for a request, and for a look at the order of the rows.

use super::rows::{Asked, RowState};
use super::{PageMiss, PoolQuestion, PoolSteps};
use files::Settings;
use rules::{CloudProvider, Coerce, UsageReserve, UsageWindow};
use serde_json::{Value, json};

/// How what an account has left is learned for one judgement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Limits {
    /// For a request: a reading too old is asked of the provider's page, and what is learned is kept.
    Fresh,
    /// For a look at the order of the rows (`order.rs`): the last reading stands whatever its age. Nobody is asked and nothing is kept.
    Last,
}

/// Whether an account's windows were read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// They were.
    Yes,
    /// They were asked for, and the answer did not read: the row does not serve.
    No,
    /// They were not, and a look asks nobody: only the provider could say.
    Unasked,
}

impl PoolSteps {
    const FRESH_SEC: f64 = 300.0;
    const FAILED_REFRESH_SEC: f64 = 30.0;
    /// Why a row of a look is not known: its account's limit was not read, and only the provider could say what is left.
    pub(super) const UNREAD: &'static str = "unread";

    /// A reset seen for the first time: an account's refusal for its quota and its last try at the page are over.
    pub(super) fn note_reset(&self, owner: &str, reset_at: f64) {
        let mut memory = self.memory();
        // absent-ok: no reset seen yet is the start of time.
        if reset_at <= memory.resets_seen.get(owner).copied().unwrap_or(0.0) {
            return;
        }
        memory.resets_seen.insert(owner.to_string(), reset_at);
        if memory.blocked.get(owner).is_some_and(|blocked| blocked.lifted_by(reset_at)) {
            memory.blocked.remove(owner);
        }
        // absent-ok: never tried is older than any reset.
        if memory.tried.get(owner).copied().unwrap_or(0.0) < reset_at {
            memory.tried.remove(owner);
        }
    }

    /// A subscription's row by what its windows have left, for this request or for a look.
    pub(super) fn subscription_row(
        &self,
        ask: &PoolQuestion<'_>,
        row: RowState,
        provider: &CloudProvider,
        model: &str,
        reset_at: f64,
        asked: &Asked<'_>,
    ) -> RowState {
        let now = asked.now;
        let (windows, at, read) = match asked.limits {
            // The account's page stands where its provider does: while nobody can connect there, a request learns no more than a look.
            _ if self.unreached.holds(provider) => self.kept_reading(&provider.usage_account_id, reset_at, now),
            Limits::Fresh => self.reading(ask.settings, provider, reset_at, now),
            Limits::Last => self.last_reading(&provider.usage_account_id, reset_at, now),
        };
        let said: Vec<Value> = windows.iter().map(UsageWindow::as_json).collect();
        let row = row.with("windows", json!(said)).with("readAt", json!(at));
        match read {
            Read::Yes => {}
            Read::No => return row.unfit("usage_unknown"),
            Read::Unasked => return row.fit(Self::UNREAD),
        }
        let (stop, switch) = ask.settings.models.levels().of(&provider.account_id, model);
        if windows.iter().any(|window| window.reset_at.is_none() && (stop.names(window.seconds) || switch.names(window.seconds)))
        {
            return row.unfit("usage_unknown");
        }
        if let Some(hit) = stop.verdict(&windows, now) {
            return row.then("reserve", hit.as_json()).then("resetAt", json!(hit.reset_at)).unfit("reserve");
        }
        let exhausted: Vec<&UsageWindow> = windows.iter().filter(|window| window.used_pct >= 100).collect();
        if !exhausted.is_empty() {
            let soonest = exhausted.iter().map(|window| window.reset_at.map_or(now + 30.0, |at| at as f64)).reduce(f64::max);
            return row.then("resetAt", json!(soonest)).unfit("quota");
        }
        self.switch_row(row, &switch, &windows, now)
    }

    fn switch_row(&self, row: RowState, switch: &UsageReserve, windows: &[UsageWindow], now: f64) -> RowState {
        match switch.verdict(windows, now) {
            // Fit, but giving way: served only when no row above its own switch level is fit.
            Some(hit) => row.then("reserve", hit.as_json()).then("resetAt", json!(hit.reset_at)).fit("switch"),
            None => row.fit("ready"),
        }
    }

    /// The last reading while it holds for a request, and nothing asked: one too old, or with a window over, does not read.
    fn kept_reading(&self, owner: &str, reset_at: f64, now: f64) -> (Vec<UsageWindow>, Option<f64>, Read) {
        let (windows, at) = self.usage.reading(owner);
        let holds = at.is_some_and(|at| at >= reset_at && now - at < Self::FRESH_SEC) && !Self::over(&windows, now);
        (windows, at, if holds { Read::Yes } else { Read::No })
    }

    /// (windows, when they were read, whether they can be read at all): the last reading while it is fresh, or the account's usage page: a
    /// row held at its switch level gets no traffic, so no answer brings a new reading, and a reset that came early would stay unseen until
    /// the old reset time.
    fn reading(
        &self,
        settings: &Settings,
        provider: &CloudProvider,
        reset_at: f64,
        now: f64,
    ) -> (Vec<UsageWindow>, Option<f64>, Read) {
        let owner = &provider.usage_account_id;
        let kept = self.kept_reading(owner, reset_at, now);
        if kept.2 == Read::Yes {
            return kept;
        }
        let due = {
            let mut memory = self.memory();
            let due = Self::due(memory.tried.get(owner).copied(), now);
            if due {
                memory.tried.insert(owner.clone(), now);
            }
            due
        };
        if !due {
            return kept;
        }
        match self.pages.page(settings, provider) {
            Ok(page) => {
                let fresh = UsageWindow::from_usage_page(&page);
                if !fresh.is_empty() {
                    self.usage.keep(owner, fresh.clone(), now);
                    return (fresh, Some(now), Read::Yes);
                }
                if Self::says_no_limits(&page) {
                    self.usage.keep_no_limits(owner, now);
                    return (Vec::new(), Some(now), Read::Yes);
                }
            }
            // This request waited for it; the next ones do not.
            Err(PageMiss::Unreached) => self.unreached.note(provider),
            Err(PageMiss::Unread) => {}
        }
        kept
    }

    /// Whether a window of a reading ended since.
    fn over(windows: &[UsageWindow], now: f64) -> bool {
        windows.iter().any(|window| window.reset_at.is_some_and(|at| at as f64 <= now))
    }

    /// Whether an account's page may be asked, last asked at `tried`.
    fn due(tried: Option<f64>, now: f64) -> bool {
        tried.is_none_or(|tried| now - tried >= Self::FAILED_REFRESH_SEC)
    }

    /// The same for a look: the last reading whatever its age, without the windows that are over — a request would read them anew, and they
    /// hold nothing any more. A reading older than a reset by hand is none. Neither is one after which the page was asked and did not answer, nor
    /// one with a window over, while the page was asked a moment ago: a request is refused the row until the page may be asked again. Nothing is
    /// kept (issue #754).
    fn last_reading(&self, owner: &str, reset_at: f64, now: f64) -> (Vec<UsageWindow>, Option<f64>, Read) {
        let (windows, at) = self.usage.reading(owner);
        // A try before the reset is over with it, as `note_reset` has it for a request.
        let tried = self.memory().tried.get(owner).copied().filter(|tried| *tried >= reset_at);
        let due = Self::due(tried, now);
        if (due || !Self::over(&windows, now)) && at.is_some_and(|at| at >= reset_at && tried.is_none_or(|tried| tried <= at)) {
            let ahead = windows.into_iter().filter(|window| window.reset_at.is_none_or(|at| at as f64 > now));
            return (ahead.collect(), at, Read::Yes);
        }
        (windows, at, if due { Read::Unasked } else { Read::No })
    }

    fn says_no_limits(page: &Value) -> bool {
        let Some(rate) = page.get("rate_limit").filter(|rate| rate.is_object()) else {
            return false;
        };
        rate.get("allowed") == Some(&Value::Bool(true))
            && !Coerce::truthy(rate.get("limit_reached"))
            && ["primary_window", "secondary_window"].iter().all(|slot| rate.get(*slot).is_none_or(Value::is_null))
    }
}
