//! Agent credentials, scoped rights and their journal. A management action publishes
//! the change and its journal entry together. Request events are kept in batches, each kind under its own ceiling.

use files::AtomicFile;
use net::{Randomness, Sha256};
use rules::{AppError, Coerce, PythonJson};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

mod audit_query;
mod call;
mod retired_grants;
mod rights;
pub use audit_query::AuditQuery;
pub use call::AgentCall;
pub use rights::AgentRequest;

/// The account a valid bearer token identifies.
pub struct AgentIdentity {
    /// The controller's ID of the account.
    pub id: String,
    /// The administrator's name for it.
    pub name: String,
    /// The currently assigned rights, as seen by the agent when it signs in.
    pub grants: Vec<Value>,
    proof: String,
}

/// The events an agent's request leaves, each kind with a retention of its own. Permission checks (#358) and refusals (#350) each
/// evict only older events of their own kind. The engine looks of before #715 (`look`, #462) stay in the journal as history.
/// Management events (account, token and grant changes) have no ceiling. A check evicted by newer checks leaves no trace: its ID
/// then finds nothing, as the agent access documentation says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RequestEvent {
    /// A permission check, `POST /api/agent/access-check`.
    Check,
    /// An operation's outcome under its ID, accepted or not.
    Operation,
    /// A request refused before any operation was opened.
    Refusal,
}

impl RequestEvent {
    /// The journal's `kind` of the event.
    fn name(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Operation => "operation",
            Self::Refusal => "refusal",
        }
    }

    /// How many of the latest events of this kind the journal keeps.
    fn kept(self) -> usize {
        match self {
            Self::Check | Self::Operation | Self::Refusal => 512,
        }
    }
}

/// The accounts and events in one private document.
#[derive(Clone, Default)]
struct AgentDocument {
    accounts: Vec<Value>,
    audit: Vec<Value>,
    pending_since: Option<i64>,
}

impl AgentDocument {
    /// The same refusal again within this many seconds of the event's first is one more of its `repeats`, not a new event.
    const REPEAT_SECONDS: i64 = 60;
    fn read(path: &Path) -> Option<Self> {
        let raw = match std::fs::read(path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == ErrorKind::NotFound => return Some(Self::default()),
            Err(_) => return None,
        };
        let doc: Value = serde_json::from_slice(&raw).ok()?;
        let mut accounts = doc.get("accounts")?.as_array()?.clone();
        let migration = retired_grants::RetiredGrants::take(&mut accounts);
        let audit = doc.get("audit")?.as_array()?.clone();
        let mut ids = HashSet::new();
        let readable = accounts.iter().all(|row| {
            row["id"].as_str().is_some_and(|id| !id.is_empty() && ids.insert(id))
                && row["name"].as_str().is_some_and(|name| !name.is_empty())
                && row["createdAt"].is_i64()
                && row["revision"].as_u64().is_some_and(|revision| revision > 0)
                && row.get("grants").is_none_or(|grants| AgentRequest::grants(grants).is_ok())
                && row.get("credential").is_none_or(|credential| {
                    credential["expiresAt"].is_i64()
                        && credential["hash"]
                            .as_str()
                            .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
                })
        });
        if !readable || !audit.iter().all(Value::is_object) {
            return None;
        }
        let document = Self { accounts, audit, pending_since: None };
        migration.keep(path, &raw, &document)?;
        Some(document)
    }

    fn changing_account(&mut self, id: &str, revision: u64) -> Result<&mut Value, AppError> {
        let account = self
            .accounts
            .iter_mut()
            .find(|row| row["id"] == id)
            .ok_or_else(|| AppError::with_status("agent account not found", 404))?;
        if account["revision"] != revision {
            return Err(AppError::with_status("agent account changed: read the current revision", 409));
        }
        let next = revision.checked_add(1).ok_or_else(|| AppError::with_status("agent account revision is exhausted", 503))?;
        account["revision"] = json!(next);
        Ok(account)
    }

    fn record(&mut self, mut entry: Value) -> Result<String, AppError> {
        let operation_id = AgentAccess::random(16)?;
        Coerce::put(&mut entry, "operationId", json!(operation_id));
        self.audit.push(entry);
        Ok(operation_id)
    }

