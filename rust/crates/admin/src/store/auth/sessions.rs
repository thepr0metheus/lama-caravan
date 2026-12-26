//! Who is signed in: a login, its session, and the fleet's token.

use super::device::SignInDevice;
use super::*;

/// An account whose password was just looked at and is right, and what it was looked at by. The accounts may change before its session is written.
pub struct ProvedAccount {
    row: Value,
}

impl ProvedAccount {
    /// Whose account it is, and what its password is told by.
    const PROOF: [&'static str; 4] = ["username", "salt", "hash", "iters"];

    /// The account's name.
    pub fn name(&self) -> String {
        Coerce::text(self.row.get("username"))
    }

    /// The account's id in `doc`; none where it is there no more, or has another password by now.
    fn id_in(&self, doc: &Map<String, Value>) -> Option<i64> {
        let is_it = |row: &&Value| Self::PROOF.iter().all(|field| row.get(*field) == self.row.get(*field));
        AuthStore::rows(doc, "users").find(is_it)?.get("id")?.as_i64()
    }
}

impl std::fmt::Debug for ProvedAccount {
    /// The name alone: what the password is told by goes to no log.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "ProvedAccount({})", self.name())
    }
}

impl AuthStore {
    pub(super) fn fails(&self) -> MutexGuard<'_, HashMap<String, (i64, f64)>> {
        self.login_fails.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn fail_key(ip: &str) -> String {
        if ip.is_empty() { "?".to_string() } else { ip.to_string() }
    }

    fn refused() -> AppError {
        AppError::with_status("invalid username or password", 401)
    }

    /// The account of a name and a password, or a refusal: "too many attempts" is said before a password is looked at.
    pub fn verify_login(&self, username: &str, password: &str, ip: &str, now: f64) -> Result<ProvedAccount, AppError> {
        let key = Self::fail_key(ip);
        // absent-ok: an address that failed nothing is locked until the epoch.
        let locked_until = self.fails().get(&key).map_or(0.0, |held| held.1);
        if now < locked_until {
            return Err(AppError::with_status("too many attempts — try again in a minute", 429));
        }
        let wanted = Coerce::strip(username).to_string();
        let row = self.with(|doc| {
            Ok(Self::rows(doc, "users").find(|row| row.get("username").and_then(Value::as_str) == Some(&wanted)).cloned())
        })?;
        let is_right = match &row {
            Some(row) => {
                // absent-ok: a salt or a hash not kept reads as empty: the password then does not match.
                let word = |key: &str| Self::unhex(row.get(key).and_then(Value::as_str).unwrap_or_default());
                // absent-ok: the rounds are in every row written; one that lacks them matches no password.
                let rounds = row.get("iters").and_then(Value::as_u64).and_then(|rounds| u32::try_from(rounds).ok()).unwrap_or(1);
                Pbkdf2::matches(password.as_bytes(), &word("salt"), rounds, &word("hash"))
            }
            None => {
                // Spend the time a real check would have, for a user who does not exist.
                let _spent = Pbkdf2::derive(password.as_bytes(), b"caravan-timing-pad", Self::ITERATIONS);
                false
            }
        };
        let Some(row) = row.filter(|_| is_right) else {
            let mut fails = self.fails();
            let held = fails.entry(key).or_insert((0, 0.0));
            held.0 += 1;
            if held.0 >= Self::MAX_FAILS {
                *held = (0, now + Self::LOCKOUT_SECONDS);
            }
            return Err(Self::refused());
        };
        self.fails().remove(&key);
        Ok(ProvedAccount { row })
    }

    /// A new session of `account`: its token. A settings import may put other accounts in the place of these after the password was looked at, and the number of
    /// this one is somebody else's then; or the password was changed. So the account is looked up under the lock its session is written under, the lock an import
    /// takes, and one that is not there with that password is refused in the words of a wrong one (#768).
    pub fn open_session(&self, account: &ProvedAccount, ip: &str, ua: &str, now: i64) -> Result<String, AppError> {
        self.put_session(|doc| account.id_in(doc).ok_or_else(Self::refused), ip, ua, now)
    }

