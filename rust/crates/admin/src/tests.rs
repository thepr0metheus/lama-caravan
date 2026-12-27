//! What this crate's tests stand on: a folder of a test's own, a controller over it, a clock in the test's hand, and an HTTP server that answers
//! what the test says. Nothing here reaches the network or the machine's real state.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use crate::app::{App, Outside};
use crate::hand_over::HandOver;
use crate::paths::{AdminPaths, Environment};
use os::clock::{Clock, SystemClock};
use plumbing::SystemCommands;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[path = "../../../tests/folder_names.rs"]
mod folder_names;

/// A folder of a test's own, gone when the test ends, whichever way it ends.
pub struct TestFolder {
    /// Where it is.
    pub path: PathBuf,
}

impl TestFolder {
    /// The folder of the test named `name`. Another test that gives this name is stopped: the two would have one folder.
    pub fn new(name: &str) -> Self {
        folder_names::FolderName::take(name);
        let path = std::env::temp_dir().join(format!("caravan-admin-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path).unwrap();
        Self { path: std::fs::canonicalize(&path).unwrap() }
    }

    /// Every name a copy of `file` could take beside it under `stamp` (`Unreadable::keep`), given to another file: the copy is not made, and the
    /// folder goes on taking writes. A sealed folder would refuse the write as well, and nobody would see who kept the file.
    pub fn takes_no_copy_of(&self, file: &str, stamp: &str) {
        let first = format!("{file}.unreadable-{stamp}");
        for name in (1..100).map(|number| format!("{first}-{number}")).chain([first.clone()]) {
            std::fs::write(self.path.join(name), "another").unwrap();
        }
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

/// A file as it stood before the test: written past the controller, with the folder it lies in.
pub fn put_down(path: &Path, document: &Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, document.to_string()).unwrap();
}

/// Stands in the way of every write of a file by one thread while it lives: a folder in the place of the file the write goes through first
/// (`files::AtomicFile`). A folder closed for writes would stop nobody where the tests run as root.
pub struct InTheWay(PathBuf);

impl InTheWay {
    /// Of the writes of `path` by this thread, from now on.
    pub fn of(path: &Path) -> Self {
        let place = Self::place(path);
        std::fs::create_dir(&place).unwrap();
        Self(place)
    }

    /// Where it stands, for a hand that puts it there later and takes it away.
    pub fn place(path: &Path) -> PathBuf {
        let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
        let name = path.file_name().unwrap().to_string_lossy();
        path.with_file_name(format!("{name}.{}.{thread}.tmp", std::process::id()))
    }
}

impl Drop for InTheWay {
    fn drop(&mut self) {
        std::fs::remove_dir(&self.0).unwrap();
    }
}

thread_local! {
    static DOCUMENTS: Cell<usize> = const { Cell::new(0) };
    static RIGHTS_HELD: Cell<bool> = const { Cell::new(false) };
    static BEFORE_A_CHANGE: Cell<Option<Box<dyn FnMut() -> bool>>> = const { Cell::new(None) };
    static ASKED: Cell<Option<Vec<(String, u64)>>> = const { Cell::new(None) };
    static LAST_MOMENT: Cell<Option<Arc<HandClock>>> = const { Cell::new(None) };
}

/// The document guard itself carries the count, including through publication and unwinding.
pub struct DocumentHeld<'a>(std::sync::MutexGuard<'a, crate::store::base::Document>);

impl<'a> DocumentHeld<'a> {
    /// Every door of the settings store goes through Store::locked.
    pub fn new(doc: std::sync::MutexGuard<'a, crate::store::base::Document>) -> Self {
        DOCUMENTS.set(DOCUMENTS.get() + 1);
        Self(doc)
    }

    /// A thread holding this lock can need the document. Never wait for it inside the document.
    #[track_caller]
    pub fn forbid(lock: &str) {
        assert!(DOCUMENTS.get() == 0, "{lock} under admin.json: take it before the document to avoid deadlock");
    }
}

impl std::ops::Deref for DocumentHeld<'_> {
    type Target = crate::store::base::Document;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for DocumentHeld<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Drop for DocumentHeld<'_> {
    fn drop(&mut self) {
        DOCUMENTS.set(DOCUMENTS.get() - 1);
    }
}

/// The order of two locks: `admin.json` first, the agents' rights second. An agent's read of the settings takes them so. A download took them the
/// other way round, and two such requests in one moment waited for each other for ever, with the whole controller behind them (#765). Whether two
/// requests meet is luck, so no test waits for a meeting: a thread that holds the rights may not ask for `admin.json` at all, whoever else asks. The
/// server answers a request that does with 500, and the test that sent it prints the words below. The controller's own build has none of this.
///
/// The value is the rights in this thread's hands.
pub struct RightsHeld(());

impl RightsHeld {
    /// This thread took the rights.
    pub fn here() -> Self {
        RIGHTS_HELD.set(true);
        Self(())
    }

