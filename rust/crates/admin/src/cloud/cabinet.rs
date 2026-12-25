//! The QwenCloud cabinet: the owner's browser session, kept for the plan's own pages. The personal APIs read only with
//! the browser's cookies — a device token cannot see them — so the board takes the cookies once: a pairing code the
//! bridge extension claims, or a paste. The credits are then read with them (cabinet/credits.rs); the night discounts
//! need no session at all (cabinet/night.rs), so they outlive an expired sign-in.

use super::call::Upstream;
use super::data::CloudData;
use super::oauth::EndedBook;
use crate::app::App;
use net::Randomness;
use plumbing::http_client::HttpError;
use rules::{AppError, Coerce, PythonJson};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

mod credits;
mod night;
pub use credits::CabinetCredits;
pub use night::NightDiscounts;

/// Where the cabinet's gateway stands, and where a session says who it belongs to.
const GATEWAY_URL: &str =
    "https://ap-southeast-1-cs-data.qwencloud.com/data/api.json?product=sfm_bailian&action=IntlBroadScopeAspnGateway";
const INFO_URL: &str = "https://home.qwencloud.com/tool/user/info.json";
/// The cookie that is the session: without it the rest are no sign-in.
const TICKET: &str = "login_aliyunid_ticket";

/// The cabinet pairings of this controller: a code the board shows, claimed once by the browser bridge.
#[derive(Default)]
pub struct PairingMemory {
    held: Mutex<PairingBook>,
}

#[derive(Default)]
struct PairingBook {
    pending: BTreeMap<String, PendingPair>,
    ended: EndedBook,
}

struct PendingPair {
    account_id: String,
    created: f64,
}

/// What a probe of the session cookies found.
struct Probe {
    sec_token: String,
    expires_at: i64,
    email: String,
}

/// Why a probe found no session. The state is named so each caller answers it its own way: the paste refuses with words,
/// the credits ask for a sign-in — and neither is a 401, which would throw the operator off the board.
#[derive(Debug)]
enum ProbeError {
    /// The cookies are no signed-in session; the words say what to do.
    NotSignedIn(&'static str),
    /// The provider failed; the refusal already shaped for the board.
    Upstream(AppError),
}

/// The cabinet of this controller.
pub struct Cabinet<'app> {
    app: &'app App,
}

impl<'app> Cabinet<'app> {
    /// How long a pairing code waits to be claimed.
    const PAIR_TTL: f64 = 10.0 * 60.0;

    /// The cabinet of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The account a cabinet session is for: it must exist, have a cabinet, and be no test alias.
    fn account(&self, account_id: &str) -> Result<Value, AppError> {
        let account = CloudData::of(self.app).account(account_id).ok_or_else(|| AppError::with_status("unknown account", 404))?;
        if Coerce::truthy(account.get("testAliasOf")) {
            return Err(AppError::new("a test alias uses its original account's cabinet"));
        }
        if self.app.presets.cabinet_preset(&Coerce::text(account.get("type"))).is_none() {
            return Err(AppError::new("this account's provider has no cabinet"));
        }
        Ok(account)
    }

    /// The session taken from a paste: the Cookie header itself, or the whole "Copy as cURL" of a cabinet request.
    pub fn take_session(&self, account_id: &str, cookie_text: &str, source: &str) -> Result<Value, AppError> {
        let account = self.account(account_id)?;
        let cabinet = self.session_of(cookie_text, source)?;
        let id = Coerce::text(account.get("id"));
        CloudData::of(self.app)
            .vault()
            .take_cabinet(&id, Coerce::fields(&cabinet))
            .map_err(|error| AppError::with_status(error.to_string(), 500))?;
        Ok(json!({"ok": true, "email": cabinet.get("email"), "sessionExpiresAt": cabinet.get("sessionExpiresAt")}))
    }

    /// The session removed; the account and its API key stay.
    pub fn sign_out(&self, account_id: &str) -> Result<Value, AppError> {
        let account = self.account(account_id)?;
        CloudData::of(self.app)
            .vault()
            .drop_cabinet(&Coerce::text(account.get("id")))
            .map_err(|error| AppError::with_status(error.to_string(), 500))?;
        Ok(json!({"ok": true}))
    }

