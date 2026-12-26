//! The plan's credits as the cabinet states them: what is left of the month and of the five hours, and when each
//! resets. The figures are the provider's own — the caravan's token counts know nothing of the plan's credits, and
//! nothing here is guessed from them. The absolute credits stand only when the quota config names a total; a
//! percentage with no total is still a reading, drawn as a percentage alone.

use super::super::data::CloudData;
use super::{Cabinet, CabinetRefusal, Gateway, GatewayError, Probe, ProbeError};
use crate::app::App;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use wire::HttpDate;

/// The credits reader of this controller.
pub struct CabinetCredits<'app> {
    app: &'app App,
}

impl<'app> CabinetCredits<'app> {
    const USAGE_API: &'static str = "zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/usage";
    const QUOTA_API: &'static str = "zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/quota-config";
    const SUBSCRIPTION_API: &'static str = "zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/subscription";
    const ADDON_API: &'static str = "zeldaHttp.apikeyMgr./tokenplan/personal/api/v2/addon/list";
    const PLAN_COMMODITY: &'static str = "sfm_tokenplansolo_public_intl";
    const ADDON_COMMODITY: &'static str = "sfm_tokenplansoloaddon_public_intl";
    const FIVE_HOURS: i64 = 18000;

    /// The reader of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// One account's credits. No session kept is `needLogin`, an expired one `sessionExpired` beside it — both are
    /// answers, not failures: the board asks for a sign-in, and the breaker counts nothing of either.
    pub fn read(&self, account_id: &str) -> Result<Value, AppError> {
        let account = Cabinet::of(self.app).account(account_id)?;
        let entry = CloudData::of(self.app).opening(&account, &Coerce::text(account.get("id")))?;
        let cookie = Coerce::text(entry.get("cabinet").and_then(|cabinet| cabinet.get("cookie")));
        if cookie.is_empty() {
            return Ok(json!({"ok": false, "needLogin": true}));
        }
        let probe = match Cabinet::of(self.app).probe(&cookie) {
            Ok(probe) => probe,
            Err(ProbeError::NotSignedIn(_)) => return Ok(Self::expired()),
            Err(ProbeError::Upstream(error)) => return Err(error),
        };
        let gateway = Gateway { app: self.app };
        match Self::plan_reading(&gateway, &cookie, &probe, self.app.now_whole()) {
            Ok(reading) => Ok(reading),
            Err(GatewayError::Auth) => Ok(Self::expired()),
            Err(error) => Err(Self::ask(error)),
        }
    }

    /// A session that is gone: the owner's to renew, never the endpoint's to be disabled for.
    fn expired() -> Value {
        json!({"ok": false, "needLogin": true, "sessionExpired": true})
    }

    /// The four reads of one plan: usage and quota are the credits themselves, the subscription's name and the
    /// add-ons are optional — without them the credits still stand.
    fn plan_reading(gateway: &Gateway<'app>, cookie: &str, probe: &Probe, now: i64) -> Result<Value, GatewayError> {
        let cornerstone = Gateway::cornerstone();
        let usage = gateway.call(cookie, &probe.sec_token, Self::USAGE_API, json!({"cornerstoneParam": cornerstone}))?;
        let quota = gateway.call(cookie, &probe.sec_token, Self::QUOTA_API, json!({"cornerstoneParam": cornerstone}))?;
        let subscription = gateway
            .call(
                cookie,
                &probe.sec_token,
                Self::SUBSCRIPTION_API,
                json!({"commodityCode": Self::PLAN_COMMODITY, "cornerstoneParam": cornerstone}),
            )
            .ok();
        let addons = gateway
            .call(
                cookie,
                &probe.sec_token,
                Self::ADDON_API,
                json!({"commodityCode": Self::ADDON_COMMODITY, "status": ["ACTIVE"], "pageNum": 1, "pageSize": 50, "cornerstoneParam": cornerstone}),
            )
            .ok();
        Ok(Self::normalize(&usage, &quota, subscription.as_ref(), addons.as_ref(), probe, now))
    }

    /// The reading as the board takes it: the limits, what the plan names, the session it was read with.
    fn normalize(
        usage: &Value,
        quota: &Value,
        subscription: Option<&Value>,
        addons: Option<&Value>,
        probe: &Probe,
        now: i64,
    ) -> Value {
        let facts = Self::plan_facts(subscription);
        let spec = Coerce::text(facts.get("spec"));
        let row = Self::quota_row(quota, &spec);
        let mut out = Map::new();
        out.insert("ok".to_string(), json!(true));
        out.extend(facts);
        out.insert("limits".to_string(), Value::Array(Self::limits_of(usage, row.as_ref())));
        if let Some(count) = addons.and_then(Self::addon_count) {
            out.insert("addons".to_string(), json!({"count": count}));
        }
        out.insert("session".to_string(), json!({"email": probe.email, "expiresAt": probe.expires_at}));
        out.insert("fetchedAt".to_string(), json!(now));
        Value::Object(out)
    }

