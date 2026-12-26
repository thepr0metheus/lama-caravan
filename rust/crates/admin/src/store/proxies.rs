//! `agent-proxies.json`: the document the board is drawn from. A change of it is one step in its writers' turn: the file read, the change
//! made on what it holds then, the text written (issue #107). Read in one place and written in another, a change wrote its copy over one
//! saved in the meantime: a router saved while a report rewrote the outputs was lost. Nothing is written when a change changed nothing, or
//! when the file holds its text already: no write and no copy, though a watched board's tick asks every 5 s. The read upgrades the pre-rename schema in place. While the file does not read, what it said last is the
//! document, and no change of it is taken (`TurnedFile`, issue #769).

use super::turn::{HeldDocument, TurnedFile, WritersTurn};
use files::Look;
use rules::{AppError, PythonJson};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a changed document passes before the file takes it: the controller's rules of the document, which the store does not know
/// (`ProxiesConfig`).
pub trait ProxyDoor {
    /// The document while there is no file.
    fn empty(&self) -> Value;

    /// `payload`, changed from `before` — the file's own —, made fit for the file; a refusal leaves the file as it is.
    fn pass(&self, before: &Value, payload: &mut Value) -> Result<(), AppError>;
}

/// The proxy document. It is written by the panel AND read by a separate proxy process that watches the file.
pub struct ProxyStore {
    file: TurnedFile,
}

