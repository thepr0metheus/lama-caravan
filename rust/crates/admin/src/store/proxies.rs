//! `agent-proxies.json`: the document the board is drawn from. A change of it is one step in its writers' turn: the file read, the change
//! made on what it holds then, the text written (issue #107). Read in one place and written in another, a change wrote its copy over one
//! saved in the meantime: a router saved while a report rewrote the outputs was lost. Nothing is written when a change changed nothing, or
//! when the file holds its text already: no write and no copy, though a watched board's tick asks every 5 s. Its write is the graph's only
//! protection: the file is backed up before a write whenever the copy on disk still has graph nodes, and a payload with NO graph does not
//! overwrite a file that HAS one. The read upgrades the pre-rename schema in place.

use super::base::Unreadable;
use files::AtomicFile;
use rules::{AppError, Coerce, PythonJson};
use serde_json::{Value, json};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

/// What a changed document passes before the file takes it: the controller's rules of the document, which the store does not know
/// (`ProxiesConfig`).
pub trait ProxyDoor {
    /// The document while there is no file, or none that reads.
    fn empty(&self) -> Value;

    /// `payload`, changed from `before` — the file's own —, made fit for the file; a refusal leaves the file as it is.
    fn pass(&self, before: &Value, payload: &mut Value) -> Result<(), AppError>;
}

/// The writers' turn: one change of the file at a time, from its read to its write. A change asked inside another, on the thread that
/// holds the turn, is refused: it would wait for itself, and every writer after it would wait too.
#[derive(Default)]
struct WritersTurn {
    lock: Mutex<()>,
    holder: Mutex<Option<ThreadId>>,
}

impl WritersTurn {
    fn take(&self) -> Result<HeldTurn<'_>, AppError> {
        let me = std::thread::current().id();
        let inside = *self.holder() == Some(me);
        if inside {
            return Err(AppError::with_status("agent-proxies.json: a change asked inside another would wait for itself", 500));
        }
        let lock = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        *self.holder() = Some(me);
        Ok(HeldTurn { turn: self, _lock: lock })
    }

    fn holder(&self) -> MutexGuard<'_, Option<ThreadId>> {
        self.holder.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The turn while a change holds it: given back on every way out of the change, a refusal and a panic too.
struct HeldTurn<'turn> {
    turn: &'turn WritersTurn,
    _lock: MutexGuard<'turn, ()>,
}

impl Drop for HeldTurn<'_> {
    fn drop(&mut self) {
        *self.turn.holder() = None;
    }
}

/// The proxy document. It is read per call, not held: it is written by the panel AND read by a separate proxy process that watches the file's mtime.
pub struct ProxyStore {
    path: PathBuf,
    turn: WritersTurn,
}

impl ProxyStore {
    const LEGACY_ROUTER_ID: &'static str = "sb:default";
    /// What a route's router is by default.
    pub const DEFAULT_ROUTER_ID: &'static str = "router:default";
    /// What a timestamped copy is called.
    const BACKUP_SUFFIX: &'static str = "bak-graph";
    /// How many of those to keep: a copy per save, never removed, left 13 678 of them beside the file (2026-09-20).
    const BACKUPS_KEPT: usize = 20;

    /// The store of the file at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { path, turn: WritersTurn::default() }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The document as stored, schema-upgraded. `default` when unreadable: a file we cannot parse, or one of the wrong shape, is kept once under `.unreadable-<stamp>`, as the next write would replace it.
    pub fn payload(&self, default: Value, stamp: &str) -> Value {
        // A file that does not read shows as none, as it always did; a change refuses it (`held`).
        let held = std::fs::read(&self.path).ok();
        self.document(held.as_deref(), default, stamp)
    }

    /// One change of the document, whole, in the writers' turn: `edit` is given what the file holds now, not a copy read before, and the
    /// file takes what it leaves, past `door`. An edit that changes nothing writes nothing, nor does one whose text the file holds already
    /// — no write and no copy —, nor a refusal of the edit or of the door. `edit` works on the document alone: what it needs of the fleet
    /// or of another document is read before the change, so that no lock is taken while this turn is held.
    pub fn change<R>(
        &self,
        door: &dyn ProxyDoor,
        stamp: &str,
        edit: impl FnOnce(&mut Value) -> Result<R, AppError>,
    ) -> Result<R, AppError> {
        let _turn = self.turn.take()?;
        let held = self.held()?;
        let before = self.document(held.as_deref(), door.empty(), stamp);
        let mut payload = before.clone();
        let said = edit(&mut payload)?;
        if payload != before {
            door.pass(&before, &mut payload)?;
            self.keep(held.as_deref(), &before, payload, stamp)?;
        }
        Ok(said)
    }