    /// A session of user `user_id` with no password asked: how the tests sign in.
    #[cfg(test)]
    pub fn create_session(&self, user_id: i64, ip: &str, ua: &str, now: i64) -> Result<String, AppError> {
        self.put_session(|_| Ok(user_id), ip, ua, now)
    }

    /// A session of the user `whose` finds in the accounts, under their lock: its token, of which only the hash is kept.
    fn put_session(
        &self,
        whose: impl FnOnce(&Map<String, Value>) -> Result<i64, AppError>,
        ip: &str,
        ua: &str,
        now: i64,
    ) -> Result<String, AppError> {
        let token =
            Randomness::token_urlsafe(32).ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))?;
        let hash = Sha256::of(token.as_bytes());
        self.changing(|doc| {
            let user_id = whose(doc)?;
            if let Some(sessions) = Self::rows_mut(doc, "sessions") {
                sessions.retain(|row| row.get("expiresAt").and_then(Value::as_i64).is_some_and(|until| until >= now));
                sessions.push(json!({"tokenHash": hash, "userId": user_id, "createdAt": now, "expiresAt": now + Self::SESSION_TTL, "lastSeen": now, "ip": Coerce::first_letters(ip, 64), "ua": Coerce::first_letters(ua, 160)}));
            }
            Ok(())
        })?;
        Ok(token)
    }

    /// Who a token is; none for a token that is no live session. Its last sight is kept in memory, where the sessions' list reads it: the
    /// file takes it with the accounts' next write, on the controller's way out (`save_seen`), or once it lags a day (`SIGHT_LAG`).
    pub fn validate_session(&self, token: &str, now: f64) -> Result<Option<SessionInfo>, AppError> {
        if token.is_empty() {
            return Ok(None);
        }
        let hash = Sha256::of(token.as_bytes());
        self.with(|doc| {
            let session = Self::rows(doc, "sessions").find(|row| row.get("tokenHash").and_then(Value::as_str) == Some(&hash));
            let Some(session) = session else {
                return Ok(None);
            };
            // absent-ok: a session with no end has ended.
            if session.get("expiresAt").and_then(Value::as_f64).unwrap_or(0.0) < now {
                return Ok(None);
            }
            let user_id = session.get("userId").and_then(Value::as_i64);
            let user = Self::rows(doc, "users").find(|row| row.get("id").and_then(Value::as_i64) == user_id);
            let found = user.map(|user| SessionInfo {
                user: Coerce::text(user.get("username")),
                role: if Coerce::truthy(user.get("role")) { Coerce::text(user.get("role")) } else { "admin".to_string() },
            });
            if found.is_some() {
                self.seen(doc, &hash, now.trunc() as i64);
                self.keep_a_day(doc, &hash, now.trunc() as i64);
            }
            Ok(found)
        })
    }

    /// A session's last sight, in memory: the file is not written for it.
    fn seen(&self, doc: &mut Map<String, Value>, hash: &str, at: i64) {
        let rows = Self::rows_mut(doc, "sessions").into_iter().flatten();
        let Some(session) = rows.into_iter().find(|row| row.get("tokenHash").and_then(Value::as_str) == Some(hash)) else {
            return;
        };
        if session.get("lastSeen").and_then(Value::as_i64) != Some(at) {
            session["lastSeen"] = json!(at);
            self.unsaved_seen.store(true, Ordering::SeqCst);
        }
    }

    /// The sessions' last sights to the file, once the one of `hash` at `at` is a day ahead of it (#768). The day is each session's own: beside a page
    /// that stands open, one used once in six days would else be told old after the power went. A request is not refused for a file that did not take
    /// them: that is said in the log, and tried again a day later or on the way out.
    fn keep_a_day(&self, doc: &Map<String, Value>, hash: &str, at: i64) {
        if self.kept_sights().get(hash).is_some_and(|kept| at - kept < Self::SIGHT_LAG) {
            return;
        }
        if let Err(error) = self.keep(doc) {
            plumbing::Log::line(&format!("auth: the sessions' last sights not saved: {error}"));
        }
    }

    /// The last sight of each session of `doc`, by its token's hash.
    pub(super) fn sights(doc: &Map<String, Value>) -> HashMap<String, i64> {
        let of = |row: &Value| Some((row.get("tokenHash")?.as_str()?.to_string(), row.get("lastSeen")?.as_i64()?));
        Self::rows(doc, "sessions").filter_map(of).collect()
    }

    pub(super) fn kept_sights(&self) -> MutexGuard<'_, HashMap<String, i64>> {
        self.kept_sights.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sessions' last sights to the file, when one came since the file was last written; whether it wrote. What the controller does on
    /// its way out (crate::leaving).
    pub fn save_seen(&self) -> Result<bool, AppError> {
        if !self.unsaved_seen.load(Ordering::SeqCst) {
            return Ok(false);
        }
        self.changing(|_| Ok(()))?;
        Ok(true)
    }

    /// Ends the session of a token.
    pub fn delete_session(&self, token: &str) -> Result<(), AppError> {
        if token.is_empty() {
            return Ok(());
        }
        let hash = Sha256::of(token.as_bytes());
        self.changing(|doc| {
            if let Some(sessions) = Self::rows_mut(doc, "sessions") {
                sessions.retain(|row| row.get("tokenHash").and_then(Value::as_str) != Some(&hash));
            }
            Ok(())
        })
    }

    /// The id the lists call a session by: the beginning of its token's hash.
    fn listed_id(row: &Value) -> String {
        Coerce::first_letters(&Coerce::text(row.get("tokenHash")), Self::SESSION_ID_LENGTH).to_string()
    }

    /// Whether nobody came by this session for a week (`OLD_AFTER`). One whose last sight is not said is not known to be old.
    fn is_old(row: &Value, now: i64) -> bool {
        row.get("lastSeen").and_then(Value::as_i64).is_some_and(|seen| now - seen >= Self::OLD_AFTER)
    }

    /// The live sessions, last seen first, under the id the panel lists a session by. Each says whether it is the one of the token `current`, what made
    /// it (`SignInDevice`), and whether it is old (`is_old`): the page draws these, and closes by the last (`revoke_old_sessions`).
    pub fn list_sessions(&self, current: &str, now: i64) -> Result<Vec<Value>, AppError> {
        let own = Self::hash_of(current);
        self.with(|doc| {
            let mut live: Vec<&Value> = Self::rows(doc, "sessions").filter(|row| row.get("expiresAt").and_then(Value::as_i64).is_some_and(|until| until >= now)).collect();
            // absent-ok: a session nobody saw stands last.
            live.sort_by_key(|row| std::cmp::Reverse(Coerce::i64_or_zero(row.get("lastSeen"))));
            let name_of = |user_id: Option<i64>| Self::rows(doc, "users").find(|row| row.get("id").and_then(Value::as_i64) == user_id).map(|row| row.get("username").cloned());
            Ok(live
                .into_iter()
                .filter_map(|row| {
                    let name = name_of(row.get("userId").and_then(Value::as_i64))?;
                    let line = Coerce::text(row.get("ua"));
                    let mine = own.is_some() && row.get("tokenHash").and_then(Value::as_str) == own.as_deref();
                    Some(json!({"id": Self::listed_id(row), "username": name, "createdAt": row.get("createdAt"), "lastSeen": row.get("lastSeen"), "ip": Coerce::text(row.get("ip")), "ua": Coerce::first_letters(&line, 60), "device": SignInDevice::of(&line), "current": mine, "old": Self::is_old(row, now)}))
                })
                .collect())
        })
    }

    /// The hash a token is kept by; none for no token.
    fn hash_of(token: &str) -> Option<String> {
        (!token.is_empty()).then(|| Sha256::of(token.as_bytes()))
    }

    /// Ends the sessions of `named`, the ids a page showed as old, that are old still (#768): how many went, and the ids of those that stay, because
    /// somebody came by them since the page looked. An id that names no session any more is neither.
    pub fn revoke_old_sessions(&self, named: &[String], now: i64) -> Result<(usize, Vec<String>), AppError> {
        self.changing(|doc| {
            let Some(sessions) = Self::rows_mut(doc, "sessions") else {
                return Ok((0, Vec::new()));
            };
            let before = sessions.len();
            sessions.retain(|row| !(Self::is_old(row, now) && named.contains(&Self::listed_id(row))));
            let stay: Vec<String> = sessions.iter().map(Self::listed_id).collect();
            Ok((before - sessions.len(), named.iter().filter(|id| stay.contains(id)).cloned().collect()))
        })
    }

    /// Kills every session except the caller's own; how many went.
    pub fn revoke_other_sessions(&self, current: &str) -> Result<usize, AppError> {
        let keep = if current.is_empty() { String::new() } else { Sha256::of(current.as_bytes()) };
        self.changing(|doc| {
            let Some(sessions) = Self::rows_mut(doc, "sessions") else {
                return Ok(0);
            };
            let before = sessions.len();
            sessions.retain(|row| row.get("tokenHash").and_then(Value::as_str) == Some(&keep));
            Ok(before - sessions.len())
        })
    }

    /// Ends the one session listed under this id.
    pub fn revoke_session(&self, short_id: &str) -> Result<(), AppError> {
        let short_id = Coerce::strip(short_id);
        if short_id.is_empty() {
            return Err(AppError::new("session id is required"));
        }
        self.changing(|doc| {
            let sessions = Self::rows_mut(doc, "sessions").ok_or_else(|| AppError::with_status("session not found", 404))?;
            let at = sessions.iter().position(|row| Self::listed_id(row) == short_id);
            let Some(at) = at else {
                return Err(AppError::with_status("session not found", 404));
            };
            sessions.remove(at);
            Ok(())
        })
    }

    /// The fleet token; "" when none is set.
    pub fn fleet_token(&self) -> Result<String, AppError> {
        self.with(|doc| {
            Ok(doc
                .get("meta")
                .and_then(|meta| meta.get("fleet_token"))
                .and_then(Value::as_str)
                .map_or_else(String::new, str::to_string))
        })
    }

    pub(super) fn new_fleet_token() -> Result<String, AppError> {
        Randomness::token_urlsafe(24)
            .map(|word| format!("caravan-{word}"))
            .ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))
    }

    pub(super) fn put_fleet_token(&self, token: &str) -> Result<(), AppError> {
        self.changing(|doc| {
            let meta = doc.entry("meta".to_string()).or_insert_with(|| json!({}));
            meta["fleet_token"] = json!(token);
            Ok(())
        })
    }

    /// The fleet token, made when there is none.
    pub fn fleet_token_ensure(&self) -> Result<String, AppError> {
        let token = self.fleet_token()?;
        if !token.is_empty() {
            return Ok(token);
        }
        let token = Self::new_fleet_token()?;
        self.put_fleet_token(&token)?;
        Ok(token)
    }

    /// A new fleet token in place of the old.
    pub fn fleet_token_regenerate(&self) -> Result<String, AppError> {
        let token = Self::new_fleet_token()?;
        self.put_fleet_token(&token)?;
        Ok(token)
    }

    /// Whether `candidate` is the fleet token. No token set matches nothing.
    pub fn fleet_token_verify(&self, candidate: &str) -> Result<bool, AppError> {
        let token = self.fleet_token()?;
        Ok(!token.is_empty() && Randomness::same(candidate.as_bytes(), token.as_bytes()))
    }
}
