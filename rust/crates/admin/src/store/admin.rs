//! `admin.json` keeps persistent settings. Machine figures stay in memory (#105). Ordinary edits wait for the next writer pass.
use super::base::{CommitError, Document, Store};
use super::cell_ids::SlotsByCell;
use super::marks::MigrationMarks;
use crate::config::threads::LaunchThreads;
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::{
    aliases::{AliasIdMint, AliasesLang, AliasesMove},
    engine_ids::EngineIdsMove,
    host::HostRecord,
    host_figures::HostFigures,
    param_favorites::ParamFavorites,
    runner::RunnerRegistry,
};
use crate::fleet::server_cells::RunMeasure;
use crate::models::fits::ModelFitsMove;
use crate::paths::{CONTROLLER_HOST_ID, HostIds};
use os::clock::{Clock, SystemClock};
use plumbing::Log;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// The admin document, with its defaults and its migrations.
pub struct AdminStore {
    store: Store,
    monitor_retention: i64,
}

impl AdminStore {
    /// How often the writer looks whether the document changed (`save_if_touched`): the changes of these seconds go to the file in one
    /// write; a controller that ends its own way writes on its way out (`crate::leaving`).
    pub const WRITE_EVERY: Duration = Duration::from_secs(5);

    /// The one-offs below cannot tell a record they repaired from one written after them by its content, so each runs once, and its name stays in the document's `migrations`.
    const METRICS_UNSAID: &'static str = "metrics-unsaid-2026-10";
    const THREADS_PLACED: &'static str = "threads-placed-2026-11";