    /// The file replaced by the text `text_of` makes of what it holds, in the writers' turn: a settings import, which brings the file as it
    /// was exported, past no door and no graph protection. Not written when the file holds that text already.
    pub fn replace(&self, text_of: impl FnOnce(Option<&[u8]>) -> Result<String, AppError>) -> Result<(), AppError> {
        let _turn = self.turn.take()?;
        let held = self.held()?;
        let text = text_of(held.as_deref())?;
        if held.as_deref() == Some(text.as_bytes()) {
            return Ok(());
        }
        AtomicFile::write(&self.path, text.as_bytes()).map_err(Self::unwritten)
    }

    /// The file's bytes; `None` while there is no file. One that is there and does not read refuses the change: written over, it would be
    /// lost as if it had held nothing.
    fn held(&self) -> Result<Option<Vec<u8>>, AppError> {
        match std::fs::read(&self.path) {
            Ok(raw) => Ok(Some(raw)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(AppError::with_status(format!("{} does not read: {error}", self.path.display()), 500)),
        }
    }

    /// What `held` says, schema-upgraded; `default` for no file, and for one that does not parse or holds no object — kept beside it.
    fn document(&self, held: Option<&[u8]>, default: Value, stamp: &str) -> Value {
        let Some(raw) = held else {
            return default;
        };
        match serde_json::from_slice::<Value>(raw) {
            Ok(document) if document.is_object() => Self::upgrade(document),
            _ => {
                Unreadable::keep(&self.path, stamp);
                default
            }
        }
    }

    /// `payload` to the file — given back the graph the file has, when it lost its own —, unless the file holds that very text; the file
    /// kept beside itself first while it has graph nodes. `before` is what `held` says. Indented, UTF-8 as itself, with a trailing
    /// newline: this document is read by a person during an incident and by `git diff` afterwards.
    fn keep(&self, held: Option<&[u8]>, before: &Value, payload: Value, stamp: &str) -> Result<(), AppError> {
        let graphed = !Self::graph_nodes(before).is_empty();
        let payload = if graphed { Self::graph_given_back(before, payload) } else { payload };
        let mut text = PythonJson::indented_letters(&payload);
        text.push('\n');
        if held == Some(text.as_bytes()) {
            return Ok(());
        }
        if let (Some(raw), true) = (held, graphed) {
            self.back_up(raw, stamp);
        }
        AtomicFile::write(&self.path, text.as_bytes()).map_err(Self::unwritten)
    }

    fn unwritten(error: std::io::Error) -> AppError {
        AppError::with_status(error.to_string(), 500)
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

    /// Every graph node in a payload, across all its routers.
    pub fn graph_nodes(payload: &Value) -> Vec<&Value> {
        let routers = payload.get("routers").and_then(Value::as_array).into_iter().flatten();
        routers.filter_map(|router| router.get("graph")?.get("nodes")?.as_array()).flatten().collect()
    }

    /// `payload` with the graphs of `old` — the file's, which has nodes — put back into its routers, when no router of the payload has a
    /// node left.
    fn graph_given_back(old: &Value, mut payload: Value) -> Value {
        if !Self::graph_nodes(&payload).is_empty() {
            return payload;
        }
        // absent-ok: an old file with no routers has no graph to give back; the nodes above came from somewhere, this is only for the type.
        let old_routers = Coerce::list(old.get("routers"));
        for router in payload.get_mut("routers").and_then(Value::as_array_mut).into_iter().flatten() {
            let keeps_nodes =
                router.get("graph").and_then(|graph| graph.get("nodes")).is_some_and(|nodes| Coerce::truthy(Some(nodes)));
            let id = router.get("id").cloned();
            let found =
                old_routers.iter().find(|row| id.is_some() && Coerce::truthy(row.get("id")) && row.get("id") == id.as_ref());
            if let (false, Some(found)) = (keeps_nodes, found) {
                let graph = found
                    .get("graph")
                    .filter(|graph| Coerce::truthy(Some(*graph)))
                    .or_else(|| router.get("graph").filter(|graph| Coerce::truthy(Some(*graph))));
                let graph = graph.cloned().unwrap_or_else(|| json!({}));
                router["graph"] = graph;
            }
        }
        payload
    }

    fn stem(&self) -> String {
        self.path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
    }

    /// The file as it is, kept beside it under the save's stamp, and the copies past the newest few removed. In silence: this is a safety
    /// net around the write, and a net that can refuse the write is worse than no net.
    fn back_up(&self, held: &[u8], stamp: &str) {
        let copy = self.path.with_file_name(format!("{}.json.{}-{stamp}", self.stem(), Self::BACKUP_SUFFIX));
        // In silence, as above.
        drop(std::fs::write(copy, held));
        self.prune_backups();
    }

    /// Leaves the newest copies and removes the rest. By the stamp in the name, not by mtime: the stamp says which save a copy belongs to. A copy that will not go is left where it is.
    fn prune_backups(&self) {
        let Some(parent) = self.path.parent() else {
            return;
        };
        let start = format!("{}.json.{}-", self.stem(), Self::BACKUP_SUFFIX);
        let Ok(names) = std::fs::read_dir(parent) else {
            return;
        };
        let mut copies: Vec<PathBuf> = names
            .flatten()
            .filter(|name| name.file_name().to_string_lossy().starts_with(&start))
            .map(|name| name.path())
            .collect();
        copies.sort();
        let doomed = copies.len().saturating_sub(Self::BACKUPS_KEPT);
        for old in copies.iter().take(doomed) {
            // Left where it is, as above.
            drop(std::fs::remove_file(old));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;
    use std::collections::BTreeMap;
    use std::os::unix::fs::MetadataExt;
    use std::sync::Arc;
    use std::time::Duration;

    /// A door that passes what it is given, but derives each router's inputs again, as the controller's own door derives them from
    /// the routes — none feeds a router here: a change of a router's inputs alone is undone by the door.
    struct Deriving;

    impl ProxyDoor for Deriving {
        fn empty(&self) -> Value {
            json!({"routes": [], "routers": []})
        }

        fn pass(&self, _before: &Value, payload: &mut Value) -> Result<(), AppError> {
            for router in payload.get_mut("routers").and_then(Value::as_array_mut).into_iter().flatten() {
                router["inputs"] = json!([]);
            }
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

    fn graphed() -> Value {
        json!({"routes": [], "routers": [{"id": "r", "outputs": [{"id": "mm:a"}], "graph": {"nodes": [{"id": "n1"}]}, "inputs": []}]})
    }

    fn set(place: &mut Value, to: &Value) -> Result<(), AppError> {
        place.clone_from(to);
        Ok(())
    }

    #[test]
    fn a_change_that_changes_nothing_writes_no_byte_and_keeps_no_copy() {
        let folder = TestFolder::new("proxy-store-nothing");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        store.change(&Deriving, "s1", |payload| set(payload, &graphed())).unwrap();
        let before = look(&folder.path, &store);
        store.change(&Deriving, "s2", |_| Ok(())).unwrap();
        store.change(&Deriving, "s3", |payload| set(payload, &graphed())).unwrap();
        // A router's inputs changed alone, which the door derives again from the routes: the file holds that text already.
        store.change(&Deriving, "s4", |payload| set(&mut payload["routers"][0]["inputs"], &json!(["client-a"]))).unwrap();
        let after = look(&folder.path, &store);
        assert_eq!(after.1, before.1, "the file is not replaced");
        assert!(after.0 == before.0, "no byte written and no copy kept: {:?}", after.0.keys().collect::<Vec<_>>());
        store.change(&Deriving, "s5", |payload| set(&mut payload["routes"], &json!([{"id": "c1"}]))).unwrap();
        let changed = look(&folder.path, &store);
        assert_ne!(changed.1, before.1, "negative: a change that changes something replaces the file");
        assert_eq!(
            changed.0.get("agent-proxies.json.bak-graph-s5"),
            before.0.get("agent-proxies.json"),
            "negative: and keeps the file with graph nodes beside it first"
        );
    }

    #[test]
    fn a_file_written_by_another_hand_is_not_rewritten_by_a_change_that_changes_nothing() {
        let folder = TestFolder::new("proxy-store-other-hand");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        // Compact, as a hand or an older release leaves it: not the store's own text for the same document.
        std::fs::write(store.path(), graphed().to_string()).unwrap();
        let before = look(&folder.path, &store);
        store.change(&Deriving, "s1", |_| Ok(())).unwrap();
        store.change(&Deriving, "s2", |payload| set(payload, &graphed())).unwrap();
        assert!(
            look(&folder.path, &store) == before,
            "a change that changes nothing writes nothing, whatever text the file holds"
        );
        store.change(&Deriving, "s3", |payload| set(&mut payload["routes"], &json!([{"id": "c1"}]))).unwrap();
        assert_ne!(look(&folder.path, &store).1, before.1, "negative: a change does");
    }

    #[test]
    fn a_refused_change_writes_nothing() {
        let folder = TestFolder::new("proxy-store-refused");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        store.change(&Deriving, "s1", |payload| set(payload, &graphed())).unwrap();
        let before = look(&folder.path, &store);
        let by_edit = store.change(&Deriving, "s2", |payload| {
            payload["routes"] = json!([{"id": "c1"}]);
            Err::<(), _>(AppError::new("refused by the edit"))
        });
        assert_eq!(by_edit.unwrap_err().message, "refused by the edit");
        let by_door = store.change(&Refusing, "s3", |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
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
            let said = outer.change(&Deriving, "s1", |payload| {
                let inside = outer.change(&Deriving, "s1", |_| Ok(()));
                payload["routes"] = json!([{"id": "outer"}]);
                Ok(inside.map_err(|error| error.message))
            });
            drop(tell.send(said.map_err(|error| error.message)));
        });
        let said = heard.recv_timeout(Duration::from_secs(10)).expect("the change inside another waited for itself");
        assert_eq!(said, Ok(Err("agent-proxies.json: a change asked inside another would wait for itself".to_string())));
        assert_eq!(store.payload(json!({}), "s")["routes"], json!([{"id": "outer"}]), "the outer change is written");
        store.change(&Deriving, "s2", |payload| set(&mut payload["routes"], &json!([]))).unwrap();
        assert_eq!(store.payload(json!({}), "s")["routes"], json!([]), "and the turn is given back for the next one");
    }

    #[test]
    fn a_save_that_lost_every_graph_gets_the_file_s_back() {
        let folder = TestFolder::new("proxy-store-graph");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        let two = json!({"routers": [
            {"id": "a", "outputs": [{"id": "mm:a"}], "graph": {"nodes": [{"id": "n1"}]}, "inputs": []},
            {"id": "b", "outputs": [{"id": "mm:a"}], "graph": {"nodes": [{"id": "n2"}]}, "inputs": []},
        ]});
        store.change(&Deriving, "s1", |payload| set(payload, &two)).unwrap();
        store
            .change(&Deriving, "s2", |payload| {
                payload["routers"][0]["graph"] = json!({});
                payload["routers"][1]["graph"] = json!({});
                Ok(())
            })
            .unwrap();
        assert_eq!(store.payload(json!({}), "s"), two, "a save with no graph left does not overwrite the file that has one");
        store.change(&Deriving, "s3", |payload| set(&mut payload["routers"][0]["graph"], &json!({}))).unwrap();
        let kept = store.payload(json!({}), "s");
        assert_eq!(
            (kept["routers"][0]["graph"].clone(), kept["routers"][1]["graph"].clone()),
            (json!({}), json!({"nodes": [{"id": "n2"}]})),
            "negative: one router's graph emptied while another keeps nodes is the operator's own"
        );
    }

    #[test]
    fn a_file_that_does_not_read_is_not_written_over() {
        let folder = TestFolder::new("proxy-store-unread");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        // A link to itself: it is there, and it does not read — for root as for anyone.
        std::os::unix::fs::symlink("agent-proxies.json", store.path()).unwrap();
        let refused = store.change(&Deriving, "s1", |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
        assert!(refused.unwrap_err().message.contains("does not read"), "the change is refused with its reason");
        assert!(std::fs::symlink_metadata(store.path()).unwrap().file_type().is_symlink(), "the file is not written over");
        assert_eq!(store.payload(json!({"empty": true}), "s"), json!({"empty": true}), "negative: a read shows it as none");
    }

    #[test]
    fn an_import_writes_only_a_text_the_file_does_not_hold() {
        let folder = TestFolder::new("proxy-store-replace");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        store.replace(|_| Ok("{}\n".to_string())).unwrap();
        let before = look(&folder.path, &store);
        store.replace(|held| Ok(String::from_utf8(held.unwrap().to_vec()).unwrap())).unwrap();
        assert!(look(&folder.path, &store) == before, "the text the file holds already: no write");
        store.replace(|_| Ok("{\"routes\": []}\n".to_string())).unwrap();
        assert_ne!(look(&folder.path, &store).1, before.1, "negative: another text is written");
    }
}
