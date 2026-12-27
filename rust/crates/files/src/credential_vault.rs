//! What opens a provider, read when it is sent, and an OAuth token renewed (`renewal`).
//!
//! Refresh tokens rotate: letting two processes renew one at once destroys the other's copy. Per-account file locks serialize a renewal, and a
//! short document lock merges writes for unrelated accounts. Every write re-reads the document under
//! that lock: a writer that read it, changed one entry and wrote it all back without the lock put a spent refresh token back whenever a
//! renewal landed in between, and the subscription needed a new login.
//!
//! A document that is there and does not read is changed by nobody: read as an empty one, it lost every key but the one a person was entering, with no
//! copy of the others (issue #769). What it said last goes on opening the providers until it is repaired.

use crate::atomic::AtomicFile;
use crate::followed::FollowedFile;
use crate::reading::Unread;
use crate::unreadable::Unreadable;
use memory::Memory;
use os::FileLock;
use renewal::{Asked, Patience};
use rules::{AppError, CloudProvider, Coerce, PythonJson};
use serde_json::{Map, Value, json};
use sign_in::SignIn;
use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

mod memory;
mod renewal;
mod sign_in;

pub use memory::Obstacle;

/// A field to send: its name and its value.
pub type AuthField = (String, String);

/// What asks for a new token: it gets the address and the form, and what comes back is the provider's JSON.
pub type TokenRequest<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> io::Result<Value>;

/// Why the document was not changed, or a token not renewed.
#[derive(Debug)]
pub enum VaultError {
    /// The document is there and does not read.
    Unread(Unread),
    /// The disk, or the provider that renews a token, as it says it.
    Failed(io::Error),
    /// A token is not renewed, and its provider was not asked.
    Obstacle(Obstacle),
}

/// Why, for a log and for the refusal of a request.
impl fmt::Display for VaultError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(unread) => unread.fmt(to),
            Self::Failed(error) => error.fmt(to),
            Self::Obstacle(obstacle) => obstacle.fmt(to),
        }
    }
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

impl From<Obstacle> for VaultError {
    fn from(obstacle: Obstacle) -> Self {
        Self::Obstacle(obstacle)
    }
}

impl From<VaultError> for AppError {
    fn from(error: VaultError) -> Self {
        match error {
            VaultError::Unread(unread) => unread.refusal(),
            VaultError::Failed(error) => Self::with_status(error.to_string(), 500),
            VaultError::Obstacle(obstacle) => Self::with_status(format!("the sign-in is not renewed: {obstacle}"), 503),
        }
    }
}

/// The credential document, and what this program knows of its sign-ins beside it.
#[derive(Debug)]
pub struct CredentialVault {
    file: Arc<FollowedFile>,
    memory: Memory,
    patience: Patience,
}

impl CredentialVault {
    /// The document in `file`. A program has one of them: a second would not know of a sign-in the first could not write.
    pub fn over(file: Arc<FollowedFile>) -> Self {
        Self { file, memory: Memory::default(), patience: Patience::USUAL }
    }

    /// The file of the lock of one account's renewal, or of the document's writers: beside the document, named after it.
    fn lock_file(&self, suffix: &str) -> PathBuf {
        let path = self.file.path();
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        path.with_file_name(format!("{name}{suffix}.lock"))
    }