    /// A session proved against the provider and shaped for the vault: the cookies, who they belong to, when they end.
    fn session_of(&self, cookie_text: &str, source: &str) -> Result<Value, AppError> {
        let cookie = Self::cookie_header(cookie_text)?;
        let probe = self.probe(&cookie).map_err(|error| match error {
            ProbeError::NotSignedIn(words) => AppError::with_status(words, 502),
            ProbeError::Upstream(error) => error,
        })?;
        Ok(json!({
            "cookie": cookie,
            "email": probe.email,
            "obtainedAt": self.app.now_whole(),
            "sessionExpiresAt": probe.expires_at,
            "source": source,
        }))
    }

    /// What the provider says of a cookie: the gateway's sec_token, the session's end, the login's name. A cookie that is
    /// no signed-in session is `NotSignedIn`, for the caller to answer in its own words.
    fn probe(&self, cookie: &str) -> Result<Probe, ProbeError> {
        let fields = vec![("Cookie".to_string(), cookie.to_string()), ("Accept".to_string(), "application/json".to_string())];
        let raw =
            Upstream::of(self.app).json("GET", INFO_URL, &fields, &[], Duration::from_secs(12)).map_err(|error| match error {
                HttpError::Status(code, _) => {
                    ProbeError::Upstream(AppError::with_status(format!("QwenCloud answered HTTP {code}"), 502))
                }
                other => ProbeError::Upstream(AppError::with_status(format!("QwenCloud did not answer: {other}"), 502)),
            })?;
        let data = raw.get("data").filter(|said| said.is_object()).cloned().unwrap_or_else(|| raw.clone());
        if Coerce::text(raw.get("code")) == "ConsoleNeedLogin" || Coerce::text(data.get("code")) == "ConsoleNeedLogin" {
            return Err(ProbeError::NotSignedIn("the cookies are not a signed-in session — sign in to QwenCloud first"));
        }
        let sec_token = Coerce::text(data.get("secToken"));
        if sec_token.is_empty() {
            return Err(ProbeError::NotSignedIn("QwenCloud named no session token — sign in again"));
        }
        let expires_at = Coerce::whole(data.get("sessionExpireTimeStamp")) / 1000;
        let email = {
            let said = Coerce::text(data.get("email"));
            if said.is_empty() { Self::cookie_value(cookie, "login_aliyunid") } else { said }
        };
        Ok(Probe { sec_token, expires_at, email })
    }

    /// The Cookie header out of what the operator pasted: the header itself, or a "Copy as cURL" command holding it.
    fn cookie_header(text: &str) -> Result<String, AppError> {
        let text = text.trim();
        let said = if text.starts_with("curl ") || text.contains(" -H ") || text.contains("--header") {
            Self::curl_cookie(text)
        } else {
            text.to_string()
        };
        let cookie = said.replace(['\r', '\n'], " ").trim().to_string();
        if Self::cookie_value(&cookie, TICKET).is_empty() {
            return Err(AppError::new("no QwenCloud login ticket in these cookies — sign in first, then copy again"));
        }
        Ok(cookie)
    }

    /// The Cookie header of a cURL command: `-H 'Cookie: …'`, `--header "Cookie: …"`, or `-b '…'`.
    fn curl_cookie(text: &str) -> String {
        let patterns = [
            r#"(?i)(?:-H|--header)\s+'Cookie:\s*([^']*)'"#,
            r#"(?i)(?:-H|--header)\s+"Cookie:\s*([^"]*)""#,
            r#"(?i)(?:-b|--cookie)\s+'([^']*)'"#,
            r#"(?i)(?:-b|--cookie)\s+"([^"]*)""#,
        ];
        for pattern in patterns {
            // absent-ok: the patterns are this function's own constants, and one that cannot compile names no cookie.
            let Ok(regex) = regex::Regex::new(pattern) else {
                continue;
            };
            if let Some(found) = regex.captures(text).and_then(|caps| caps.get(1)) {
                return found.as_str().to_string();
            }
        }
        String::new()
    }