    /// This thread asks for `admin.json`: it is stopped here if it holds the rights.
    pub fn assert_none() {
        assert!(
            !RIGHTS_HELD.get(),
            "admin.json is asked for under the agents' rights: read it before them, or take it first (#765)"
        );
    }
}

impl Drop for RightsHeld {
    fn drop(&mut self) {
        RIGHTS_HELD.set(false);
    }
}

/// Another hand that changes `admin.json`, or the accounts, at the worst moment for whoever looks at them, decides, and writes under a lock of its own: after
/// the last look and before that write (#763). Two threads meet there by luck, so the one that writes does the other's work too, as it asks for the lock. The
/// controller's own build has none of this. A deletion of a model uses it after the last look at who names the file (#772).
///
/// The value is the hand: gone, it does nothing any more.
pub struct Meanwhile(());

impl Meanwhile {
    /// `act` is asked before each change this thread makes, until it says that its moment came and its work is done.
    pub fn before_a_change(act: impl FnMut() -> bool + 'static) -> Self {
        BEFORE_A_CHANGE.set(Some(Box::new(act)));
        Self(())
    }

    /// This thread is about to change the document, or the accounts.
    pub fn comes() {
        // Taken out first: what it does is a change of its own.
        if let Some(mut act) = BEFORE_A_CHANGE.take()
            && !act()
        {
            BEFORE_A_CHANGE.set(Some(act));
        }
    }
}

impl Drop for Meanwhile {
    fn drop(&mut self) {
        BEFORE_A_CHANGE.set(None);
    }
}

/// What this thread asks the scouts, and how long it waits for each answer at most. That limit is given with the question: a test that adds up the constants
/// goes by, when a question takes another one (#768). The controller's own build has none of this.
pub struct Asked;

impl Asked {
    /// What `work` came to, and what it asked: the path of each question, and its limit in seconds.
    pub fn during<T>(work: impl FnOnce() -> T) -> (T, Vec<(String, u64)>) {
        ASKED.set(Some(Vec::new()));
        let out = work();
        (out, ASKED.take().unwrap())
    }

    /// As `during`, and every answer comes at the very end of the time its question waits: `clock` goes on by it.
    pub fn at_the_last_moment<T>(clock: &Arc<HandClock>, work: impl FnOnce() -> T) -> (T, Vec<(String, u64)>) {
        LAST_MOMENT.set(Some(Arc::clone(clock)));
        let out = Self::during(work);
        LAST_MOMENT.set(None);
        out
    }

    /// This thread asks a scout for `path`, and waits `seconds` for it.
    pub fn note(path: &str, seconds: u64) {
        let clock = LAST_MOMENT.take();
        if let Some(clock) = &clock {
            clock.pass(seconds);
        }
        LAST_MOMENT.set(clock);
        ASKED.set(ASKED.take().map(|mut asked| {
            asked.push((path.to_string(), seconds));
            asked
        }));
    }
}

/// The bytes of a GGUF value: the type code the reader expects, and the value in it. Strings, whole numbers, floats, flags, and
/// arrays of the first two are what a model's header carries; anything else is written as a string rather than guessed at.
fn gguf_value(value: &Value) -> (u32, Vec<u8>) {
    let word = |text: &str| [(text.len() as u64).to_le_bytes().to_vec(), text.as_bytes().to_vec()].concat();
    let number = |value: f64| {
        if value.fract() == 0. && value >= 0. && value <= u64::MAX as f64 {
            (10, (value as u64).to_le_bytes().to_vec())
        } else if value.fract() == 0. {
            (11, (value as i64).to_le_bytes().to_vec())
        } else {
            (12, value.to_le_bytes().to_vec())
        }
    };
    match value {
        Value::String(text) => (8, word(text)),
        Value::Bool(flag) => (7, vec![u8::from(*flag)]),
        Value::Number(one) => number(one.as_f64().unwrap_or_default()),
        Value::Array(items) => {
            let (code, bytes): (Vec<u32>, Vec<Vec<u8>>) = items.iter().map(gguf_value).unzip();
            let item = code.first().copied().unwrap_or(8);
            let mut out = vec![];
            if items.iter().all(|one| one.is_string()) {
                out.extend(items.iter().flat_map(|one| word(one.as_str().unwrap_or_default())));
            } else {
                out.extend(bytes.into_iter().flatten());
            }
            (9, [item.to_le_bytes().to_vec(), (items.len() as u64).to_le_bytes().to_vec(), out].concat())
        }
        other => (8, word(&other.to_string())),
    }
}

/// A GGUF of version 3 with these (key, value) pairs and no tensors after them, the value saying its own type: what a test needs
/// when a reader weighs a model by its numbers — the count of its layers, the width of its heads, the window it was trained for.
/// `models/gguf_header.rs` tests write tensors of their own, to say where they lie.
pub fn gguf_of(pairs: &[(&str, Value)]) -> Vec<u8> {
    let word = |text: &str| [(text.len() as u64).to_le_bytes().to_vec(), text.as_bytes().to_vec()].concat();
    let mut out = b"GGUF".to_vec();
    out.extend(3_u32.to_le_bytes());
    out.extend(0_u64.to_le_bytes());
    out.extend((pairs.len() as u64).to_le_bytes());
    for (key, value) in pairs {
        out.extend(word(key));
        let (code, bytes) = gguf_value(value);
        out.extend(code.to_le_bytes());
        out.extend(bytes);
    }
    out
}

/// A GGUF of these pairs whose header lists `tensors` — each a name and where its data starts after the list — with `data` bytes
/// of a hole after the list: the reader weighs a tensor from its start to the next one's, and the last to the end of the file, so a
/// test says what each weighs by where the next starts, and a model of tens of GiB takes no room on the disk of the test. Each
/// tensor is written as four F32 values: its kind is no part of what is weighed.
pub fn gguf_file(path: &std::path::Path, pairs: &[(&str, Value)], tensors: &[(&str, u64)], data: u64) {
    let word = |text: &str| [(text.len() as u64).to_le_bytes().to_vec(), text.as_bytes().to_vec()].concat();
    let mut out = gguf_of(pairs);
    out.splice(8..16, (tensors.len() as u64).to_le_bytes());
    for (name, offset) in tensors {
        out.extend(word(name));
        out.extend(1_u32.to_le_bytes());
        out.extend(4_u64.to_le_bytes());
        out.extend(0_u32.to_le_bytes());
        out.extend(offset.to_le_bytes());
    }
    let header = (out.len() as u64).div_ceil(32) * 32;
    out.resize(header as usize, 0);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, &out).unwrap();
    std::fs::File::options().write(true).open(path).unwrap().set_len(header + data).unwrap();
}