    fn lock(&self, suffix: &str) -> io::Result<FileLock> {
        FileLock::exclusive(&self.lock_file(suffix))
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

    /// Whether the document may be changed now. Asked before the first step of a change that has more of them than the document's own: one refused in
    /// the middle has changed half.
    pub fn takes_changes(&self) -> Result<(), VaultError> {
        self.document().map(drop).map_err(VaultError::from)
    }

    /// The field `provider`'s request goes with; `None` for no usable credential. `renew` asks for a new token: it gets the address and the
    /// form, and what comes back is the provider's JSON. A credential that expired and cannot be renewed is no working sign-in, and the error says why.
    pub fn field_for(
        &self,
        provider: &CloudProvider,
        now: i64,
        renew: TokenRequest<'_>,
    ) -> Result<Option<AuthField>, VaultError> {
        if provider.oauth {
            return Ok(self.renewed(&Asked::by_request(provider, now), renew)?.field());
        }
        let look = self.file.look_soon();
        let entry = look.document.as_ref().and_then(|document| document.get(&provider.credential_account_id));
        let key = match entry {
            Some(Value::String(key)) => key.clone(),
            Some(entry @ Value::Object(_)) => Coerce::text(entry.get("apiKey")),
            _ => String::new(),
        };
        let (field, prefix) = provider.key_field();
        Ok((!key.is_empty()).then(|| (field.to_string(), format!("{prefix}{key}"))))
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

    /// The tokens a sign-in just took. They wait for no renewal: one that is under way writes over the sign-in it renews and over no other.
    pub fn take_oauth(&self, account: &str, oauth: Map<String, Value>) -> Result<(), VaultError> {
        self.put_field(account, "oauth", Value::Object(oauth))?;
        // One that waited here to be written is of no use any more: let go now, it is in nobody's way.
        drop(self.settle(account));
        Ok(())
    }

    /// One account's API key set.
    pub fn put_api_key(&self, account: &str, key: &str) -> Result<(), VaultError> {
        self.put_field(account, "apiKey", json!(key))
    }

    /// The cabinet session an account just took: the entry's other fields — an API key — stay.
    pub fn take_cabinet(&self, account: &str, cabinet: Map<String, Value>) -> Result<(), VaultError> {
        self.put_field(account, "cabinet", Value::Object(cabinet))
    }

    /// The cabinet session removed, the rest of the entry kept: a plan account holds an API key beside it. An entry left
    /// with nothing goes whole.
    pub fn drop_cabinet(&self, account: &str) -> Result<(), VaultError> {
        let _held = self.lock_to_change(".write")?;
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

    /// This registration removed, never another login of its identity; what it held, or `None` when it held nothing. A renewal is not waited for: one that
    /// is under way finds no sign-in to write over.
    pub fn delete(&self, account: &str) -> Result<Option<Value>, VaultError> {
        let _held = self.lock_to_change(".write")?;
        let Some(mut document) = self.document()? else {
            return Ok(None);
        };
        let Some(mut removed) = document.remove(account) else {
            return Ok(None);
        };
        self.write_document(document)?;
        if let Some(unsaved) = self.memory.unsaved(account) {
            self.memory.let_go(account, &unsaved.given);
            // The sign-in that is ended at its provider is the newest one: the other is spent.
            unsaved.put_into(&mut removed);
        }
        Ok(Some(removed))
    }

    /// What `delete` removed in its place again: the change it was the first step of did not go through. An entry made since stays.
    pub fn put_back(&self, account: &str, entry: &Value) -> Result<(), VaultError> {
        let _held = self.lock_to_change(".write")?;
        // absent-ok: a document that is not there takes the entry as its first one.
        let mut document = self.document()?.unwrap_or_default();
        if document.contains_key(account) {
            return Ok(());
        }
        document.insert(account.to_string(), entry.clone());
        Ok(self.write_document(document)?)
    }

    /// The account's sign-in, renewed first when it is about to end (or always, when `force`). `token_url` empty, or a sign-in with no refresh
    /// token, cannot be renewed: what is kept is the answer. While a new one could not be kept, the one there is is the answer until its end.
    pub fn oauth(
        &self,
        account: &str,
        config: (&str, &str),
        force: bool,
        now: i64,
        renew: TokenRequest<'_>,
    ) -> Result<Map<String, Value>, VaultError> {
        let (token_url, client_id) = config;
        self.renewed(&Asked { account, token_url, client_id, force, now }, renew).map(SignIn::into_fields)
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
        let field = |account: Value| place.vault.field_for(&provider(account), NOW, &no_renewal).unwrap();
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
        let within = SignIn::RENEW_WITHIN;
        for (name, left, renewed) in [("edge", within, false), ("inside", within - 1, true), ("far", within * 1000, false)] {
            let temp = with_end(name, NOW + left);
            let asked = Cell::new(0);
            let said = temp.vault.field_for(&signed_in_provider(), NOW, &renewing(&asked)).unwrap();
            let token = if renewed { "Bearer new" } else { "Bearer old" };
            assert_eq!(said.map(|field| field.1), Some(token.to_string()), "{name}");
            assert_eq!(asked.get(), u32::from(renewed), "{name}");
        }
    }

    #[test]
    fn a_token_that_names_no_end_or_an_empty_one_is_not_renewed() {
        let temp = with_end("no-end", 0);
        let asked = Cell::new(0);
        let said = temp.vault.field_for(&signed_in_provider(), NOW, &renewing(&asked)).unwrap();
        assert_eq!(said.map(|field| field.1), Some("Bearer old".to_string()));
        assert_eq!(asked.get(), 0, "a token that names no end does not expire");
        let temp =
            Place::new("empty", &json!({"acc": {"oauth": {"accessToken": "", "refreshToken": "r", "expiresAt": NOW + 1}}}));
        let said = temp.vault.field_for(&signed_in_provider(), NOW, &renewing(&asked)).unwrap();
        assert_eq!(said, None, "no token is no sign-in");
        assert_eq!(asked.get(), 0);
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

    /// Whoever takes an account off and cannot end that puts its key back, and a person may have set another one meanwhile.
    #[test]
    fn what_was_removed_is_put_back_in_an_empty_place_and_over_no_newer_key() {
        let place = Place::new("put-back", &json!({"a": {"apiKey": "old"}, "b": {"apiKey": "kept"}}));
        let removed = place.vault.delete("a").unwrap().unwrap();
        place.vault.put_back("a", &removed).unwrap();
        assert_eq!(place.written(), json!({"a": {"apiKey": "old"}, "b": {"apiKey": "kept"}}));
        place.vault.delete("a").unwrap();
        place.vault.put_api_key("a", "new").unwrap();
        place.vault.put_back("a", &removed).unwrap();
        assert_eq!(place.written(), json!({"a": {"apiKey": "new"}, "b": {"apiKey": "kept"}}));
    }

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
        let opens = || place.vault.field_for(&open, NOW, &no_renewal).unwrap().map(|field| field.1);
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
        let field = || place.vault.field_for(&open, NOW, &no_renewal).unwrap().map(|field| field.1);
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
            unknown.vault.field_for(&open, NOW, &no_renewal).unwrap(),
            None,
            "negative: a file that has not read once opens nothing"
        );
    }

    #[test]
    fn a_token_is_not_renewed_while_its_file_does_not_read_and_goes_on_until_its_end() {
        let (within, config) = (SignIn::RENEW_WITHIN, ("https://t/x", "client"));
        let place = with_end("unread-renewal", NOW + within);
        let path = place.folder.join("provider-secrets.json");
        // The provider spends the old refresh token when it gives a new one: asked with no file to keep the new one in, the sign-in is lost.
        let asked = Cell::new(0);
        let renew = renewing(&asked);
        let bearer = |now| place.vault.field_for(&signed_in_provider(), now, &renew).map(|field| field.unwrap().1);
        let board = |now, force| {
            let said = place.vault.oauth("acc", config, force, now, &renew);
            said.map(|oauth| Coerce::text(oauth.get("accessToken"))).map_err(|error| AppError::from(error).status)
        };
        assert_eq!(bearer(NOW).unwrap(), "Bearer old", "the file reads");
        fs::write(&path, BROKEN[0]).unwrap();
        assert_eq!(bearer(NOW + 1).unwrap(), "Bearer old", "due, and good for a minute yet");
        let refused = bearer(NOW + within).unwrap_err().to_string();
        assert!(refused.starts_with("provider-secrets.json does not read ("), "past its end it opens nothing: {refused}");
        assert_eq!((board(NOW, false).as_deref(), board(NOW + 1, false).as_deref()), (Ok("old"), Ok("old")), "not due, and due");
        assert_eq!((board(NOW + within, false), board(NOW, true)), (Err(409), Err(409)), "ended, or refused by the provider");
        assert_eq!(asked.get(), 0, "the provider is not asked");
        assert_eq!(fs::read_to_string(&path).unwrap(), BROKEN[0], "and the file is as it was");
    }

    #[test]
    fn the_board_s_sign_in_is_renewed_when_it_is_due_or_asked_for() {
        let within = SignIn::RENEW_WITHIN;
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
                place.vault.field_for(&provider(signed_in()), NOW, &no_renewal).unwrap(),
                Some(("Authorization".to_string(), "Bearer t".to_string()))
            );
        }
        let place = Place::new("none", &json!({"sub": {"oauth": {}}, "key": {"apiKey": "k"}}));
        assert_eq!(place.vault.field_for(&provider(signed_in()), NOW, &no_renewal).unwrap(), None);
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
            place.vault.field_for(&provider(signed_in()), NOW, &renew).unwrap(),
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
        assert!(place.vault.field_for(&provider(signed_in()), NOW, &renew).unwrap().is_some());
        assert_eq!(place.written()["sub"]["oauth"]["refreshToken"], "r1");
    }