    /// The windows the usage names: the month always when its percentage is there, the five hours only when the
    /// provider states that one too.
    fn limits_of(usage: &Value, quota: Option<&Value>) -> Vec<Value> {
        let total_of = |key: &str| quota.and_then(|row| row.get(key)).and_then(Coerce::int);
        let mut limits = Vec::new();
        if let Some(pct) = usage.get("per1MonthPercentage").and_then(Coerce::float) {
            let reset = Coerce::whole(usage.get("per1MonthResetTime"));
            limits.push(Self::limit("Monthly credits", pct, reset, total_of("monthly"), None));
        }
        if let Some(pct) = usage.get("per5HourPercentage").and_then(Coerce::float) {
            let reset = Coerce::whole(usage.get("per5HourResetTime"));
            limits.push(Self::limit("5h credits", pct, reset, total_of("five_hour"), Some(Self::FIVE_HOURS)));
        }
        limits
    }

    /// One window as the board reads it: the percentage left, the absolute credits only when the total is known,
    /// the reset only when the provider names one.
    fn limit(label: &str, pct: f64, reset_ms: i64, total: Option<i64>, window_seconds: Option<i64>) -> Value {
        let mut row = json!({"label": label, "remainingPct": Coerce::rounded(100.0 - pct, 2)});
        if let Some(total) = total.filter(|total| *total > 0) {
            let left = (total as f64 * (100.0 - pct) / 100.0).round() as i64;
            Coerce::put(&mut row, "total", json!(total));
            Coerce::put(&mut row, "remaining", json!(left.max(0)));
        }
        if reset_ms > 0 {
            Coerce::put(&mut row, "resetsAt", json!(HttpDate::iso_z(reset_ms / 1000)));
        }
        if let Some(seconds) = window_seconds {
            Coerce::put(&mut row, "windowSeconds", json!(seconds));
        }
        row
    }

    /// The plan's quota row: the spec names it; a config of a single row needs no name; a flat config is the row
    /// itself. A config of several unnamed rows names none of them — no total is guessed.
    fn quota_row(quota: &Value, spec: &str) -> Option<Value> {
        if let Some(row) = quota.get(spec).filter(|row| row.is_object()) {
            return Some(row.clone());
        }
        if quota.get("monthly").is_some() || quota.get("five_hour").is_some() {
            return Some(quota.clone());
        }
        let mut rows = quota.as_object().into_iter().flatten().map(|(_, row)| row).filter(|row| row.is_object());
        let first = rows.next().cloned();
        if rows.next().is_some() { None } else { first }
    }

    /// What the subscription names: the plan, its spec, its instance. The payload's keys are read defensively —
    /// the first live reading pins them; a key that is not there names nothing.
    fn plan_facts(subscription: Option<&Value>) -> Map<String, Value> {
        let empty = json!({});
        let row = Self::first_row(subscription.unwrap_or(&empty));
        let word = |keys: &[&str]| -> String {
            keys.iter().map(|key| Coerce::text(row.get(key))).find(|said| !said.is_empty()).unwrap_or_else(String::new)
        };
        let named = [
            ("planType", word(&["planType", "planName", "edition"])),
            ("spec", word(&["specCode", "spec", "commoditySpecCode"])),
            ("instanceId", word(&["instanceId", "instanceCode"])),
        ];
        let mut facts = Map::new();
        for (key, said) in named {
            if !said.is_empty() {
                facts.insert(key.to_string(), json!(said));
            }
        }
        facts
    }

    /// The subscription's row: the payload is the row itself, a list of rows, or a page holding a list.
    fn first_row(said: &Value) -> Value {
        let listed = said.as_array().or_else(|| said.get("list").and_then(Value::as_array));
        if let Some(rows) = listed {
            return rows.iter().find(|row| row.is_object()).cloned().unwrap_or_else(|| json!({}));
        }
        if said.is_object() { said.clone() } else { json!({}) }
    }

    /// How many active add-ons the list names; `None` when the payload holds no countable list — a failed optional
    /// read is not "no add-ons".
    fn addon_count(addons: &Value) -> Option<i64> {
        if let Some(total) = addons.get("total").and_then(Coerce::int) {
            return Some(total);
        }
        let rows = addons.as_array().or_else(|| addons.get("list").and_then(Value::as_array))?;
        Some(rows.len() as i64)
    }

