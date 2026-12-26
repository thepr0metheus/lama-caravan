//! The accounts: who may drive the fleet, and what proves it, with the file a JSON document at mode 0600 in place of SQLite: read from the old database at the first start, which stays as it was.
//!
//! What is deliberate here, and would be easy to "simplify" away:
//! * Passwords are never stored, and never compared as bytes by ==. Each user has their own salt, and the comparison is constant-time.
//! * An unknown user costs the same as a wrong password: a login form that answers faster for names that do not exist is a way to enumerate the ones that do.
//! * Sessions are stored as a hash of the token: reading the file does not hand anyone a live session.
//! * The last admin cannot be demoted or deleted: there is no other way back in.
//! * A file that does not read is no empty file: it would read as "no accounts yet", and anyone could make the first one.

use super::sqlite::{SqlRow, SqlValue, SqliteFile};
use files::{AtomicFile, Unreadable};
use net::{Pbkdf2, Randomness, Sha256};
use rules::{AppError, Coerce, PythonJson};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

mod device;

mod document;

mod sessions;

pub use sessions::ProvedAccount;

/// Who a session is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    /// The user's name.
    pub user: String,
    /// "admin" or "viewer".
    pub role: String,
}

impl SessionInfo {
    /// Whether the account is an admin: the role that may change what anyone wrote (issue #226), not only its own.
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
}

/// The accounts document, its rate limiter.
pub struct AuthStore {
    path: PathBuf,
    doc: Mutex<Result<Map<String, Value>, String>>,
    login_fails: Mutex<HashMap<String, (i64, f64)>>,
    /// Whether a session's last sight came that the file does not hold: it is kept in memory, and written with the accounts' next write,
    /// on the way out (`save_seen`), or once it is a day ahead of the file (`SIGHT_LAG`). Once in ten minutes it rewrote the file for every
    /// open board, on the NAS's disks (issue #105).
    unsaved_seen: AtomicBool,
    /// The last sight of each session, by its token's hash, as it was when the file was last written, or refused to be.
    kept_sights: Mutex<HashMap<String, i64>>,
}

impl AuthStore {
    /// How long a session lives without being renewed.
    pub const SESSION_TTL: i64 = 30 * 24 * 3600;
    /// PBKDF2 rounds for a NEW password. Stored per user, so raising this does not invalidate anybody.
    const ITERATIONS: u32 = 200_000;
    /// The shortest password the caravan takes, in characters: an account's, and the one that shuts the models' answers.
    pub(crate) const PASSWORD_LEAST: usize = 8;
    /// Wrong passwords from one address before it is made to wait.
    const MAX_FAILS: i64 = 5;
    const LOCKOUT_SECONDS: f64 = 60.0;
    const SESSION_ID_LENGTH: usize = 12;
    /// A sign-in nobody came by for this long is old (#768): the page puts it apart, and one button closes them all.
    const OLD_AFTER: i64 = 7 * 24 * 3600;
    /// How far the file may lag behind a session's last sight. A controller that ends with no word, the power gone, loses that much of it: a
    /// sign-in used in the last six days is never told old for it (#768).
    const SIGHT_LAG: i64 = 24 * 3600;
    /// The cookie's name.
    pub const SESSION_COOKIE: &'static str = "caravan_session";
    const UNAVAILABLE: &'static str = "the sign-in store did not answer, try again in a moment";

    /// The store whose old database is at `database`; its document stands beside it. `stamp` names the copy of a document that does not read.
    pub fn open(database: &Path, stamp: &str) -> Self {
        let path = database.with_file_name("auth.json");
        let doc = Self::read_document(&path, database, stamp);
        if let Err(error) = &doc {
            plumbing::Log::line(&format!("auth: the accounts did not read, every request is answered 503: {error}"));
        }
        // absent-ok: accounts that did not read hold no sight, and answer nobody.
        let kept = doc.as_ref().map_or_else(|_| HashMap::new(), Self::sights);
        Self {
            path,
            doc: Mutex::new(doc),
            login_fails: Mutex::new(HashMap::new()),
            unsaved_seen: AtomicBool::new(false),
            kept_sights: Mutex::new(kept),
        }
    }