    /// One cookie's value out of a Cookie header; "" when it is not there.
    fn cookie_value(cookie: &str, name: &str) -> String {
        for pair in cookie.split(';') {
            if let Some((key, value)) = pair.trim().split_once('=')
                && key.trim() == name
            {
                return value.trim().to_string();
            }
        }
        String::new()
    }

    /// A pairing code started for an account: what the bridge extension claims once with the session cookies. A newer
    /// code takes the account's older one's place.
    pub fn pair_start(&self, account_id: &str) -> Result<Value, AppError> {
        let account = self.account(account_id)?;
        let id = Coerce::text(account.get("id"));
        let code = Randomness::token_urlsafe(9).ok_or_else(|| AppError::with_status("no randomness for a pairing code", 503))?;
        let now = self.app.now();
        let mut book = self.app.cabinet_pairings.held.lock().unwrap_or_else(PoisonError::into_inner);
        book.pending.retain(|_, pair| now - pair.created < Self::PAIR_TTL && pair.account_id != id);
        book.pending.insert(code.clone(), PendingPair { account_id: id, created: now });
        Ok(json!({"ok": true, "state": code, "expiresAt": (now + Self::PAIR_TTL) as i64}))
    }

    /// Where a pairing stands.
    pub fn pair_status(&self, state: &str) -> Value {
        let now = self.app.now();
        let book = self.app.cabinet_pairings.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pair) = book.pending.get(state).filter(|pair| now - pair.created < Self::PAIR_TTL) {
            return json!({"state": "pending", "expiresAt": (pair.created + Self::PAIR_TTL) as i64});
        }
        book.ended.ended_result(state, now).unwrap_or_else(|| json!({"state": "unknown"}))
    }

    /// The bridge extension's call: a pairing code claimed once, or a paired token refreshing the session after a re-login.
    pub fn bridge(&self, body: &Value) -> Result<Value, AppError> {
        let cookie_text = Coerce::stripped(body.get("cookie"));
        if cookie_text.is_empty() {
            return Err(AppError::new("cookie required"));
        }
        let code = Coerce::stripped(body.get("code"));
        if !code.is_empty() {
            return self.claim(&code, &cookie_text);
        }
        let token = Coerce::stripped(body.get("bridgeToken"));
        if !token.is_empty() {
            return self.refresh(&token, &cookie_text);
        }
        Err(AppError::new("code or bridgeToken required"))
    }

    /// A pairing code claimed: the session kept, a bridge token minted for the refreshes that follow. A failed claim
    /// leaves the code pending: the owner fixes the cookies and tries again with the same code.
    fn claim(&self, code: &str, cookie_text: &str) -> Result<Value, AppError> {
        let account_id = {
            let book = self.app.cabinet_pairings.held.lock().unwrap_or_else(PoisonError::into_inner);
            let now = self.app.now();
            book.pending.get(code).filter(|pair| now - pair.created < Self::PAIR_TTL).map(|pair| pair.account_id.clone())
        };
        let Some(account_id) = account_id else {
            return Err(AppError::with_status("pairing code unknown or expired — start a new one on the board", 404));
        };
        self.account(&account_id)?;
        let mut cabinet = Coerce::fields(&self.session_of(cookie_text, "bridge")?);
        let bridge_token =
            Randomness::token_urlsafe(32).ok_or_else(|| AppError::with_status("no randomness for a bridge token", 503))?;
        cabinet.insert("bridgeToken".to_string(), json!(bridge_token));
        CloudData::of(self.app)
            .vault()
            .take_cabinet(&account_id, cabinet.clone())
            .map_err(|error| AppError::with_status(error.to_string(), 500))?;
        let email = cabinet.get("email").cloned().unwrap_or(Value::Null);
        let mut book = self.app.cabinet_pairings.held.lock().unwrap_or_else(PoisonError::into_inner);
        book.pending.remove(code);
        book.ended.note_ended(code.to_string(), json!({"state": "done", "email": email, "account": account_id}), self.app.now());
        Ok(json!({"ok": true, "email": email, "account": account_id, "bridgeToken": bridge_token}))
    }

    /// A paired token's refresh: the account it belongs to, its cookies replaced, the token kept.
    fn refresh(&self, token: &str, cookie_text: &str) -> Result<Value, AppError> {
        let secrets = CloudData::of(self.app).secrets();
        let found = secrets
            .as_object()
            .into_iter()
            .flatten()
            .find(|(_, entry)| Coerce::text(entry.get("cabinet").and_then(|cabinet| cabinet.get("bridgeToken"))) == token);
        let Some((account_id, _)) = found else {
            return Err(AppError::with_status("unknown bridge token — pair again from the board", 403));
        };
        let account_id = account_id.clone();
        self.account(&account_id)?;
        let mut cabinet = Coerce::fields(&self.session_of(cookie_text, "bridge")?);
        cabinet.insert("bridgeToken".to_string(), json!(token));
        CloudData::of(self.app)
            .vault()
            .take_cabinet(&account_id, cabinet.clone())
            .map_err(|error| AppError::with_status(error.to_string(), 500))?;
        Ok(json!({"ok": true, "email": cabinet.get("email"), "account": account_id}))
    }
}