    /// What scouts' reports and adoption left in the document, and what no code reads since 2026-09-24.
    const SCOUT_WORDS_CLIENT: [&'static str; 6] = ["manual", "candidates", "assignments", "applyStatus", "state", "ageSeconds"];
    const SCOUT_WORDS_AGENT: [&'static str; 2] = ["manual", "runtimeDetected"];
    const SCOUT_WORDS_ENTRY: [&'static str; 3] = ["agentUrl", "applyStatus", "desiredAt"];
    const SCOUT_WORDS_ROW: [&'static str; 1] = ["manual"];

    /// What the copy of the file before the cells' move to their ids is called after the file's own name.
    const BEFORE_CELL_IDS: &'static str = "bak-before-cell-ids";

    /// Opens the document, seeds it and brings it forward; `stamp` names a copy kept before a move.
    pub fn open(path: PathBuf, retention: i64, runners: &RunnerRegistry, stamp: &str) -> Self {
        Self::open_with_aliases(path, retention, runners, (stamp, &SystemClock::new()), (AliasesLang::Ru, &AliasIdMint::random()))
    }

    /// Opens the document with explicit alias migration language (`CARAVAN_ALIASES_LANG`) and ID mint (`#648` step 4), by `clock` (`Store::open`).
    pub fn open_with_aliases(
        path: PathBuf,
        monitor_retention: i64,
        runners: &RunnerRegistry,
        (stamp, clock): (&str, &dyn Clock),
        aliases: (AliasesLang, &AliasIdMint),
    ) -> Self {
        let this = Self { store: Store::open(path, clock), monitor_retention };
        this.forget_figures();
        let seeded = this.seed();
        this.migrate(runners, stamp, seeded, this.store.has_file(), aliases);
        this
    }

    /// The machines' figures that a file of before kept, or an imported one carries: a record read from a file holds no report's moment,
    /// and waits for its machine's next report (`HostRecord::liveness`) rather than standing for it.
    fn forget_figures(&self) {
        self.store.change(Self::kept);
    }

    /// The document as its file keeps it: every machine's record without its figures.
    fn kept(doc: &mut Document) {
        let hosts = doc.get_mut("topology").and_then(|topology| topology.get_mut("hosts")).and_then(Value::as_object_mut);
        for record in hosts.into_iter().flat_map(|hosts| hosts.values_mut()) {
            HostFigures::forget(record);
        }
    }

    /// The file as it was, kept beside it before the slots move to their cells' ids: a release before the move knows a slot by its machine
    /// and its port and reads none of a later one, and the way back past it is this copy (deploy/nas/README.md). Whether it was kept: no
    /// copy, no move — the next start tries again.
    fn keep_copy_before_cell_ids(&self, stamp: &str) -> bool {
        let path = self.store.path();
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let copy = path.with_file_name(format!("{name}.{}-{stamp}", Self::BEFORE_CELL_IDS));
        match std::fs::copy(path, &copy) {
            Ok(_) => true,
            Err(error) => {
                Log::line(&format!(
                    "store: the cells stay under their ports for now: the copy before the move was not kept ({error})"
                ));
                false
            }
        }
    }

    /// The store itself.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// A look at the document.
    pub fn read<R>(&self, look: impl FnOnce(&Document) -> R) -> R {
        self.store.read(look)
    }

    /// A change in memory. The writer checks the shaped text at its next pass.
    pub fn change<R>(&self, edit: impl FnOnce(&mut Document) -> R) -> R {
        self.store.change(edit)
    }

    /// An operator action or migration for the next writer pass.
    pub fn saving<R>(&self, edit: impl FnOnce(&mut Document) -> R) -> R {
        self.store.change(edit)
    }

    /// Check and persist one action before publishing it locally under the document lock (see `Store::commit`).
    pub fn commit<R>(
        &self,
        edit: impl FnOnce(&mut Document) -> Result<R, AppError>,
        publish: impl FnOnce(&R),
    ) -> Result<R, CommitError> {
        self.store.commit(edit, Self::kept, publish)
    }

    /// Flush pending changes before exit, export or migration.
    pub fn save(&self) -> std::io::Result<bool> {
        self.store.keep(Self::kept)
    }

    /// The writer's pass: what changed since the file last took the document goes to it in one write; whether it wrote. A pass that finds
    /// only figures or looks changed writes nothing. A write that fails is said, and the change waits for the next pass.
    pub fn save_if_touched(&self) -> bool {
        if !self.store.touched() {
            return false;
        }
        match self.save() {
            Ok(wrote) => wrote,
            Err(error) => {
                Log::line(&format!("admin state not saved: {error}"));
                false
            }
        }
    }

    /// Whether a change waits for the writer's pass.
    pub fn waiting(&self) -> bool {
        self.store.touched()
    }

    /// The file and the document replaced by what a settings import makes of the document as it stands, `brought`, in one turn (`Store::replace`).
    pub fn import(&self, stamp: &str, brought: impl FnOnce(&Document) -> String) -> std::io::Result<()> {
        self.store.replace(stamp, brought)?;
        self.forget_figures();
        self.seed();
        Ok(())
    }

    /// Fills in default non-alias sections the document does not have yet, in memory; a new caravan starts with no aliases.
    pub fn seed(&self) -> bool {
        let retention = self.monitor_retention;
        let before_touched = self.store.touched();
        self.store.change(|doc| {
            Store::section(doc, "monitor", &[]).entry("retentionSeconds").or_insert_with(|| json!(retention));
            // With every map a read of the board looks into (issue #85): made by the read, an empty map was a change, and the writer
            // saved it — a read wrote. Made here, the read finds it.
            let topo_maps =
                ["clients", "hosts", "assignments", "layout", "agentAliases", "hostPowerSchedules", "modelNotes", "modelRatings"];
            Store::section(doc, "topology", &topo_maps);
            // A manual price for LOCAL tokens, $ per 1M: the usage panel's "what this would have cost in the cloud".
            let local = Store::section(doc, "localPricing", &[]);
            local.entry("inputPer1M").or_insert_with(|| json!(0.0));
            local.entry("outputPer1M").or_insert_with(|| json!(0.0));
            // Manual per-model API price overrides, for a model LiteLLM has no entry for.
            Store::section(doc, "apiPricing", &[]);
            doc.entry("hfToken").or_insert_with(|| json!(""));
            doc.entry("hfFavorites").or_insert_with(|| json!([]));
            // Field keys starred to mirror into the launch form's "Favorites" tab.
            doc.entry("favFields").or_insert_with(|| json!([]));
        });
        !before_touched && self.store.touched()
    }

    /// The topology section with every subsection this caravan expects: a document written by an older version has sections this one needs, and the first caller should find them.
    pub fn topology(doc: &mut Document) -> &mut Document {
        let topology = Store::section(doc, "topology", &["clients", "hosts", "assignments", "clientAliases", "layout"]);
        // Persistent server slots so a proxy cable stays attached even when the server is stopped.
        topology.entry("serverSlots").or_insert_with(|| Value::Object(Map::new()));
        topology
    }

    fn migrate(
        &self,
        runners: &RunnerRegistry,
        stamp: &str,
        seeded: bool,
        existed: bool,
        (aliases_lang, alias_ids): (AliasesLang, &AliasIdMint),
    ) {
        let movable = !self.store.read(SlotsByCell::pending) || self.keep_copy_before_cell_ids(stamp);
        let (rekeyed, by_cell, dropped, split, (unsaid, placed)) = self.store.change(|doc| {
            ParamFavorites::migrate(doc, runners);
            let rekeyed = Self::rekey_legacy_controller_slots(doc);
            (
                rekeyed,
                if movable { SlotsByCell::migrate(doc) } else { Vec::new() },
                Self::forget_what_reports_said(doc),
                Self::split_hosts_from_clients(doc),
                (Self::metrics_unsaid(doc, runners), Self::threads_placed(doc, runners)),
            )
        });
        let engine_ids = EngineIdsMove::apply_on_store(&self.store, runners, stamp, existed);
        // The marks of the models (#720) read the engine IDs the move above gave the slots, and go into the copy the aliases' move keeps.
        let fits = ModelFitsMove::apply_on_store(&self.store, runners);
        let runs_named = RunMeasure::name_engines_on(&self.store, runners);
        let aliases_moved = AliasesMove::apply_on_store(&self.store, runners, stamp, existed, aliases_lang, alias_ids);
        let dirty = [seeded, engine_ids, aliases_moved, rekeyed, !by_cell.is_empty(), !dropped.is_empty(), !split.is_empty()]
            .into_iter()
            .any(|x| x)
            || unsaid.is_some()
            || placed.is_some()
            || fits
            || runs_named;
        if dirty && let Err(error) = self.save() {
            Log::line(&format!("store: migrated, not saved: {error}"));
        }
        if !by_cell.is_empty() {
            let moves: Vec<String> = by_cell.iter().map(|(key, id)| format!("{key} → {id}")).collect();
            Log::line(&format!("store: cells are known by their own id now, a port is leased at a start: {}", moves.join(", ")));
        }
        if let Some(keys) = unsaid.filter(|keys| !keys.is_empty()) {
            Log::line(&format!(
                "store: llama.cpp cells start with their metrics again, the form had said off for them: {}",
                keys.join(", ")
            ));
        }
        if let Some(keys) = placed.filter(|keys| !keys.is_empty()) {
            Log::line(&format!(
                "store: the threads a placement wrote are the place's now (PLACE_THREADS), each cell starts with the same: {}",
                keys.join(", ")
            ));
        }
        if !dropped.is_empty() {
            let words: Vec<String> = dropped.iter().map(|(what, count)| format!("{count} {what}")).collect();
            Log::line(&format!("store: dropped what scout reports and adoption left: {}", words.join(", ")));
        }
        if !split.is_empty() {
            let words: Vec<String> = split.iter().map(|(id, what)| format!("{id} ({what})")).collect();
            Log::line(&format!("store: machines split into host and client records: {}", words.join(", ")));
        }
    }

    /// The controller's stored host id used to be the literal machine name; slots move to the role-based sentinel. Never over a canonical key: if both spellings of one port exist, the canonical record wins.
    fn rekey_legacy_controller_slots(doc: &mut Document) -> bool {
        let Some(slots) =
            doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).and_then(Value::as_object_mut)
        else {
            return false;
        };
        let mut changed = false;
        let keys: Vec<String> = slots.keys().cloned().collect();
        for key in keys {
            let Some((head, port)) = key.split_once(':') else {
                continue;
            };
            if !HostIds::LEGACY.contains(&head) {
                continue;
            }
            let new_key = format!("{CONTROLLER_HOST_ID}:{port}");
            let Some(mut slot) = slots.shift_remove(&key) else {
                continue;
            };
            if let Some(fields) = slot.as_object_mut() {
                fields.insert("hostId".to_string(), json!(CONTROLLER_HOST_ID));
                fields.insert("id".to_string(), json!(new_key));
            }
            slots.entry(new_key).or_insert(slot);
            changed = true;
        }
        changed
    }

    /// A llama.cpp cell's metrics box says "0" because the form took it from the controller's own config: nobody turned it off. The box is unsaid again. Once: a "0" set after this is the operator's. The keys of the slots changed; `None` when it was done before.
    fn metrics_unsaid(doc: &mut Document, runners: &RunnerRegistry) -> Option<Vec<String>> {
        Self::once(doc, Self::METRICS_UNSAID, |config| {
            let box_says = config.get(Field::ENABLE_METRICS).map_or_else(String::new, |said| Coerce::stripped(Some(said)));
            let unsaid = box_says == "0" && runners.for_config(config).row().llama_config;
            if unsaid {
                config.put(Field::ENABLE_METRICS, json!(""));
            }
            unsaid
        })
    }

    /// A llama.cpp cell's threads that a placement wrote, made the place's (issue #127, `LaunchThreads::place_pair`): THREADS and THREADS_BATCH said alike go to PLACE_THREADS, and the start keeps its flags. Once: a pair the operator sets alike after this is theirs. The keys of the slots changed; `None` when it was done before.
    fn threads_placed(doc: &mut Document, runners: &RunnerRegistry) -> Option<Vec<String>> {
        Self::once(doc, Self::THREADS_PLACED, |config| {
            runners.for_config(config).row().llama_config && LaunchThreads::place_pair(config)
        })
    }

    /// A one-off over every slot's config, done once by its `mark` in the document's `migrations`: `None` when the mark is there; else the keys of the slots `change` said it changed, and the mark is written.
    fn once(doc: &mut Document, mark: &str, mut change: impl FnMut(&mut BuildFields) -> bool) -> Option<Vec<String>> {
        if MigrationMarks::has(doc, mark) {
            return None;
        }
        let mut changed = Vec::new();
        if let Some(slots) =
            doc.get_mut("topology").and_then(|topology| topology.get_mut("serverSlots")).and_then(Value::as_object_mut)
        {
            for (key, slot) in slots.iter_mut() {
                if BuildFields::edit_in(slot.get_mut("config"), &mut change) {
                    changed.push(key.clone());
                }
            }
        }
        MigrationMarks::put(doc, mark);
        Some(changed)
    }

    /// One combined record per machine becomes a host record and a client record, by `HostRecord::split`. A host already in `hosts` is left as it is.
    fn split_hosts_from_clients(doc: &mut Document) -> Vec<(String, &'static str)> {
        let Some(topology) = doc.get_mut("topology").and_then(Value::as_object_mut) else {
            return Vec::new();
        };
        let Some(clients) = topology.get("clients").and_then(Value::as_object).cloned() else {
            return Vec::new();
        };
        let mut split = Vec::new();
        let mut left = clients.clone();
        // absent-ok: `setdefault("hosts", {})`: a document with no hosts has none yet.
        let mut hosts = topology.get("hosts").and_then(Value::as_object).cloned().unwrap_or_default();
        for (id, row) in &clients {
            let (host, client) = HostRecord::split(row);
            let Some(host) = host else {
                continue;
            };
            hosts.entry(id.clone()).or_insert(host);
            match client {
                None => {
                    left.shift_remove(id);
                    split.push((id.clone(), "host only"));
                }
                Some(client) => {
                    left.insert(id.clone(), client);
                    split.push((id.clone(), "host+client"));
                }
            }
        }
        topology.insert("hosts".to_string(), Value::Object(hosts));
        topology.insert("clients".to_string(), Value::Object(left));
        split
    }

    fn drop_words(row: &mut Value, what: &str, words: &[&str], dropped: &mut BTreeMap<String, i64>) {
        if let Some(fields) = row.as_object_mut() {
            for key in words {
                if fields.shift_remove(*key).is_some() {
                    *dropped.entry(format!("{what} {key}")).or_default() += 1;
                }
            }
        }
    }

    /// Drops the scout's words and the tombstones of deleted agents. What went, by what it was.
    fn forget_what_reports_said(doc: &mut Document) -> BTreeMap<String, i64> {
        let mut dropped = BTreeMap::new();
        let Some(topology) = doc.get_mut("topology").and_then(Value::as_object_mut) else {
            return dropped;
        };
        for client in
            topology.get_mut("clients").and_then(Value::as_object_mut).into_iter().flat_map(|clients| clients.values_mut())
        {
            Self::drop_words(client, "client", &Self::SCOUT_WORDS_CLIENT, &mut dropped);
            for agent in client.get_mut("agents").and_then(Value::as_array_mut).into_iter().flatten() {
                Self::drop_words(agent, "agent", &Self::SCOUT_WORDS_AGENT, &mut dropped);
            }
        }
        for entry in
            topology.get_mut("assignments").and_then(Value::as_object_mut).into_iter().flat_map(|entries| entries.values_mut())
        {
            Self::drop_words(entry, "assignment entry", &Self::SCOUT_WORDS_ENTRY, &mut dropped);
            for row in entry.get_mut("assignments").and_then(Value::as_array_mut).into_iter().flatten() {
                Self::drop_words(row, "assignment row", &Self::SCOUT_WORDS_ROW, &mut dropped);
            }
        }
        if let Some(tombstones) = topology.shift_remove("deletedAgents") {
            let lists = tombstones.as_object().into_iter().flat_map(|lists| lists.values()).filter_map(Value::as_array);
            dropped.insert("tombstones".to_string(), lists.map(|list| list.len() as i64).sum());
        }
        dropped
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::domain::runner::RunnerDefaults;
    use crate::store::topology::Topology;

    /// A real file and an isolated store. A directory at AtomicFile's temporary name
    /// prevents creation even as root, without moving the original file or changing its permissions.
    struct CommitCase {
        _folder: crate::tests::TestFolder,
        admin: AdminStore,
    }

    impl CommitCase {
        fn new(name: &str, waiting: bool) -> Self {
            let folder = crate::tests::TestFolder::new(name);
            let admin =
                AdminStore { store: Store::open(folder.path.join("admin.json"), &SystemClock::new()), monitor_retention: 600 };
            admin.saving(|doc| {
                doc.insert("version".into(), json!(1));
                doc.insert("topology".into(), json!({"hosts":{"box":{"id":"box","lastSeen":50,"cpu":{"ncpu":8,"loadPct":25}}}}));
            });
            assert!(admin.save().unwrap());
            if waiting {
                admin.saving(|doc| doc.insert("deferred".into(), json!("keep me")));
                admin.change(|doc| doc["topology"]["hosts"]["box"]["lastSeen"] = json!(99));
            }
            assert_eq!(admin.waiting(), waiting);
            Self { _folder: folder, admin }
        }

        fn block_temporary(&self) -> PathBuf {
            let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
            let target = self.admin.store().path();
            let name = target.file_name().unwrap().to_string_lossy();
            let path = target.with_file_name(format!("{name}.{}.{thread}.tmp", std::process::id()));
            std::fs::create_dir(&path).unwrap();
            path
        }

        fn bytes(&self) -> Vec<u8> {
            std::fs::read(self.admin.store().path()).unwrap()
        }

        fn reopened(&self) -> Document {
            Store::open(self.admin.store().path().to_owned(), &SystemClock::new()).read(Clone::clone)
        }
    }

    #[test]
    fn transfer_commit_preserves_dirty_state() {
        for waiting in [false, true] {
            for reject in [true, false] {
                let case = CommitCase::new("admin-commit-failure", waiting);
                let admin = &case.admin;
                let before = admin.read(Clone::clone);
                let bytes = case.bytes();
                let blocker = (!reject).then(|| case.block_temporary());
                let refusal = AppError::with_status("rejected after editing", 409).said("changed", [("id", "example")]);
                let mut published = 0;
                let result = admin.commit(
                    |candidate| {
                        candidate.insert("version".into(), json!(2));
                        candidate.remove("deferred");
                        if reject { Err(refusal.clone()) } else { Ok(()) }
                    },
                    |_| published += 1,
                );
                if reject {
                    assert!(matches!(result, Err(CommitError::Rejected(ref error)) if error == &refusal), "{result:?}");
                } else {
                    let blocked = std::io::ErrorKind::IsADirectory;
                    assert!(matches!(result, Err(CommitError::Write(ref error)) if error.kind() == blocked), "{result:?}");
                }
                assert_eq!(admin.read(Clone::clone), before);
                assert_eq!(case.bytes(), bytes);
                assert_eq!(admin.waiting(), waiting);
                assert_eq!(published, 0);
                if let Some(path) = blocker {
                    std::fs::remove_dir(path).unwrap();
                }
                assert_eq!(admin.save_if_touched(), waiting);
                assert!(!admin.save().unwrap(), "the cached text still agrees with the file");
                assert_eq!(case.reopened()["version"], 1);
                assert_eq!(case.reopened().get("deferred"), before.get("deferred"));
                assert_eq!(admin.read(Clone::clone), before);
            }
        }
    }

    #[test]
    fn transfer_commit_keeps_the_ordinary_writers_retry() {
        let case = CommitCase::new("admin-commit-retry", true);
        let blocker = case.block_temporary();
        let bytes = case.bytes();
        assert_eq!(case.admin.save().unwrap_err().kind(), std::io::ErrorKind::IsADirectory);
        assert!(case.admin.waiting());
        assert_eq!(case.bytes(), bytes);
        std::fs::remove_dir(blocker).unwrap();
        assert!(case.admin.save_if_touched());
        assert_eq!(case.reopened()["deferred"], "keep me");
        assert!(!case.admin.waiting());
    }

    #[test]
    fn transfer_commit_is_atomic() {
        for waiting in [false, true] {
            let case = CommitCase::new("admin-commit-success", waiting);
            let admin = &case.admin;
            let mut expected = admin.read(Clone::clone);
            expected.insert("version".into(), json!(2));
            expected["topology"]["hosts"]["box"]["cpu"]["loadPct"] = json!(75);
            let mut published = Vec::new();
            let answer = admin
                .commit(
                    |candidate| {
                        candidate.insert("version".into(), json!(2));
                        candidate["topology"]["hosts"]["box"]["cpu"]["loadPct"] = json!(75);
                        Ok(candidate["version"].clone())
                    },
                    |version| published.push(version.clone()),
                )
                .unwrap();
            assert_eq!(answer, 2);
            assert_eq!(published, [json!(2)]);
            assert_eq!(admin.read(Clone::clone), expected);
            assert!(!admin.waiting());
            assert!(!admin.save_if_touched());
            assert!(!admin.save().unwrap(), "no second replacement even on forced comparison");
            expected["topology"]["hosts"]["box"] = json!({"id":"box","cpu":{"ncpu":8}});
            assert_eq!(case.reopened(), expected);
            admin.saving(|doc| doc.insert("later".into(), json!(3)));
            assert!(admin.waiting());
            assert!(!case.reopened().contains_key("later"));
            assert!(admin.save_if_touched());
            assert_eq!(case.reopened()["later"], 3);
        }
    }

    /// A change of each kind of what must outlive a restart, as the code that makes it writes the document.
    type Kind = (&'static str, fn(&mut Document));

    const KINDS: [Kind; 8] = [
        ("a cell's settings", |doc| {
            Topology::of(doc).put_slot("c22001", json!({"hostId": "box", "config": {"CTX_SIZE": "4096"}}))
        }),
        ("a client's routes", |doc| {
            Topology::of(doc).assignments().insert("box".to_string(), json!({"assignments": [{"agentId": "a", "routes": []}]}));
        }),
        ("a machine's settings", |doc| {
            Topology::of(doc).named("machineSettings").insert("box".to_string(), json!({"keep": 2}));
        }),
        ("a machine first heard of", |doc| {
            let record = json!({"id": "box", "name": "Box", "cpu": {"ncpu": 8, "loadPct": 1.0}, "lastSeen": 5});
            Topology::of(doc).hosts().insert("box".to_string(), record);
        }),
        ("a cell that started", |doc| {
            let mut topology = Topology::of(doc);
            let host = topology.hosts().get_mut("box").unwrap();
            Coerce::put(host, "llamaNodes", json!([{"id": "c22001", "running": true, "phase": "running"}]));
        }),
        ("a key", |doc| drop(doc.insert("hfToken".to_string(), json!("hf_x")))),
        ("a launch set", |doc| drop(doc.insert("launchSets".to_string(), json!({"sets": [{"id": "s1"}]})))),
        ("the monitor's retention", |doc| drop(doc.insert("monitor".to_string(), json!({"retentionSeconds": 1200})))),
    ];

    /// What only moves a machine's figures: its report's moment, its load, a card's heat, a cell's speed.
    const FIGURES: [Kind; 3] = [
        ("the report's moment", |doc| Coerce::put(Topology::of(doc).hosts().get_mut("box").unwrap(), "lastSeen", json!(99))),
        ("the machine's load", |doc| {
            Coerce::put(Topology::of(doc).hosts().get_mut("box").unwrap(), "cpu", json!({"ncpu": 8, "loadPct": 77.0}));
        }),
        ("a cell's speed", |doc| {
            let mut topology = Topology::of(doc);
            let host = topology.hosts().get_mut("box").unwrap();
            Coerce::put(
                host,
                "llamaNodes",
                json!([{"id": "c22001", "running": true, "phase": "running", "genTps": 51.5, "ctxUsed": 9}]),
            );
        }),
    ];

    #[test]
    fn every_kind_of_change_that_must_outlive_a_restart_is_written_and_a_figure_is_not() {
        let folder = crate::tests::TestFolder::new("admin-kinds");
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        app.admin.save_if_touched();
        assert!(!app.admin.save_if_touched(), "negative: nothing changed, nothing is written");
        for (kind, edit) in KINDS {
            app.admin.saving(edit);
            assert!(app.admin.save_if_touched(), "{kind} goes to the file with the writer's next pass");
            assert!(!app.admin.save_if_touched(), "negative: {kind} is written once");
        }
        for (figure, edit) in FIGURES {
            app.admin.change(edit);
            assert!(!app.admin.save_if_touched(), "negative: {figure} alone is no write");
        }
        let doc: Value = serde_json::from_slice(&std::fs::read(app.admin.store().path()).unwrap()).unwrap();
        assert_eq!(doc["topology"]["hosts"]["box"]["llamaNodes"], json!([{"id": "c22001", "running": true, "phase": "running"}]));
        assert_eq!(doc["topology"]["hosts"]["box"].get("lastSeen"), None);
    }

    #[test]
    fn an_operator_s_action_saves_itself_and_a_burst_of_them_is_one_write() {
        let folder = crate::tests::TestFolder::new("admin-actions");
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        app.admin.save_if_touched();
        crate::fleet::clients::ClientDesk::of(&app).set_alias(Some(&json!("box")), Some(&json!("Big box"))).unwrap();
        assert!(app.admin.save_if_touched(), "a machine's name on the board");
        crate::monitoring::MonitorSampler::of(&app).set_retention(Some(&json!(1500))).unwrap();
        crate::board_layout::ServerOrder::save(&app, Some(&json!(["node:box"]))).unwrap();
        crate::fleet::clients::ClientDesk::of(&app).set_alias(Some(&json!("box")), Some(&json!("Bigger box"))).unwrap();
        let before = std::fs::read(app.admin.store().path()).unwrap();
        assert!(app.admin.save_if_touched(), "three actions in a few seconds");
        assert!(!app.admin.save_if_touched(), "negative: are one write");
        let doc: Value = serde_json::from_slice(&std::fs::read(app.admin.store().path()).unwrap()).unwrap();
        assert_ne!(std::fs::read(app.admin.store().path()).unwrap(), before);
        assert_eq!(
            (doc["monitor"]["retentionSeconds"].clone(), doc["topology"]["clientAliases"]["box"].clone()),
            (json!(1500), json!("Bigger box"))
        );
        assert_eq!(doc["topology"]["layout"]["serverOrder"], json!(["node:box"]));
    }

    #[test]
    fn a_file_of_before_loses_its_figures_and_is_written_once() {
        let folder = crate::tests::TestFolder::new("admin-figures-of-before");
        let path = folder.path.join("admin.json");
        let before = json!({"topology": {"hosts": {"box": {"id": "box", "name": "Box", "cpu": {"loadPct": 5.0, "ncpu": 8}, "lastSeen": 900}}}});
        std::fs::write(&path, before.to_string()).unwrap();
        let runners = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let store = AdminStore::open(path.clone(), 600, &runners, "20261115-120000");
        let host = store.read(|doc| Value::Object(doc.clone())["topology"]["hosts"]["box"].clone());
        assert_eq!(host, json!({"id": "box", "name": "Box", "cpu": {"ncpu": 8}}), "a record read from a file holds no figure");
        store.save_if_touched();
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("loadPct") && !written.contains("lastSeen"), "the file holds none either");
        assert!(!store.save_if_touched(), "negative: once");
        drop(store);
        let again = AdminStore::open(path.clone(), 600, &runners, "20261115-130000");
        assert!(!again.save_if_touched(), "negative: the next start finds the file as it would write it");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written);
    }

    /// Issues #715 and #760: the installs and the trials of engines' versions and the comments on engines are gone from the caravan, their
    /// sections are not from its file. The release before reads them again after a rollback, so this one opens a file with them, writes
    /// it over and leaves each as it stood, a record it could not read among them.
    #[test]
    fn the_sections_no_code_reads_any_more_stay_in_the_file_for_the_release_before() {
        let folder = crate::tests::TestFolder::new("admin-sections-of-before");
        let path = folder.path.join("admin.json");
        let record =
            |state: &str| json!({"verdict": {"engine": "sample", "version": "v1", "state": state, "startedAt": 7}, "keptAt": 9});
        let of_before = json!({
            "engineTrials": {"box": {"sample": {"v1": record("passed"), "v0": record("failed"), "odd": "no verdict"}}},
            "engineTrialsHanded": {"box": {"tag": "sample@v1", "at": 9}},
            "comments": {"engine": {"sample": [{"id": "a1", "text": "Builds with GCC 14", "at": 5, "pinned": true}]}},
            "engineInstallers": {"box": "someone"},
            "engineTrustRequests": [{"engine": "sample", "at": 3}],
        });
        let mut before = of_before.clone();
        before["topology"] = json!({"hosts": {"box": {"id": "box", "name": "Box"}}});
        std::fs::write(&path, before.to_string()).unwrap();
        let runners = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let on_disk = || serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap();
        let store = AdminStore::open(path.clone(), 600, &runners, "20261225-120000");
        store.saving(|doc| doc["topology"]["hosts"]["box"]["name"] = json!("Bigger box"));
        assert!(store.save_if_touched(), "the change is written");
        assert_eq!(on_disk()["topology"]["hosts"]["box"]["name"], "Bigger box");
        for (section, said) in of_before.as_object().unwrap() {
            assert_eq!(on_disk()[section], *said, "{section}: as the release before wrote it");
        }
    }

    #[test]
    fn the_file_before_the_cells_move_is_kept_beside_it_once() {
        let folder = crate::tests::TestFolder::new("admin-before-cell-ids");
        let path = folder.path.join("admin.json");
        let before = json!({"topology": {"serverSlots": {"box:22001": {"id": "box:22001", "hostId": "box", "port": 22001}}}});
        std::fs::write(&path, before.to_string()).unwrap();
        let runners = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let store = AdminStore::open(path.clone(), 600, &runners, "20261108-120000");
        assert!(store.read(|doc| doc["topology"]["serverSlots"].get("c22001").is_some()), "the slot is under its cell's id");
        let copy = folder.path.join("admin.json.bak-before-cell-ids-20261108-120000");
        let kept: Value = serde_json::from_slice(&std::fs::read(&copy).unwrap()).unwrap();
        assert_eq!(kept, before, "the copy is the file as it was: the way back past the move");
        // Negative: once — a second start finds nothing to move, and keeps no second copy.
        drop(AdminStore::open(path, 600, &runners, "20261108-130000"));
        assert!(!folder.path.join("admin.json.bak-before-cell-ids-20261108-130000").exists());
    }

    /// Issue #127: the threads a placement wrote into a llama.cpp cell before are the place's, once, and the start keeps its flags.
    #[test]
    fn the_threads_a_placement_wrote_become_the_place_s_once() {
        let folder = crate::tests::TestFolder::new("admin-threads-placed");
        let path = folder.path.join("admin.json");
        let slot = |config: Value| json!({"hostId": "box", "config": config});
        let before = json!({"topology": {"serverSlots": {
            "c1": slot(json!({"MODEL_FILE": "m.gguf", "THREADS": "16", "THREADS_BATCH": "16", "CTX_SIZE": "4096"})),
            "c2": slot(json!({"MODEL_FILE": "m.gguf", "THREADS": "8", "THREADS_BATCH": "1"})),
            "c3": slot(json!({"RUNNER": "vllm", "VLLM_MODEL": "/m", "THREADS": "4", "THREADS_BATCH": "4"})),
            "c4": {"hostId": "box"},
        }}});
        std::fs::write(&path, before.to_string()).unwrap();
        let runners = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let config = |store: &AdminStore, id: &str| store.read(|doc| doc["topology"]["serverSlots"][id]["config"].clone());
        let store = AdminStore::open(path.clone(), 600, &runners, "20261116-120000");
        assert_eq!(
            config(&store, "c1"),
            json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "PLACE_THREADS": "16"}),
            "a pair said alike is the place's, and nothing else of the config moves"
        );
        assert_eq!(
            config(&store, "c2"),
            before["topology"]["serverSlots"]["c2"]["config"],
            "negative: a pair said apart is the operator's"
        );
        assert_eq!(
            config(&store, "c3"),
            before["topology"]["serverSlots"]["c3"]["config"],
            "negative: no llama.cpp cell, no llama.cpp threads"
        );
        let marks = store.read(|doc| doc["migrations"].clone());
        assert!(marks.as_array().unwrap().contains(&json!(AdminStore::THREADS_PLACED)), "{marks}");
        // A cell saved after the change by an operator who set both threads alike, and no place has laid yet: no threads of a place.
        let theirs = json!({"MODEL_FILE": "m.gguf", "THREADS": "6", "THREADS_BATCH": "6"});
        store.saving(|doc| {
            let slots = doc["topology"]["serverSlots"].as_object_mut().unwrap();
            slots.insert("c5".to_string(), slot(theirs.clone()));
        });
        store.save_if_touched();
        drop(store);
        let again = AdminStore::open(path, 600, &runners, "20261116-130000");
        assert_eq!(config(&again, "c5"), theirs, "negative: once — a pair the operator sets alike after it is theirs");
    }

    /// A settings file as a caravan of a machine, an assembly and a key left it, and the ways it does not read.
    struct UnreadCase {
        folder: crate::tests::TestFolder,
        path: PathBuf,
        runners: RunnerRegistry,
    }

    impl UnreadCase {
        fn new(name: &str) -> Self {
            let folder = crate::tests::TestFolder::new(name);
            let path = folder.path.join("admin.json");
            let runners = RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
            Self { folder, path, runners }
        }

        /// What the settings hold: a slot under its port, which a start would move, and beside it what every move of a start looks for.
        fn whole() -> String {
            let slot = json!({"id": "box:22001", "hostId": "box", "port": 22001, "config": {"MODEL_FILE": "m.gguf"}});
            json!({"hfToken": "hf_x", "engineChoices": {}, "topology": {"serverSlots": {"box:22001": slot}}}).to_string()
        }

        fn broken() -> Vec<(&'static str, String)> {
            let whole = Self::whole();
            vec![
                ("a comma too many", whole.replacen("\"hf_x\",", "\"hf_x\",,", 1)),
                ("half of it", whole[..whole.len() / 2].to_string()),
                ("0 bytes", String::new()),
                ("no object", "[]".to_string()),
            ]
        }

        /// A start at the hand clock: a disk that refuses the file costs the test no seconds.
        fn start(&self) -> AdminStore {
            let aliases = (AliasesLang::Ru, &AliasIdMint::sequential());
            let clock = crate::tests::HandClock::at(1_798_000_000);
            AdminStore::open_with_aliases(self.path.clone(), 600, &self.runners, ("20261225-050000", clock.as_ref()), aliases)
        }

        fn names(&self) -> Vec<String> {
            let names = std::fs::read_dir(&self.folder.path).unwrap();
            let mut names: Vec<String> = names.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        }
    }

    #[test]
    fn a_settings_file_that_did_not_read_is_left_as_it_is_by_every_start_and_every_writer() {
        let case = UnreadCase::new("admin-unread-untouched");
        for (what, text) in UnreadCase::broken() {
            std::fs::write(&case.path, &text).unwrap();
            for start in ["the first start", "the second start"] {
                let admin = case.start();
                let same = || {
                    assert_eq!(std::fs::read_to_string(&case.path).unwrap(), text, "{what}, {start}");
                    assert_eq!(case.names(), ["admin.json"], "{what}, {start}: no copy and no other file");
                };
                same();
                let unread = admin.store().unread().unwrap();
                assert_eq!(unread.file, "admin.json");
                assert!(!unread.why.is_empty(), "{what}: the cause is said");
                // What goes on without a person: a machine's report, the writer's pass, a change of the caravan's own, the way out.
                admin.change(|doc| Topology::of(doc).hosts().insert("box".to_string(), json!({"id": "box", "lastSeen": 5})));
                admin.saving(|doc| doc.insert("version".into(), json!(1)));
                assert!(!admin.save_if_touched(), "{what}: nothing is written");
                assert!(admin.commit(|doc| Ok(doc.insert("version".into(), json!(2))), |_| {}).is_ok());
                assert!(!admin.save().unwrap(), "{what}: nor on the way out");
                assert_eq!(admin.read(|doc| doc["version"].clone()), 2, "{what}: the caravan goes on in memory");
                same();
            }
        }
    }

    #[test]
    fn a_settings_file_the_disk_does_not_give_is_left_as_it_is_and_reads_whole_once_it_is_given() {
        use std::os::unix::fs::PermissionsExt;
        let case = UnreadCase::new("admin-unread-refused");
        std::fs::write(&case.path, UnreadCase::whole()).unwrap();
        std::fs::set_permissions(&case.path, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Root reads a file of no rights: there the start is an ordinary one, and nothing here is asked of it.
        if std::fs::read(&case.path).is_err() {
            let admin = case.start();
            assert!(admin.store().unread().is_some_and(|unread| unread.why.contains("denied")), "{:?}", admin.store().unread());
            admin.saving(|doc| doc.insert("version".into(), json!(1)));
            assert!(!admin.save_if_touched());
            assert_eq!(case.names(), ["admin.json"]);
        }
        std::fs::set_permissions(&case.path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(std::fs::read_to_string(&case.path).unwrap(), UnreadCase::whole());
        let admin = case.start();
        assert_eq!(admin.store().unread(), None, "the next start reads it, and nothing is forbidden any more");
        assert_eq!(admin.read(|doc| doc["hfToken"].clone()), "hf_x");
        assert!(admin.read(|doc| doc["topology"]["serverSlots"].get("c22001").is_some()), "every assembly is there");
    }

    #[test]
    fn no_file_is_a_first_start_and_writes_one() {
        let case = UnreadCase::new("admin-first-start");
        let admin = case.start();
        assert_eq!(admin.store().unread(), None);
        assert_eq!(case.names(), ["admin.json"], "the seeds are written, and nothing is kept of a file that was not there");
        assert!(admin.commit(|doc| Ok(doc.insert("version".into(), json!(1))), |_| {}).is_ok());
        assert_eq!(case.start().read(|doc| doc["version"].clone()), 1);
    }

    #[test]
    fn settings_loaded_over_a_file_that_did_not_read_keep_it_beside_and_lift_the_refusals() {
        let case = UnreadCase::new("admin-unread-import");
        for (at, (what, text)) in UnreadCase::broken().into_iter().enumerate() {
            std::fs::write(&case.path, &text).unwrap();
            let admin = case.start();
            admin.import(&format!("s{at}"), |_| UnreadCase::whole()).unwrap();
            assert_eq!(admin.store().unread(), None, "{what}");
            let kept = case.folder.path.join(format!("admin.json.unreadable-s{at}"));
            assert_eq!(std::fs::read_to_string(kept).unwrap(), text, "{what}: the file that did not read is beside");
            assert_eq!(admin.read(|doc| doc["hfToken"].clone()), "hf_x");
            admin.saving(|doc| doc.insert("version".into(), json!(at)));
            assert!(admin.save_if_touched(), "{what}: changes go to the file again");
        }
    }

    #[test]
    fn settings_loaded_over_a_file_not_given_to_read_leave_it_under_a_second_name() {
        use std::os::unix::fs::PermissionsExt;
        let case = UnreadCase::new("admin-unread-second-name");
        let may = |path: &std::path::Path, mode| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        // Text that is no settings either: root reads it, copies it, and finds the same beside.
        std::fs::write(&case.path, "nobody may read this").unwrap();
        may(&case.path, 0o000);
        let admin = case.start();
        admin.import("s", |_| UnreadCase::whole()).unwrap();
        assert_eq!(case.names(), ["admin.json", "admin.json.unreadable-s"]);
        let kept = case.folder.path.join("admin.json.unreadable-s");
        may(&kept, 0o600);
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "nobody may read this", "it is the very file");
        let admin = case.start();
        assert_eq!(admin.store().unread(), None, "what was loaded is given to read, whatever the file before it was");
        assert_eq!(admin.read(|doc| doc["hfToken"].clone()), "hf_x");
    }

    #[test]
    fn a_file_that_cannot_be_kept_refuses_the_load_of_settings_and_a_load_of_no_settings_replaces_nothing() {
        let case = UnreadCase::new("admin-unread-not-kept");
        // A folder in the file's place is neither copied nor given a second name, not even by root.
        std::fs::create_dir(&case.path).unwrap();
        let admin = case.start();
        let refused = admin.import("s", |_| UnreadCase::whole()).unwrap_err().to_string();
        assert!(refused.contains("admin.json did not read"), "{refused}");
        assert!(admin.store().unread().is_some(), "and everything stays refused");
        assert_eq!(case.names(), ["admin.json"]);
        std::fs::remove_dir(&case.path).unwrap();
        std::fs::write(&case.path, "{").unwrap();
        let admin = case.start();
        assert!(admin.import("s", |_| "[]".to_string()).is_err(), "a list is no settings");
        assert_eq!((std::fs::read_to_string(&case.path).unwrap().as_str(), case.names().len()), ("{", 1));
        assert!(admin.store().unread().is_some());
        // Where the write itself would go through, the refusal alone keeps the file: neither a copy nor a second name is free.
        case.folder.takes_no_copy_of("admin.json", "s");
        let refused = admin.import("s", |_| UnreadCase::whole()).unwrap_err().to_string();
        assert!(refused.contains("is not kept beside"), "{refused}");
        assert_eq!(std::fs::read_to_string(&case.path).unwrap(), "{");
        assert!(admin.store().unread().is_some());
    }
}