    /// A gateway failure as the board's refusal. The Auth arm is a backstop: `read` answers an expired session itself,
    /// before a failure reaches here — and even so it is a 502, never a 401 that would log the operator off the board.
    fn ask(error: GatewayError) -> AppError {
        match error {
            GatewayError::Auth => AppError::with_status("the cabinet session expired — sign in again", 502),
            GatewayError::Refused(words) => AppError::with_status(format!("{}{words}", CabinetRefusal::CREDITS), 502),
            GatewayError::Silent(words) => AppError::with_status(format!("QwenCloud did not answer: {words}"), 502),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn probe() -> Probe {
        Probe { sec_token: "sec".to_string(), expires_at: 1797004800, email: "owner@icloud.com".to_string() }
    }

    fn usage() -> Value {
        json!({"per1MonthPercentage": 0.29, "per1MonthResetTime": 1797004800000_i64})
    }

    fn quota() -> Value {
        json!({"pro": {"monthly": 200000, "five_hour": 12000}})
    }

    #[test]
    fn the_month_s_credits_are_the_provider_s_own_percent_and_total() {
        let subscription = json!({"specCode": "pro", "instanceId": "sfm_tokenplansolo_public_intl-sg-fmj51id5u6d"});
        let addons = json!({"list": [], "total": 0});
        let said = CabinetCredits::normalize(&usage(), &quota(), Some(&subscription), Some(&addons), &probe(), 1762900000);
        assert_eq!(said["ok"], json!(true));
        assert_eq!(said["spec"], json!("pro"));
        assert_eq!(said["instanceId"], json!("sfm_tokenplansolo_public_intl-sg-fmj51id5u6d"));
        let limits = said["limits"].as_array().unwrap();
        assert_eq!(limits.len(), 1, "no five-hour percentage is no five-hour window");
        let month = &limits[0];
        assert_eq!(month["label"], json!("Monthly credits"));
        assert_eq!(month["remainingPct"], json!(99.71));
        assert_eq!(month["remaining"], json!(199420));
        assert_eq!(month["total"], json!(200000));
        assert_eq!(month["resetsAt"], json!("2026-12-11T16:00:00Z"));
        assert!(month.get("windowSeconds").is_none(), "the month is no rolling window");
        assert_eq!(said["addons"]["count"], json!(0));
        assert_eq!(said["session"]["email"], json!("owner@icloud.com"));
        assert_eq!(said["session"]["expiresAt"], json!(1797004800));
        assert_eq!(said["fetchedAt"], json!(1762900000));
    }

    #[test]
    fn a_five_hour_window_stands_only_when_the_provider_names_it() {
        let usage = json!({"per1MonthPercentage": 0.29, "per1MonthResetTime": 1797004800000_i64, "per5HourPercentage": 40.0, "per5HourResetTime": 1762903600000_i64});
        let said = CabinetCredits::normalize(&usage, &quota(), None, None, &probe(), 1762900000);
        let limits = said["limits"].as_array().unwrap();
        assert_eq!(limits.len(), 2);
        let five = &limits[1];
        assert_eq!(five["label"], json!("5h credits"));
        assert_eq!(five["remainingPct"], json!(60.0));
        assert_eq!(five["remaining"], json!(7200));
        assert_eq!(five["total"], json!(12000));
        assert_eq!(five["windowSeconds"], json!(18000));
        assert_eq!(five["resetsAt"], json!("2025-11-11T23:26:40Z"));
    }

    #[test]
    fn a_percentage_with_no_quota_reads_as_a_percentage_alone() {
        let said = CabinetCredits::normalize(&usage(), &json!({}), None, None, &probe(), 1762900000);
        let month = &said["limits"][0];
        assert_eq!(month["remainingPct"], json!(99.71));
        assert!(month.get("remaining").is_none(), "no total is no absolute figure");
        assert!(month.get("total").is_none());
        assert!(said.get("addons").is_none(), "a read that never happened is not nought add-ons");
        assert!(said.get("spec").is_none());
    }

    #[test]
    fn the_quota_row_is_found_by_spec_or_as_the_only_one() {
        let named = CabinetCredits::quota_row(&quota(), "pro").unwrap();
        assert_eq!(named["monthly"], json!(200000));
        let single = CabinetCredits::quota_row(&json!({"whatever": {"monthly": 5}}), "").unwrap();
        assert_eq!(single["monthly"], json!(5));
        let flat = CabinetCredits::quota_row(&json!({"monthly": 7}), "").unwrap();
        assert_eq!(flat["monthly"], json!(7));
        assert!(CabinetCredits::quota_row(&json!({"a": {"monthly": 1}, "b": {"monthly": 2}}), "").is_none());
        assert!(CabinetCredits::quota_row(&json!({}), "pro").is_none());
    }

    #[test]
    fn the_subscription_row_is_read_in_any_of_its_shapes() {
        let row = json!({"specCode": "pro"});
        assert_eq!(CabinetCredits::first_row(&row), row);
        assert_eq!(CabinetCredits::first_row(&json!([row.clone()])), row);
        assert_eq!(CabinetCredits::first_row(&json!({"list": [row.clone()]})), row);
        assert_eq!(CabinetCredits::first_row(&json!({"list": []})), json!({}));
        let facts = CabinetCredits::plan_facts(Some(&json!({"spec": "pro", "planType": "Solo"})));
        assert_eq!(facts["spec"], json!("pro"));
        assert_eq!(facts["planType"], json!("Solo"));
        assert!(CabinetCredits::plan_facts(None).is_empty());
    }

    #[test]
    fn add_ons_are_counted_only_when_the_payload_names_them() {
        assert_eq!(CabinetCredits::addon_count(&json!({"total": 3})), Some(3));
        assert_eq!(CabinetCredits::addon_count(&json!({"list": [json!({}), json!({})]})), Some(2));
        assert_eq!(CabinetCredits::addon_count(&json!([json!({})])), Some(1));
        assert_eq!(CabinetCredits::addon_count(&json!({})), None);
    }
}
