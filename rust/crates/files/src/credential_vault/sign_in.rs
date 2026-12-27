//! An account's sign-in, as the credential document keeps it.

use super::AuthField;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::fmt;

/// The tokens of an account, when they end, and whatever else was said when a person signed in. One with no token opens nothing.
#[derive(Clone, Default)]
pub(super) struct SignIn(Map<String, Value>);

/// What it holds is in no line of a log.
impl fmt::Debug for SignIn {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("SignIn")
    }
}

impl SignIn {
    /// A token this near its end is renewed before it goes.
    pub(super) const RENEW_WITHIN: i64 = 60;
    /// For how long a new one is taken to be good when its provider does not say. Nothing renews a sign-in the provider refuses (401) before its end, so it has
    /// to have one; that of the one before is over, and by it every request asked for another (issue #787).
    const UNSAID_LASTS: i64 = 3_600;

    /// The sign-in in an account's entry of the document. An account with none, or one that is not there, has nothing to go by and nothing to renew.
    pub(super) fn of(entry: Option<&Value>) -> Self {
        // absent-ok: the empty sign-in says it itself: it opens nothing.
        Self(entry.and_then(|entry| entry.get("oauth")?.as_object()).cloned().unwrap_or_default())
    }

    fn access(&self) -> String {
        Coerce::text(self.0.get("accessToken"))
    }

    /// The field a request goes with; none for one with no token.
    pub(super) fn field(&self) -> Option<AuthField> {
        let token = self.access();
        (!token.is_empty()).then(|| ("Authorization".to_string(), format!("Bearer {token}")))
    }

    /// What a new one is asked for with. The provider spends it when it gives one.
    pub(super) fn refresh(&self) -> String {
        Coerce::text(self.0.get("refreshToken"))
    }

    /// As the document keeps it.
    pub(super) fn into_fields(self) -> Map<String, Value> {
        self.0
    }

    /// When it ends; none for one that names no end, which does not.
    fn ends(&self) -> Option<i64> {
        Coerce::int_or_zero(self.0.get("expiresAt")).filter(|ends| *ends != 0)
    }

    /// Whether it is about to end at `now`, or has ended. One with no token has nothing to end.
    pub(super) fn is_due(&self, now: i64) -> bool {
        !self.access().is_empty() && self.ends().is_some_and(|ends| ends - now < Self::RENEW_WITHIN)
    }

    /// Whether it is good for more than `seconds` after `now`.
    pub(super) fn lasts(&self, now: i64, seconds: i64) -> bool {
        !self.access().is_empty() && self.ends().is_none_or(|ends| ends - now > seconds)
    }

    /// Whether the two are one sign-in. Both tokens are asked: a provider may give a new one of them and leave the other as it was.
    pub(super) fn is(&self, other: &Self) -> bool {
        (self.access(), self.refresh()) == (other.access(), other.refresh())
    }

    /// The sign-in that follows this one by its provider's answer to a renewal: what the answer does not say stays, but for the end. None for an answer with no
    /// token in it.
    pub(super) fn followed_by(&self, tokens: &Value, now: i64) -> Option<Self> {
        let said = |name: &str| Some(Coerce::text(tokens.get(name))).filter(|word| !word.is_empty());
        let access = said("access_token")?;
        let mut fields = self.0.clone();
        fields.insert("accessToken".to_string(), json!(access));
        fields.insert("refreshToken".to_string(), json!(said("refresh_token").unwrap_or_else(|| self.refresh())));
        fields.insert("obtainedAt".to_string(), json!(now));
        // absent-ok: a time that is over already, or is no number, says as little as none.
        let lasts = tokens.get("expires_in").and_then(Coerce::int).filter(|lasts| *lasts > 0).unwrap_or(Self::UNSAID_LASTS);
        fields.insert("expiresAt".to_string(), json!(now.saturating_add(lasts)));
        Some(Self(fields))
    }
}