/// The same file with every value written as a string: enough for a reader to say what the file is, and the simplest thing that is
/// still a GGUF.
pub fn gguf_with(pairs: &[(&str, &str)]) -> Vec<u8> {
    gguf_of(&pairs.iter().map(|(key, value)| (*key, json!(value))).collect::<Vec<_>>())
}

/// The table part of a BASALTMF v2 pack: the 64 KiB header with an entry per section and the `meta` entry beside them, the
/// metadata blob itself, where the sections stand, and where the blob stands. Section data is not in the header — only its
/// declared bytes, which is all the reader weighs a pack by.
fn basalt_table(kv: &Value, sections: &[(&str, u64)]) -> (Vec<u8>, Vec<u8>, u64) {
    let meta = serde_json::to_vec(&json!({"gguf_kv": kv})).unwrap();
    let mut at = 65536u64;
    let mut offsets = Vec::new();
    for (_, length) in sections {
        offsets.push(at);
        at += length;
    }
    let meta_at = at;
    let mut head = vec![0u8; 65536];
    head[..8].copy_from_slice(b"BASALTMF");
    head[8..12].copy_from_slice(&2u32.to_le_bytes());
    head[12..16].copy_from_slice(&((sections.len() + 1) as u32).to_le_bytes());
    head[16..24].copy_from_slice(&(meta_at + meta.len() as u64).to_le_bytes());
    for (index, (name, length)) in sections.iter().enumerate() {
        let entry = 64 + index * 128;
        head[entry..entry + name.len()].copy_from_slice(name.as_bytes());
        head[entry + 64..entry + 72].copy_from_slice(&offsets[index].to_le_bytes());
        head[entry + 72..entry + 80].copy_from_slice(&length.to_le_bytes());
    }
    let entry = 64 + sections.len() * 128;
    head[entry..entry + 4].copy_from_slice(b"meta");
    head[entry + 64..entry + 72].copy_from_slice(&meta_at.to_le_bytes());
    head[entry + 72..entry + 80].copy_from_slice(&(meta.len() as u64).to_le_bytes());
    (head, meta, meta_at)
}

/// The bytes of a small BASALTMF v2 pack of these sections and this `gguf_kv`, written whole: section data stands between
/// the table and the metadata as zeros, so this is only for sections of a test's size.
pub fn basalt_pack(kv: &Value, sections: &[(&str, u64)]) -> Vec<u8> {
    let (mut out, meta, meta_at) = basalt_table(kv, sections);
    out.extend(vec![0u8; (meta_at - 65536) as usize]);
    out.extend(meta);
    out
}

/// A BASALTMF v2 pack of these section sizes laid down on the disk as the real one lies in the machine: the table, the
/// metadata where its entry points, and the holes between them reading as nought — a pack whose experts section is 50 GiB
/// costs one sparse extension, not one write.
pub fn basalt_pack_at(path: &Path, kv: &Value, sections: &[(&str, u64)]) {
    let (head, meta, meta_at) = basalt_table(kv, sections);
    let mut file = std::fs::File::create(path).unwrap();
    file.write_all(&head).unwrap();
    file.seek(SeekFrom::Start(meta_at)).unwrap();
    file.write_all(&meta).unwrap();
}

/// A package's table of models as the runner registry reads it (#437): the file its engine.toml declares (`[models] table`), the one an
/// import and the library read — a test reads that file, not a copy of its own.
pub struct PackageTable;

impl PackageTable {
    /// The table of listed files `engine`'s package declares, as an import reads it (`Runner::weights_table`).
    pub fn weights(engine: &str) -> Value {
        let defaults = crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() };
        let registry = crate::domain::runner::RunnerRegistry::new(&defaults).unwrap();
        serde_json::from_str(registry.get(engine).weights_table().unwrap()).unwrap()
    }

    /// The row of `table` its field takes as `word`.
    pub fn row<'t>(table: &'t Value, word: &str) -> &'t Value {
        table["rows"].as_array().unwrap().iter().find(|row| row["word"] == word).unwrap()
    }
}

