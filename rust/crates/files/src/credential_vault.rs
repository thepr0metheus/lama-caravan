//! What opens a provider, read when it is sent, and an OAuth token renewed.
//!
//! Refresh tokens rotate: letting two processes renew one at once destroys the other's copy. Per-account file locks serialize a renewal, and a
//! short document lock merges writes for unrelated accounts, with the same locks in either language. Every write re-reads the document under
//! that lock: a writer that read it, changed one entry and wrote it all back without the lock put a spent refresh token back whenever a
//! renewal landed in between, and the subscription needed a new login.
//!
//! A document that is there and does not read is changed by nobody: read as an empty one, it lost every key but the one a person was entering, with no
//! copy of the others (issue #769). What it said last goes on opening the providers until it is repaired.

use crate::atomic::AtomicFile;
use crate::followed::FollowedFile;
use crate::reading::Unread;
use crate::unreadable::Unreadable;
use os::FileLock;
use rules::{AppError, CloudProvider, Coerce, PythonJson};
use serde_json::{Map, Value, json};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

/// A field to send: its name and its value.
pub type AuthField = (String, String);

/// What asks for a new token: it gets the address and the form, and what comes back is the provider's JSON.
pub type TokenRequest<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> io::Result<Value>;

/// The document to go by, none for no file, and why the file does not read now.
type InForce = (Option<Map<String, Value>>, Option<Unread>);

/// Why the document was not changed, or a token not renewed.
#[derive(Debug)]
pub enum VaultError {
    /// The document is there and does not read.
    Unread(Unread),
    /// The disk, or the provider that renews a token, as it says it.
    Failed(io::Error),
}

impl From<io::Error> for VaultError {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

impl From<Unread> for VaultError {
    fn from(unread: Unread) -> Self {
        Self::Unread(unread)
    }
}

impl From<VaultError> for AppError {
    fn from(error: VaultError) -> Self {
        match error {
            VaultError::Unread(unread) => unread.refusal(),
            VaultError::Failed(error) => Self::with_status(error.to_string(), 500),
        }
    }
}

/// The credential document.
#[derive(Debug, Clone)]
pub struct CredentialVault {
    file: Arc<FollowedFile>,
}

impl CredentialVault {
    /// A token this near its end is renewed before it goes.
    const RENEW_WITHIN: i64 = 60;

    /// The document in `file`.
    pub const fn over(file: Arc<FollowedFile>) -> Self {
        Self { file }
    }

    /// The lock of one account's renewal, or of the document's writers: a file beside the document, named after it.
    fn lock(&self, suffix: &str) -> io::Result<FileLock> {
        let path = self.file.path();
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        FileLock::exclusive(&path.with_file_name(format!("{name}{suffix}.lock")))
    }

    /// The lock of a change. A document that does not read is refused before it: made for one whose folder is gone, the lock would make an empty folder
    /// in the place it is to come back to.
    fn lock_to_change(&self, suffix: &str) -> Result<FileLock, VaultError> {
        self.document()?;
        Ok(self.lock(suffix)?)
    }

    /// The document as the disk holds it at this moment: what every writer starts from, and a renewal, which ends in a write. None for no document;
    /// one that does not read, or is gone, is the error, and nothing is written in its place.
    fn document(&self) -> Result<Option<Map<String, Value>>, Unread> {
        self.file.read().map(|said| said.map(|(document, _)| document))
    }

    /// The document as the disk holds it or, while it does not read, what it said last and why it does not. One that has not read once is the error.
    fn known(&self) -> Result<InForce, Unread> {
        let unread = match self.document() {
            Ok(document) => return Ok((document, None)),
            Err(unread) => unread,
        };
        match self.file.look().document.as_deref() {
            Some(Value::Object(last)) => Ok((Some(last.clone()), Some(unread))),
            _ => Err(unread),
        }
    }

    /// Whether the document may be changed now. Asked before the first step of a change that has more of them than the document's own: one refused in
    /// the middle has changed half.
    pub fn takes_changes(&self) -> Result<(), VaultError> {
        self.document().map(drop).map_err(VaultError::from)
    }

    /// The field `provider`'s request goes with; `None` for no usable credential. `renew` asks for a new token: it gets the address and the
    /// form, and what comes back is the provider's JSON. A credential that expired and cannot be renewed is no working sign-in.
    pub fn field_for(&self, provider: &CloudProvider, now: i64, renew: TokenRequest<'_>) -> Option<AuthField> {
        let entry = self.file.look().document?.get(&provider.credential_account_id)?.clone();
        if provider.oauth {
            return self.oauth_field(provider, &entry, now, renew);
        }
        let key = match &entry {
            Value::String(key) => key.clone(),
            Value::Object(_) => Coerce::text(entry.get("apiKey")),
            _ => String::new(),
        };
        if key.is_empty() {
            return None;
        }
        let (field, prefix) = provider.key_field();
        Some((field.to_string(), format!("{prefix}{key}")))
    }

