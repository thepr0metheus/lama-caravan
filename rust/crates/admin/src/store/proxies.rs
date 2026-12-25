//! `agent-proxies.json`: the document the board is drawn from. A change of it is one step in its writers' turn: the file read, the change
//! made on what it holds then, the text written (issue #107). Read in one place and written in another, a change wrote its copy over one
//! saved in the meantime: a router saved while a report rewrote the outputs was lost. Nothing is written when a change changed nothing, or
//! when the file holds its text already: no write and no copy, though a watched board's tick asks every 5 s. Its write is the graph's only
//! protection: the file is backed up before a write whenever the copy on disk still has graph nodes, and a payload with NO graph does not
//! overwrite a file that HAS one. The read upgrades the pre-rename schema in place. While the file does not read, what it said last is the
//! document, and no change of it is taken (`TurnedFile`, issue #769).

use super::turn::{HeldDocument, TurnedFile, WritersTurn};
use files::Look;
use rules::{AppError, Coerce, PythonJson};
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
    /// What a timestamped copy is called.
    const BACKUP_SUFFIX: &'static str = "bak-graph";
    /// How many of those to keep: a copy per save, never removed, left 13 678 of them beside the file (2026-09-20).
    const BACKUPS_KEPT: usize = 20;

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
    pub fn change<R>(
        &self,
        door: &dyn ProxyDoor,
        stamp: &str,
        edit: impl FnOnce(&mut Value) -> Result<R, AppError>,
    ) -> Result<R, AppError> {
        self.change_then(door, stamp, edit, |_| ())
    }

    /// The same, and `then` is told in the same turn once the file holds the document (`TurnedFile::change_then`).
    pub fn change_then<R>(
        &self,
        door: &dyn ProxyDoor,
        stamp: &str,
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
            Ok((Some(self.text_of(held, &before, payload, stamp)), said))
        };
        self.file.change_then(edit, then)
    }

    /// The file, for a settings import: it brings the document as it was exported, past no door and no graph protection.
    pub const fn file(&self) -> &TurnedFile {
        &self.file
    }

    /// The text the file takes for `payload` — given back the graph the file has, when it lost its own. The file is kept beside itself first
    /// while it has graph nodes, unless it holds that very text. `before` is what `held` says. Indented, UTF-8 as itself, with a trailing
    /// newline: this document is read by a person during an incident and by `git diff` afterwards.
    fn text_of(&self, held: Option<&HeldDocument>, before: &Value, payload: Value, stamp: &str) -> String {
        let graphed = !Self::graph_nodes(before).is_empty();
        let payload = if graphed { Self::graph_given_back(before, payload) } else { payload };
        let mut text = PythonJson::indented_letters(&payload);
        text.push('\n');
        if let Some(held) = held.filter(|held| graphed && held.text != text) {
            self.back_up(&held.text, stamp);
        }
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
        self.path().file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
    }

    /// The file as it is, kept beside it under the save's stamp, and the copies past the newest few removed. In silence: this is a safety
    /// net around the write, and a net that can refuse the write is worse than no net.
    fn back_up(&self, held: &str, stamp: &str) {
        let copy = self.path().with_file_name(format!("{}.json.{}-{stamp}", self.stem(), Self::BACKUP_SUFFIX));
        // In silence, as above.
        drop(std::fs::write(copy, held));
        self.prune_backups();
    }

    /// Leaves the newest copies and removes the rest. By the stamp in the name, not by mtime: the stamp says which save a copy belongs to. A copy that will not go is left where it is.
    fn prune_backups(&self) {
        let Some(parent) = self.path().parent() else {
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

#[cfg(not(feature = "half_two"))]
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
        assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "outer"}]), "the outer change is written");
        store.change(&Deriving, "s2", |payload| set(&mut payload["routes"], &json!([]))).unwrap();
        assert_eq!(store.payload(json!({}))["routes"], json!([]), "and the turn is given back for the next one");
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
        assert_eq!(store.payload(json!({})), two, "a save with no graph left does not overwrite the file that has one");
        store.change(&Deriving, "s3", |payload| set(&mut payload["routers"][0]["graph"], &json!({}))).unwrap();
        let kept = store.payload(json!({}));
        assert_eq!(
            (kept["routers"][0]["graph"].clone(), kept["routers"][1]["graph"].clone()),
            (json!({}), json!({"nodes": [{"id": "n2"}]})),
            "negative: one router's graph emptied while another keeps nodes is the operator's own"
        );
    }

    /// A comma too many in the clients' file, and the next change of any client left one client of four: the caravan's own writers change it with no hand (#769).
    #[test]
    fn a_file_that_does_not_read_keeps_the_last_clients_in_force_and_takes_no_change() {
        let folder = TestFolder::new("proxy-store-unread");
        let store = ProxyStore::new(folder.path.join("agent-proxies.json"));
        let change = |stamp| store.change(&Deriving, stamp, |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
        change("s1").unwrap();
        for broken in ["{\"routes\": [{\"id\": \"c1\"},]}", "{\"routes\": [", "", "[]"] {
            std::fs::write(store.path(), broken).unwrap();
            let before = look(&folder.path, &store);
            let refused = store.change(&Deriving, "s2", |payload| set(&mut payload["routes"], &json!([]))).unwrap_err();
            assert_eq!((refused.status, refused.said.unwrap().key), (409, files::Unread::KEY), "{broken:?}");
            assert!(look(&folder.path, &store) == before, "{broken:?}: no byte written and no copy made");
            assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "c1"}]), "{broken:?}: what the file said last");
            assert!(store.look().unread.is_some_and(|unread| unread.file == "agent-proxies.json"), "{broken:?}");
        }
        std::fs::write(store.path(), "{\"routes\": [{\"id\": \"c2\"}]}").unwrap();
        assert_eq!(store.payload(json!({}))["routes"], json!([{"id": "c2"}]), "repaired, it is in force with no start");
        change("s3").unwrap();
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
        let refused = store.change(&Deriving, "s1", |payload| set(&mut payload["routes"], &json!([{"id": "c1"}])));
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