/// The catalog compiled in, with the package of one engine as it stood before #229 gave it a source: the tables of its install taken
/// out, its row as it is. The catalog holds fewer packages that say no source as #229 goes on; a test of what such a package is told
/// stands on this one, not on whichever package of the catalog still says none.
pub struct CatalogBefore {
    texts: Vec<(&'static str, String)>,
}

impl CatalogBefore {
    /// The tables of an install, by the first word of their header: `[source.pip]`, `[[fetch]]`, `[license]`, `[[install]]`, …
    const INSTALL: [&'static str; 7] = ["source", "fetch", "license", "install", "needs", "newer", "frozen"];

    /// The catalog with the package of `engine` before its source.
    pub fn source_of(engine: &str) -> Self {
        let texts = crate::domain::runner::PackageShelf::BUILT_IN
            .iter()
            .map(|(id, text)| (*id, if *id == engine { Self::without_install(text) } else { (*text).to_string() }))
            .collect();
        Self { texts }
    }

    /// The shelf of these texts.
    pub fn shelf(&self) -> crate::domain::runner::PackageShelf {
        let texts: Vec<(&str, &str)> = self.texts.iter().map(|(id, text)| (*id, text.as_str())).collect();
        crate::domain::runner::PackageShelf::of(&texts).unwrap()
    }

    /// The registry over these texts.
    pub fn registry(&self, defaults: &crate::domain::runner::RunnerDefaults) -> crate::domain::runner::RunnerRegistry {
        crate::domain::runner::RunnerRegistry::with(defaults, self.shelf()).unwrap()
    }

    /// `text` without the tables of an install: a header's line starts a table, and every line up to the next header is that table's.
    fn without_install(text: &str) -> String {
        let mut dropping = false;
        let mut kept = String::new();
        for line in text.lines() {
            if let Some(header) = line.trim_start().strip_prefix('[') {
                let first = header.trim_start_matches('[').split(['.', ']']).next().unwrap_or_default().trim();
                dropping = Self::INSTALL.contains(&first);
            }
            if !dropping {
                kept.push_str(line);
                kept.push('\n');
            }
        }
        kept
    }
}

/// A machine that holds every engine of the catalog as its package installs it (#424): a start runs only on a version of its engine's
/// package, so a test of anything else starts its cells on a machine whose scout says each package stands there whole, at the version
/// it pins, in `/home/u/engines/<id>/<version>`.
pub struct PinsHeld;

impl PinsHeld {
    /// Such a machine's list of installs (`installedEngines`), by the catalog of `registry`.
    pub fn list(registry: &crate::domain::runner::RunnerRegistry) -> Value {
        let rows = registry.catalog_packages().filter_map(|facts| {
            let version = facts.plan.as_ref()?.version();
            let path = format!("/home/u/engines/{}/{version}", facts.id);
            Some(json!({"engine": facts.id, "version": version, "state": "installed", "path": path}))
        });
        Value::Array(rows.collect())
    }

    /// The record of machine `host` of `app` says that list: made where there is none, kept as it was otherwise but for the list.
    pub fn on(app: &App, host: &str) {
        let list = Self::list(&app.runners);
        app.admin.saving(|doc| {
            let mut topology = crate::store::topology::Topology::of(doc);
            let record = topology.hosts().entry(host.to_string()).or_insert_with(|| json!({}));
            if !record.is_object() {
                *record = json!({});
            }
            record["installedEngines"] = list;
        });
    }

    /// `record`, a machine's record a test writes, with that list.
    pub fn in_record(registry: &crate::domain::runner::RunnerRegistry, mut record: Value) -> Value {
        record["installedEngines"] = Self::list(registry);
        record
    }
}

/// The caravan as #648 left the owner's (its twin over the snapshot is `owner_aliases` of `tests/golden.rs`): every meaning of the
/// dictionary an alias under its own key, with its role and its commands on every engine ID.
pub struct OwnerAliases;

impl OwnerAliases {
    /// Document `doc` given the groups and the aliases.
    pub fn put(doc: &mut crate::store::base::Document, registry: &crate::domain::runner::RunnerRegistry) {
        use crate::domain::aliases::{AliasIdMint, AliasesLang, AliasesMove};
        use crate::domain::param_groups::ParamGroups;
        let mut entries = serde_json::Map::new();
        for ready in crate::domain::aliases::ready::ReadyAliasesTable::get().unwrap().aliases() {
            if ready.key == "all-experts-in-ram" {
                continue;
            }
            entries.insert(
                ready.key.clone(),
                json!({"id":ready.key,"group":ready.group,"kind":ready.template.agent_kind(),"memory":true,"carriers":{}}),
            );
        }
        let groups: serde_json::Map<String, Value> =
            ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
        doc.insert("paramGroups".into(), json!({"groups": groups, "order": ParamGroups::SEED}));
        doc.insert("paramEntries".into(), Value::Object(entries));
        assert!(AliasesMove::migrate(doc, registry, AliasesLang::Ru, &AliasIdMint::sequential()).unwrap());
    }
}

/// The body of a review mark of the adapter of engine ID `number` as the row stands in `doc` (#714): its key, its active revision and
/// that revision's files — what a reviewer that read the revision sends.
pub struct ReviewMark;

impl ReviewMark {
    /// `{number, rowId, rev, files}` of the active revision.
    pub fn of(doc: &crate::store::base::Document, registry: &crate::domain::runner::RunnerRegistry, number: &str) -> Value {
        let row = crate::domain::engine_ids::EngineIds::find(doc, registry, number).unwrap().unwrap();
        let adapter = row.launch.as_ref().unwrap().adapter.as_ref().unwrap();
        let files: Vec<Value> = adapter
            .revision(adapter.current)
            .unwrap()
            .files
            .iter()
            .map(|file| json!({"name": file.name, "sha256": file.sha256}))
            .collect();
        json!({"number": number, "rowId": row.row_id(), "rev": adapter.current, "files": files})
    }
}

/// A controller over a folder, in a container's layout: its data folder is `<folder>/data`, its models `<folder>/models`.
pub struct TestApp;

impl TestApp {
    /// With the machine's clock; `vars` are laid over the environment it starts in.
    pub fn over(folder: &Path, vars: &[(&str, &str)]) -> Arc<App> {
        Self::with_clock(folder, vars, Arc::new(SystemClock::new()))
    }