impl ProxyStore {
    const LEGACY_ROUTER_ID: &'static str = "sb:default";
    /// What a route's router is by default.
    pub const DEFAULT_ROUTER_ID: &'static str = "router:default";
    /// The store of the file at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { file: TurnedFile::new(path, None) }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        self.file.path()
    }

    /// Its writers' turn: a change of the pools' file takes it inside its own (`CloudStore`).
    pub fn turn(&self) -> Arc<WritersTurn> {
        self.file.turn()
    }

    /// The file as those who go by it see it: the document in force, and why the file does not read when it does not.
    pub fn look(&self) -> Look {
        self.file.look()
    }

    /// The document in force, schema-upgraded; `default` when there is none: no file, or one that has not read once (`Look::unknown`).
    pub fn payload(&self, default: Value) -> Value {
        self.look().document.map_or(default, |document| Self::upgrade((*document).clone()))
    }

    /// One change of the document, whole, in the writers' turn: `edit` is given what the file holds now, not a copy read before, and the
    /// file takes what it leaves, past `door`. An edit that changes nothing writes nothing, nor does one whose text the file holds already
    /// — no write and no copy —, nor a refusal of the edit or of the door. `edit` works on the document alone: what it needs of the fleet
    /// or of another document is read before the change, so that no lock is taken while this turn is held.
    pub fn change<R>(&self, door: &dyn ProxyDoor, edit: impl FnOnce(&mut Value) -> Result<R, AppError>) -> Result<R, AppError> {
        self.change_then(door, edit, |_| ())
    }

    /// The same, and `then` is told in the same turn once the file holds the document (`TurnedFile::change_then`).
    pub fn change_then<R>(
        &self,
        door: &dyn ProxyDoor,
        edit: impl FnOnce(&mut Value) -> Result<R, AppError>,
        then: impl FnOnce(&R),
    ) -> Result<R, AppError> {
        let edit = |held: Option<&HeldDocument>| {
            let before = held.map_or_else(|| door.empty(), |held| Self::upgrade(held.document.clone()));
            let mut payload = before.clone();
            let said = edit(&mut payload)?;
            if payload == before {
                return Ok((None, said));
            }
            door.pass(&before, &mut payload)?;
            Ok((Some(Self::text_of(&payload)), said))
        };
        self.file.change_then(edit, then)
    }

    /// The file, for a settings import: it brings the document as it was exported, without normalization.
    pub const fn file(&self) -> &TurnedFile {
        &self.file
    }

    /// Human-readable JSON with a final newline, also used for a change of format at startup.
    pub(crate) fn text_of(payload: &Value) -> String {
        let mut text = PythonJson::indented_letters(payload);
        text.push('\n');
        text
    }

    /// Pre-rename `switchboard` schema to `router`, idempotent: a file already in the new shape has nothing left to match.
    pub fn upgrade(mut payload: Value) -> Value {
        let Some(fields) = payload.as_object_mut() else {
            return payload;
        };
        if !fields.contains_key("routers")
            && fields.get("switchboards").is_some_and(Value::is_array)
            && let Some(routers) = fields.shift_remove("switchboards")
        {
            fields.insert("routers".to_string(), routers);
        }
        for router in fields.get_mut("routers").and_then(Value::as_array_mut).into_iter().flatten() {
            if router.get("id").and_then(Value::as_str) == Some(Self::LEGACY_ROUTER_ID) {
                router["id"] = json!(Self::DEFAULT_ROUTER_ID);
            }
        }
        for route in fields.get_mut("routes").and_then(Value::as_array_mut).into_iter().flatten() {
            let Some(row) = route.as_object_mut() else {
                continue;
            };
            if !row.contains_key("routerId")
                && let Some(said) = row.shift_remove("switchboardId")
            {
                row.insert("routerId".to_string(), said);
            }
            if row.get("routerId").and_then(Value::as_str) == Some(Self::LEGACY_ROUTER_ID) {
                row.insert("routerId".to_string(), json!(Self::DEFAULT_ROUTER_ID));
            }
        }
        payload
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;
    use std::collections::BTreeMap;
    use std::os::unix::fs::MetadataExt;
    use std::sync::Arc;
    use std::time::Duration;

    /// A test door that discards a transient field before writing.
    struct Deriving;

    impl ProxyDoor for Deriving {
        fn empty(&self) -> Value {
            json!({"routes": [], "routers": []})
        }

        fn pass(&self, _before: &Value, payload: &mut Value) -> Result<(), AppError> {
            payload.as_object_mut().unwrap().shift_remove("temporary");
            Ok(())
        }
    }

    /// A door that refuses every change.
    struct Refusing;

    impl ProxyDoor for Refusing {
        fn empty(&self) -> Value {
            json!({})
        }

        fn pass(&self, _before: &Value, _payload: &mut Value) -> Result<(), AppError> {
            Err(AppError::new("refused by the door"))
        }
    }

    /// The folder's files, each with what it holds, and the inode the document stands on: a write replaces the file, and its inode.
    fn look(folder: &Path, store: &ProxyStore) -> (BTreeMap<String, Vec<u8>>, u64) {
        let files = std::fs::read_dir(folder).unwrap().flatten();
        let held = files.map(|file| (file.file_name().to_string_lossy().into_owned(), std::fs::read(file.path()).unwrap()));
        (held.collect(), std::fs::metadata(store.path()).unwrap().ino())
    }

    fn document() -> Value {
        json!({"routes": [], "routers": [{"id":"r","outputs":[{"id":"mm:a"}]}]})
    }

    fn set(place: &mut Value, to: &Value) -> Result<(), AppError> {
        place.clone_from(to);
        Ok(())
    }

    #[test]
    fn a_change_that_changes_nothing_writes_no_byte_and_keeps_no_copy() {
        let folder = TestFolder::new("proxy-store-nothing");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        store.change(&Deriving, |payload| set(payload, &document())).unwrap();
        let before = look(&folder.path, &store);
        store.change(&Deriving, |_| Ok(())).unwrap();
        store.change(&Deriving, |payload| set(payload, &document())).unwrap();
        // A change the door undoes must not replace the file either.
        store.change(&Deriving, |payload| set(&mut payload["temporary"], &json!(true))).unwrap();
        let after = look(&folder.path, &store);
        assert_eq!(after.1, before.1, "the file is not replaced");
        assert!(after.0 == before.0, "no byte written and no copy kept: {:?}", after.0.keys().collect::<Vec<_>>());
        store.change(&Deriving, |payload| set(&mut payload["routes"], &json!([{"id": "c1"}]))).unwrap();
        let changed = look(&folder.path, &store);
        assert_ne!(changed.1, before.1, "negative: a change that changes something replaces the file");
        assert_eq!(changed.0.len(), 1);
    }

    #[test]
    fn a_file_written_by_another_hand_is_not_rewritten_by_a_change_that_changes_nothing() {
        let folder = TestFolder::new("proxy-store-other-hand");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        // Compact, as a hand or an older release leaves it: not the store's own text for the same document.
        std::fs::write(store.path(), document().to_string()).unwrap();
        let before = look(&folder.path, &store);
        store.change(&Deriving, |_| Ok(())).unwrap();
        store.change(&Deriving, |payload| set(payload, &document())).unwrap();
        assert!(
            look(&folder.path, &store) == before,
            "a change that changes nothing writes nothing, whatever text the file holds"
        );
        store.change(&Deriving, |payload| set(&mut payload["routes"], &json!([{"id": "c1"}]))).unwrap();
        assert_ne!(look(&folder.path, &store).1, before.1, "negative: a change does");
    }

    #[test]
    fn a_refused_change_writes_nothing() {
        let folder = TestFolder::new("proxy-store-refused");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        store.change(&Deriving, |payload| set(payload, &document())).unwrap();
        let before = look(&folder.path, &store);
        let by_edit = store.change(&Deriving, |payload| {
            payload["routes"] = json!([{"id": "c1"}]);
            Err::<(), _>(AppError::new("refused by the edit"))
        });
        assert_eq!(by_edit.unwrap_err().message, "refused by the edit");
        let by_door = store.change(&Refusing, |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
        assert_eq!(by_door.unwrap_err().message, "refused by the door");
        assert!(look(&folder.path, &store) == before, "a refusal writes nothing and keeps no copy");
    }

    #[test]
    fn a_change_asked_inside_another_is_refused_and_does_not_wait_for_itself() {
        let folder = TestFolder::new("proxy-store-inside");
        let store = Arc::new(ProxyStore::new(folder.path.join("agent-proxies.json")));
        let (tell, heard) = std::sync::mpsc::channel();
        let outer = Arc::clone(&store);
        std::thread::spawn(move || {
            let said = outer.change(&Deriving, |payload| {
                let inside = outer.change(&Deriving, |_| Ok(()));
                payload["routes"] = json!([{"id": "outer"}]);
                Ok(inside.map_err(|error| error.message))
            });
            drop(tell.send(said.map_err(|error| error.message)));
        });
        let said = heard.recv_timeout(Duration::from_secs(10)).expect("the change inside another waited for itself");
        assert_eq!(said, Ok(Err("agent-proxies.json: a change asked inside another would wait for itself".to_string())));
        assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "outer"}]), "the outer change is written");
        store.change(&Deriving, |payload| set(&mut payload["routes"], &json!([]))).unwrap();
        assert_eq!(store.payload(json!({}))["routes"], json!([]), "and the turn is given back for the next one");
    }

    /// A comma too many in the clients' file, and the next change of any client left one client of four: the caravan's own writers change it with no hand (#769).
    #[test]
    fn a_file_that_does_not_read_keeps_the_last_clients_in_force_and_takes_no_change() {
        let folder = TestFolder::new("proxy-store-unread");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        let change = || store.change(&Deriving, |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
        change().unwrap();
        for broken in ["{\"routes\": [{\"id\": \"c1\"},]}", "{\"routes\": [", "", "[]"] {
            std::fs::write(store.path(), broken).unwrap();
            let before = look(&folder.path, &store);
            let refused = store.change(&Deriving, |payload| set(&mut payload["routes"], &json!([]))).unwrap_err();
            assert_eq!((refused.status, refused.said.unwrap().key), (409, files::Unread::KEY), "{broken:?}");
            assert!(look(&folder.path, &store) == before, "{broken:?}: no byte written and no copy made");
            assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "c1"}]), "{broken:?}: what the file said last");
            assert!(store.look().unread.is_some_and(|unread| unread.file == "agent-proxies.json"), "{broken:?}");
        }
        std::fs::write(store.path(), "{\"routes\": [{\"id\": \"c2\"}]}").unwrap();
        assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "c2"}]), "repaired, it is in force with no start");
        change().unwrap();
        assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "c1"}]), "and takes changes");
    }

    #[test]
    fn a_file_that_has_not_read_once_is_not_an_empty_list() {
        let folder = TestFolder::new("proxy-store-unknown");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        assert!(store.look().unknown().is_none(), "negative: no file is a first start");
        // A link to itself: it is there, and it does not read — for root as for anyone.
        std::os::unix::fs::symlink("agent-proxies.json", store.path()).unwrap();
        assert!(store.look().unknown().is_some());
        let refused = store.change(&Deriving, |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
        assert_eq!(refused.unwrap_err().status, 409);
        assert!(std::fs::symlink_metadata(store.path()).unwrap().file_type().is_symlink(), "the file is not written over");
    }

    #[test]
    fn an_import_writes_only_a_text_the_file_does_not_hold() {
        let folder = TestFolder::new("proxy-store-replace");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        store.file().replace("s", |_| Ok("{}\n".to_string())).unwrap();
        let before = look(&folder.path, &store);
        store.file().replace("s", |held| Ok(format!("{}\n", held.unwrap()))).unwrap();
        assert!(look(&folder.path, &store) == before, "the text the file holds already: no write");
        store.file().replace("s", |_| Ok("{\"routes\": []}\n".to_string())).unwrap();
        assert_ne!(look(&folder.path, &store).1, before.1, "negative: another text is written");
    }
}