/// The cabinet's web gateway: one form, one envelope, every personal API behind it.
struct Gateway<'app> {
    app: &'app App,
}

/// What a gateway call failed with: an expired session is the owner's to renew, never the breaker's to count.
#[derive(Debug)]
enum GatewayError {
    /// The cookies are no longer a session.
    Auth,
    /// The provider answered a refusal.
    Refused(String),
    /// No answer came.
    Silent(String),
}

impl<'app> Gateway<'app> {
    /// The cornerstone block every call carries: which console it stands in.
    fn cornerstone() -> Value {
        json!({"domain": "home.qwencloud.com", "consoleSite": "QWENCLOUD", "console": "ONE_CONSOLE", "xsp_lang": "en-US", "protocol": "V2", "productCode": "p_efm"})
    }

    /// One API called through the gateway; `cookie` empty for the public listings.
    fn call(&self, cookie: &str, sec_token: &str, api: &str, data: Value) -> Result<Value, GatewayError> {
        let params = json!({"Api": api, "Data": data, "V": "1.0"});
        let form = Upstream::form(&[
            ("product", "sfm_bailian"),
            ("action", "IntlBroadScopeAspnGateway"),
            ("sec_token", sec_token),
            ("region", "ap-southeast-1"),
            ("language", "en-US"),
            ("params", &PythonJson::spaced(&params)),
        ]);
        let mut fields = vec![
            ("Content-Type".to_string(), "application/x-www-form-urlencoded".to_string()),
            ("Accept".to_string(), "application/json".to_string()),
        ];
        if !cookie.is_empty() {
            fields.push(("Cookie".to_string(), cookie.to_string()));
        }
        let raw = Upstream::of(self.app).json("POST", GATEWAY_URL, &fields, form.as_bytes(), Duration::from_secs(15)).map_err(
            |error| match error {
                HttpError::Status(code, _) => GatewayError::Refused(format!("HTTP {code}")),
                other => GatewayError::Silent(other.to_string()),
            },
        )?;
        Self::payload(&raw)
    }

    /// The payload inside the gateway's envelope: DataV2's ret says SUCCESS, or a direct answer codes it.
    fn payload(raw: &Value) -> Result<Value, GatewayError> {
        let data = raw.get("data").filter(|said| said.is_object()).cloned().unwrap_or_else(|| json!({}));
        if Self::login_refusal(raw, &data) {
            return Err(GatewayError::Auth);
        }
        if let Some(dv2) = data.get("DataV2").filter(|said| said.is_object()) {
            let ret = dv2
                .get("ret")
                .and_then(Value::as_array)
                .and_then(|rows| rows.first())
                .map(|said| Coerce::str_of(Some(said)))
                .unwrap_or_default(); // absent-ok: a DataV2 with no ret says nothing of success.
            if ret.starts_with("SUCCESS") {
                let inner = dv2.get("data").filter(|said| said.is_object()).cloned().unwrap_or_else(|| json!({}));
                return Ok(inner.get("data").cloned().unwrap_or(inner));
            }
            let upper = ret.to_uppercase();
            if upper.contains("SESSION") || upper.contains("LOGIN") {
                return Err(GatewayError::Auth);
            }
            return Err(GatewayError::Refused(ret.chars().take(120).collect()));
        }
        if Coerce::text(data.get("code")) == "SUCCESS" {
            return Ok(data.get("data").cloned().unwrap_or(Value::Null));
        }
        let code = Coerce::text(data.get("errorCode"));
        let words = if code.is_empty() { Coerce::text(data.get("code")) } else { code };
        Err(GatewayError::Refused(words.chars().take(120).collect()))
    }