    /// With a clock of the test's.
    pub fn with_clock(folder: &Path, vars: &[(&str, &str)], clock: Arc<dyn Clock>) -> Arc<App> {
        for inner in ["data", "models", "home"] {
            std::fs::create_dir_all(folder.join(inner)).unwrap();
        }
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let mut all: BTreeMap<String, String> = BTreeMap::from([
            ("CARAVAN_DATA_DIR".to_string(), text(folder.join("data"))),
            ("LLAMA_MODELS_DIR".to_string(), text(folder.join("models"))),
            ("HOME".to_string(), text(folder.join("home"))),
            ("CARAVAN_TEST_ALIAS_IDS".to_string(), "1".to_string()),
            // No test asks the internet: port 0 refuses at once. A test of what the internet says names its own stand-in (#654).
            (App::OUTSIDE.to_string(), "http://127.0.0.1:0".to_string()),
        ]);
        all.extend(vars.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())));
        let env = Environment::of(all, folder.join("home"));
        let paths = AdminPaths::from_env(&env, folder.to_path_buf(), true).unwrap();
        let handed = HandOver::of(&env);
        App::new(paths, Outside { clock, commands: Arc::new(SystemCommands::default()), env, handed }).unwrap()
    }
}

/// A clock in the test's hand: it stands where it was put, and goes on by `step` at each look when one is set.
#[derive(Debug, Default)]
pub struct HandClock {
    millis: AtomicU64,
    step: AtomicU64,
    /// By how many seconds the time of day was put, on or back.
    put: AtomicI64,
    /// Whether whoever sleeps by it sleeps until the test wakes them, and how many do.
    sleepers: Mutex<(bool, usize)>,
    woken: Condvar,
}

impl HandClock {
    /// Standing at `seconds`.
    pub fn at(seconds: u64) -> Arc<Self> {
        let clock = Self::default();
        clock.millis.store(seconds * 1000, Ordering::SeqCst);
        Arc::new(clock)
    }

    /// Goes on by `seconds`.
    pub fn pass(&self, seconds: u64) {
        self.millis.fetch_add(seconds * 1000, Ordering::SeqCst);
    }

    /// Somebody puts the time of day `seconds` on, or back where that is below 0. The side that only goes forward knows nothing of it.
    pub fn put(&self, seconds: i64) {
        self.put.fetch_add(seconds, Ordering::SeqCst);
    }

    /// Whoever sleeps by it from now on sleeps until `wake`: the test has its way meanwhile.
    pub fn hold_sleepers(&self) {
        self.sleepers.lock().unwrap().0 = true;
    }

    /// How many sleep.
    pub fn sleepers(&self) -> usize {
        self.sleepers.lock().unwrap().1
    }

    pub fn wake(&self) {
        self.sleepers.lock().unwrap().0 = false;
        self.woken.notify_all();
    }

    /// Every look at it from now on takes `seconds`: a wait that counts on the clock ends without waiting.
    pub fn each_look_takes(&self, seconds: u64) {
        self.step.store(seconds * 1000, Ordering::SeqCst);
    }
}

impl Clock for HandClock {
    fn epoch(&self) -> f64 {
        self.monotonic() + self.put.load(Ordering::SeqCst) as f64
    }

    fn monotonic(&self) -> f64 {
        self.millis.fetch_add(self.step.load(Ordering::SeqCst), Ordering::SeqCst) as f64 / 1000.0
    }

    fn thread_cpu(&self) -> Option<f64> {
        None
    }

    fn sleep(&self, duration: Duration) {
        self.millis.fetch_add(u64::try_from(duration.as_millis()).unwrap(), Ordering::SeqCst);
        let mut sleepers = self.sleepers.lock().unwrap();
        sleepers.1 += 1;
        self.woken.wait_while(sleepers, |(held, _)| *held).unwrap().1 -= 1;
    }
}