    fn management(&mut self, actor: &str, action: &str, id: &str, at: i64, target: Value) -> Result<String, AppError> {
        self.record(json!({
            "actor": actor, "actorKind": "admin", "action": action, "agentId": id, "at": at, "result": "ok", "target": target
        }))
    }

    fn batched(&mut self, kind: RequestEvent, entry: Value, at: i64) {
        self.audit.push(entry);
        self.trimmed(kind);
        self.pending_since.get_or_insert(at);
    }

    /// Past its kind's ceiling, the oldest event of that kind goes, and nothing else (issue #358).
    fn trimmed(&mut self, kind: RequestEvent) {
        let mine = |event: &Value| event["kind"] == kind.name();
        if self.audit.iter().filter(|event| mine(event)).count() > kind.kept()
            && let Some(oldest) = self.audit.iter().position(mine)
        {
            self.audit.remove(oldest);
        }
    }

    /// A request refused before any operation was opened (issue #350). The same agent, action, target and code within a minute of the
    /// event's first are one event that counts them in `repeats`; past the refusals' ceiling, the oldest refusal goes, and nothing else.
    fn refused(&mut self, entry: Value, at: i64) {
        let same = |event: &Value| {
            event["kind"] == RequestEvent::Refusal.name()
                && ["agentId", "action", "target", "code"].iter().all(|field| event.get(field) == entry.get(field))
                && event["at"].as_i64().is_some_and(|first| at.saturating_sub(first) < Self::REPEAT_SECONDS)
        };
        if let Some(event) = self.audit.iter_mut().rev().find(|event| same(event)) {
            let repeats = event["repeats"].as_u64().unwrap_or(1).saturating_add(1); // absent-ok: every refusal event is written with its count
            event["repeats"] = json!(repeats);
        } else {
            let mut entry = entry;
            Coerce::put(&mut entry, "repeats", json!(1));
            self.audit.push(entry);
            self.trimmed(RequestEvent::Refusal);
        }
        self.pending_since.get_or_insert(at);
    }

    fn text(&self) -> String {
        PythonJson::indented_letters(&json!({"accounts": self.accounts, "audit": self.audit}))
    }
}

/// Agent accounts, separate from browser sessions, fleet credentials and settings exports.
pub struct AgentAccess {
    path: PathBuf,
    doc: Mutex<Option<AgentDocument>>,
}

impl AgentAccess {
    const PREFIX: &'static str = "caravan-agent-";
    const TOKEN_BYTES: usize = 32;
    const TOKEN_LENGTH: usize = Self::PREFIX.len() + (Self::TOKEN_BYTES * 8).div_ceil(6);
    const UNAVAILABLE: &'static str = "agent account storage is unavailable";
    const AUDIT_INTERVAL: i64 = 120;

    /// Opens the private document. An unreadable document closes the agent API.
    pub fn open(path: PathBuf) -> Self {
        let doc = AgentDocument::read(&path);
        if doc.is_none() {
            plumbing::Log::line("agent access: the accounts document did not read");
        } else if path.is_file() {
            AtomicFile::narrow(&path);
        }
        Self { path, doc: Mutex::new(doc) }
    }

    fn locked(&self) -> MutexGuard<'_, Option<AgentDocument>> {
        self.doc.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn unavailable() -> AppError {
        AppError::with_status(Self::UNAVAILABLE, 503)
    }

    fn change<T>(&self, edit: impl FnOnce(&mut AgentDocument) -> Result<T, AppError>) -> Result<T, AppError> {
        let mut held = self.locked();
        let mut next = held.as_ref().ok_or_else(Self::unavailable)?.clone();
        let answer = edit(&mut next)?;
        self.write(&next)?;
        next.pending_since = None;
        *held = Some(next);
        Ok(answer)
    }

    fn write(&self, doc: &AgentDocument) -> Result<(), AppError> {
        AtomicFile::write_private(&self.path, doc.text().as_bytes()).map_err(|error| {
            plumbing::Log::line(&format!("agent access: could not save the accounts document: {error}"));
            Self::unavailable()
        })
    }