    /// Issue #787: a new token whose provider did not say its end kept the end of the one before, and every request asked for another.
    #[test]
    fn a_new_token_whose_end_is_not_said_is_good_for_an_hour() {
        for said in [
            json!({}),
            json!({"expires_in": null}),
            json!({"expires_in": 0}),
            json!({"expires_in": -5}),
            json!({"expires_in": "soon"}),
        ] {
            for left in [-3_600, 0, 59] {
                let place = with_end("no-said-end", NOW + left);
                let asked = Cell::new(0);
                let renew = |_: &str, _: &[(&str, &str)]| {
                    asked.set(asked.get() + 1);
                    let mut tokens = said.clone();
                    Coerce::put(&mut tokens, "access_token", json!(format!("new{}", asked.get())));
                    Ok(tokens)
                };
                let token = |now: i64| place.vault.field_for(&signed_in_provider(), now, &renew).unwrap().unwrap().1;
                assert_eq!([NOW, NOW + 1, NOW + 3_540].map(token), ["Bearer new1"; 3], "{said}, {left} s left");
                assert_eq!(place.written()["acc"]["oauth"]["expiresAt"], NOW + 3_600, "{said}, {left} s left");
                assert_eq!(
                    (token(NOW + 3_541).as_str(), asked.get()),
                    ("Bearer new2", 2),
                    "{said}: near that end it is renewed as any"
                );
            }
        }
    }