/// A disk in a test's hands: what the test does as a thread comes to read or to write, on that very thread and before the disk answers it. So what comes
/// «while the disk writes» comes then, and not by luck. The controller's own build has none of this.
#[derive(Default)]
pub struct DiskInHand(Mutex<Option<Box<dyn FnMut() + Send>>>);

impl DiskInHand {
    /// `act` is done each time the disk is asked from now on.
    pub fn takes(&self, act: impl FnMut() + Send + 'static) {
        *self.0.lock().unwrap() = Some(Box::new(act));
    }

    /// A thread has come to the disk.
    pub fn is_asked(&self) {
        // Taken out first: what it does may bring somebody to the disk too.
        let act = self.0.lock().unwrap().take();
        if let Some(mut act) = act {
            act();
            self.0.lock().unwrap().get_or_insert(act);
        }
    }
}

/// A disk that does not answer: whoever asks it stands there until the test's word. It answers by itself after `LIMIT`, so that a test nobody should wait
/// in ends whichever way the code goes.
pub struct StuckDisk {
    came: std::sync::mpsc::Receiver<()>,
    word: std::sync::mpsc::Sender<()>,
    late: Arc<AtomicBool>,
}

impl StuckDisk {
    /// How long it stands without a word.
    const LIMIT: Duration = Duration::from_secs(10);

    /// In the place of `disk`, which does what it is asked `first` times more.
    pub fn after(mut first: usize, disk: &DiskInHand) -> Self {
        Self::unless(disk, move || {
            let answers = first > 0;
            first = first.saturating_sub(1);
            answers
        })
    }

    /// In the place of `disk`, which does what it is asked for as long as `answers` says so.
    pub fn unless(disk: &DiskInHand, mut answers: impl FnMut() -> bool + Send + 'static) -> Self {
        let ((comes, came), (word, said)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
        let late = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&late);
        disk.takes(move || {
            if answers() {
                return;
            }
            comes.send(()).unwrap_or_default();
            if said.recv_timeout(Self::LIMIT) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                seen.store(true, Ordering::SeqCst);
            }
        });
        Self { came, word, late }
    }

    /// Waits till somebody stands there.
    pub fn holds_somebody(&self) {
        self.came.recv_timeout(Self::LIMIT).unwrap();
    }

    /// It answers now and from now on; whether it stood till this word: nobody the test followed waited for it.
    pub fn answers(self) -> bool {
        drop(self.word);
        !self.late.load(Ordering::SeqCst)
    }
}

/// A folder whose disk does not answer, till it is let go: whoever looks into it stands there. The thread of the test itself stops at once in words instead, for
/// it would stand there too, with whatever it holds. The places the program looks into a library at come here first (`stands`).
pub struct SilentFolder(PathBuf);

/// The silent folders of all the tests under way, each with the thread of its test.
type Silences = Vec<(PathBuf, std::thread::ThreadId)>;

impl SilentFolder {
    /// How long somebody stands there at the most: a test nobody should wait in ends whichever way the code goes.
    const LIMIT: Duration = Duration::from_secs(60);

    /// `folder` answers nobody from now on.
    pub fn of(folder: &Path) -> Self {
        Self::held().push((folder.to_path_buf(), std::thread::current().id()));
        Self(folder.to_path_buf())
    }

    fn held() -> std::sync::MutexGuard<'static, Silences> {
        static HELD: Mutex<Silences> = Mutex::new(Vec::new());
        HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Told whenever one answers again.
    fn answered() -> &'static Condvar {
        static ANSWERED: Condvar = Condvar::new();
        &ANSWERED
    }

    /// Somebody has come to look at `path`.
    #[track_caller]
    pub fn stands(path: &Path) {
        let held = Self::held();
        let Some((_, test)) = held.iter().find(|(folder, _)| path.starts_with(folder)) else { return };
        if *test == std::thread::current().id() {
            drop(held);
            panic!("the thread of the test looks at {}, whose disk does not answer", path.display());
        }
        let silent = |held: &mut Silences| held.iter().any(|(folder, _)| path.starts_with(folder));
        drop(Self::answered().wait_timeout_while(held, Self::LIMIT, silent));
    }
}

impl Drop for SilentFolder {
    fn drop(&mut self) {
        Self::held().retain(|(folder, _)| *folder != self.0);
        Self::answered().notify_all();
    }
}

/// One answer of the controller's as a client receives it: a GET of `target` (with these fields) handed to `answer`, which writes into
/// the exchange; what comes back is its status, its head and its body. A route's handler is called the way the server calls it.
pub struct OneAnswer;