    /// Flushes a batch of request events after two minutes, or immediately during a graceful stop.
    pub fn save_audit(&self, now: Option<i64>) {
        let mut held = self.locked();
        let Some(doc) = held.as_mut() else { return };
        let Some(since) = doc.pending_since else { return };
        if now.is_some_and(|at| at.saturating_sub(since) < Self::AUDIT_INTERVAL) {
            return;
        }
        doc.pending_since = if self.write(doc).is_ok() { None } else { now.or(Some(since)) };
    }

    fn is_token(word: &str) -> bool {
        word.starts_with(Self::PREFIX) && word.len() == Self::TOKEN_LENGTH
    }

    fn random(bytes: usize) -> Result<String, AppError> {
        Randomness::token_urlsafe(bytes).ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))
    }

    fn account(row: &Value, now: i64) -> Value {
        let until = row.get("credential").and_then(|credential| credential.get("expiresAt")).and_then(Value::as_i64);
        let state = match until {
            Some(until) if now < until => "active",
            Some(_) => "expired",
            None if row["revokedAt"].is_i64() => "revoked",
            None => "unissued",
        };
        json!({
            "id": row["id"], "name": row["name"], "revision": row["revision"], "createdAt": row["createdAt"],
            "tokenState": state, "expiresAt": until, "grants": Self::row_grants(row)
        })
    }

    fn row_grants(row: &Value) -> &[Value] {
        row.get("grants").and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    /// The accounts as seen by an administrator.
    pub fn accounts(&self, now: i64) -> Result<Vec<Value>, AppError> {
        let held = self.locked();
        let doc = held.as_ref().ok_or_else(Self::unavailable)?;
        Ok(doc.accounts.iter().map(|row| Self::account(row, now)).collect())
    }

    /// Creates an account without a token.
    pub fn create(&self, actor: &str, name: &str, now: i64) -> Result<Value, AppError> {
        let name = Coerce::strip(name);
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err(AppError::new("a name of up to 64 characters is required"));
        }
        self.change(|doc| {
            if doc.accounts.iter().any(|row| row["name"] == name) {
                return Err(AppError::with_status("agent account name already exists", 409));
            }
            let id = Self::random(16)?;
            let row = json!({"id": id, "name": name, "createdAt": now, "revision": 1});
            let operation = doc.management(actor, "create", &id, now, json!({"agentId": id}))?;
            let account = Self::account(&row, now);
            doc.accounts.push(row);
            Ok(json!({"ok": true, "account": account, "operationId": operation}))
        })
    }

    /// Issues a token to the account. An earlier token for that account stops working in the same write.
    pub fn issue(&self, actor: &str, id: &str, revision: u64, until: i64, now: i64) -> Result<Value, AppError> {
        if until <= now {
            return Err(AppError::new("expiresAt must be a future Unix time in seconds"));
        }
        let token = format!("{}{}", Self::PREFIX, Self::random(Self::TOKEN_BYTES)?);
        let hash = Sha256::of(token.as_bytes());
        self.change(|doc| {
            let row = doc.changing_account(id, revision)?;
            let action = if row.get("credential").is_some() { "rotate" } else { "issue" };
            row["credential"] = json!({"hash": hash, "expiresAt": until});
            let account = Self::account(row, now);
            let operation = doc.management(actor, action, id, now, json!({"agentId": id}))?;
            Ok(json!({"ok": true, "account": account, "token": token, "operationId": operation}))
        })
    }

    /// Ends access for the current token. The account's ID survives a later issue.
    pub fn revoke(&self, actor: &str, id: &str, revision: u64, now: i64) -> Result<Value, AppError> {
        self.change(|doc| {
            let row = doc.changing_account(id, revision)?;
            let fields = row.as_object_mut().ok_or_else(Self::unavailable)?;
            if fields.remove("credential").is_none() {
                return Err(AppError::with_status("agent account has no token", 409));
            }
            row["revokedAt"] = json!(now);
            let account = Self::account(row, now);
            let operation = doc.management(actor, "revoke", id, now, json!({"agentId": id}))?;
            Ok(json!({"ok": true, "account": account, "operationId": operation}))
        })
    }

    /// Replaces one account's rights at the revision the administrator saw.
    pub fn set_grants(&self, actor: &str, id: &str, revision: u64, input: &Value, now: i64) -> Result<Value, AppError> {
        let grants = AgentRequest::grants(input)?;
        self.change(|doc| {
            let row = doc.changing_account(id, revision)?;
            let old = Self::row_grants(row).to_vec();
            row["grants"] = json!(grants);
            let account = Self::account(row, now);
            let operation = doc.management(actor, "set-grants", id, now, json!({"before": old, "after": grants}))?;
            Ok(json!({"ok": true, "account": account, "operationId": operation}))
        })
    }

    /// Use the live grants. Holding this lock through the operation orders a write with rotation and revocation. `admin.json` is taken before it, never under it (#765).
    pub fn with_current<R>(
        &self,
        agent: &AgentIdentity,
        now: i64,
        run: impl FnOnce(&mut AgentCall<'_>) -> Result<R, AppError>,
    ) -> Result<Option<R>, AppError> {
        let mut held = self.locked();
        #[cfg(test)]
        let _rights = crate::tests::RightsHeld::here();
        let doc = held.as_mut().ok_or_else(Self::unavailable)?;
        let Some(account) = doc.accounts.iter().position(|row| row["id"] == agent.id && Self::matches(row, &agent.proof, now))
        else {
            return Ok(None);
        };
        run(&mut AgentCall::new(doc, agent, account, now)).map(Some)
    }

    /// Current access to a resolved action and target. Recheck the proof since the HTTP guard may precede a rotation.
    pub fn check(&self, agent: &AgentIdentity, request: &AgentRequest, now: i64) -> Result<Option<Value>, AppError> {
        self.with_current(agent, now, |call| {
            let allowed = call.permits(request);
            let id = Self::random(16)?;
            let (result, code) = if allowed { ("allowed", None) } else { ("denied", Some("insufficient_scope")) };
            call.record(RequestEvent::Check, id.clone(), request.action, json!(request.target), result, code);
            Ok(if allowed {
                json!({"ok": true, "allowed": true, "operationId": id})
            } else {
                json!({"ok": false, "allowed": false, "code": code, "error": AgentCall::denied().message, "operationId": id})
            })
        })
    }

    /// Account changes and request events, newest first, the latest 100 that `query` finds.
    pub fn audit(&self, query: &AuditQuery<'_>) -> Result<Vec<Value>, AppError> {
        let held = self.locked();
        let doc = held.as_ref().ok_or_else(Self::unavailable)?;
        Ok(doc.audit.iter().rev().filter(|event| query.finds(event)).take(100).cloned().collect())
    }

    /// Checks the current credential of each account. Agent authentication reads only the Authorization header.
    pub fn identify(&self, authorization: &str, now: i64) -> Result<Option<AgentIdentity>, AppError> {
        let held = self.locked();
        let doc = held.as_ref().ok_or_else(Self::unavailable)?;
        let Some((scheme, word)) = authorization.split_once(' ') else { return Ok(None) };
        let word = word.trim_start_matches(' ');
        if !scheme.eq_ignore_ascii_case("Bearer") || !Self::is_token(word) {
            return Ok(None);
        }
        let hash = Sha256::of(word.as_bytes());
        Ok(doc.accounts.iter().find(|row| Self::matches(row, &hash, now)).map(|row| AgentIdentity {
            id: Coerce::text(row.get("id")),
            name: Coerce::text(row.get("name")),
            grants: Self::row_grants(row).to_vec(),
            proof: hash,
        }))
    }

    fn matches(row: &Value, hash: &str, now: i64) -> bool {
        row.get("credential").is_some_and(|credential| {
            credential.get("expiresAt").and_then(Value::as_i64).is_some_and(|until| now < until)
                && credential
                    .get("hash")
                    .and_then(Value::as_str)
                    .is_some_and(|stored| Randomness::same(hash.as_bytes(), stored.as_bytes()))
        })
    }
}