    fn locked(&self) -> MutexGuard<'_, Result<Map<String, Value>, String>> {
        self.doc.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with<R>(&self, work: impl FnOnce(&mut Map<String, Value>) -> Result<R, AppError>) -> Result<R, AppError> {
        let mut held = self.locked();
        let doc = held.as_mut().map_err(|_| AppError::with_status(Self::UNAVAILABLE, 503))?;
        work(doc)
    }

    /// A change, saved, with the sessions' last sights kept in memory. A file that does not take it fails the request: an account that
    /// exists only in memory is gone at the next start.
    fn changing<R>(&self, work: impl FnOnce(&mut Map<String, Value>) -> Result<R, AppError>) -> Result<R, AppError> {
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        self.with(|doc| {
            let out = work(doc)?;
            self.keep(doc).map_err(|error| AppError::with_status(error.to_string(), 500))?;
            Ok(out)
        })
    }

    /// The document to its file, every last sight so far with it. A file that refuses it is not asked again for a day of sights (`keep_a_day`).
    fn keep(&self, doc: &Map<String, Value>) -> std::io::Result<()> {
        *self.kept_sights() = Self::sights(doc);
        Self::write(&self.path, doc)?;
        self.unsaved_seen.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn rows<'doc>(doc: &'doc Map<String, Value>, name: &str) -> impl Iterator<Item = &'doc Value> {
        doc.get(name).and_then(Value::as_array).into_iter().flatten()
    }

    fn rows_mut<'doc>(doc: &'doc mut Map<String, Value>, name: &str) -> Option<&'doc mut Vec<Value>> {
        doc.get_mut(name).and_then(Value::as_array_mut)
    }

    /// The accounts whole, for a settings export.
    pub fn document(&self) -> Result<Value, AppError> {
        self.with(|doc| Ok(Value::Object(doc.clone())))
    }

    /// The accounts of a settings import. Whoever was signed in by the sessions it replaces is out, and a store that did not read before reads now. The file
    /// and the memory change under one lock: a request that writes in between would put the accounts of before over the file (#768).
    pub fn replace_document(&self, document: Map<String, Value>) -> Result<(), AppError> {
        let mut held = self.locked();
        self.keep(&document).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        *held = Ok(document);
        drop(held);
        self.login_fails.lock().unwrap_or_else(PoisonError::into_inner).clear();
        Ok(())
    }

    /// The accounts of an older settings export, of the database file it carries. Nothing is replaced yet: a file that is no database is told first.
    pub fn of_database(raw: Vec<u8>) -> Result<Map<String, Value>, AppError> {
        let file = SqliteFile::of_bytes(raw).map_err(AppError::new)?;
        Self::from_file(&file).map_err(AppError::new)
    }

    fn has_users(doc: &Map<String, Value>) -> bool {
        Self::rows(doc, "users").next().is_some()
    }

    /// Whether any account exists: what "sign-in is on" means.
    pub fn enabled(&self) -> Result<bool, AppError> {
        self.with(|doc| Ok(Self::has_users(doc)))
    }

    fn salted(password: &str) -> Result<(String, String), AppError> {
        let salt = Randomness::bytes(16).ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))?;
        let digest = Pbkdf2::derive(password.as_bytes(), &salt, Self::ITERATIONS);
        Ok((Self::hex(&salt), Self::hex(&digest)))
    }

    fn word_role(role: &str) -> Result<String, AppError> {
        let role = Coerce::strip(role).to_lowercase();
        if role == "admin" || role == "viewer" { Ok(role) } else { Err(AppError::new("role must be admin or viewer")) }
    }

    /// Whether `password` is too short to take.
    pub(crate) fn short(password: &str) -> bool {
        password.chars().count() < Self::PASSWORD_LEAST
    }

    fn long_enough(password: &str) -> Result<(), AppError> {
        let least = Self::PASSWORD_LEAST;
        if Self::short(password) { Err(AppError::new(format!("password must be at least {least} characters"))) } else { Ok(()) }
    }

    /// Makes an account.
    pub fn create_user(&self, username: &str, password: &str, role: &str, now: i64) -> Result<Value, AppError> {
        self.create(username, password, role, now, |_| Ok(()))
    }

    fn nobody_yet(doc: &Map<String, Value>) -> Result<(), AppError> {
        if Self::has_users(doc) { Err(AppError::with_status("auth is already enabled", 409)) } else { Ok(()) }
    }

    /// Makes the first account, an admin's, in one step: whether there is none yet is asked where the account is written (#772).
    pub fn create_first_user(&self, username: &str, password: &str, now: i64) -> Result<Value, AppError> {
        self.with(|doc| Self::nobody_yet(doc))?;
        self.create(username, password, "admin", now, Self::nobody_yet)
    }

    /// Makes an account while `may` says yes of the accounts it is written among.
    fn create(
        &self,
        username: &str,
        password: &str,
        role: &str,
        now: i64,
        may: impl FnOnce(&Map<String, Value>) -> Result<(), AppError>,
    ) -> Result<Value, AppError> {
        let username = Coerce::strip(username).to_string();
        let role = Self::word_role(if role.is_empty() { "admin" } else { role })?;
        if username.is_empty() || username.chars().count() > 64 {
            return Err(AppError::new("username is required (max 64 chars)"));
        }
        Self::long_enough(password)?;
        let (salt, digest) = Self::salted(password)?;
        self.changing(|doc| {
            may(doc)?;
            if Self::rows(doc, "users").any(|row| row.get("username").and_then(Value::as_str) == Some(&username)) {
                return Err(AppError::with_status(format!("user {username} already exists"), 409));
            }
            let id = Self::rows(doc, "users").filter_map(|row| row.get("id").and_then(Value::as_i64)).max().map_or(1, |most| most + 1);
            let row = json!({"id": id, "username": username, "salt": salt, "hash": digest, "iters": Self::ITERATIONS, "createdAt": now, "role": role});
            if let Some(users) = Self::rows_mut(doc, "users") {
                users.push(row);
            }
            Ok(())
        })?;
        Ok(json!({"username": username, "role": role}))
    }

    /// How many admins there are beside `username`: without one there is no way back in.
    fn other_admins(doc: &Map<String, Value>, username: &str) -> usize {
        let word = |row: &Value, key: &str| Coerce::text(row.get(key));
        Self::rows(doc, "users").filter(|row| word(row, "role") == "admin" && word(row, "username") != username).count()
    }

    /// Changes a role. The last admin cannot be demoted.
    pub fn set_role(&self, username: &str, role: &str) -> Result<(), AppError> {
        let role = Self::word_role(role)?;
        self.changing(|doc| {
            if role == "viewer" && Self::other_admins(doc, username) == 0 {
                return Err(AppError::new("cannot demote the last admin"));
            }
            let found = Self::rows_mut(doc, "users")
                .into_iter()
                .flatten()
                .find(|row| row.get("username").and_then(Value::as_str) == Some(username));
            let Some(found) = found else {
                return Err(AppError::with_status(format!("no such user: {username}"), 404));
            };
            found["role"] = json!(role);
            Ok(())
        })
    }

    /// Changes a password.
    pub fn set_password(&self, username: &str, password: &str) -> Result<(), AppError> {
        Self::long_enough(password)?;
        let (salt, digest) = Self::salted(password)?;
        self.changing(|doc| {
            let found = Self::rows_mut(doc, "users")
                .into_iter()
                .flatten()
                .find(|row| row.get("username").and_then(Value::as_str) == Some(username));
            let Some(found) = found else {
                return Err(AppError::with_status(format!("no such user: {username}"), 404));
            };
            found["salt"] = json!(salt);
            found["hash"] = json!(digest);
            found["iters"] = json!(Self::ITERATIONS);
            Ok(())
        })
    }

    /// Deletes an account and its sessions. The last one stays: the UI offers no "disable auth". So does the last admin, whoever else is there.
    pub fn delete_user(&self, username: &str) -> Result<(), AppError> {
        self.changing(|doc| {
            let Some(id) = Self::rows(doc, "users")
                .find(|row| row.get("username").and_then(Value::as_str) == Some(username))
                .and_then(|row| row.get("id").and_then(Value::as_i64))
            else {
                return Err(AppError::with_status(format!("no such user: {username}"), 404));
            };
            if Self::rows(doc, "users").count() <= 1 {
                return Err(AppError::new("cannot delete the last user — disable auth is not supported from the UI"));
            }
            if Self::other_admins(doc, username) == 0 {
                return Err(AppError::new("cannot delete the last admin"));
            }
            if let Some(sessions) = Self::rows_mut(doc, "sessions") {
                sessions.retain(|row| row.get("userId").and_then(Value::as_i64) != Some(id));
            }
            if let Some(users) = Self::rows_mut(doc, "users") {
                users.retain(|row| row.get("id").and_then(Value::as_i64) != Some(id));
            }
            Ok(())
        })
    }

    /// The accounts, as the row «People and sign-ins» of the page System lists them.
    pub fn list_users(&self) -> Result<Vec<Value>, AppError> {
        self.with(|doc| {
            Ok(Self::rows(doc, "users")
                .map(|row| json!({"username": row.get("username"), "createdAt": row.get("createdAt"), "role": row.get("role")}))
                .collect())
        })
    }

    /// The cookie's field.
    pub fn cookie_header(token: &str, clear: bool) -> String {
        let name = Self::SESSION_COOKIE;
        if clear {
            return format!("{name}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax");
        }
        format!("{name}={token}; Path=/; Max-Age={}; HttpOnly; SameSite=Lax", Self::SESSION_TTL)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Meanwhile;
    use std::sync::Arc;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("auth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// The accounts a settings file brings: one, and no password fits it.
    fn imported() -> Map<String, Value> {
        let row =
            json!({"id": 1, "username": "imported", "salt": "00", "hash": "00", "iters": 1, "createdAt": 1, "role": "admin"});
        let mut doc = AuthStore::empty();
        doc.insert("users".to_string(), json!([row]));
        doc
    }

    #[test]
    fn an_account_signs_in_and_a_wrong_password_is_counted() {
        let root = folder("signin");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        assert!(!store.enabled().unwrap());
        store.create_user("me", "password1", "", 1).unwrap();
        assert!(store.enabled().unwrap());
        assert_eq!(store.create_user("me", "password1", "", 1).unwrap_err().status, 409);
        assert_eq!(store.create_user("x", "short", "", 1).unwrap_err().message, "password must be at least 8 characters");
        let account = store.verify_login(" me ", "password1", "ip", 10.0).unwrap();
        assert_eq!(account.name(), "me");
        for _ in 0..5 {
            assert_eq!(store.verify_login("me", "wrong", "ip", 10.0).unwrap_err().status, 401);
        }
        assert_eq!(store.verify_login("me", "password1", "ip", 11.0).unwrap_err().status, 429);
        assert!(store.verify_login("me", "password1", "ip", 71.0).is_ok());
        let token = store.open_session(&account, "ip", "ua", 100).unwrap();
        assert_eq!(
            store.validate_session(&token, 100.0).unwrap(),
            Some(SessionInfo { user: "me".to_string(), role: "admin".to_string() })
        );
        assert_eq!(store.validate_session("other", 100.0).unwrap(), None);
        assert_eq!(store.validate_session(&token, 100.0 + 31.0 * 86400.0).unwrap(), None);
        // A session lives to its end, the last second of it included.
        let end = 100.0 + AuthStore::SESSION_TTL as f64;
        assert!(store.validate_session(&token, end).unwrap().is_some());
        assert!(store.validate_session(&token, end + 1.0).unwrap().is_none(), "negative: and not a second past it");
        let listed = store.list_sessions("", 100).unwrap();
        assert_eq!(listed.first().and_then(|row| row.get("id")).and_then(Value::as_str).map(str::len), Some(12));
        store.delete_session(&token).unwrap();
        assert_eq!(store.validate_session(&token, 100.0).unwrap(), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The first account is created in one step (#772).
    #[test]
    fn of_several_first_accounts_asked_for_at_once_one_is_made() {
        let root = folder("first");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        let asked: Vec<Result<Value, AppError>> = std::thread::scope(|scope| {
            let store = &store;
            let asked = ["one", "two", "three", "four"].map(|name| scope.spawn(|| store.create_first_user(name, "password1", 1)));
            asked.into_iter().map(|asked| asked.join().unwrap()).collect()
        });
        let made: Vec<&Value> = asked.iter().filter_map(|asked| asked.as_ref().ok()).collect();
        assert_eq!(made.len(), 1, "{asked:?}");
        for refused in asked.iter().filter_map(|asked| asked.as_ref().err()) {
            assert_eq!((refused.status, refused.message.as_str()), (409, "auth is already enabled"));
        }
        let kept: Vec<Value> = store.list_users().unwrap().into_iter().map(|row| row["username"].clone()).collect();
        assert_eq!(kept, [made[0]["username"].clone()], "and it is the one that was told so");
        assert_eq!(
            store.create_first_user("", "short", 1).unwrap_err().status,
            409,
            "one that comes later is told no more than that"
        );
        store.create_user("five", "password1", "viewer", 1).unwrap();
        assert_eq!(store.list_users().unwrap().len(), 2, "negative: an admin makes the others as before");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_session_s_last_sight_is_kept_in_memory_and_written_on_the_way_out() {
        let root = folder("seen");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        store.create_user("me", "password1", "", 1).unwrap();
        let token = store.create_session(1, "ip", "ua", 100).unwrap();
        let file = || std::fs::read(root.join("auth.json")).unwrap();
        let on_disk = || -> Value { serde_json::from_slice(&file()).unwrap() };
        let seen = || store.list_sessions("", 100).unwrap().first().and_then(|row| row.get("lastSeen")).cloned();
        let before = file();
        assert!(!store.save_seen().unwrap(), "negative: no sight yet, nothing to write");
        for at in [700.0, 4_000.5, 80_000.0] {
            assert!(store.validate_session(&token, at).unwrap().is_some());
        }
        assert_eq!(
            (seen(), file() == before),
            (Some(json!(80_000)), true),
            "the list reads the last sight; the file is not written"
        );
        assert!(store.save_seen().unwrap(), "on the way out, it is");
        assert_eq!(on_disk()["sessions"][0]["lastSeen"], json!(80_000));
        assert!(!store.save_seen().unwrap(), "negative: once");
        assert!(store.validate_session(&token, 80_010.0).unwrap().is_some());
        store.set_role("me", "admin").unwrap();
        assert_eq!(on_disk()["sessions"][0]["lastSeen"], json!(80_010), "a write of the accounts takes the sight with it");
        assert!(!store.save_seen().unwrap(), "negative: and nothing waits after it");
        assert!(store.validate_session("other", 80_020.0).unwrap().is_none());
        assert!(!store.save_seen().unwrap(), "negative: a token that is no session is no sight");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A controller whose power went writes nothing on its way out (#768). What the file holds then is a day old at most, and the next controller reads it:
    /// a sign-in whose page stood open until that moment is not one nobody came by for a week.
    #[test]
    fn the_file_is_a_day_behind_the_last_sights_at_most() {
        let root = folder("lag");
        let open = || AuthStore::open(&root.join("auth.db"), "s");
        let store = open();
        store.create_user("me", "password1", "", 1).unwrap();
        let day = 24 * 3600;
        let token = store.create_session(1, "ip", "ua", 1_000).unwrap();
        let on_disk = || -> i64 {
            let doc: Value = serde_json::from_slice(&std::fs::read(root.join("auth.json")).unwrap()).unwrap();
            doc["sessions"][0]["lastSeen"].as_i64().unwrap()
        };
        let come = |store: &AuthStore, at: i64| assert!(store.validate_session(&token, at as f64).unwrap().is_some());
        come(&store, 1_000 + day - 1);
        assert_eq!(on_disk(), 1_000, "negative: within the day the file is not written");
        come(&store, 1_000 + day);
        assert_eq!(on_disk(), 1_000 + day, "a day ahead of it, it is");
        let next = open();
        come(&next, 1_000 + 2 * day - 1);
        assert_eq!(on_disk(), 1_000 + day, "negative: a controller started over the file counts from what the file holds");
        for hour in 0..10 * 24 {
            come(&next, 1_000 + 2 * day + hour * 3600);
        }
        let last = 1_000 + 2 * day + (10 * 24 - 1) * 3600;
        assert!(last - on_disk() < day, "{} s behind", last - on_disk());
        let after = open().list_sessions("", last + 60).unwrap();
        assert_eq!(after[0]["old"], false, "the power went a minute ago, and the page was open");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The lag is each sign-in's own. A phone that comes by once in six days came yesterday, while a page elsewhere stood open all along; then the power went.
    /// The phone is in use: told old, it would be closed by the button with the rest.
    #[test]
    fn a_sign_in_that_comes_by_rarely_is_a_day_ahead_of_the_file_at_most_too() {
        let root = folder("lag-rare");
        let open = || AuthStore::open(&root.join("auth.db"), "s");
        let store = open();
        store.create_user("me", "password1", "", 1).unwrap();
        let (hour, day) = (3_600, 24 * 3_600);
        let (page, phone) =
            (store.create_session(1, "ip", "page", 0).unwrap(), store.create_session(1, "ip", "phone", 0).unwrap());
        let come = |token: &str, at: i64| assert!(store.validate_session(token, at as f64).unwrap().is_some());
        for hours in 1..=6 * 24 {
            come(&page, hours * hour);
        }
        come(&phone, 6 * day + 12 * hour);
        let file = || std::fs::read(root.join("auth.json")).unwrap();
        let kept = file();
        come(&phone, 6 * day + 13 * hour);
        come(&page, 6 * day + 13 * hour);
        assert_eq!(file(), kept, "negative: within the day of its last write the file is not written again");
        let after = open().list_sessions("", 7 * day + 13 * hour).unwrap();
        let is_old = |ua: &str| after.iter().find(|row| row["ua"] == ua).unwrap()["old"].clone();
        assert_eq!((is_old("phone"), is_old("page")), (json!(false), json!(false)), "both came by a day ago: {after:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A settings import brings other accounts, and a request is under way in the same moment. Each writes the file: the request puts a day of sights there
    /// (`keep_a_day`). One that came between the import's file and its memory put the accounts of before over the imported ones, and a restart brought back
    /// them and their passwords (#768).
    #[test]
    fn a_request_under_way_puts_no_accounts_of_before_over_an_import() {
        let root = folder("import");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        store.create_user("before", "password1", "", 1).unwrap();
        let names = |rows: &[Value]| rows.iter().map(|row| Coerce::text(row.get("username"))).collect::<Vec<_>>();
        let on_disk = || {
            let doc: Value = serde_json::from_slice(&std::fs::read(root.join("auth.json")).unwrap()).unwrap();
            names(doc["users"].as_array().unwrap())
        };
        let imported = imported();
        std::thread::scope(|scope| {
            let store = &store;
            let under_way = store.changing(|_| {
                scope.spawn(move || store.replace_document(imported).unwrap());
                // The import is given its time to come in between. It waits for the request, so the time runs out.
                for _ in 0..60 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    if on_disk() == ["imported"] {
                        break;
                    }
                }
                Ok(())
            });
            under_way.unwrap();
        });
        assert_eq!(names(&store.list_users().unwrap()), ["imported"]);
        assert_eq!(on_disk(), ["imported"], "what a restart reads");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A person signs in, and a settings import comes in the last moment before the session is written: the password was looked at in the accounts of before. The
    /// number the person had there is somebody else's by now, or the account has another password. Nobody is signed in then, and the person is told what a wrong
    /// password is told. An account that came with the same password is the person's still, whatever number and role it has (#768).
    #[test]
    fn a_sign_in_is_of_the_accounts_that_are_there_when_it_is_written() {
        let root = folder("import-sign-in");
        let store = Arc::new(AuthStore::open(&root.join("auth.db"), "s"));
        store.create_user("me", "password1", "", 1).unwrap();
        let before = store.document().unwrap().as_object().unwrap().clone();
        let wrong = store.verify_login("me", "password2", "ip", 1.0).unwrap_err();
        let account = store.verify_login("me", "password1", "ip", 1.0).unwrap();
        let cases = [
            ("somebody else", json!({"username": "imported", "salt": "00", "hash": "00"}), false),
            ("another name", json!({"username": "imported"}), false),
            ("another password", json!({"hash": "00"}), false),
            ("another salt", json!({"salt": "00"}), false),
            ("other rounds", json!({"iters": 1}), false),
            ("another number", json!({"id": 7}), true),
            ("another role", json!({"role": "viewer"}), true),
        ];
        for (name, fields, is_in) in cases {
            store.replace_document(before.clone()).unwrap();
            let (mut imported, importing) = (before.clone(), Arc::clone(&store));
            Coerce::extend(&mut imported["users"][0], &fields);
            let import = Meanwhile::before_a_change(move || {
                importing.replace_document(imported.clone()).unwrap();
                true
            });
            let answer = store.open_session(&account, "ip", "ua", 100);
            drop(import);
            if is_in {
                let session = store.validate_session(&answer.unwrap(), 100.0).unwrap().unwrap();
                assert_eq!(session.user, "me", "{name}");
                continue;
            }
            let told = answer.unwrap_err();
            assert_eq!((told.status, &told.message), (wrong.status, &wrong.message), "{name}");
            assert_eq!(store.document().unwrap()["sessions"], json!([]), "{name}: nobody is signed in");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// An import goes to the file first, and to the memory after it. A disk that does not take it refuses the import, and nothing changes: the accounts of before
    /// are what a restart reads, so whoever is signed in by them stays (#768).
    #[test]
    fn an_import_the_disk_did_not_take_leaves_the_accounts_of_before() {
        let root = folder("import-disk");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        store.create_user("me", "password1", "", 1).unwrap();
        let token = store.create_session(1, "ip", "ua", 100).unwrap();
        let file = root.join("auth.json");
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert_eq!(store.replace_document(imported()).unwrap_err().status, 500);
        let session = store.validate_session(&token, 100.0).unwrap();
        assert_eq!(session.map(|session| session.user).as_deref(), Some("me"), "its session goes on");
        assert!(store.verify_login("me", "password1", "ip", 100.0).is_ok());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The attempts that failed were at the accounts that went. The address they locked signs in at once by the ones that came.
    #[test]
    fn attempts_that_failed_before_an_import_hold_nobody_after_it() {
        let root = folder("import-fails");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        store.create_user("me", "password1", "", 1).unwrap();
        for _ in 0..AuthStore::MAX_FAILS {
            assert_eq!(store.verify_login("me", "wrong", "ip", 10.0).unwrap_err().status, 401);
        }
        assert_eq!(store.verify_login("me", "password1", "ip", 10.0).unwrap_err().status, 429);
        store.replace_document(store.document().unwrap().as_object().unwrap().clone()).unwrap();
        assert!(store.verify_login("me", "password1", "ip", 10.0).is_ok());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A disk that takes no more is no reason to turn a person out: the request is answered, and the sights go to the file on the way out.
    #[test]
    fn a_sight_the_disk_did_not_take_refuses_nobody() {
        let root = folder("lag-disk");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        store.create_user("me", "password1", "", 1).unwrap();
        let token = store.create_session(1, "ip", "ua", 1_000).unwrap();
        let (file, aside) = (root.join("auth.json"), root.join("aside.json"));
        std::fs::rename(&file, &aside).unwrap();
        std::fs::create_dir(&file).unwrap();
        assert!(store.validate_session(&token, 200_000.0).unwrap().is_some());
        std::fs::remove_dir(&file).unwrap();
        assert!(store.validate_session(&token, 200_001.0).unwrap().is_some());
        assert!(!file.exists(), "negative: a file that refused is not tried at every request");
        assert!(store.save_seen().unwrap());
        assert!(file.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_last_admin_stays() {
        let root = folder("last");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        store.create_user("me", "password1", "admin", 1).unwrap();
        assert_eq!(store.set_role("me", "viewer").unwrap_err().message, "cannot demote the last admin");
        assert_eq!(store.delete_user("me").unwrap_err().status, 400);
        store.create_user("two", "password2", "viewer", 1).unwrap();
        let refused = store.delete_user("me").unwrap_err();
        assert_eq!(
            (refused.status, refused.message.as_str()),
            (400, "cannot delete the last admin"),
            "a viewer is no way back in"
        );
        assert!(store.set_role("two", "admin").is_ok());
        assert!(store.delete_user("two").is_ok());
        assert_eq!(store.delete_user("nobody").unwrap_err().status, 404);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_document_that_does_not_read_is_no_empty_one() {
        let root = folder("broken");
        std::fs::write(root.join("auth.json"), "{").unwrap();
        let store = AuthStore::open(&root.join("auth.db"), "s");
        assert_eq!(store.enabled().unwrap_err().status, 503);
        assert!(root.join("auth.json.unreadable-s").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_fleet_token_is_made_once_and_matched_whole() {
        let root = folder("fleet");
        let store = AuthStore::open(&root.join("auth.db"), "s");
        assert!(!store.fleet_token_verify("").unwrap());
        let token = store.fleet_token_ensure().unwrap();
        assert!(token.starts_with("caravan-"));
        assert_eq!(store.fleet_token_ensure().unwrap(), token);
        assert!(store.fleet_token_verify(&token).unwrap());
        assert!(!store.fleet_token_verify("caravan-").unwrap());
        assert_ne!(store.fleet_token_regenerate().unwrap(), token);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Only the admin's role changes what anyone wrote (issue #226): a viewer is no admin, and neither is a role the caravan does not
    /// have yet — the one the author's half of that rule waits for. Mutants found nothing else that could tell (2026-11-21).
    #[test]
    fn a_session_is_an_admin_s_by_its_role_alone() {
        let session = |role: &str| SessionInfo { user: "admin".to_string(), role: role.to_string() };
        assert!(session("admin").is_admin());
        for role in ["viewer", "member", "Admin", ""] {
            assert!(!session(role).is_admin(), "negative: {role:?} is no admin, whatever the account is called");
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod from_the_old_file {
    use super::*;

    /// A file sqlite3 made: an old account from before roles, more rows than one page holds, and a value past a page.
    fn store() -> (PathBuf, AuthStore) {
        let root = std::env::temp_dir().join(format!("auth-old-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("auth.db"), include_bytes!("../../tests/tables/auth.db")).unwrap();
        let store = AuthStore::open(&root.join("auth.db"), "s");
        (root, store)
    }

    #[test]
    fn its_accounts_and_sessions_are_all_here() {
        let (root, store) = store();
        let users = store.list_users().unwrap();
        assert_eq!(users.len(), 42);
        assert_eq!(users.first().and_then(|row| row.get("role")), Some(&json!("admin")));
        assert_eq!(users.get(1).and_then(|row| row.get("role")), Some(&json!("viewer")));
        assert_eq!(users.get(41).and_then(|row| row.get("username")), Some(&json!("user-39")));
        assert_eq!(store.verify_login("old-admin", "other", "", 1.0).unwrap_err().status, 401);
        assert_eq!(store.fleet_token().unwrap(), "caravan-test-token");
        let sessions = store.list_sessions("", 100).unwrap();
        assert_eq!(sessions.len(), 31);
        assert!(sessions.iter().any(|row| row.get("ua").and_then(Value::as_str) == Some(&"x".repeat(60))));
        assert!(root.join("auth.json").exists());
        for (name, password, id) in [("old-admin", "password-of-old", 1), ("user-39", "password-39", 42)] {
            let account = store.verify_login(name, password, "", 1.0).unwrap();
            store.open_session(&account, "", "", 1).unwrap();
            let doc = store.document().unwrap();
            let newest = doc.get("sessions").and_then(Value::as_array).and_then(|rows| rows.last()).cloned().unwrap();
            assert_eq!(newest.get("userId"), Some(&json!(id)), "{name} signs in as the account of that number");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