impl OneAnswer {
    /// The answer to a GET of `target`.
    pub fn of(
        target: &str,
        fields: &[(&str, &str)],
        answer: impl FnOnce(&mut crate::web::Exchange<'_>),
    ) -> (u16, String, Vec<u8>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let reader = std::thread::spawn(move || {
            let mut raw = Vec::new();
            client.read_to_end(&mut raw).unwrap();
            raw
        });
        let mut source = std::io::BufReader::new(server.try_clone().unwrap());
        let mut headers = wire::Headers::new();
        for (name, value) in fields {
            headers.push(*name, value.as_bytes());
        }
        let head = wire::RequestHead { method: "GET".to_string(), target: target.to_string(), headers };
        let mut exchange = crate::web::Exchange::new(head, &mut source, &server, "127.0.0.1".to_string(), 0, "test");
        assert!(exchange.reads_less(), "until a guard says who asks, the secrets of an answer are hidden");
        // No guard stands before a route asked by itself: it answers as to who reads all of it.
        exchange.reads_by(None);
        answer(&mut exchange);
        drop(exchange);
        server.shutdown(std::net::Shutdown::Both).unwrap();
        let raw = reader.join().unwrap();
        let cut = raw.windows(4).position(|four| four == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(raw.get(..cut).unwrap()).into_owned();
        let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, head, raw.get(cut + 4..).unwrap().to_vec())
    }
}

/// An HTTP server that answers what the test says: one request on a connection, the answer's bytes as they are, and then it closes. So an answer can
/// be cut anywhere, or be no HTTP at all. Pointed at by `CARAVAN_HUB_URL`, it is the hub.
pub struct StandIn {
    address: String,
    heads: Arc<Mutex<Vec<String>>>,
    /// Said when the test lets it go (`Drop`): its thread ends at the next connection, and its socket with it.
    closed: Arc<AtomicBool>,
}

impl StandIn {
    /// Serving: `answer` takes the head of a request, as it came, and gives the bytes that go back.
    pub fn serving(answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        Self::serve(false, answer)
    }

    /// A pre-header scout identifies itself before each order. The stand still counts the question.
    pub fn scout(host: &str, answer: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> Self {
        let pairing = json!({"hostId": host}).to_string();
        Self::serving_at_once(move |request| {
            if request.starts_with("GET /api/pairing ") {
                Self::answer("200 OK", "", pairing.as_bytes())
            } else {
                answer(request)
            }
        })
    }

    /// Serving as `serving` does, each request read whole and each connection on a thread of its own: an answer that waits — a model that
    /// still writes — holds up no other request of its machine (issue #746).
    pub fn serving_at_once(answer: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heads = Arc::new(Mutex::new(Vec::new()));
        let closed = Arc::new(AtomicBool::new(false));
        let (kept, closing, answer) = (Arc::clone(&heads), Arc::clone(&closed), Arc::new(answer));
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if closing.load(Ordering::SeqCst) {
                    return;
                }
                let (kept, answer) = (Arc::clone(&kept), Arc::clone(&answer));
                std::thread::spawn(move || {
                    let request = Self::read(&mut stream, true);
                    kept.lock().unwrap().push(request.clone());
                    drop(stream.write_all(&answer(&request)));
                });
            }
        });
        Self { address, heads, closed }
    }

    fn serve(whole: bool, answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heads = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&heads);
        let closed = Arc::new(AtomicBool::new(false));
        let closing = Arc::clone(&closed);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if closing.load(Ordering::SeqCst) {
                    return;
                }
                let head = Self::read(&mut stream, whole);
                let bytes = answer(&head);
                kept.lock().unwrap().push(head);
                drop(stream.write_all(&bytes));
            }
        });
        Self { address, heads, closed }
    }

    /// What one read gives; `whole`, the request to the end of its body.
    fn read(stream: &mut std::net::TcpStream, whole: bool) -> String {
        let mut bytes = Vec::new();
        let mut chunk = vec![0u8; 16 * 1024];
        loop {
            let read = stream.read(&mut chunk).unwrap_or(0);
            bytes.extend_from_slice(&chunk[..read]);
            let text = String::from_utf8_lossy(&bytes).into_owned();
            if read == 0 || !whole {
                return text;
            }
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let length = head
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase().strip_prefix("content-length:").map(|said| said.trim().to_string())
                    })
                    .and_then(|said| said.parse::<usize>().ok())
                    .unwrap_or(0);
                if body.len() >= length {
                    return text;
                }
            }
        }
    }

    /// Serving a table: the first row whose path the target starts with answers with `(status line, fields, body)`, and any other target with a 404.
    pub fn table(rows: Vec<(String, String, String, Vec<u8>)>) -> Self {
        Self::table_of(false, rows)
    }

    /// Serving a table as `table` does, each request read whole first — its head, and its body as far as its `Content-Length` says. A
    /// server that answers over a body it left unread resets the connection, and the client may see its answer dropped (`net::Closing`):
    /// a stand-in of a scout that takes a plan in its body reads it, or its test goes red by the clock (#296, a full run under load).
    pub fn table_whole(rows: Vec<(String, String, String, Vec<u8>)>) -> Self {
        Self::table_of(true, rows)
    }

    fn table_of(whole: bool, rows: Vec<(String, String, String, Vec<u8>)>) -> Self {
        Self::serve(whole, move |head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            match rows.iter().find(|row| target.starts_with(row.0.as_str())) {
                Some((_, status, fields, body)) => Self::answer(status, fields, body),
                None => Self::answer("404 Not Found", "", b"nothing here"),
            }
        })
    }

    /// A whole answer's bytes. `fields` are whole lines, each with its CRLF.
    pub fn answer(status: &str, fields: &str, body: &[u8]) -> Vec<u8> {
        let mut out =
            format!("HTTP/1.1 {status}\r\n{fields}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out
    }

    /// The address it listens at, with no slash at its end.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The head of each request so far, in their order.
    pub fn asked(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }

    /// The target of each request so far.
    pub fn targets(&self) -> Vec<String> {
        self.asked().iter().map(|head| head.split_whitespace().nth(1).unwrap_or_default().to_string()).collect()
    }
}