    /// Whether the envelope says the session is gone, in any of the shapes it says it.
    fn login_refusal(raw: &Value, data: &Value) -> bool {
        if Coerce::text(raw.get("code")) == "ConsoleNeedLogin" || Coerce::text(data.get("code")) == "ConsoleNeedLogin" {
            return true;
        }
        let error = Coerce::text(data.get("errorCode"));
        error.contains("NotLogined")
            || error.contains("NeedLogin")
            || (data.get("success") == Some(&json!(false)) && (error.contains("Login") || error.contains("Session")))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cookie_header_is_taken_from_a_paste_or_a_curl() {
        let raw = "login_aliyunid_ticket=TICKET; login_aliyunid_pk=123";
        assert_eq!(Cabinet::cookie_header(raw).unwrap(), raw);
        let curl = format!("curl 'https://home.qwencloud.com/x' -H 'accept: application/json' -H 'Cookie: {raw}' --compressed");
        assert_eq!(Cabinet::cookie_header(&curl).unwrap(), raw);
        let curl_double = format!("curl \"https://x\" --header \"Cookie: {raw}\"");
        assert_eq!(Cabinet::cookie_header(&curl_double).unwrap(), raw);
        let curl_b = format!("curl 'https://x' -b '{raw}'");
        assert_eq!(Cabinet::cookie_header(&curl_b).unwrap(), raw);
        assert!(Cabinet::cookie_header("other=1").is_err(), "no ticket is no session");
        assert!(Cabinet::cookie_header("curl 'https://x' -H 'accept: json'").is_err());
    }

    #[test]
    fn one_cookie_s_value_is_read_by_name() {
        let cookie = "a=1; login_aliyunid_ticket=TICKET; b=2";
        assert_eq!(Cabinet::cookie_value(cookie, "login_aliyunid_ticket"), "TICKET");
        assert_eq!(Cabinet::cookie_value(cookie, "b"), "2");
        assert_eq!(Cabinet::cookie_value(cookie, "c"), "");
    }

    #[test]
    fn the_envelope_gives_its_payload_in_both_shapes() {
        let dv2 = json!({"code": "200", "data": {"DataV2": {"ret": ["SUCCESS::ok"], "data": {"data": {"list": [1]}}}}});
        assert_eq!(Gateway::payload(&dv2).unwrap(), json!({"list": [1]}));
        let direct = json!({"code": "200", "data": {"code": "SUCCESS", "data": {"pro": {"monthly": 200000}}}});
        assert_eq!(Gateway::payload(&direct).unwrap(), json!({"pro": {"monthly": 200000}}));
        let inner_only = json!({"data": {"DataV2": {"ret": ["SUCCESS::ok"], "data": {"quota": 1}}}});
        assert_eq!(Gateway::payload(&inner_only).unwrap(), json!({"quota": 1}));
    }

    #[test]
    fn a_gone_session_is_auth_and_never_a_breaker_refusal() {
        for raw in [
            json!({"code": "ConsoleNeedLogin"}),
            json!({"data": {"success": false, "errorCode": "BailianGateway.Login.NotLogined"}}),
            json!({"data": {"DataV2": {"ret": ["FAIL_SYS_SESSION_EXPIRED"]}}}),
        ] {
            assert!(matches!(Gateway::payload(&raw), Err(GatewayError::Auth)), "{raw}");
        }
        let refused = json!({"data": {"DataV2": {"ret": ["FAIL_BIZ_QUOTA::no quota"]}}});
        assert!(matches!(Gateway::payload(&refused), Err(GatewayError::Refused(_))));
    }
}