    fn oauth_field(&self, provider: &CloudProvider, entry: &Value, now: i64, renew: TokenRequest<'_>) -> Option<AuthField> {
        let oauth = entry.get("oauth").filter(|oauth| oauth.is_object())?;
        let mut token = Coerce::text(oauth.get("accessToken"));
        // absent-ok: `int(oauth.get("expiresAt") or 0)`: a token that names no end does not expire.
        let expires = Coerce::int_or_zero(oauth.get("expiresAt")).unwrap_or(0);
        if !token.is_empty() && expires != 0 && expires - now < Self::RENEW_WITHIN {
            match self.renewed(provider, now, renew) {
                Ok(renewed) if renewed.is_empty() => {}
                Ok(renewed) => token = renewed,
                // No token is renewed while there is nowhere to keep it: this one goes on until its end.
                Err(VaultError::Unread(_)) if now < expires => {}
                Err(_) => return None,
            }
        }
        (!token.is_empty()).then(|| ("Authorization".to_string(), format!("Bearer {token}")))
    }

    /// The account's token after a renewal, under the account's lock: another process may have renewed it while this one waited, and then
    /// nothing is asked. The refresh token a provider rotates is kept before anyone else can read the old one. The document is read before the provider
    /// is asked: the provider spends the old refresh token when it gives a new one, and one that cannot be kept is a sign-in lost.
    fn renewed(&self, provider: &CloudProvider, now: i64, renew: TokenRequest<'_>) -> Result<String, VaultError> {
        let account = &provider.credential_account_id;
        let _held = self.lock_to_change(&format!(".{account}"))?;
        let mut oauth = Self::oauth_in(self.document()?, account);
        // absent-ok: a token that names no end does not expire.
        let expires = Coerce::int_or_zero(oauth.get("expiresAt")).unwrap_or(0);
        let refresh = Coerce::text(oauth.get("refreshToken"));
        if expires == 0 || expires - now >= Self::RENEW_WITHIN || refresh.is_empty() || provider.token_url.is_empty() {
            return Ok(Coerce::text(oauth.get("accessToken")));
        }
        let form =
            [("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()), ("client_id", provider.client_id.as_str())];
        let tokens = renew(&provider.token_url, &form)?;
        let access = Coerce::text(tokens.get("access_token"));
        if access.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "the renewal returned no access token").into());
        }
        oauth.insert("accessToken".to_string(), json!(access));
        let new_refresh = Coerce::text(tokens.get("refresh_token"));
        oauth.insert("refreshToken".to_string(), json!(if new_refresh.is_empty() { refresh } else { new_refresh }));
        oauth.insert("obtainedAt".to_string(), json!(now));
        if let Some(lasts) = tokens.get("expires_in").filter(|lasts| Coerce::truthy(Some(*lasts))).and_then(Coerce::int) {
            oauth.insert("expiresAt".to_string(), json!(now + lasts));
        }
        self.put_oauth(account, oauth)?;
        Ok(access)
    }

    fn oauth_in(document: Option<Map<String, Value>>, account: &str) -> Map<String, Value> {
        let entry = document.and_then(|mut document| document.remove(account));
        // absent-ok: an account with no sign-in has nothing to renew, and an empty map says so to the caller.
        entry.and_then(|entry| entry.get("oauth").and_then(Value::as_object).cloned()).unwrap_or_default()
    }

    /// One account's tokens written, every other entry as the file holds them at this moment.
    fn put_oauth(&self, account: &str, oauth: Map<String, Value>) -> Result<(), VaultError> {
        self.put_field(account, "oauth", Value::Object(oauth))
    }