    #[test]
    fn a_renewal_that_fails_is_no_sign_in_and_spends_nothing() {
        let document = json!({"sub": {"oauth": {"accessToken": "old", "refreshToken": "r1", "expiresAt": NOW}}});
        let place = Place::new("fail", &document);
        let refused = |_: &str, _: &[(&str, &str)]| Err(io::Error::other("refused"));
        let empty = |_: &str, _: &[(&str, &str)]| Ok(json!({}));
        let why = |renew: TokenRequest<'_>| place.vault.field_for(&provider(signed_in()), NOW, renew).unwrap_err().to_string();
        assert_eq!((why(&refused), why(&empty)), ("refused".to_string(), "the renewal returned no access token".to_string()));
        assert_eq!(place.written(), document);
    }

    #[test]
    fn with_nothing_to_renew_by_the_old_token_goes_on() {
        let place = Place::new("no-refresh", &json!({"sub": {"oauth": {"accessToken": "old", "expiresAt": NOW}}}));
        assert_eq!(
            place.vault.field_for(&provider(signed_in()), NOW, &no_renewal).unwrap(),
            Some(("Authorization".to_string(), "Bearer old".to_string()))
        );
        let place =
            Place::new("no-address", &json!({"sub": {"oauth": {"accessToken": "old", "refreshToken": "r", "expiresAt": NOW}}}));
        let bare = json!({"id": "sub", "authMode": "oauth", "accountType": "openai-subscription"});
        assert_eq!(
            place.vault.field_for(&provider(bare), NOW, &no_renewal).unwrap(),
            Some(("Authorization".to_string(), "Bearer old".to_string()))
        );
    }
}
