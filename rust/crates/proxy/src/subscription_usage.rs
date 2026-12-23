//! What this process last heard about each subscription account's limit windows.
//! The Codex backend states both of an account's windows on every answer, a refusal included.

use rules::UsageWindow;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// Per account, the last reading of its windows and when it was heard. A reading of no windows is of an account that has none.
#[derive(Debug, Default)]
pub struct SubscriptionUsage {
    rows: Mutex<BTreeMap<String, (Vec<UsageWindow>, f64)>>,
}

impl SubscriptionUsage {
    /// Keeps a reading. An empty one leaves the last as it was: absence is not a reading.
    pub fn keep(&self, account: &str, windows: Vec<UsageWindow>, now: f64) {
        if !account.is_empty() && !windows.is_empty() {
            self.rows.lock().unwrap_or_else(PoisonError::into_inner).insert(account.to_string(), (windows, now));
        }
    }

    /// Keeps the word of the account's page that it has no limits at all.
    pub fn keep_no_limits(&self, account: &str, now: f64) {
        if !account.is_empty() {
            self.rows.lock().unwrap_or_else(PoisonError::into_inner).insert(account.to_string(), (Vec::new(), now));
        }
    }

    /// The state file's field for all of this.
    pub const FIELD: &'static str = "subscriptionUsage";

    /// Takes over what the process before this one read, from the state file it left: a new version of the proxy chooses as the old one would
    /// have (issue #754). A reading has this one place, whichever process heard it, and its age goes on from where it was. One that does not
    /// read whole is not taken: a window it lost would say that the account has no such limit. Nor is one from ahead of the clock: it would
    /// stay fresh for as long as the clock was moved.
    pub fn recall(&self, left: &Value, now: f64) {
        let mut rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        for (account, said) in left.get(Self::FIELD).and_then(Value::as_object).into_iter().flatten() {
            if let Some(reading) = Self::read_back(said).filter(|(_, at)| *at <= now) {
                rows.entry(account.clone()).or_insert(reading);
            }
        }
    }

    fn read_back(said: &Value) -> Option<(Vec<UsageWindow>, f64)> {
        let windows = said.get("windows")?.as_array()?.iter().map(UsageWindow::read).collect::<Option<Vec<_>>>()?;
        Some((windows, said.get("readAt")?.as_f64()?))
    }

    /// The account's last reading and when it was heard; `None`: never, not a made-up moment.
    pub fn reading(&self, account: &str) -> (Vec<UsageWindow>, Option<f64>) {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        rows.get(account).map_or_else(|| (Vec::new(), None), |(windows, at)| (windows.clone(), Some(*at)))
    }

    /// Every account's last reading, for the state file.
    pub fn snapshot(&self) -> Value {
        let rows = self.rows.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = Map::new();
        for (account, (windows, at)) in rows.iter() {
            let said: Vec<Value> = windows.iter().map(UsageWindow::as_json).collect();
            out.insert(account.clone(), json!({"windows": said, "readAt": at}));
        }
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: UsageWindow = UsageWindow { seconds: 18_000, used_pct: 5, reset_at: None };

    #[test]
    fn an_empty_reading_leaves_the_last_as_it_was() {
        let usage = SubscriptionUsage::default();
        assert_eq!(usage.reading("a"), (Vec::new(), None));
        usage.keep("a", vec![WINDOW], 10.0);
        usage.keep("a", Vec::new(), 20.0);
        assert_eq!(usage.reading("a"), (vec![WINDOW], Some(10.0)));
        usage.keep("", vec![WINDOW], 30.0);
        assert_eq!(
            usage.snapshot(),
            json!({"a": {"windows": [{"seconds": 18000, "usedPct": 5, "resetAt": null}], "readAt": 10.0}})
        );
    }

    #[test]
    fn a_reading_outlives_its_process() {
        let before = SubscriptionUsage::default();
        before.keep("a", vec![WINDOW, UsageWindow { seconds: 604_800, used_pct: 71, reset_at: Some(900) }], 10.5);
        before.keep_no_limits("free", 20.0);
        let after = SubscriptionUsage::default();
        after.recall(&json!({"subscriptionUsage": before.snapshot()}), 30.0);
        assert_eq!(after.snapshot(), before.snapshot());
        assert_eq!(after.reading("free"), (Vec::new(), Some(20.0)), "an account with no limits is known to have none");
        let newer = SubscriptionUsage::default();
        newer.keep("a", vec![WINDOW], 29.0);
        newer.recall(&json!({"subscriptionUsage": before.snapshot()}), 30.0);
        assert_eq!(newer.reading("a"), (vec![WINDOW], Some(29.0)), "negative: what this process read itself stands");
    }

    #[test]
    fn a_file_that_does_not_read_leaves_nothing_to_recall() {
        let good = json!({"seconds": 18000, "usedPct": 5, "resetAt": null});
        for left in [
            json!(null),
            json!([]),
            json!({}),
            json!({"subscriptionUsage": []}),
            json!({"subscriptionUsage": {"a": null}}),
            json!({"subscriptionUsage": {"a": {"windows": [good], "readAt": null}}}),
            json!({"subscriptionUsage": {"a": {"windows": [good], "readAt": 31.0}}}),
            json!({"subscriptionUsage": {"a": {"windows": "none", "readAt": 10.0}}}),
            // Short of one of its windows, a reading would say that there is no such limit.
            json!({"subscriptionUsage": {"a": {"windows": [good, {"seconds": 604800, "usedPct": null}], "readAt": 10.0}}}),
        ] {
            let usage = SubscriptionUsage::default();
            usage.recall(&left, 30.0);
            assert_eq!(usage.reading("a"), (Vec::new(), None), "{left}");
        }
    }
}