impl Drop for StandIn {
    /// Its thread waits for a connection: one more, after the word to close, lets it see the word.
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
        drop(std::net::TcpStream::connect(self.address.trim_start_matches("http://")));
    }
}

/// Issue #772: two tests that gave one name to their folders failed now and then, when they met. The second is stopped also when they do not.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_folder_has_one_test() {
    let asked_by = |test: &str| {
        let thread = std::thread::Builder::new().name(test.to_string());
        thread.spawn(|| drop(TestFolder::new("of-one-test"))).unwrap().join()
    };
    assert!(asked_by("the-first").is_ok() && asked_by("the-first").is_ok(), "a test takes its own folder again");
    let words = asked_by("another").unwrap_err().downcast::<String>().unwrap();
    assert!(["`of-one-test`", "`the-first`", "`another`"].iter().all(|said| words.contains(said)), "{words}");
    assert!(
        std::thread::spawn(|| drop(TestFolder::new("of-one-test"))).join().is_ok(),
        "negative: a thread with no name of a test"
    );
}

/// A stand-in closes when its test lets it go. Each one stayed open to the end of the run before: 489 listening sockets in the one
/// process of the controller's tests, past what the CI's container lets it open (os error 24, pipelines 3175 and 3177).
#[cfg(not(feature = "half_two"))]
#[test]
fn a_stand_in_closes_when_its_test_lets_it_go() {
    let stand_in = StandIn::table(Vec::new());
    let at = stand_in.address().trim_start_matches("http://").to_string();
    assert!(std::net::TcpStream::connect(&at).is_ok(), "it listens while the test holds it");
    drop(stand_in);
    let closed = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        std::net::TcpStream::connect(&at).is_err()
    });
    assert!(closed, "negative: nothing listens at {at} once the stand-in is gone");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_stand_in_answers_by_its_table_and_remembers() {
    let stand_in = StandIn::table(vec![("/a".to_string(), "200 OK".to_string(), String::new(), b"yes".to_vec())]);
    let client = plumbing::HttpClient::new();
    let timeout = std::time::Duration::from_secs(5);
    let said = client.ask("GET", &format!("{}/a/b", stand_in.address()), &[], b"", timeout).unwrap().text(100).unwrap();
    assert_eq!(said, b"yes");
    assert!(client.ask("GET", &format!("{}/z", stand_in.address()), &[], b"", timeout).is_err());
    assert_eq!(stand_in.targets(), ["/a/b", "/z"]);
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_hand_clock_stands_until_it_is_moved() {
    let clock = HandClock::at(100);
    assert_eq!(clock.epoch(), 100.0);
    clock.pass(5);
    assert_eq!(clock.epoch(), 105.0);
    clock.each_look_takes(1);
    assert_eq!((clock.epoch(), clock.epoch()), (105.0, 106.0));
    clock.each_look_takes(0);
    clock.put(-60);
    assert_eq!((clock.epoch(), clock.monotonic()), (47.0, 107.0), "put back, and nobody can put the other side");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn an_app_lives_in_its_folder_and_is_told_the_hub() {
    let folder = TestFolder::new("rig");
    let real = TestApp::over(&folder.path, &[]);
    assert_eq!(real.hub(), "https://huggingface.co");
    assert!(real.models_dir().starts_with(&folder.path));
    let told = TestApp::over(&folder.path, &[("CARAVAN_HUB_URL", "http://127.0.0.1:9/")]);
    assert_eq!(told.hub(), "http://127.0.0.1:9");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_thread_that_holds_the_agents_rights_is_stopped_when_it_asks_for_the_main_document() {
    let folder = TestFolder::new("lock-order");
    let app = TestApp::over(&folder.path, &[]);
    let rights = &app.agent_access;
    let id = rights.create("operator", "Codex", 1_000).unwrap()["account"]["id"].as_str().unwrap().to_string();
    let issued = rights.issue("operator", &id, 1, 9_000, 1_000).unwrap();
    let agent = rights.identify(&format!("Bearer {}", issued["token"].as_str().unwrap()), 1_000).unwrap().unwrap();

    let document_first = app.admin.read(|_| rights.with_current(&agent, 1_000, |_| Ok(())));
    assert_eq!(document_first.unwrap(), Some(()), "the one order goes through");
    let rights_first = || rights.with_current(&agent, 1_000, |_| Ok(app.admin.read(|doc| doc.len())));
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(rights_first)).unwrap_err();
    let words = stopped.downcast_ref::<&str>().unwrap();
    assert!(words.contains("under the agents' rights"), "negative: the other order is stopped in words: {words}");
    app.admin.read(|_| ());
}