    fn put_field(&self, account: &str, field: &str, value: Value) -> Result<(), VaultError> {
        let _held = self.lock_to_change(".write")?;
        // absent-ok: no document yet has this one entry to hold now.
        let mut document = self.document()?.unwrap_or_default();
        let entry = document.entry(account.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        if let Some(fields) = entry.as_object_mut() {
            fields.insert(field.to_string(), value);
        }
        Ok(self.write_document(document)?)
    }

    fn write_document(&self, document: Map<String, Value>) -> io::Result<()> {
        let text = PythonJson::indented_letters(&Value::Object(document));
        if let Some(parent) = self.file.path().parent() {
            fs::create_dir_all(parent)?;
        }
        AtomicFile::write_private(self.file.path(), format!("{text}\n").as_bytes())?;
        // Seen at once: gone before anybody looked, a file this program wrote would be one that never was.
        drop(self.file.look());
        Ok(())
    }

    /// The tokens a sign-in just took, under the account's lock: a renewal in another process waits for them.
    pub fn take_oauth(&self, account: &str, oauth: Map<String, Value>) -> Result<(), VaultError> {
        let _held = self.lock_to_change(&format!(".{account}"))?;
        self.put_oauth(account, oauth)
    }

    /// One account's API key set.
    pub fn put_api_key(&self, account: &str, key: &str) -> Result<(), VaultError> {
        self.put_field(account, "apiKey", json!(key))
    }

    /// The cabinet session an account just took, under the account's lock: the entry's other fields — an API key — stay.
    pub fn take_cabinet(&self, account: &str, cabinet: Map<String, Value>) -> Result<(), VaultError> {
        let _held = self.lock_to_change(&format!(".{account}"))?;
        self.put_field(account, "cabinet", Value::Object(cabinet))
    }

    /// The cabinet session removed, the rest of the entry kept: a plan account holds an API key beside it. An entry left
    /// with nothing goes whole.
    pub fn drop_cabinet(&self, account: &str) -> Result<(), VaultError> {
        let _renewal = self.lock_to_change(&format!(".{account}"))?;
        let _held = self.lock(".write")?;
        let Some(mut document) = self.document()? else {
            return Ok(());
        };
        let Some(entry) = document.get_mut(account).and_then(Value::as_object_mut) else {
            return Ok(());
        };
        if entry.remove("cabinet").is_none() {
            return Ok(());
        }
        if entry.is_empty() {
            document.remove(account);
        }
        Ok(self.write_document(document)?)
    }

    /// The document that does not read, kept beside itself under `stamp` (`Unreadable::kept`), and where; nothing to do for one that reads.
    pub fn unread_kept(&self, stamp: &str) -> io::Result<Option<PathBuf>> {
        let _held = self.lock(".write")?;
        self.kept_in_turn(stamp)
    }

    fn kept_in_turn(&self, stamp: &str) -> io::Result<Option<PathBuf>> {
        if self.document().is_ok() { Ok(None) } else { Unreadable::kept(self.file.path(), stamp) }
    }

    /// A whole document written (a settings restore) under the document lock: the one way over a document that does not read, which is kept beside
    /// first.
    pub fn replace(&self, document: Map<String, Value>, stamp: &str) -> io::Result<()> {
        let _held = self.lock(".write")?;
        self.kept_in_turn(stamp)?;
        self.write_document(document)
    }

    /// This registration removed, never another login of its identity; what it held, or `None` when it held nothing.
    pub fn delete(&self, account: &str) -> Result<Option<Value>, VaultError> {
        let _renewal = self.lock_to_change(&format!(".{account}"))?;
        let _held = self.lock(".write")?;
        let Some(mut document) = self.document()? else {
            return Ok(None);
        };
        let removed = document.remove(account);
        if removed.is_some() {
            self.write_document(document)?;
        }
        Ok(removed)
    }

    /// The account's sign-in, renewed first when it is about to end (or always, when `force`). `token_url` empty, or a sign-in with no refresh
    /// token, cannot be renewed: what is kept is the answer. While the document does not read, what it said last is the answer until the token's end; one
    /// that is to be renewed is refused, for the new one could not be kept.
    pub fn oauth(
        &self,
        account: &str,
        config: (&str, &str),
        force: bool,
        now: i64,
        renew: TokenRequest<'_>,
    ) -> Result<Map<String, Value>, VaultError> {
        let (token_url, client_id) = config;
        // Nothing is renewed while the document does not read, so there is nobody to wait for.
        let _held = if self.known()?.1.is_none() { Some(self.lock(&format!(".{account}"))?) } else { None };
        let (known, unread) = self.known()?;
        let mut oauth = Self::oauth_in(known, account);
        // absent-ok: a token that names no end does not expire.
        let expires = Coerce::int_or_zero(oauth.get("expiresAt")).unwrap_or(0);
        let refresh = Coerce::text(oauth.get("refreshToken"));
        if !force && (expires == 0 || expires - now >= Self::RENEW_WITHIN) {
            return Ok(oauth);
        }
        if refresh.is_empty() || token_url.is_empty() {
            return Ok(oauth);
        }
        if let Some(unread) = unread {
            return Err(unread.into());
        }
        let form = [("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()), ("client_id", client_id)];
        let tokens = renew(token_url, &form)?;
        let access = Coerce::text(tokens.get("access_token"));
        if access.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "OAuth renewal returned no access token").into());
        }
        oauth.insert("accessToken".to_string(), json!(access));
        let new_refresh = Coerce::text(tokens.get("refresh_token"));
        oauth.insert("refreshToken".to_string(), json!(if new_refresh.is_empty() { refresh } else { new_refresh }));
        oauth.insert("obtainedAt".to_string(), json!(now));
        if let Some(lasts) = tokens.get("expires_in").filter(|lasts| Coerce::truthy(Some(*lasts))).and_then(Coerce::int) {
            oauth.insert("expiresAt".to_string(), json!(now + lasts));
        }
        self.put_oauth(account, oauth.clone())?;
        Ok(oauth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::{CloudAccounts, Credentials};
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;

    struct Place {
        folder: PathBuf,
        vault: CredentialVault,
    }

    impl Place {
        fn new(name: &str, document: &Value) -> Self {
            let folder = std::env::temp_dir().join(format!("caravan-vault-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            let path = folder.join("provider-secrets.json");
            fs::write(&path, document.to_string()).unwrap();
            let vault = CredentialVault::over(Arc::new(FollowedFile::new(path, Box::new(|_| {}))));
            Self { folder, vault }
        }

        fn written(&self) -> Value {
            serde_json::from_slice(&fs::read(self.folder.join("provider-secrets.json")).unwrap()).unwrap()
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.folder).unwrap();
        }
    }

    fn provider(account: Value) -> CloudProvider {
        let id = account["id"].as_str().unwrap().to_string();
        CloudAccounts::read(Some(&json!([account]))).provider(&id, &Credentials::default()).unwrap()
    }

    fn no_renewal(_: &str, _: &[(&str, &str)]) -> io::Result<Value> {
        panic!("nothing should be renewed here");
    }

    const NOW: i64 = 1_000_000;

    #[test]
    fn a_key_goes_in_the_field_its_type_names() {
        let place =
            Place::new("keys", &json!({"open": {"apiKey": "k1"}, "text": "k2", "anth": {"apiKey": "k3"}, "none": {}, "odd": 5}));
        let field = |account: Value| place.vault.field_for(&provider(account), NOW, &no_renewal);
        assert_eq!(field(json!({"id": "open", "type": "openai"})), Some(("Authorization".to_string(), "Bearer k1".to_string())));
        assert_eq!(field(json!({"id": "text"})), Some(("Authorization".to_string(), "Bearer k2".to_string())));
        assert_eq!(field(json!({"id": "anth", "type": "anthropic"})), Some(("x-api-key".to_string(), "k3".to_string())));
        assert_eq!(field(json!({"id": "none"})), None);
        assert_eq!(field(json!({"id": "odd"})), None);
        assert_eq!(field(json!({"id": "nobody"})), None);
    }

    fn signed_in() -> Value {
        json!({"id": "sub", "authMode": "oauth", "accountType": "openai-subscription", "oauthConfig": {"tokenUrl": "https://auth/token", "clientId": "app"}})
    }

    /// A sign-in whose token ends at `expires`, and the provider that answers a renewal.
    fn with_end(name: &str, expires: i64) -> Place {
        Place::new(name, &json!({"acc": {"oauth": {"accessToken": "old", "refreshToken": "refresh", "expiresAt": expires}}}))
    }

    fn renewing(asked: &Cell<u32>) -> impl Fn(&str, &[(&str, &str)]) -> io::Result<Value> + '_ {
        move |_, _| {
            asked.set(asked.get() + 1);
            Ok(json!({"access_token": "new"}))
        }
    }

    fn signed_in_provider() -> CloudProvider {
        provider(
            json!({"id": "acc", "type": "openai-subscription", "accountType": "openai-subscription", "authMode": "oauth", "oauthConfig": {"tokenUrl": "https://t/x", "clientId": "c"}}),
        )
    }

    #[test]
    fn a_token_is_renewed_inside_the_window_and_not_at_its_edge() {
        let within = CredentialVault::RENEW_WITHIN;
        for (name, left, renewed) in [("edge", within, false), ("inside", within - 1, true), ("far", within * 1000, false)] {
            let temp = with_end(name, NOW + left);
            let asked = Cell::new(0);
            let said = temp.vault.field_for(&signed_in_provider(), NOW, &renewing(&asked));
            let token = if renewed { "Bearer new" } else { "Bearer old" };
            assert_eq!(said.map(|field| field.1), Some(token.to_string()), "{name}");
            assert_eq!(asked.get(), u32::from(renewed), "{name}");
        }
    }

    #[test]
    fn a_token_that_names_no_end_or_an_empty_one_is_not_renewed() {
        let temp = with_end("no-end", 0);
        let asked = Cell::new(0);
        let said = temp.vault.field_for(&signed_in_provider(), NOW, &renewing(&asked));
        assert_eq!(said.map(|field| field.1), Some("Bearer old".to_string()));
        assert_eq!(asked.get(), 0, "a token that names no end does not expire");
        let temp =
            Place::new("empty", &json!({"acc": {"oauth": {"accessToken": "", "refreshToken": "r", "expiresAt": NOW + 1}}}));
        let said = temp.vault.field_for(&signed_in_provider(), NOW, &renewing(&asked));
        assert_eq!(said, None, "no token is no sign-in");
        assert_eq!(asked.get(), 0);
    }

    #[test]
    fn a_process_that_renewed_it_first_spares_this_one_the_question() {
        let within = CredentialVault::RENEW_WITHIN;
        for (name, expires) in [("renewed-meanwhile", NOW + within), ("no-end-meanwhile", 0)] {
            let temp = with_end(name, expires);
            let asked = Cell::new(0);
            let said = temp.vault.renewed(&signed_in_provider(), NOW, &renewing(&asked)).unwrap();
            assert_eq!((said.as_str(), asked.get()), ("old", 0), "{name}");
        }
        let temp = with_end("still-due", NOW + within - 1);
        let asked = Cell::new(0);
        let said = temp.vault.renewed(&signed_in_provider(), NOW, &renewing(&asked)).unwrap();
        assert_eq!((said.as_str(), asked.get()), ("new", 1));
    }

    #[test]
    fn what_the_board_writes_reaches_the_file_and_touches_no_other_account() {
        let place = Place::new("board-writes", &json!({"old": {"apiKey": "k"}, "other": {"apiKey": "o"}}));
        place.vault.put_api_key("new", "sk").unwrap();
        assert_eq!(place.written()["new"]["apiKey"], json!("sk"));
        place.vault.take_oauth("sub", Map::from_iter([("accessToken".to_string(), json!("t"))])).unwrap();
        assert_eq!(place.written()["sub"]["oauth"]["accessToken"], json!("t"));
        assert_eq!(place.vault.delete("old").unwrap(), Some(json!({"apiKey": "k"})));
        assert!(place.written().get("old").is_none());
        assert_eq!(place.vault.delete("old").unwrap(), None, "what is not there held nothing");
        assert_eq!(place.written()["other"]["apiKey"], json!("o"));
        place.vault.replace(Map::from_iter([("only".to_string(), json!({"apiKey": "x"}))]), "s").unwrap();
        assert_eq!(place.written(), json!({"only": {"apiKey": "x"}}));
        assert!(
            !place.folder.join("provider-secrets.json.unreadable-s").exists(),
            "negative: a document that reads is kept nowhere"
        );
    }

    /// The texts of a file that is there and is no document: a comma too many, half a file, no byte at all, and a list.
    const BROKEN: [&str; 4] = ["{\"a\": {\"apiKey\": \"made-up\"},}", "{\"a\": {\"apiKey\": \"made-up", "", "[]"];

    #[test]
    fn a_file_that_does_not_read_is_changed_by_no_door() {
        let fields = |name: &str| Map::from_iter([(name.to_string(), json!("made-up"))]);
        for (number, text) in BROKEN.iter().enumerate() {
            let place = Place::new(&format!("unread-{number}"), &json!({}));
            let path = place.folder.join("provider-secrets.json");
            fs::write(&path, text).unwrap();
            let vault = &place.vault;
            let doors: [(&str, Result<(), VaultError>); 6] = [
                ("a key set", vault.put_api_key("b", "made-up")),
                ("a sign-in taken", vault.take_oauth("b", fields("accessToken"))),
                ("a cabinet taken", vault.take_cabinet("b", fields("cookie"))),
                ("a cabinet dropped", vault.drop_cabinet("a")),
                ("an account deleted", vault.delete("a").map(drop)),
                ("a change of several steps", vault.takes_changes()),
            ];
            for (door, said) in doors {
                let refusal = AppError::from(said.unwrap_err());
                assert_eq!((refusal.status, refusal.said.map(|said| said.key)), (409, Some(Unread::KEY)), "{door} over {text:?}");
                assert!(!refusal.message.contains("made-up"), "{door}: the refusal says no word of the file");
            }
            assert_eq!(fs::read_to_string(&path).unwrap(), *text, "the file is as it was, to the byte");
        }
    }

    /// The file renamed on the run was taken for one that never was: one key set, and it was the only one left of three.
    #[test]
    fn a_file_that_is_gone_is_written_by_no_door_and_takes_changes_again_once_it_is_back() {
        let fields = |name: &str| Map::from_iter([(name.to_string(), json!("made-up"))]);
        let place = Place::new("keys-gone", &json!({"a": {"apiKey": "k1"}, "b": {"apiKey": "k2"}}));
        let open = provider(json!({"id": "a", "type": "openai"}));
        let opens = || place.vault.field_for(&open, NOW, &no_renewal).map(|field| field.1);
        assert_eq!(opens().as_deref(), Some("Bearer k1"));
        // The folder with it: the lock of a change would make an empty one in its place.
        let aside = place.folder.with_extension("aside");
        fs::rename(&place.folder, &aside).unwrap();
        let vault = &place.vault;
        let doors: [(&str, Result<(), VaultError>); 6] = [
            ("a key set", vault.put_api_key("c", "made-up")),
            ("a sign-in taken", vault.take_oauth("c", fields("accessToken"))),
            ("a cabinet taken", vault.take_cabinet("c", fields("cookie"))),
            ("a cabinet dropped", vault.drop_cabinet("a")),
            ("an account deleted", vault.delete("a").map(drop)),
            ("a change of several steps", vault.takes_changes()),
        ];
        // The folder is back before anything is asserted: a test that fails takes its own folder away, and would abort the rest without one.
        let (opened, made, back) = (opens(), place.folder.exists(), fs::rename(&aside, &place.folder));
        for (door, said) in doors {
            let refusal = AppError::from(said.unwrap_err());
            assert_eq!((refusal.status, refusal.said.map(|said| said.key)), (409, Some(Unread::GONE)), "{door}");
        }
        assert_eq!(opened.as_deref(), Some("Bearer k1"), "the keys it said last go on");
        assert!(!made, "and nothing is made in its place");
        back.unwrap();
        vault.put_api_key("c", "k3").unwrap();
        assert_eq!(place.written(), json!({"a": {"apiKey": "k1"}, "b": {"apiKey": "k2"}, "c": {"apiKey": "k3"}}));
        fs::remove_file(place.folder.join("provider-secrets.json")).unwrap();
        assert_eq!(vault.unread_kept("s").unwrap(), None, "of a file that is gone there is nothing to keep");
        vault.replace(Map::from_iter([("new".to_string(), json!({"apiKey": "x"}))]), "s").unwrap();
        vault.put_api_key("d", "k4").unwrap();
        assert_eq!(
            place.written(),
            json!({"new": {"apiKey": "x"}, "d": {"apiKey": "k4"}}),
            "a load of the settings is a file again"
        );
    }

    #[test]
    fn a_load_of_the_settings_keeps_the_file_that_does_not_read_beside_first() {
        let place = Place::new("unread-replaced", &json!({}));
        let path = place.folder.join("provider-secrets.json");
        fs::write(&path, BROKEN[0]).unwrap();
        let beside = place.folder.join("provider-secrets.json.unreadable-s");
        assert_eq!(place.vault.unread_kept("s").unwrap(), Some(beside.clone()));
        place.vault.replace(Map::from_iter([("new".to_string(), json!({"apiKey": "x"}))]), "t").unwrap();
        assert_eq!(place.written(), json!({"new": {"apiKey": "x"}}));
        assert_eq!(fs::read_to_string(&beside).unwrap(), BROKEN[0], "to the byte, and once");
        assert!(!place.folder.join("provider-secrets.json.unreadable-t").exists());
        place.vault.put_api_key("other", "y").unwrap();
        assert_eq!(place.written()["other"]["apiKey"], json!("y"), "and the document takes changes again");
        fs::write(&path, BROKEN[1]).unwrap();
        place.vault.replace(Map::new(), "u").unwrap();
        let kept = fs::read_to_string(place.folder.join("provider-secrets.json.unreadable-u")).unwrap();
        assert_eq!(kept, BROKEN[1], "a file that broke after it was looked at is kept by the writing itself");
    }

    #[test]
    fn the_keys_the_file_said_last_go_on_opening_the_providers() {
        let place = Place::new("unread-last", &json!({"open": {"apiKey": "k1"}}));
        let path = place.folder.join("provider-secrets.json");
        let open = provider(json!({"id": "open", "type": "openai"}));
        let field = || place.vault.field_for(&open, NOW, &no_renewal).map(|field| field.1);
        assert_eq!(field().as_deref(), Some("Bearer k1"));
        for text in BROKEN {
            fs::write(&path, text).unwrap();
            assert_eq!(field().as_deref(), Some("Bearer k1"), "{text:?}");
        }
        fs::write(&path, r#"{"open": {"apiKey": "k2"}}"#).unwrap();
        assert_eq!(field().as_deref(), Some("Bearer k2"), "repaired, the file is gone by at once");
        let unknown = Place::new("unread-first", &json!({}));
        fs::write(unknown.folder.join("provider-secrets.json"), BROKEN[0]).unwrap();
        assert_eq!(
            unknown.vault.field_for(&open, NOW, &no_renewal),
            None,
            "negative: a file that has not read once opens nothing"
        );
    }

    #[test]
    fn a_token_is_not_renewed_while_its_file_does_not_read_and_goes_on_until_its_end() {
        let (within, config) = (CredentialVault::RENEW_WITHIN, ("https://t/x", "client"));
        let place = with_end("unread-renewal", NOW + within);
        let path = place.folder.join("provider-secrets.json");
        // The provider spends the old refresh token when it gives a new one: asked with no file to keep the new one in, the sign-in is lost.
        let asked = Cell::new(0);
        let renew = renewing(&asked);
        let bearer = |now| place.vault.field_for(&signed_in_provider(), now, &renew).map(|field| field.1);
        let board = |now, force| {
            let said = place.vault.oauth("acc", config, force, now, &renew);
            said.map(|oauth| Coerce::text(oauth.get("accessToken"))).map_err(|error| AppError::from(error).status)
        };
        assert_eq!(bearer(NOW).as_deref(), Some("Bearer old"), "the file reads");
        fs::write(&path, BROKEN[0]).unwrap();
        assert_eq!(bearer(NOW + 1).as_deref(), Some("Bearer old"), "due, and good for a minute yet");
        assert_eq!(bearer(NOW + within), None, "past its end it opens nothing");
        assert_eq!(board(NOW, false).as_deref(), Ok("old"), "not due");
        assert_eq!((board(NOW + 1, false), board(NOW, true)), (Err(409), Err(409)), "due, or asked for: the refusal says why");
        assert_eq!(asked.get(), 0, "the provider is not asked");
        assert_eq!(fs::read_to_string(&path).unwrap(), BROKEN[0], "and the file is as it was");
    }

    #[test]
    fn the_board_s_sign_in_is_renewed_when_it_is_due_or_asked_for() {
        let within = CredentialVault::RENEW_WITHIN;
        let config = ("https://t/x", "client");
        for (name, expires, force, renewed) in [
            ("edge", NOW + within, false, false),
            ("due", NOW + within - 1, false, true),
            ("past", NOW - 5, false, true),
            ("no-end", 0, false, false),
            ("forced", NOW + within * 1000, true, true),
            ("forced-no-end", 0, true, true),
        ] {
            let temp = with_end(&format!("board-{name}"), expires);
            let asked = Cell::new(0);
            let said = temp.vault.oauth("acc", config, force, NOW, &renewing(&asked)).unwrap();
            assert_eq!(asked.get(), u32::from(renewed), "{name}");
            assert_eq!(said["accessToken"], json!(if renewed { "new" } else { "old" }), "{name}");
            assert_eq!(temp.written()["acc"]["oauth"]["accessToken"], json!(if renewed { "new" } else { "old" }), "{name}");
        }
        let asked = Cell::new(0);
        let no_refresh = Place::new("board-no-refresh", &json!({"acc": {"oauth": {"accessToken": "old", "expiresAt": NOW + 1}}}));
        assert_eq!(no_refresh.vault.oauth("acc", config, false, NOW, &renewing(&asked)).unwrap()["accessToken"], json!("old"));
        let no_address = with_end("board-no-address", NOW + 1);
        assert_eq!(
            no_address.vault.oauth("acc", ("", "client"), true, NOW, &renewing(&asked)).unwrap()["accessToken"],
            json!("old")
        );
        assert_eq!(asked.get(), 0, "nothing to renew by, or nowhere to ask");
    }

    #[test]
    fn a_cabinet_session_is_kept_beside_the_key_and_dropped_alone() {
        let place = Place::new("cabinet", &json!({"qwen": {"apiKey": "sk-sp-k"}, "other": {"apiKey": "o"}}));
        place.vault.take_cabinet("qwen", Map::from_iter([("cookie".to_string(), json!("c=1"))])).unwrap();
        assert_eq!(place.written()["qwen"]["apiKey"], json!("sk-sp-k"), "the key stays beside the session");
        assert_eq!(place.written()["qwen"]["cabinet"]["cookie"], json!("c=1"));
        place.vault.drop_cabinet("qwen").unwrap();
        assert_eq!(place.written()["qwen"], json!({"apiKey": "sk-sp-k"}));
        assert_eq!(place.written()["other"]["apiKey"], json!("o"));
        place.vault.drop_cabinet("qwen").unwrap();
        place.vault.drop_cabinet("nobody").unwrap();
        assert_eq!(place.written()["qwen"], json!({"apiKey": "sk-sp-k"}), "dropping what is not there writes nothing");
    }

    #[test]
    fn a_cabinet_entry_left_with_nothing_goes_whole() {
        let place = Place::new("cabinet-only", &json!({"qwen": {"cabinet": {"cookie": "c"}}}));
        place.vault.drop_cabinet("qwen").unwrap();
        assert!(place.written().get("qwen").is_none());
    }

    #[test]
    fn a_token_far_from_its_end_goes_as_it_is() {
        for oauth in [
            json!({"accessToken": "t", "expiresAt": NOW + 60}),
            json!({"accessToken": "t"}),
            json!({"accessToken": "t", "expiresAt": 0}),
        ] {
            let place = Place::new("far-oauth", &json!({"sub": {"oauth": oauth}}));
            assert_eq!(
                place.vault.field_for(&provider(signed_in()), NOW, &no_renewal),
                Some(("Authorization".to_string(), "Bearer t".to_string()))
            );
        }
        let place = Place::new("none", &json!({"sub": {"oauth": {}}, "key": {"apiKey": "k"}}));
        assert_eq!(place.vault.field_for(&provider(signed_in()), NOW, &no_renewal), None);
    }

    #[test]
    fn a_token_near_its_end_is_renewed_and_the_rest_of_the_file_stays() {
        let document = json!({"sub": {"oauth": {"accessToken": "old", "refreshToken": "r1", "expiresAt": NOW + 59, "kept": 1}, "apiKey": "k"}, "other": {"apiKey": "o"}});
        let place = Place::new("renew", &document);
        let asked = Cell::new(0);
        let renew = |url: &str, form: &[(&str, &str)]| {
            asked.set(asked.get() + 1);
            assert_eq!(url, "https://auth/token");
            assert_eq!(form, [("grant_type", "refresh_token"), ("refresh_token", "r1"), ("client_id", "app")]);
            Ok(json!({"access_token": "new", "refresh_token": "r2", "expires_in": 3600}))
        };
        assert_eq!(
            place.vault.field_for(&provider(signed_in()), NOW, &renew),
            Some(("Authorization".to_string(), "Bearer new".to_string()))
        );
        assert_eq!(asked.get(), 1);
        let written = place.written();
        assert_eq!(written["sub"]["oauth"]["refreshToken"], "r2");
        assert_eq!(written["sub"]["oauth"]["expiresAt"], NOW + 3600);
        assert_eq!(written["sub"]["oauth"]["obtainedAt"], NOW);
        assert_eq!(written["sub"]["oauth"]["kept"], 1);
        assert_eq!(written["sub"]["apiKey"], "k");
        assert_eq!(written["other"]["apiKey"], "o");
        let mode = fs::metadata(place.folder.join("provider-secrets.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_refresh_token_the_provider_does_not_rotate_is_kept() {
        let place =
            Place::new("keep", &json!({"sub": {"oauth": {"accessToken": "old", "refreshToken": "r1", "expiresAt": NOW}}}));
        let renew = |_: &str, _: &[(&str, &str)]| Ok(json!({"access_token": "new"}));
        assert!(place.vault.field_for(&provider(signed_in()), NOW, &renew).is_some());
        let written = place.written();
        assert_eq!(written["sub"]["oauth"]["refreshToken"], "r1");
        assert_eq!(written["sub"]["oauth"]["expiresAt"], NOW);
    }

    #[test]
    fn a_renewal_that_fails_is_no_sign_in_and_spends_nothing() {
        let document = json!({"sub": {"oauth": {"accessToken": "old", "refreshToken": "r1", "expiresAt": NOW}}});
        let place = Place::new("fail", &document);
        let refused = |_: &str, _: &[(&str, &str)]| Err(io::Error::other("refused"));
        assert_eq!(place.vault.field_for(&provider(signed_in()), NOW, &refused), None);
        let empty = |_: &str, _: &[(&str, &str)]| Ok(json!({}));
        assert_eq!(place.vault.field_for(&provider(signed_in()), NOW, &empty), None);
        assert_eq!(place.written(), document);
    }

    #[test]
    fn with_nothing_to_renew_by_the_old_token_goes_on() {
        let place = Place::new("no-refresh", &json!({"sub": {"oauth": {"accessToken": "old", "expiresAt": NOW}}}));
        assert_eq!(
            place.vault.field_for(&provider(signed_in()), NOW, &no_renewal),
            Some(("Authorization".to_string(), "Bearer old".to_string()))
        );
        let place =
            Place::new("no-address", &json!({"sub": {"oauth": {"accessToken": "old", "refreshToken": "r", "expiresAt": NOW}}}));
        let bare = json!({"id": "sub", "authMode": "oauth", "accountType": "openai-subscription"});
        assert_eq!(
            place.vault.field_for(&provider(bare), NOW, &no_renewal),
            Some(("Authorization".to_string(), "Bearer old".to_string()))
        );
    }
}
