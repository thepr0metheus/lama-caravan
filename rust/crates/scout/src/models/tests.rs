//! The model cache of a machine, by value: only what this scout downloaded ever goes, never what a cell holds or what is being written, and a copy takes a
//! model's name only when it is whole.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::*;
use crate::config::ScoutConfig;
use crate::http_client::HttpClient;
use crate::models::reservations::{RoomAsked, RoomFor};
use crate::models::uses::ModelUses;
use crate::state::ScoutState;
use crate::tests::{HandClock, HandDisks, Soon, StandIn, TestFolder, pieces_of};
use net::Sha256;
use rules::Pieces;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const A: &str = "org/a/q4/a-Q4.gguf";
const B: &str = "org/b/q4/b-Q4.gguf";
const C: &str = "org/c/q4/c-Q4.gguf";
const C_MM: &str = "org/c/mmproj-c.gguf";
const S1: &str = "org/s/q4/s-00001-of-00002.gguf";
const S2: &str = "org/s/q4/s-00002-of-00002.gguf";
const FOLDER: &str = "fold/x";
const FOREIGN: &str = "org/f/foreign.gguf";
/// A model that is not here: what room is asked for.
const NEW: &str = "org/n/q4/n-Q4.gguf";
const RECORD: &str = ".caravan-downloads.json";

type Files = Box<dyn Fn() -> Vec<String> + Send>;

/// The cells as the keeper asks them, in the test's hand.
#[derive(Default)]
struct Cells {
    requested: Mutex<Vec<String>>,
    held: Mutex<Vec<String>>,
    /// What they hold besides, by the moment they are asked.
    by_now: Mutex<Option<Files>>,
    live: Mutex<BTreeSet<String>>,
    loading: Mutex<BTreeSet<String>>,
}

impl CellsInUse for Cells {
    fn requested(&self) -> Vec<(String, Vec<String>)> {
        let files = self.requested.lock().unwrap().clone();
        if files.is_empty() { Vec::new() } else { vec![("c30300".into(), files)] }
    }

    fn named_files(&self) -> Vec<(String, Vec<String>)> {
        let mut held = self.held.lock().unwrap().clone();
        held.extend(self.by_now.lock().unwrap().iter().flat_map(|held| held()));
        vec![("c30300".into(), held)]
    }

    fn live_cells(&self) -> BTreeSet<String> {
        self.live.lock().unwrap().clone()
    }

    fn loading_cells(&self) -> BTreeSet<String> {
        self.loading.lock().unwrap().clone()
    }

    /// The test's cells are called by their names: no port is leased here.
    fn called(&self, cells: &BTreeSet<String>) -> Vec<String> {
        cells.iter().cloned().collect()
    }
}

/// A scout's two shelves in a folder of their own: the cache, and the SSD cache.
pub(super) struct Rig {
    folder: TestFolder,
    cache: PathBuf,
    config: Arc<ScoutConfig>,
    state: Arc<ScoutState>,
    models: Arc<ModelFetcher>,
    pub(super) keeper: Arc<CacheKeeper>,
    work_models: Arc<ModelFetcher>,
    work: Arc<CacheKeeper>,
    cells: Arc<Cells>,
    clock: Arc<HandClock>,
    disks: Arc<HandDisks>,
}

impl Rig {
    pub(super) fn new(name: &str) -> Self {
        Self::with_view(name, || false)
    }

    /// The same, with this word on whether the machine can show a model through the controller.
    fn with_view(name: &str, can: fn() -> bool) -> Self {
        Self::with_progress(name, can, Arc::new(|_, _| {}))
    }

    fn with_progress(name: &str, can: fn() -> bool, report: Progress) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        // TestFolder adds the PID. Distinguish rigs in the same process even if their labels match.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = TestFolder::new(&format!("models-{}-{name}", NEXT.fetch_add(1, Ordering::Relaxed)));
        let cache = folder.path.join("cache");
        fs::write(folder.path.join("config.json"), json!({"modelsBasePath": cache.to_string_lossy()}).to_string()).unwrap();
        Self::from_folder(folder, can, report)
    }

    fn from_folder(folder: TestFolder, can: fn() -> bool, report: Progress) -> Self {
        let cache = folder.path.join("cache");
        let config = Arc::new(ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        let state = Arc::new(ScoutState::load(&folder.path.join("state.json"), 0));
        let clock = HandClock::at(1000);
        let splits = Arc::new(SplitGguf::new().unwrap());
        let disks = Arc::new(HandDisks::default());
        let parts = ShelfParts::new(
            Arc::clone(&config),
            report,
            &state,
            Arc::<HandClock>::clone(&clock),
            Arc::new(HttpClient::new()),
            Arc::clone(&splits),
            Arc::<HandDisks>::clone(&disks),
        )
        .with_view_word(can);
        let (models, work_models) =
            (Arc::new(ModelFetcher::new(&parts, &Shelf::CACHE)), Arc::new(ModelFetcher::new(&parts, &Shelf::WORK)));
        // A lost config would otherwise send model operations to the user's home directory.
        assert_eq!(models.cache_dir(), cache, "model test cache outside its temporary folder");
        assert_eq!(work_models.cache_dir(), cache.join(".strata"), "model test work shelf outside its temporary folder");
        let cells = Arc::new(Cells::default());
        let keeper_of = |models: &Arc<ModelFetcher>| {
            CacheKeeper::new(
                &state,
                Arc::clone(models),
                Arc::<Cells>::clone(&cells),
                Arc::clone(&splits),
                Arc::<HandClock>::clone(&clock),
            )
        };
        // The keepers are Arcs, as `Cells` owns them: a shelf asked to bring a copy hands itself to the thread that brings it.
        let (keeper, work) = (Arc::new(keeper_of(&models)), Arc::new(keeper_of(&work_models)));
        Self { folder, cache, config, state, models, keeper, work_models, work, cells, clock, disks }
    }

    /// A file in the cache this scout did not download.
    fn put(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.cache.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    /// A file in the cache this scout downloaded.
    fn ours(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.put(rel, bytes);
        self.models.downloaded.add(&path);
        path
    }

    /// A file of `size` bytes that takes no room: a budget is counted in gibibytes.
    fn ours_of(&self, rel: &str, size: u64) -> PathBuf {
        let path = self.cache.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(&path).unwrap().set_len(size).unwrap();
        self.models.downloaded.add(&path);
        path
    }

    /// A cache holding three models that ran or may have (A oldest, C with its projector), a split model, a folder model and a file this scout did not download.
    fn shelf(name: &str) -> Self {
        let rig = Self::new(name);
        for (rel, size) in [(A, 10), (B, 20), (C, 30), (C_MM, 5), (S1, 7), (S2, 8)] {
            rig.ours(rel, &vec![b'x'; size]);
        }
        rig.put(FOREIGN, &[b'x'; 9]);
        rig.put(&format!("{FOLDER}/FP32/weights.bin"), &[b'x'; 40]);
        rig.put(&format!("{FOLDER}/FP32/config.json"), &[b'x'; 2]);
        rig.models.downloaded.add(&rig.cache.join(FOLDER));
        rig
    }

    /// A start of these files that got as far as a running process.
    fn ran(&self, cell: &str, files: &[&str]) {
        self.begin(cell, files);
        self.keeper.uses.commit(cell);
    }

    fn begin(&self, cell: &str, files: &[&str]) {
        self.keeper.uses.begin(cell, &files.iter().map(|file| (*file).to_string()).collect::<Vec<_>>());
    }

    /// The files in the cache, its hidden ones not.
    fn left(&self) -> Vec<String> {
        let mut out: Vec<String> = Walk::entries(&self.cache)
            .into_iter()
            .filter(|path| path.is_file() && !path.file_name().unwrap().to_string_lossy().starts_with('.'))
            .map(|path| path.strip_prefix(&self.cache).unwrap().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    /// What the record names, inside the cache.
    fn written_down(&self) -> Vec<String> {
        self.models.downloaded.names().into_iter().collect()
    }

    fn with_controller(self, controller: &StandIn) -> Self {
        self.config.set("controllerUrl", json!(controller.address()));
        self
    }

    /// The library has every file that lies on the two shelves, by the name it has there, for as long as the test holds it.
    #[must_use]
    fn has_a_whole_library(&self) -> StandIn {
        let shelves = [Arc::clone(&self.models), Arc::clone(&self.work_models)];
        let controller = StandIn::serving(move |head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            let asked = target.split_once("path=").and_then(|(_, query)| query.split('&').next()).unwrap_or_default();
            let here = shelves.iter().map(|models| models.cache_dir().join(asked)).find(|path| path.exists());
            let Some(path) = here else { return StandIn::answer("404 Not Found", b"") };
            if target.starts_with("/api/models/folder?") {
                let files = Walk::files_with_sizes(&path);
                let files: Vec<Value> =
                    files.iter().map(|(file, size)| json!({"path": file.strip_prefix(&path).unwrap(), "size": size})).collect();
                return StandIn::answer("200 OK", json!({"files": files, "links": []}).to_string().as_bytes());
            }
            let (file, bytes) = (fs::File::open(&path).unwrap(), fs::metadata(&path).unwrap().len());
            let pieces = Pieces::of(bytes, |piece, from| file.read_exact_at(piece, from), Sha256::of).unwrap();
            let said = format!("X-Caravan-Source: one\r\nX-Caravan-At-Rest: yes\r\n{}: {pieces}", Pieces::HEAD);
            StandIn::answer(&format!("206 Partial Content\r\n{said}\r\nContent-Range: bytes 0-0/{bytes}"), b"x")
        });
        self.config.set("controllerUrl", json!(controller.address()));
        controller
    }

    /// What `work` comes to with such a library, and the controller of before again.
    fn with_a_whole_library(&self, work: impl FnOnce() -> Value) -> Value {
        let before = self.config.text("controllerUrl");
        let _library = self.has_a_whole_library();
        let done = work();
        self.config.set("controllerUrl", json!(before));
        done
    }

    /// A clearing of the cache.
    fn purge(&self, keep: &[String]) -> Value {
        self.with_a_whole_library(|| self.models.purging(keep).done(ModelFetcher::resolved_all(keep)))
    }

    /// A clearing of all that this scout downloaded into the cache's folder.
    fn emptied(&self) -> Value {
        self.with_a_whole_library(|| self.models.emptying(self.models.asked_until()).done(BTreeSet::new()))
    }
}

fn sorted(mut names: Vec<&str>) -> Vec<&str> {
    names.sort_unstable();
    names
}

fn removed(result: &Value) -> (&Value, &Value) {
    (&result["removed"], &result["freedBytes"])
}

/// What a controller says to a question about a copy when its own file, of these bytes, is whole and lies there for good.
fn whole_there(bytes: &[u8]) -> Vec<u8> {
    let said = format!("X-Caravan-Unpaired: goes-first\r\nX-Caravan-At-Rest: yes\r\nX-Caravan-Pieces: {}", pieces_of(bytes));
    let length = bytes.len();
    StandIn::answer(&format!("206 Partial Content\r\nX-Caravan-Source: one\r\n{said}\r\nContent-Range: bytes 0-0/{length}"), b"G")
}

/// A controller with these files at `/api/models/download?path=…`, all of them whole.
fn controller_of(files: &[(&'static str, &'static [u8])]) -> StandIn {
    let files: BTreeMap<String, Vec<u8>> = files.iter().map(|(rel, bytes)| ((*rel).to_string(), bytes.to_vec())).collect();
    StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        let asked = target.split_once("path=").and_then(|(_, query)| query.split('&').next()).unwrap_or_default();
        match files.get(asked) {
            Some(bytes) if target.contains("copyBytes=") => whole_there(bytes),
            Some(bytes) => StandIn::answer("200 OK", bytes),
            None => StandIn::answer("404 Not Found", b"nothing here"),
        }
    })
}

fn fetch() -> Fetch {
    Fetch { use_cache: true, ..Fetch::default() }
}

#[test]
fn model_disk_rigs_with_the_same_label_keep_separate_roots() {
    let first = Rig::new("disk-same-label");
    let second = Rig::new("disk-same-label");
    assert_ne!(first.cache, second.cache);
    drop(second);
    assert!(first.folder.path.join("config.json").is_file());
}

#[test]
#[should_panic(expected = "model test cache outside its temporary folder")]
fn model_disk_rig_rejects_a_missing_configuration_before_using_the_cache() {
    let folder = TestFolder::new("models-disk-missing-config");
    Rig::from_folder(folder, || false, Arc::new(|_, _| {}));
}

#[test]
fn a_purge_takes_what_this_scout_downloaded_and_only_that() {
    let rig = Rig::new("purge");
    let (kept, projector) = (rig.ours(A, &[b'x'; 10]), rig.ours(C_MM, &[b'x'; 5]));
    rig.ours("org/a/partial.tmp", &[b'x'; 3]);
    rig.ours("org/other/stale.gguf", &[b'x'; 7]);
    rig.put("notes.json", &[b'x'; 2]);
    let library = rig.put("lib/library.gguf", &[b'x'; 9]);
    let copying = rig.put("lib/copying.tmp", &[b'x'; 4]);
    let result = rig.purge(&[kept.to_string_lossy().into_owned()]);
    assert_eq!(removed(&result), (&json!(3), &json!(15)));
    assert!(kept.exists() && !projector.exists());
    assert!(
        library.exists() && copying.exists(),
        "a cache folder can be a library: deleting by pattern there deletes the library"
    );
    assert!(rig.cache.join("notes.json").exists());
    assert!(!rig.cache.join("org/other").exists() && !rig.cache.join("org/c").exists(), "the folders it emptied go");
    assert_eq!(rig.written_down(), [A], "what went is off the record");
    let result = rig.purge(&[]);
    assert_eq!(removed(&result), (&json!(1), &json!(10)));
    assert!(!rig.cache.join(RECORD).exists(), "nothing downloaded: no bookkeeping file either");
    assert!(rig.cache.is_dir() && library.exists());
}

#[test]
fn the_last_file_of_the_cache_goes_and_the_folder_stays_for_the_next_download() {
    let rig = Rig::new("purge-last");
    rig.ours("m.gguf", b"x");
    assert_eq!(removed(&rig.purge(&[])), (&json!(1), &json!(1)));
    assert!(rig.cache.is_dir());
    assert_eq!(fs::read_dir(&rig.cache).unwrap().count(), 0);
}

#[test]
fn a_purge_of_a_cache_that_is_not_there_finds_nothing() {
    let rig = Rig::new("purge-none");
    assert_eq!(removed(&rig.purge(&[])), (&json!(0), &json!(0)));
}

#[test]
fn a_purge_takes_a_folder_whole_and_leaves_one_that_holds_a_kept_path() {
    let rig = Rig::new("purge-folders");
    let (seam, whisper) = (rig.cache.join("seam/FP32"), rig.cache.join("whisper/x"));
    rig.put("seam/FP32/weights.bin", &[b'x'; 6]);
    rig.put("seam/FP32/.caravan-folder.json", &[b'x'; 2]);
    rig.put("whisper/x/blob", &[b'x'; 3]);
    rig.models.downloaded.add(&seam);
    rig.models.downloaded.add(&whisper);
    let result = rig.purge(&[whisper.join("blob").to_string_lossy().into_owned()]);
    assert_eq!(removed(&result), (&json!(1), &json!(8)), "the folder is one entry, its every file in the bytes");
    assert!(!rig.cache.join("seam").exists(), "and its emptied parent goes");
    assert!(whisper.join("blob").exists(), "a kept file inside a folder keeps the folder");
    assert_eq!(rig.written_down(), ["whisper/x"]);
    let result = rig.purge(&[whisper.to_string_lossy().into_owned()]);
    assert_eq!(removed(&result), (&json!(0), &json!(0)), "the folder kept by its own name");
    assert!(whisper.join("blob").exists());
}

#[test]
fn a_purge_leaves_what_is_being_written_until_it_is_over() {
    let rig = Rig::new("purge-flight");
    let live = rig.ours("org/a/live.tmp", &[b'x'; 4]);
    let part = rig.cache.join("seam/FP32.part");
    rig.put("seam/FP32.part/a.bin", b"1");
    rig.models.downloaded.add(&part);
    rig.models.flying(&live, true);
    rig.models.flying(&part, true);
    assert!(rig.models.is_flying(&live));
    assert_eq!(removed(&rig.purge(&[])), (&json!(0), &json!(0)));
    assert_eq!(removed(&rig.emptied()), (&json!(0), &json!(0)), "a clearing either");
    assert!(live.exists() && part.join("a.bin").exists());
    assert_eq!(rig.written_down(), ["org/a/live.tmp", "seam/FP32.part"]);
    rig.models.flying(&live, false);
    rig.models.flying(&part, false);
    assert_eq!(removed(&rig.purge(&[])), (&json!(2), &json!(5)), "when it ends or fails it goes with the next purge");
    assert!(!live.exists() && !part.exists());
}

#[test]
fn a_purge_takes_models_and_their_temporary_files_and_a_clearing_takes_every_kind() {
    let rig = Rig::new("purge-kinds");
    rig.ours("w/ggml-base.bin", &[b'x'; 11]);
    rig.ours("m.gguf", &[b'x'; 2]);
    rig.ours("m.tmp", &[b'x'; 1]);
    rig.put("foreign.gguf", b"f");
    let result = rig.purge(&[]);
    assert_eq!(removed(&result), (&json!(2), &json!(3)));
    assert!(rig.cache.join("w/ggml-base.bin").exists(), "not of those kinds");
    let result = rig.emptied();
    assert_eq!(removed(&result), (&json!(1), &json!(11)), "the cache is moving: everything of this scout's");
    assert!(rig.cache.join("foreign.gguf").exists(), "and nothing of anyone else's");
}

/// #320: «purge cache: removed 12 file(s), freed 18,130,424,151 bytes» named no model, and the operator could not tell what a start now brings back.
#[test]
fn a_purge_names_the_models_it_deleted_and_what_each_took() {
    let rig = Rig::new("purge-names");
    // Two parts of one set, a copy that never finished, a projector of its own, and a model whole in a folder.
    rig.ours("org/q8/qwen-Q8-00001-of-00002.gguf", &[b'x'; 60]);
    rig.ours("org/q8/qwen-Q8-00002-of-00002.gguf", &[b'x'; 40]);
    rig.ours("org/q4/qwen-Q4.gguf", &[b'x'; 10]);
    rig.ours("org/q4/qwen-Q4.tmp", &[b'x'; 5]);
    rig.ours("org/q4/mmproj-qwen.gguf", &[b'x'; 3]);
    rig.put("fold/whisper/weights.bin", &[b'x'; 20]);
    rig.models.downloaded.add(&rig.cache.join("fold/whisper"));
    assert_eq!(
        rig.purge(&[]).get("models").cloned(),
        Some(json!([
            {"name": "qwen-Q8", "sizeBytes": 100},
            {"name": "fold/whisper", "sizeBytes": 20},
            {"name": "qwen-Q4", "sizeBytes": 15},
            {"name": "mmproj-qwen", "sizeBytes": 3},
        ])),
        "the parts of a set and a copy under way are one model with their bytes together, a folder model is its place, for its own name may be a format alone, and the biggest comes first"
    );
}

/// The same words are said by the purge, a stopped cell's models, an eviction and the cache's keeper: `ModelFetcher::removal_words` is where they are made.
#[test]
fn a_cleaning_names_its_models_in_the_journal_and_cuts_a_long_list() {
    let rig = Rig::new("journal-words");
    for at in 1..=10u64 {
        rig.ours_of(&format!("org/m{at:02}/m{at:02}-Q4.gguf"), at << 30);
    }
    rig.ours("org/tiny/tiny.gguf", &[b'x'; 640]);
    let result = rig.purge(&[]);
    assert_eq!(result["removed"], json!(11), "every file went");
    let (freed, models) = (result["freedBytes"].as_u64().unwrap(), result["models"].as_array().unwrap().clone());
    assert_eq!(models.len(), 11, "and every model of them is answered");
    assert_eq!(freed, 55 * (1u64 << 30) + 640, "the bytes of every file that went");
    let words = ModelFetcher::removal_words("purge cache", 11, &models, freed);
    assert!(words.starts_with("[llama-node] purge cache: removed 11 file(s), freed 59,055,800,960 bytes — "), "{words}");
    assert!(words.contains("m10-Q4 (10.0 GiB)"), "the biggest model first, in a size an operator reads: {words}");
    assert!(words.contains("m03-Q4 (3.0 GiB)"), "and the last of what the line names: {words}");
    assert!(!words.contains("m02-Q4") && !words.contains("tiny"), "what the line leaves out is the smaller: {words}");
    assert!(words.ends_with(", … and 3 model(s) more, the smaller ones"), "{words}");
    assert_eq!(words.matches(" (").count(), ModelFetcher::NAMED_MODELS, "a model is named once: {words}");
    assert_eq!(
        ModelFetcher::removal_words("to make room", 1, &[json!({"name": "tiny", "sizeBytes": 640})], 640),
        "[llama-node] to make room: removed 1 file(s), freed 640 bytes — tiny (640 bytes)"
    );
}

#[test]
fn a_link_out_of_the_cache_is_written_nowhere_and_what_it_points_at_stays() {
    let rig = Rig::new("purge-link");
    let target = rig.folder.path.join("elsewhere.gguf");
    fs::write(&target, b"library").unwrap();
    fs::create_dir_all(&rig.cache).unwrap();
    let link = rig.cache.join("m.gguf");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    rig.models.downloaded.add(&link);
    assert_eq!(rig.written_down(), Vec::<String>::new(), "it comes to a path outside the cache: nothing there is this scout's");
    assert_eq!(removed(&rig.purge(&[])), (&json!(0), &json!(0)));
    assert!(link.is_symlink() && target.exists());
}

#[test]
fn a_dead_link_on_the_record_goes_as_a_link() {
    let rig = Rig::new("purge-dead-link");
    fs::create_dir_all(&rig.cache).unwrap();
    let link = rig.cache.join("m.gguf");
    std::os::unix::fs::symlink("nowhere.gguf", &link).unwrap();
    rig.models.downloaded.add(&link);
    assert_eq!(rig.written_down(), ["m.gguf"]);
    assert_eq!(rig.purge(&[])["removed"], json!(1));
    assert!(!link.is_symlink());
}

#[test]
fn a_link_to_a_folder_in_the_cache_is_not_walked_and_what_is_behind_it_stays() {
    let rig = Rig::new("foreign-link-folder");
    let library = rig.folder.path.join("library");
    fs::create_dir_all(&library).unwrap();
    fs::write(library.join("big.gguf"), b"a library's").unwrap();
    fs::create_dir_all(&rig.cache).unwrap();
    std::os::unix::fs::symlink(&library, rig.cache.join("shelf")).unwrap();
    assert_eq!(rig.keeper.foreign_files(), Vec::<(PathBuf, u64)>::new());
    assert_eq!(rig.keeper.delete_foreign(Some(&json!(0))).unwrap(), json!({"removed": 0, "freedBytes": 0}));
    rig.emptied();
    assert!(rig.cache.join("shelf").is_symlink() && library.join("big.gguf").exists());
}

#[test]
fn a_foreign_link_to_a_file_is_measured_as_a_link_and_goes_as_a_link() {
    let rig = Rig::new("foreign-link-file");
    let _library = rig.has_a_whole_library();
    let target = rig.folder.path.join("elsewhere.gguf");
    fs::write(&target, [b'x'; 7]).unwrap();
    fs::create_dir_all(&rig.cache).unwrap();
    let link = rig.cache.join("m.gguf");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let figure = fs::symlink_metadata(&link).unwrap().len();
    assert_eq!(rig.keeper.foreign_files(), [(link.clone(), figure)]);
    assert_eq!(rig.keeper.delete_foreign(Some(&json!(figure))).unwrap(), json!({"removed": 1, "freedBytes": figure}));
    assert!(!link.is_symlink());
    assert!(target.exists(), "the file behind it is no file of this cache");
}

#[test]
fn a_record_that_does_not_read_names_nothing_and_nothing_goes() {
    let rig = Rig::new("record-broken");
    let file = rig.ours(A, b"x");
    fs::write(rig.cache.join(RECORD), "not json").unwrap();
    assert_eq!(removed(&rig.purge(&[])), (&json!(0), &json!(0)), "what it does not name stays, the safe way to be wrong");
    assert!(file.exists());
}

#[test]
fn an_entry_of_the_record_whose_file_is_gone_is_forgotten() {
    let rig = Rig::new("record-gone");
    let file = rig.ours(A, b"x");
    fs::remove_file(&file).unwrap();
    assert_eq!(removed(&rig.purge(&[])), (&json!(0), &json!(0)));
    assert_eq!(rig.written_down(), Vec::<String>::new());
}

#[test]
fn a_release_takes_the_named_files_and_nothing_else() {
    let rig = Rig::new("release");
    let (model, projector, draft) = (rig.ours(A, &[b'x'; 10]), rig.ours(C_MM, &[b'x'; 5]), rig.ours(B, &[b'x'; 4]));
    let stale = rig.ours("org/other/stale.gguf", &[b'x'; 7]);
    let library = rig.put("lib/library.gguf", &[b'x'; 9]);
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let released = |files: &[&Path]| {
        let files: Vec<String> = files.iter().map(|path| text(path)).collect();
        rig.with_a_whole_library(|| rig.keeper.released(&files))
    };
    assert_eq!(
        removed(&released(&[])),
        (&json!(0), &json!(0)),
        "a cell of an engine has nothing to let go of: one such stop erased 92 GB"
    );
    assert!(model.exists() && stale.exists());
    assert_eq!(removed(&released(&[&library])), (&json!(0), &json!(0)), "named, and not this scout's");
    assert!(library.exists());
    rig.cells.held.lock().unwrap().push(text(&model));
    assert_eq!(removed(&released(&[&model])), (&json!(0), &json!(0)), "named, and a running cell holds it");
    assert!(model.exists());
    rig.cells.held.lock().unwrap().clear();
    assert_eq!(removed(&released(&[&model, &projector])), (&json!(2), &json!(15)));
    assert!(!model.exists() && !projector.exists());
    assert!(draft.exists() && stale.exists() && library.exists(), "the other models of the cache are not this stop's");
}

#[test]
fn the_record_holds_what_is_inside_the_cache_and_a_folder_holds_its_files() {
    let rig = Rig::new("record");
    let record = &rig.models.downloaded;
    let inside = rig.ours("a/b.gguf", b"x");
    assert!(record.has(&inside));
    let outside = rig.folder.path.join("outside.gguf");
    fs::write(&outside, b"x").unwrap();
    record.add(&outside);
    assert!(!record.has(&outside));
    assert_eq!(rig.written_down(), ["a/b.gguf"]);
    let names: BTreeSet<String> = ["seam/FP3".to_string(), "x.gguf".to_string()].into();
    for (rel, covered) in [
        ("x.gguf", true),
        ("seam/FP3/a.bin", true),
        ("seam/FP3", true),
        ("seam/FP32/a.bin", false),
        ("seam/FP32", false),
        ("y.gguf", false),
    ] {
        assert_eq!(DownloadedFiles::covers(&names, rel), covered, "{rel}: under a folder means under it");
    }
    record.add(&rig.cache.join("a"));
    record.forget_under(&rig.cache.join("a"), |_| true);
    assert_eq!(rig.written_down(), ["a"], "the folder now holds its files itself");
    record.forget(&rig.cache.join("a"));
    assert!(!rig.cache.join(RECORD).exists());
}

#[test]
fn the_files_under_a_folder_nobody_wrote_down_are_foreign_hidden_ones_too() {
    let rig = Rig::new("foreign-in");
    let record = &rig.models.downloaded;
    let folder = rig.cache.join("seam/FP32");
    rig.ours("seam/FP32/config.json", b"x");
    assert_eq!(record.foreign_in(&folder), Vec::<PathBuf>::new());
    rig.put("seam/FP32/.note", b"x");
    assert_eq!(record.foreign_in(&folder), [folder.join(".note")]);
    record.add(&folder);
    assert_eq!(record.foreign_in(&folder), Vec::<PathBuf>::new(), "a folder written down holds all that lies in it");
}

#[test]
fn a_file_from_the_controller_lands_whole_under_its_name_and_on_the_record() {
    let controller = controller_of(&[(A, b"GGUF model")]);
    let rig = Rig::new("copy").with_controller(&controller);
    rig.config.set("controllerToken", json!("tok-1"));
    let local = rig.cache.join(A);
    let got = rig.models.ensure(A, &fetch()).unwrap();
    assert_eq!(got, local);
    assert_eq!(fs::read(&local).unwrap(), b"GGUF model");
    assert_eq!(controller.targets(), [format!("/api/models/download?path={A}")]);
    assert!(controller.asked()[0].contains("X-Caravan-Token: tok-1\r\n"));
    assert!(!local.with_extension("tmp").exists());
    assert_eq!(rig.written_down(), [A], "only what is written down ever goes");
}

#[test]
fn a_copy_cut_short_is_tried_again_and_no_half_file_stays_or_takes_the_name() {
    let mut cut = StandIn::answer("200 OK", &[b'x'; 100]);
    cut.truncate(cut.len() - 40);
    let controller = StandIn::serving(move |_| cut.clone());
    let rig = Rig::new("copy-cut").with_controller(&controller);
    let refused = rig.models.ensure(A, &fetch()).err().unwrap();
    assert_eq!(refused.status, 500);
    assert_eq!(
        refused.message,
        "model download failed: incomplete download: received 60 of 100 bytes (60.0%) — connection closed prematurely"
    );
    assert_eq!(controller.targets().len(), 4, "a cut is transient: a controller restarting during a deploy");
    assert_eq!(rig.left(), Vec::<String>::new(), "no model and no temporary file");
    assert_eq!(rig.written_down(), Vec::<String>::new());
}

#[test]
fn a_copy_that_comes_through_after_a_cut_lands_whole() {
    let turn = std::sync::atomic::AtomicUsize::new(0);
    let controller = StandIn::serving(move |_| {
        if turn.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nGG".to_vec()
        } else {
            StandIn::answer("200 OK", b"GGUF")
        }
    });
    let rig = Rig::new("copy-retry").with_controller(&controller);
    rig.models.ensure(A, &fetch()).unwrap();
    assert_eq!(fs::read(rig.cache.join(A)).unwrap(), b"GGUF");
    assert_eq!(controller.targets().len(), 2);
    assert_eq!(rig.written_down(), [A]);
}

#[test]
fn a_copy_cut_short_goes_on_from_what_it_has_and_asks_only_for_the_rest() {
    let bytes: Vec<u8> = (0..100u8).collect();
    let served = bytes.clone();
    let turn = std::sync::atomic::AtomicUsize::new(0);
    let controller = StandIn::serving(move |head| {
        if turn.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            let mut cut = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n".to_vec();
            cut.extend_from_slice(&served[..60]);
            return cut;
        }
        let from: usize =
            head.lines().find_map(|line| line.strip_prefix("Range: bytes=")).unwrap().trim_end_matches('-').parse().unwrap();
        let mut rest = format!("HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {from}-99/100\r\nConnection: close\r\n\r\n", 100 - from).into_bytes();
        rest.extend_from_slice(&served[from..]);
        rest
    });
    let rig = Rig::new("copy-goes-on").with_controller(&controller);
    rig.models.ensure(A, &fetch()).unwrap();
    assert_eq!(fs::read(rig.cache.join(A)).unwrap(), bytes, "the two halves are the file");
    let asked = controller.asked();
    assert!(!asked[0].contains("Range:"), "the first try asks for all of it");
    assert!(asked[1].contains("Range: bytes=60-"), "the next for what is missing");
    assert_eq!(rig.written_down(), [A]);
}

#[test]
fn a_file_that_changed_during_its_copy_is_brought_again_from_the_start() {
    let turn = std::sync::atomic::AtomicUsize::new(0);
    let controller = StandIn::serving(move |_| match turn.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
        0 => b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nold".to_vec(),
        // Another length now: these bytes do not go on from the three that came.
        1 => b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 3-6/7\r\nConnection: close\r\n\r\nWXYZ"
            .to_vec(),
        _ => StandIn::answer("200 OK", b"NEWFILE"),
    });
    let rig = Rig::new("copy-changed").with_controller(&controller);
    rig.models.ensure(A, &fetch()).unwrap();
    assert_eq!(fs::read(rig.cache.join(A)).unwrap(), b"NEWFILE");
    let asked = controller.asked();
    assert!(asked[1].contains("Range: bytes=3-"));
    assert!(!asked[2].contains("Range:"), "it starts over: {:?}", asked[2]);
}

#[test]
fn a_temporary_file_found_from_before_is_not_gone_on_from() {
    let controller = StandIn::serving(|_| StandIn::answer("200 OK", b"GGUF"));
    let rig = Rig::new("copy-left-before").with_controller(&controller);
    rig.put("org/a/q4/a-Q4.tmp", b"somebody else's half");
    rig.models.ensure(A, &fetch()).unwrap();
    assert_eq!(fs::read(rig.cache.join(A)).unwrap(), b"GGUF");
    assert!(!controller.asked()[0].contains("Range:"), "it may be of another file under the same name");
    assert_eq!(fs::read(rig.cache.join(A).with_extension("tmp")).unwrap(), b"somebody else's half");
}

#[test]
fn an_answer_of_no_said_length_cannot_spend_the_reserve() {
    let controller = StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nGGUF".to_vec());
    let rig = Rig::new("copy-no-length").with_controller(&controller);
    assert!(rig.models.ensure(A, &fetch()).unwrap_err().message.contains("size unknown"));
    assert!(!rig.cache.join(A).exists());
}

#[test]
fn a_chunked_answer_cut_short_is_no_copy() {
    let controller =
        StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\nGGUF\r\n".to_vec());
    let rig = Rig::new("copy-chunked").with_controller(&controller);
    assert_eq!(rig.models.ensure(A, &fetch()).err().map(|refused| refused.status), Some(500));
    assert_eq!(rig.left(), Vec::<String>::new());
}

#[test]
fn a_copy_under_way_is_on_the_record_and_marked_as_being_written() {
    let holder = Arc::new(Mutex::new(None::<(Arc<ModelFetcher>, PathBuf)>));
    let seen = Arc::new(Mutex::new(None));
    let (rig_of, noted) = (Arc::clone(&holder), Arc::clone(&seen));
    let controller = StandIn::serving(move |_| {
        let (models, temporary) = rig_of.lock().unwrap().clone().unwrap();
        *noted.lock().unwrap() = Some((models.downloaded.has(&temporary), models.is_flying(&temporary)));
        StandIn::answer("200 OK", b"GGUF")
    });
    let rig = Rig::new("copy-flight").with_controller(&controller);
    let temporary = rig.cache.join("org/a/q4/a-Q4.tmp");
    *holder.lock().unwrap() = Some((Arc::clone(&rig.models), temporary.clone()));
    rig.models.ensure(A, &fetch()).unwrap();
    assert_eq!(*seen.lock().unwrap(), Some((true, true)), "a scout that dies here leaves a file it can still purge");
    assert!(!rig.models.is_flying(&temporary));
    assert_eq!(rig.written_down(), [A]);
}

#[test]
fn a_missing_absolute_path_is_fetched_to_that_very_path_as_it_always_was() {
    let rig = Rig::new("absolute-missing");
    let elsewhere = rig.folder.path.join("elsewhere/m.gguf");
    let controller = StandIn::serving(|_| StandIn::answer("200 OK", b"GGUF"));
    let rig = rig.with_controller(&controller);
    assert_eq!(rig.models.ensure(&elsewhere.to_string_lossy(), &Fetch::default()).unwrap(), elsewhere);
    assert_eq!(fs::read(&elsewhere).unwrap(), b"GGUF");
    assert_eq!(rig.written_down(), Vec::<String>::new(), "outside the cache: not this scout's, so never purged");
}

#[test]
fn a_length_the_answer_does_not_keep_is_no_copy_and_the_old_copy_stands() {
    let controller = StandIn::serving(|head| match head.contains("copyBytes=") {
        true => whole_there(&[b'n'; 100]),
        false => b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort".to_vec(),
    });
    let rig = Rig::new("copy-old").with_controller(&controller);
    let old = rig.ours(A, b"GGUF old copy");
    let refused = rig.models.ensure(A, &Fetch::default()).err().unwrap();
    assert_eq!(refused.status, 500);
    assert_eq!(fs::read(&old).unwrap(), b"GGUF old copy", "a failed copy does not spoil the one that was there");
    assert_eq!(rig.left(), [A]);
}

#[test]
fn a_new_copy_replaces_the_old_only_when_it_is_whole() {
    let cache_old = Arc::new(Mutex::new(Vec::new()));
    let (seen, path) = (Arc::clone(&cache_old), Arc::new(Mutex::new(PathBuf::new())));
    let at = Arc::clone(&path);
    let controller = StandIn::serving(move |head| {
        if head.contains("copyBytes=") {
            return whole_there(b"GGUF a new copy");
        }
        seen.lock().unwrap().push(fs::read(&*at.lock().unwrap()).unwrap());
        StandIn::answer("200 OK", b"GGUF a new copy")
    });
    let rig = Rig::new("copy-swap").with_controller(&controller);
    let old = rig.ours(A, b"GGUF old copy");
    *path.lock().unwrap() = old.clone();
    rig.models.ensure(A, &Fetch::default()).unwrap();
    assert_eq!(cache_old.lock().unwrap().as_slice(), [b"GGUF old copy".to_vec()], "while it comes the old copy is whole");
    assert_eq!(fs::read(&old).unwrap(), b"GGUF a new copy");
}

#[test]
fn a_refusal_of_the_controller_is_not_tried_again() {
    let controller = controller_of(&[]);
    let rig = Rig::new("copy-404").with_controller(&controller);
    let refused = rig.models.ensure(A, &fetch()).err().unwrap();
    assert_eq!(refused.status, 500);
    assert_eq!(controller.targets().len(), 1);
    assert_eq!(rig.written_down(), Vec::<String>::new());
    assert_eq!(rig.left(), Vec::<String>::new());
}

#[test]
fn a_copy_here_is_taken_only_when_asked_for_and_no_controller_is_a_refusal_that_names_the_file() {
    let controller = controller_of(&[(A, b"new")]);
    let rig = Rig::new("copy-cache").with_controller(&controller);
    let local = rig.ours(A, b"cached");
    assert_eq!(rig.models.ensure(A, &fetch()).unwrap(), local);
    assert_eq!(controller.targets().len(), 0, "use_cache and a copy here: nothing is asked");
    assert_eq!(fs::read(&local).unwrap(), b"cached");
    rig.models.ensure(A, &Fetch::default()).unwrap();
    assert_eq!(fs::read(&local).unwrap(), b"new", "without it the model is fetched again");
    let bare = Rig::new("copy-no-controller");
    let refused = bare.models.ensure(A, &fetch()).err().unwrap();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (404, format!("model not found locally and controllerUrl not set: {A}").as_str())
    );
}

#[test]
fn a_fresh_copy_never_takes_the_place_of_a_file_this_scout_did_not_download() {
    let controller = controller_of(&[(A, b"new")]);
    let rig = Rig::new("copy-foreign").with_controller(&controller);
    let local = rig.put(A, b"somebody's");
    let refused = rig.models.ensure(A, &Fetch::default()).err().unwrap();
    assert_eq!(
        (refused.status, refused.message),
        (409, format!("{} is there and was not downloaded by this scout: not replaced", local.display()))
    );
    assert_eq!(controller.targets().len(), 0, "asked before a byte is fetched");
    assert_eq!(rig.written_down(), Vec::<String>::new(), "and it is not on the record");
    assert_eq!(rig.models.ensure(A, &fetch()).unwrap(), local, "a start that keeps a cache reads it as it is");
    rig.purge(&[]);
    assert_eq!(fs::read(&local).unwrap(), b"somebody's", "and a clean-up leaves it");
}

#[test]
fn a_fresh_copy_does_not_go_through_a_link_nor_over_one_that_leads_nowhere() {
    let controller = controller_of(&[(A, b"new")]);
    let rig = Rig::new("copy-link").with_controller(&controller);
    let target = rig.folder.path.join("library.gguf");
    fs::write(&target, b"somebody's").unwrap();
    let link = rig.cache.join(A);
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert_eq!(rig.models.ensure(A, &Fetch::default()).err().unwrap().status, 409);
    assert!(link.is_symlink() && fs::read(&target).unwrap() == b"somebody's");
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("nowhere.gguf", &link).unwrap();
    assert_eq!(rig.models.ensure(A, &Fetch::default()).err().unwrap().status, 409);
    assert!(link.is_symlink());
    assert_eq!(controller.targets().len(), 0);
}

/// Two starts of one file, the second while the first is copying it: how many copies the controller was asked for.
fn two_starts(name: &str, asked: &Fetch) -> usize {
    let (first_came, heard) = std::sync::mpsc::channel();
    let controller = StandIn::serving(move |_| {
        // A second copy finds nobody listening for this.
        let _heard_or_gone = first_came.send(0_u8);
        std::thread::sleep(std::time::Duration::from_millis(50));
        StandIn::answer("200 OK", b"GGUF")
    });
    let rig = Rig::new(name).with_controller(&controller);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| rig.models.ensure(A, asked).unwrap());
        heard.recv().unwrap();
        drop(heard);
        assert_eq!(rig.models.ensure(A, asked).unwrap(), rig.cache.join(A));
        first.join().unwrap();
    });
    assert_eq!(fs::read(rig.cache.join(A)).unwrap(), b"GGUF");
    controller.targets().len()
}

#[test]
fn a_second_start_of_a_file_waits_for_its_copy_and_finds_it_whole() {
    assert_eq!(two_starts("copy-one", &fetch()), 1, "one copy, and both starts have the path");
    assert_eq!(
        two_starts("copy-no-cache", &Fetch::default()),
        1,
        "a start that keeps no cache takes it too: the copy that came as it waited is as new as one of its own (issue #763)"
    );
}

#[test]
fn a_file_read_in_place_is_not_written_down_and_so_never_deleted() {
    let controller = controller_of(&[(A, b"from the controller")]);
    let rig = Rig::new("in-place").with_controller(&controller);
    let model = rig.folder.path.join("library/m.gguf");
    fs::create_dir_all(model.parent().unwrap()).unwrap();
    fs::write(&model, b"GGUF").unwrap();
    let hinted = |size: i64| Fetch { hint: Some(json!({"path": model.to_string_lossy(), "size": size})), ..Fetch::default() };
    assert_eq!(rig.models.ensure(A, &hinted(4)).unwrap(), model);
    assert_eq!(controller.targets().len(), 0);
    assert_eq!(rig.written_down(), Vec::<String>::new());
    assert_eq!(removed(&rig.purge(&[])), (&json!(0), &json!(0)));
    assert!(model.exists());
    // Another file at that path: not read, and not touched.
    assert_eq!(rig.models.ensure(A, &hinted(999)).unwrap(), rig.cache.join(A));
    assert_eq!(fs::read(&model).unwrap(), b"GGUF");
    assert_eq!(rig.written_down(), [A]);
}

#[test]
fn an_absolute_path_that_is_there_is_read_as_it_is_and_never_written_down() {
    let controller = controller_of(&[]);
    let rig = Rig::new("absolute").with_controller(&controller);
    let own = rig.folder.path.join("store/m.gguf");
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    fs::write(&own, b"GGUF").unwrap();
    assert_eq!(rig.models.ensure(&own.to_string_lossy(), &Fetch::default()).unwrap(), own);
    assert_eq!(controller.targets().len(), 0);
    assert_eq!(rig.written_down(), Vec::<String>::new());
}

#[test]
fn a_model_in_a_library_this_machine_lacks_comes_through_the_controller() {
    let controller = controller_of(&[(A, b"from a library")]);
    let rig = Rig::new("library").with_controller(&controller);
    let fetch = Fetch {
        hint: Some(json!({"path": "/nowhere/m.gguf", "library": "NAS", "size": 14})),
        use_cache: true,
        ..Fetch::default()
    };
    let brought = rig.models.ensure(A, &fetch).unwrap();
    assert_eq!(fs::read(brought).unwrap(), b"from a library", "the machine needs no mount of its own");
}

#[test]
fn a_split_model_brings_its_parts_and_one_read_in_place_needs_them_beside_it() {
    let controller = controller_of(&[(S1, b"one"), (S2, b"two")]);
    let rig = Rig::new("split").with_controller(&controller);
    rig.models.ensure(S1, &fetch()).unwrap();
    assert_eq!(fs::read(rig.cache.join(S2)).unwrap(), b"two");
    assert_eq!(rig.written_down(), [S1, S2], "both are this scout's: a purge takes both");
    assert_eq!(
        controller.targets(),
        [format!("/api/models/download?path={S1}"), format!("/api/models/download?path={S2}")],
        "in their order"
    );
    // Read in place: the other part is looked for beside it, and its lack is said.
    let place = rig.folder.path.join("library");
    fs::create_dir_all(&place).unwrap();
    let first = place.join("s-00001-of-00002.gguf");
    fs::write(&first, b"one").unwrap();
    let hinted = Fetch { hint: Some(json!({"path": first.to_string_lossy(), "size": 3})), ..Fetch::default() };
    let refused = rig.models.ensure(S1, &hinted).err().unwrap();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("s-00002-of-00002.gguf is not there"), "{}", refused.message);
    fs::write(place.join("s-00002-of-00002.gguf"), b"two").unwrap();
    assert_eq!(rig.models.ensure(S1, &hinted).unwrap(), first);
}

#[test]
fn the_parts_of_a_split_model_are_named_from_its_first() {
    let splits = SplitGguf::new().unwrap();
    assert_eq!(
        splits.parts("org/big-00001-of-00003.gguf"),
        ["org/big-00001-of-00003.gguf", "org/big-00002-of-00003.gguf", "org/big-00003-of-00003.gguf"]
    );
    assert_eq!(splits.parts("big-00001-OF-00002.GGUF"), ["big-00001-OF-00002.GGUF", "big-00002-OF-00002.GGUF"]);
    for alone in ["org/big-00002-of-00003.gguf", "org/big-00001-of-00001.gguf", "org/big.gguf"] {
        assert_eq!(splits.parts(alone), [alone], "a later part named by itself is a file like any other");
    }
    assert_eq!(splits.whole_of("org/big-00002-of-00003.gguf"), splits.parts("org/big-00001-of-00003.gguf"));
    for alone in ["org/big-00004-of-00003.gguf", "org/big-00000-of-00003.gguf", "org/big-00001-of-00001.gguf", "org/big.gguf"] {
        assert_eq!(splits.whole_of(alone), [alone], "it is a part of nothing");
    }
}

#[test]
fn the_parts_of_a_split_model_share_the_name_the_journal_uses() {
    let splits = SplitGguf::new().unwrap();
    assert_eq!(splits.stem("org/big-00001-of-00003.gguf"), "big", "the first part, and its folder is not the name");
    assert_eq!(splits.stem("org/big-00003-of-00003.gguf"), "big", "a later part is of the same model");
    assert_eq!(
        splits.stem("qwen-Q4.gguf"),
        "qwen-Q4.gguf",
        "a file that is no part keeps its name whole, the suffix and all: it is the journal that cuts it"
    );
    assert_eq!(splits.stem("weights.bin"), "weights.bin", "and of another kind, whole");
}

#[test]
fn a_start_may_bring_fewer_parts_of_a_split_than_its_name_says() {
    let splits = SplitGguf::new().unwrap();
    let six = "ds/iq1m/set-00001-of-00006.gguf";
    let five: Vec<String> = (1..=5).map(|at| format!("ds/iq1m/set-{at:05}-of-00006.gguf")).collect();
    assert_eq!(
        splits.brought(six, Some(&json!({"parts": 5}))).unwrap(),
        five,
        "an IST-DAS set: its sixth part is the Engram, named apart"
    );
    assert_eq!(splits.brought(six, Some(&json!({"parts": 1}))).unwrap(), [six], "a part read for its metadata comes alone");
    assert_eq!(splits.brought(six, None).unwrap().len(), 6, "no word: every part, as the name says");
    assert_eq!(
        splits.brought(six, Some(&json!({"path": "/lib/x", "size": 3}))).unwrap().len(),
        6,
        "a hint silent on parts: every part"
    );
    assert_eq!(splits.brought(six, Some(&json!({"parts": null}))).unwrap().len(), 6, "null is no word");
    for wrong in [json!(0), json!(7), json!(-1), json!("5"), json!(2.5)] {
        let refused = splits.brought(six, Some(&json!({"parts": wrong}))).err().unwrap();
        assert!(refused.message.contains("which has 6"), "{wrong}: {}", refused.message);
    }
    assert_eq!(splits.brought("org/big.gguf", Some(&json!({"parts": 1}))).unwrap(), ["org/big.gguf"], "one file is one part");
    assert!(splits.brought("org/big.gguf", Some(&json!({"parts": 2}))).is_err(), "and no more");
}

#[test]
fn a_split_brings_only_the_parts_its_start_asks_for() {
    // The controller holds parts 1 and 2 of three, as the library holds an IST-DAS set: the last is named apart.
    const T1: &str = "org/t/q/t-00001-of-00003.gguf";
    const T2: &str = "org/t/q/t-00002-of-00003.gguf";
    let controller = controller_of(&[(T1, b"one"), (T2, b"two")]);
    let rig = Rig::new("brought").with_controller(&controller);
    rig.models.ensure(T1, &Fetch { hint: Some(json!({"parts": 2})), ..fetch() }).unwrap();
    assert_eq!(fs::read(rig.cache.join(T2)).unwrap(), b"two");
    let asked = [format!("/api/models/download?path={T1}"), format!("/api/models/download?path={T2}")];
    assert_eq!(controller.targets(), asked, "the third is not asked for");
    // Without the word the third is asked for, and its lack refuses the start.
    let rig = Rig::new("brought-all").with_controller(&controller);
    assert!(rig.models.ensure(T1, &fetch()).is_err(), "every part, as the name says");
    // A number past the split refuses before a byte is fetched.
    let rig = Rig::new("brought-wrong").with_controller(&controller);
    let before = controller.targets().len();
    assert!(rig.models.ensure(T1, &Fetch { hint: Some(json!({"parts": 4})), ..fetch() }).is_err());
    assert_eq!(controller.targets().len(), before, "nothing fetched");
}

#[test]
fn only_a_cell_s_own_scratch_is_cleared() {
    let rig = Rig::new("scratch");
    rig.put(".cells/22001/made.bin", b"x");
    let other = rig.put(".cells/22002/made.bin", b"x");
    assert!(rig.models.clear_scratch("c22001"));
    assert!(!rig.cache.join(".cells/c22001").exists() && other.exists());
    assert!(!rig.models.clear_scratch("c22001"), "there was none");
}

#[test]
fn the_words_of_a_broken_file_are_told_apart_from_other_failures() {
    for text in
        ["tensor 'blk.0' data is not within the file bounds", "model is CORRUPTED OR INCOMPLETE", "gguf: Unexpected End Of File"]
    {
        assert!(ModelFetcher::is_corruption_error(text), "{text}");
    }
    for text in ["out of memory", "file bounds ok", ""] {
        assert!(!ModelFetcher::is_corruption_error(text), "{text}");
    }
}

const WHOLE: &str = "seam/facebook/FP32";

/// The controller of a folder model: its listing, then each file.
fn folder_controller(listing: Value, files: &[(&'static str, &'static [u8])]) -> StandIn {
    let files: BTreeMap<String, Vec<u8>> = files.iter().map(|(rel, bytes)| (format!("{WHOLE}/{rel}"), bytes.to_vec())).collect();
    let listing = listing.to_string().into_bytes();
    StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        if target.starts_with("/api/models/folder?") {
            return StandIn::answer("200 OK", &listing);
        }
        let asked = target.split_once("path=").and_then(|(_, query)| query.split('&').next()).unwrap_or_default();
        match files.get(asked) {
            Some(bytes) if target.contains("copyBytes=") => whole_there(bytes),
            Some(bytes) => StandIn::answer("200 OK", bytes),
            None => StandIn::answer("404 Not Found", b"nothing here"),
        }
    })
}

fn listing() -> Value {
    json!({"path": WHOLE, "size": 26,
        "files": [{"path": "config.json", "size": 8}, {"path": "model-00001.safetensors", "size": 9}, {"path": "sub/conf.yaml", "size": 5}, {"path": "blobs/abc", "size": 4}],
        "links": [{"path": "snap/h1/model.bin", "target": "../../blobs/abc"}, {"path": "snap/h2", "target": "h1"}]})
}

const FILES: [(&str, &[u8]); 4] = [
    ("config.json", b"{\"a\": 1}"),
    ("model-00001.safetensors", b"WEIGHTS-1"),
    ("sub/conf.yaml", b"k: v\n"),
    ("blobs/abc", b"BLOB"),
];

fn folder_fetch() -> Fetch {
    Fetch { use_cache: true, hint: Some(json!({"path": format!("/data/models/{WHOLE}"), "dir": true})), ..Fetch::default() }
}

fn fetched_files(controller: &StandIn) -> Vec<String> {
    controller
        .targets()
        .iter()
        .filter_map(|target| target.strip_prefix(&format!("/api/models/download?path={WHOLE}/")).map(str::to_string))
        .collect()
}

#[test]
fn a_folder_is_built_under_another_name_and_takes_its_own_when_it_is_whole() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder").with_controller(&controller);
    let local = rig.cache.join(WHOLE);
    assert_eq!(rig.models.ensure(WHOLE, &folder_fetch()).unwrap(), local);
    assert_eq!(controller.targets()[0], format!("/api/models/folder?path={WHOLE}"));
    assert_eq!(fetched_files(&controller), ["config.json", "model-00001.safetensors", "sub/conf.yaml", "blobs/abc"]);
    for (rel, bytes) in FILES {
        assert_eq!(fs::read(local.join(rel)).unwrap(), bytes, "{rel}");
    }
    assert_eq!(fs::read_link(local.join("snap/h1/model.bin")).unwrap().to_string_lossy(), "../../blobs/abc");
    assert_eq!(fs::read_link(local.join("snap/h2")).unwrap().to_string_lossy(), "h1");
    let mark: Value = serde_json::from_slice(&fs::read(local.join(".caravan-folder.json")).unwrap()).unwrap();
    assert_eq!(mark, listing(), "the mark of a whole folder lies last, and it is the listing");
    assert!(!rig.cache.join("seam/facebook/FP32.part").exists());
    assert_eq!(rig.written_down(), [WHOLE], "one folder on the record, not each file in it");
    let fetched = fetched_files(&controller).len();
    assert_eq!(rig.models.ensure(WHOLE, &folder_fetch()).unwrap(), local);
    assert_eq!(
        fetched_files(&controller).len(),
        fetched,
        "a second start takes the whole folder as it is: it asks for the listing, and for no file"
    );
    assert_eq!(controller.targets().last().unwrap(), &format!("/api/models/folder?path={WHOLE}"));
}

#[test]
fn a_folder_whose_links_changed_is_brought_again() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-links").with_controller(&controller);
    let local = rig.cache.join(WHOLE);
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    let mut changed = listing();
    changed["links"][1] = json!({"path": "snap/h3", "target": "h1"});
    let newer = folder_controller(changed, &FILES);
    let rig = rig.with_controller(&newer);
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    assert!(local.join("snap/h3").symlink_metadata().is_ok(), "the link the controller lists now");
    assert!(local.join("snap/h2").symlink_metadata().is_err(), "and not the one it listed before");
}

#[test]
fn a_folder_the_controller_lists_otherwise_is_brought_again_and_one_nobody_can_ask_about_stays() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-stale").with_controller(&controller);
    let local = rig.cache.join(WHOLE);
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    let changed = {
        let mut changed = listing();
        changed["files"][0] = json!({"path": "config.json", "size": 9});
        changed
    };
    let newer = folder_controller(changed.clone(), &[("config.json", b"{\"a\": 22}"), FILES[1], FILES[2], FILES[3]]);
    let rig = rig.with_controller(&newer);
    assert_eq!(rig.models.ensure(WHOLE, &folder_fetch()).unwrap(), local);
    assert_eq!(
        fs::read(local.join("config.json")).unwrap(),
        b"{\"a\": 22}",
        "the checkpoint changed in the library: the old folder is not run"
    );
    let mark: Value = serde_json::from_slice(&fs::read(local.join(".caravan-folder.json")).unwrap()).unwrap();
    assert_eq!(mark["files"], changed["files"]);
    let down = StandIn::serving(|_| StandIn::answer("502 Bad Gateway", b"down"));
    let gone = rig.with_controller(&down);
    assert_eq!(
        gone.models.ensure(WHOLE, &folder_fetch()).unwrap(),
        local,
        "a machine that comes up before its controller starts what it has"
    );
}

#[test]
fn a_fetch_cut_short_keeps_what_arrived_and_never_takes_the_name() {
    let broken = folder_controller(listing(), &FILES[..2]);
    let rig = Rig::new("folder-cut").with_controller(&broken);
    let refused = rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap();
    assert_eq!(refused.status, 500);
    let local = rig.cache.join(WHOLE);
    assert!(!local.exists(), "no half a folder under the model's name");
    let part = rig.cache.join("seam/facebook/FP32.part");
    assert_eq!(fs::read(part.join("config.json")).unwrap(), FILES[0].1);
    assert_eq!(rig.written_down(), ["seam/facebook/FP32.part"], "and it is this scout's to finish or to purge");
    let whole = folder_controller(listing(), &FILES);
    rig.config.set("controllerUrl", json!(whole.address()));
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    assert_eq!(fetched_files(&whole), ["sub/conf.yaml", "blobs/abc"], "a file of its own size stays");
    assert_eq!(fs::read(local.join("blobs/abc")).unwrap(), b"BLOB");
    assert!(!part.exists());
    assert_eq!(rig.written_down(), [WHOLE]);
}

#[test]
fn a_file_of_the_wrong_size_in_the_part_is_fetched_again() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-short").with_controller(&controller);
    let part = rig.cache.join("seam/facebook/FP32.part");
    rig.put("seam/facebook/FP32.part/config.json", FILES[0].1);
    rig.put("seam/facebook/FP32.part/model-00001.safetensors", b"WEIGHTS");
    rig.models.downloaded.add(&part);
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    assert_eq!(fetched_files(&controller), ["model-00001.safetensors", "sub/conf.yaml", "blobs/abc"]);
    assert_eq!(fs::read(rig.cache.join(WHOLE).join("model-00001.safetensors")).unwrap(), b"WEIGHTS-1");
}

#[test]
fn a_folder_this_scout_did_not_download_is_not_replaced_and_nothing_is_asked() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-foreign").with_controller(&controller);
    let foreign = rig.put(&format!("{WHOLE}/config.json"), b"by hand");
    let refused = rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap();
    assert_eq!(refused.status, 409);
    assert_eq!(
        refused.message,
        format!("{} is there and was not downloaded by this scout: not replaced", rig.cache.join(WHOLE).display())
    );
    assert_eq!(fs::read(&foreign).unwrap(), b"by hand");
    assert_eq!(controller.targets().len(), 0);
    assert!(!rig.cache.join("seam/facebook/FP32.part").exists());
}

#[test]
fn a_link_where_the_folder_should_be_is_not_replaced() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-link").with_controller(&controller);
    let real = rig.folder.path.join("real");
    fs::create_dir_all(real.join("sub")).unwrap();
    let parent = rig.cache.join("seam/facebook");
    fs::create_dir_all(&parent).unwrap();
    std::os::unix::fs::symlink(&real, parent.join("FP32")).unwrap();
    assert_eq!(rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap().status, 409);
    assert!(parent.join("FP32").is_symlink() && real.join("sub").is_dir());
    fs::remove_dir_all(&real).unwrap();
    assert_eq!(
        rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap().status,
        409,
        "a link that leads nowhere is in the way too"
    );
    assert_eq!(controller.targets().len(), 0);
}

#[test]
fn a_folder_of_this_scout_s_own_files_is_completed_where_it_is_and_one_foreign_file_makes_it_foreign() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-own").with_controller(&controller);
    let local = rig.cache.join(WHOLE);
    rig.ours(&format!("{WHOLE}/config.json"), FILES[0].1);
    rig.ours(&format!("{WHOLE}/model-00001.safetensors"), FILES[1].1);
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    assert_eq!(fetched_files(&controller), ["sub/conf.yaml", "blobs/abc"]);
    assert!(local.join(".caravan-folder.json").is_file() && !rig.cache.join("seam/facebook/FP32.part").exists());
    assert_eq!(rig.written_down(), [WHOLE], "the folder is written down, its files one by one forgotten");

    for (name, stranger) in [("folder-note", "notes.txt"), ("folder-hidden", ".hidden-note")] {
        let controller = folder_controller(listing(), &FILES);
        let rig = Rig::new(name).with_controller(&controller);
        rig.ours(&format!("{WHOLE}/config.json"), FILES[0].1);
        let foreign = rig.put(&format!("{WHOLE}/{stranger}"), b"by hand");
        assert_eq!(rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap().status, 409, "{stranger}");
        assert_eq!(controller.targets().len(), 0, "{stranger}");
        assert_eq!(fs::read(&foreign).unwrap(), b"by hand", "{stranger}");
        assert_eq!(rig.written_down(), [format!("{WHOLE}/config.json")], "{stranger}");
    }

    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-neighbour").with_controller(&controller);
    rig.ours("seam/facebook/FP3", b"a file of this scout");
    let foreign = rig.put(&format!("{WHOLE}/config.json"), b"by hand");
    assert_eq!(
        rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap().status,
        409,
        "FP3 on the record does not make FP32 this scout's"
    );
    assert_eq!(fs::read(&foreign).unwrap(), b"by hand");
}

#[test]
fn a_folder_on_the_record_is_replaced_whole_when_a_new_one_is_ready() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("folder-replace").with_controller(&controller);
    let local = rig.cache.join(WHOLE);
    rig.put(&format!("{WHOLE}/config.json"), b"{}");
    let stale = rig.put(&format!("{WHOLE}/old/empty.txt"), b"");
    rig.models.downloaded.add(&local);
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    assert!(!stale.exists(), "the old folder went");
    assert_eq!(fs::read(local.join("config.json")).unwrap(), FILES[0].1);
    assert_eq!(rig.written_down(), [WHOLE]);
}

#[test]
fn the_record_is_asked_again_at_the_moment_of_the_swap() {
    let rig = Arc::new(Mutex::new(None::<Arc<ModelFetcher>>));
    let local = Arc::new(Mutex::new(PathBuf::new()));
    let (holder, place) = (Arc::clone(&rig), Arc::clone(&local));
    let files: BTreeMap<String, Vec<u8>> = FILES.iter().map(|(rel, bytes)| (format!("{WHOLE}/{rel}"), bytes.to_vec())).collect();
    let said = listing().to_string().into_bytes();
    let controller = StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        if target.starts_with("/api/models/folder?") {
            return StandIn::answer("200 OK", &said);
        }
        let asked = target.split_once("path=").and_then(|(_, query)| query.split('&').next()).unwrap();
        if target.contains("copyBytes=") {
            return whole_there(&files[asked]);
        }
        // While the files come, the folder there stops being this scout's.
        let models = holder.lock().unwrap().clone().unwrap();
        models.downloaded.forget(&place.lock().unwrap());
        StandIn::answer("200 OK", &files[asked])
    });
    let scout = Rig::new("folder-swap").with_controller(&controller);
    *rig.lock().unwrap() = Some(Arc::clone(&scout.models));
    let there = scout.cache.join(WHOLE);
    *local.lock().unwrap() = there.clone();
    let kept = scout.put(&format!("{WHOLE}/config.json"), b"keep");
    scout.models.downloaded.add(&there);
    assert_eq!(scout.models.ensure(WHOLE, &folder_fetch()).err().unwrap().status, 409);
    assert_eq!(fs::read(&kept).unwrap(), b"keep");
    assert!(scout.cache.join("seam/facebook/FP32.part/config.json").exists(), "what came stays for the next try");
}

#[test]
fn a_listing_that_leads_out_of_the_folder_writes_nothing_and_a_listing_that_is_none_is_refused() {
    let cases = [
        ("out-file", json!({"files": [{"path": "../../evil", "size": 1}], "links": []})),
        ("abs-file", json!({"files": [{"path": "/etc/evil", "size": 1}], "links": []})),
        ("out-link", json!({"files": [], "links": [{"path": "x", "target": "../../../evil"}]})),
        ("abs-link", json!({"files": [], "links": [{"path": "x", "target": "/etc/passwd"}]})),
        ("out-at", json!({"files": [], "links": [{"path": "../../x", "target": "y"}]})),
        ("empty", json!({"files": [{"path": "", "size": 1}], "links": []})),
        ("none", json!([1, 2])),
        ("no-links", json!({"files": []})),
    ];
    for (name, said) in cases {
        let controller = folder_controller(said, &[("../../evil", b"E")]);
        let rig = Rig::new(&format!("folder-{name}")).with_controller(&controller);
        let refused = rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap();
        assert_eq!(refused.status, 502, "{name}: {}", refused.message);
        assert!(!rig.cache.join(WHOLE).exists(), "{name}");
        assert!(!rig.cache.join("seam/evil").exists() && !rig.cache.join("seam/facebook/evil").exists(), "{name}");
        assert_eq!(fetched_files(&controller), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn an_absolute_path_in_a_listing_is_refused_even_when_it_comes_to_the_folder_itself() {
    let rig = Rig::new("folder-abs-inside");
    let inside = rig.cache.join("seam/facebook/FP32.part/x");
    let said = json!({"files": [{"path": inside.to_string_lossy(), "size": 1}], "links": []});
    let controller = StandIn::serving(move |head| {
        if head.split_whitespace().nth(1).unwrap_or_default().starts_with("/api/models/folder?") {
            StandIn::answer("200 OK", said.to_string().as_bytes())
        } else {
            StandIn::answer("200 OK", b"x")
        }
    });
    let rig = rig.with_controller(&controller);
    let refused = rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap();
    assert_eq!(refused.status, 502, "{}", refused.message);
    assert!(!inside.exists());
}

#[test]
fn a_link_to_an_absolute_path_is_said_to_be_one() {
    let controller = folder_controller(json!({"files": [], "links": [{"path": "x", "target": "/etc/passwd"}]}), &[]);
    let rig = Rig::new("folder-abs-link").with_controller(&controller);
    let refused = rig.models.ensure(WHOLE, &folder_fetch()).err().unwrap();
    assert_eq!(refused.message, format!("the controller listed a link out of the folder {WHOLE}: x -> /etc/passwd"));
}

#[test]
fn a_folder_with_no_controller_is_refused() {
    let bare = Rig::new("folder-no-controller");
    let refused = bare.models.ensure(WHOLE, &folder_fetch()).err().unwrap();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (404, format!("model not found locally and controllerUrl not set: {WHOLE}").as_str())
    );
}

#[test]
fn the_keep_is_one_to_five_and_anything_else_is_refused_not_rounded() {
    let rig = Rig::new("keep");
    let keep = &rig.keeper.keep;
    assert_eq!(keep.value(), 1, "until set");
    assert_eq!((keep.set(&json!(3)).unwrap(), keep.value()), (3, 3));
    assert_eq!(rig.state.get("cacheKeep"), Some(json!(3)), "in the scout's own memory");
    for bad in [
        json!(0),
        json!(6),
        json!(-1),
        json!(100),
        json!("3"),
        json!(2.5),
        json!(true),
        json!(false),
        Value::Null,
        json!([]),
        json!({}),
    ] {
        let refused = keep.set(&bad).err().unwrap();
        assert_eq!((refused.status, refused.message.as_str()), (400, "keep must be a whole number from 1 to 5"), "{bad}");
        assert_eq!(keep.value(), 3, "{bad}");
    }
    assert_eq!((keep.set(&json!(1)).unwrap(), keep.set(&json!(5)).unwrap()), (1, 5));
    for stored in [json!(9), json!(0), json!("2"), json!(true), json!(2.0), Value::Null, json!([1])] {
        rig.state.change(|doc| doc.insert("cacheKeep".to_string(), stored.clone()));
        assert_eq!(keep.value(), 1, "{stored}: a hand-edited file does not break the trim");
    }
}

#[test]
fn the_budget_is_a_whole_number_of_bytes_and_null_takes_it_off() {
    let rig = Rig::new("budget");
    let budget = &rig.keeper.budget;
    let five = 5_i64 << 30;
    // The setting alone, with no disk to say its own bound (#164): what is left is the bound against a typo.
    assert_eq!(budget.value(), None, "a size nobody chose is not made up");
    assert_eq!((budget.set(&json!(five), None).unwrap(), budget.value()), (Some(five), Some(five)));
    for bad in
        [json!(0), json!((1_i64 << 30) - 1), json!((1_i64 << 50) + 1), json!("5"), json!(2.5), json!(true), json!([]), json!({})]
    {
        assert_eq!(budget.set(&bad, None).err().map(|refused| refused.status), Some(400), "{bad}");
        assert_eq!(budget.value(), Some(five), "{bad}");
    }
    assert_eq!(budget.set(&json!(1_i64 << 30), None).unwrap(), Some(1 << 30));
    let typo = budget.set(&json!((1_i64 << 50) + 1), None).expect_err("a number past even the bound against a typo is refused");
    assert!(
        !typo.message.contains("disk can give it"),
        "{typo}: no disk was asked here, so none of them is blamed for the refusal"
    );
    assert_eq!((budget.set(&Value::Null, None).unwrap(), budget.value()), (None, None));
    assert_eq!(rig.state.get("cacheBudgetBytes"), None);
    for stored in [json!("5"), json!(true), json!(12), json!(-1), json!(2.0)] {
        rig.state.change(|doc| doc.insert("cacheBudgetBytes".to_string(), stored.clone()));
        assert_eq!(budget.value(), None, "{stored}: a hand-edited file does not trim the cache");
    }
}

#[test]
fn the_log_of_starts_is_newest_first_and_a_model_that_ran_keeps_its_word() {
    let rig = Rig::new("uses");
    let uses = &rig.keeper.uses;
    rig.begin("c22001", &[A, "", "  ", C_MM]);
    let first = &uses.entries()[0];
    assert_eq!((&first["files"], &first["cell"], &first["ok"]), (&json!([A, C_MM]), &json!("c22001"), &json!(false)));
    rig.begin("c22002", &[B]);
    uses.commit("c22001");
    let row = |entry: &Value| {
        (
            entry["files"][0].as_str().unwrap().to_string(),
            entry["cell"].as_str().unwrap().to_string(),
            entry["ok"].as_bool().unwrap(),
        )
    };
    let entry = |file: &str, cell: &str, ok: bool| (file.to_string(), cell.to_string(), ok);
    assert_eq!(uses.entries().iter().map(row).collect::<Vec<_>>(), [entry(B, "c22002", false), entry(A, "c22001", true)]);
    rig.begin("c22003", &[A]);
    assert_eq!(
        uses.entries().iter().map(row).collect::<Vec<_>>(),
        [entry(A, "c22003", true), entry(B, "c22002", false)],
        "a model that ran is not unmade by a start that may fail"
    );
    uses.commit("c99999");
    assert_eq!(uses.entries().len(), 2);
    rig.begin("c22009", &["", "  "]);
    assert_eq!(uses.entries().len(), 2, "a start that names no file is no entry");
    for at in 0..30 {
        rig.begin(&format!("c{}", 23000 + at), &[&format!("m{at}.gguf")]);
    }
    assert_eq!(uses.entries().len(), 20);
    assert_eq!(uses.entries()[0]["files"], json!(["m29.gguf"]));
    rig.state.change(|doc| {
        doc.insert(
            "modelUse".to_string(),
            json!([1, "x", {"files": []}, {"files": [3]}, {"files": ["a.gguf"], "cell": "c1", "ok": true}, {"nofiles": 1}]),
        )
    });
    assert_eq!(uses.entries().len(), 1, "junk is skipped, a sound entry is read");
    assert_eq!(uses.newest(1), [json!({"files": ["a.gguf"], "cell": "c1", "ok": true})]);
    assert_eq!(uses.newest(0), Vec::<Value>::new());
}

#[test]
fn nothing_is_trimmed_while_no_model_is_known_to_have_run() {
    let rig = Rig::shelf("trim-waiting");
    let before = rig.left();
    assert_eq!(
        rig.keeper.trim(),
        json!({"removed": 0, "freedBytes": 0, "models": [], "waiting": true}),
        "unknown is not nothing, and nothing named is nothing deleted"
    );
    rig.begin("c22005", &[A]);
    assert_eq!(rig.keeper.trim()["waiting"], json!(true), "a start that reached no running process is no model that ran");
    assert_eq!(rig.left(), before);
    assert_eq!(rig.keeper.set_keep(&json!(1)).unwrap()["waiting"], json!(true));
    assert_eq!(rig.left(), before);
}

#[test]
fn changing_a_legacy_setting_takes_nothing() {
    let rig = Rig::shelf("trim-set");
    rig.keeper.keep.set(&json!(3)).unwrap();
    rig.ran("c22001", &[A]);
    rig.ran("c22002", &[B]);
    rig.ran("c22003", &[C, C_MM]);
    let result = rig.keeper.set_keep(&json!(1)).unwrap();
    assert_eq!((&result["keep"], &result["waiting"]), (&json!(1), &json!(false)));
    assert!(rig.cache.join(A).exists() && rig.cache.join(B).exists() && rig.cache.join(C).exists());
    let before = rig.left();
    assert_eq!(rig.keeper.set_keep(&json!(5)).unwrap()["removed"], json!(0));
    assert_eq!(rig.left(), before);
    assert_eq!(rig.keeper.set_keep(&json!(0)).err().map(|refused| refused.status), Some(400));
    assert_eq!(rig.keeper.keep.value(), 5);
    assert_eq!(rig.left(), before);
}

/// A cache of models that weigh gibibytes and take no room: A 10, B 20, C and its projector 35, the rest 57, all of them this scout's, and one foreign file.
fn weighed(name: &str, budget: i64, live: &[&str]) -> Rig {
    const GIB: u64 = 1 << 30;
    let rig = Rig::new(name);
    for (rel, size) in [(A, 10), (B, 20), (C, 30), (C_MM, 5), (S1, 7), (S2, 8), ("fold/x.gguf", 42)] {
        rig.ours_of(rel, size * GIB);
    }
    rig.put(FOREIGN, b"f");
    rig.ran("c22001", &[A]);
    rig.ran("c22002", &[B]);
    rig.ran("c22003", &[C, C_MM]);
    rig.cells.live.lock().unwrap().extend(live.iter().map(|cell| cell.to_string()));
    rig.keeper.set_budget(&json!(budget << 30)).unwrap();
    rig
}

/// Issue #308: a running cell's file that lies on another shelf takes none of this shelf's room. Basalt's 106 GiB on the SSD cache weighed
/// against the model cache's 100 GiB, and every trim deleted every model there while Basalt ran — 20.5 GB of gemma at a scout's restart.
#[test]
fn a_running_cell_s_file_on_another_shelf_takes_none_of_this_shelf_s_budget() {
    let rig = weighed("budget-other-shelf", 60, &[]);
    let before = rig.left();
    let elsewhere = rig.folder.path.join("ssd/basalt/model.basalt");
    fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    fs::File::create(&elsewhere).unwrap().set_len(106 << 30).unwrap();
    rig.cells.held.lock().unwrap().push(elsewhere.display().to_string());
    rig.keeper.trim();
    assert_eq!(rig.left(), before, "the same models stay while the other shelf's cell runs");
    assert!(elsewhere.exists(), "the other shelf's file is not this shelf's to delete");
}

/// The other half of #308: a running cell's file that this shelf downloaded still takes its room. A runs (10 GiB of 25): B's 20 do not fit beside it.
#[test]
fn a_running_cell_s_file_on_this_shelf_still_takes_its_room() {
    const GIB: u64 = 1 << 30;
    let rig = Rig::new("budget-held-here");
    for (rel, size) in [(A, 10), (B, 20)] {
        rig.ours_of(rel, size * GIB);
    }
    rig.ran("c22001", &[A]);
    rig.ran("c22002", &[B]);
    rig.cells.held.lock().unwrap().push(rig.cache.join(A).display().to_string());
    rig.keeper.set_budget(&json!(25_i64 << 30)).unwrap();
    assert_eq!(rig.left(), sorted(vec![A, B]), "the legacy setting cannot evict either");
}

#[test]
fn a_size_that_is_no_size_takes_nothing() {
    let rig = weighed("budget-bad", 100, &[]);
    let before = rig.left();
    assert_eq!(rig.keeper.set_budget(&json!("2")).err().map(|refused| refused.status), Some(400));
    assert_eq!(rig.left(), before);
    assert_eq!(rig.keeper.budget.value(), Some(100 << 30));
}

#[test]
fn foreign_files_are_counted_without_the_hidden_scratch_and_what_is_no_model() {
    let rig = Rig::shelf("foreign");
    for (rel, size) in [
        (".cells/22001/scratch.bin", 50),
        ("llama-server.22001.log", 4),
        ("stray.tmp", 1),
        ("half.part", 1),
        ("org/f/readme.txt", 6),
        ("other/zz.gguf", 12),
        (".hidden/x.gguf", 99),
    ] {
        rig.put(rel, &vec![b'x'; size]);
    }
    let mut found: Vec<(String, u64)> = rig
        .keeper
        .foreign_files()
        .into_iter()
        .map(|(path, size)| (path.strip_prefix(&rig.cache).unwrap().to_string_lossy().into_owned(), size))
        .collect();
    found.sort();
    assert_eq!(found, [(FOREIGN.to_string(), 9), ("org/f/readme.txt".to_string(), 6), ("other/zz.gguf".to_string(), 12)]);
    assert_eq!(
        rig.keeper.facts()["foreign"],
        json!({"files": 3, "bytes": 27, "folders": [{"folder": "org", "files": 2, "bytes": 15}, {"folder": "other", "files": 1, "bytes": 12}]})
    );
    assert_eq!(Rig::new("foreign-none").keeper.foreign_files(), Vec::<(PathBuf, u64)>::new());
}

#[test]
fn the_cache_names_the_copies_a_start_of_this_machine_would_read() {
    // Issue #170: the board refuses an assembly whose file the library lacks, and a start reads the copy lying in the machine's cache instead — so the machine
    // says which names it holds. A name the writing of a copy leaves behind (`.tmp`), a log, and the scout's own hidden scratch are not models; a copy this
    // scout did not download is named too, since a start reads whatever lies at the name it was given (`foreign` is what counts those apart, for the operator
    // to delete). A folder answers by its own name when it carries the mark of a finished bring, and is not walked into: its files carry no name a cell uses.
    let rig = Rig::new("copies");
    rig.ours(A, b"x");
    rig.put(FOREIGN, b"yy");
    rig.put("org/a/q4/a-Q4.gguf.tmp", b"z");
    rig.put("org/a/q4/a-Q4.log", b"w");
    rig.put(".cells/22001/scratch.bin", b"s");
    rig.put(&format!("{FOLDER}/.caravan-folder.json"), br#"{"files": [{"path": "weights.bin", "size": 1}], "links": []}"#);
    rig.put(&format!("{FOLDER}/weights.bin"), b"m");
    rig.put("fold/half.part/weights.bin", b"p");
    assert_eq!(rig.keeper.copies(), (vec![FOLDER.to_string(), A.to_string(), FOREIGN.to_string()], false));
    assert_eq!(rig.keeper.facts()["copies"], json!([FOLDER, A, FOREIGN]));
    assert!(rig.keeper.facts().get("copiesMore").is_none(), "a list that holds everything says nothing more");
    // A cache that holds more names than one report carries says so: the board reads such a list as no answer, not as the absence of what it left out.
    let crowd = Rig::new("copies-crowd");
    for at in 0..=CacheKeeper::COPIES_MAX {
        crowd.ours(&format!("crowd/m{at:04}.gguf"), b"x");
    }
    let (names, more) = crowd.keeper.copies();
    assert_eq!((names.len(), more), (CacheKeeper::COPIES_MAX, true));
    assert_eq!(crowd.keeper.facts()["copiesMore"], json!(true));
    // A machine with nothing in its cache says an empty list, and is not answered for by an absence of the key.
    assert_eq!(Rig::new("copies-none").keeper.copies(), (Vec::<String>::new(), false));
}

#[test]
fn foreign_files_go_only_with_the_figure_the_operator_was_shown() {
    let rig = Rig::shelf("foreign-delete");
    let _library = rig.has_a_whole_library();
    let foreign = rig.cache.join(FOREIGN);
    for bad in [None, Some(json!("many")), Some(Value::Null), Some(json!([9]))] {
        let refused = rig.keeper.delete_foreign(bad.as_ref()).err().unwrap();
        assert_eq!(
            (refused.status, refused.message.as_str()),
            (400, "expectBytes is required: the size the operator was shown"),
            "{bad:?}"
        );
    }
    for wrong in [json!(10), json!(8), json!(0), json!(-9)] {
        let refused = rig.keeper.delete_foreign(Some(&wrong)).err().unwrap();
        assert_eq!(refused.status, 409, "{wrong}");
        assert!(refused.message.contains("nothing was deleted"), "{}", refused.message);
        assert!(foreign.is_file(), "{wrong}");
    }
    rig.cells.held.lock().unwrap().push(foreign.to_string_lossy().into_owned());
    assert_eq!(
        rig.keeper.delete_foreign(Some(&json!(9))).unwrap(),
        json!({"removed": 0, "freedBytes": 0}),
        "a running cell holds it"
    );
    assert!(foreign.is_file());
    rig.cells.held.lock().unwrap().clear();
    rig.models.flying(&foreign, true);
    assert_eq!(
        rig.keeper.delete_foreign(Some(&json!(9))).unwrap(),
        json!({"removed": 0, "freedBytes": 0}),
        "it is being written"
    );
    rig.models.flying(&foreign, false);
    assert_eq!(rig.keeper.delete_foreign(Some(&json!(9))).unwrap(), json!({"removed": 1, "freedBytes": 9}));
    assert!(!foreign.exists() && !rig.cache.join("org/f").exists());
    assert!(
        rig.cache.join(A).is_file() && rig.cache.join(FOLDER).join("FP32/weights.bin").is_file(),
        "what the record holds is not touched"
    );
    assert!(rig.cache.is_dir());
}

#[test]
fn a_deletion_of_foreign_files_prunes_empty_folders_but_not_the_hidden_ones() {
    let rig = Rig::new("foreign-prune");
    let _library = rig.has_a_whole_library();
    let scratch = rig.put(".cells/22001/x", b"1");
    fs::create_dir_all(rig.cache.join(".cells/c22002")).unwrap();
    rig.put("org/zz/lonely.gguf", &[b'x'; 4]);
    assert_eq!(rig.keeper.delete_foreign(Some(&json!(4))).unwrap()["removed"], json!(1));
    assert!(scratch.is_file() && rig.cache.join(".cells/c22002").is_dir(), "a cell's scratch not yet filled");
    assert!(!rig.cache.join("org").exists());
}

#[test]
fn the_figures_are_reused_for_some_seconds_and_measured_again_after_a_deletion() {
    let rig = Rig::shelf("facts");
    rig.keeper.keep.set(&json!(2)).unwrap();
    let facts = rig.keeper.facts();
    assert_eq!((&facts["keep"], &facts["budgetBytes"]), (&json!(2), &Value::Null));
    assert_eq!(facts["dir"], json!(rig.cache.to_string_lossy()));
    assert_eq!(facts["managedBytes"], json!(122), "what the record names and the disk holds, a folder whole");
    rig.put("org/f/new.gguf", &[b'x'; 100]);
    assert_eq!(rig.keeper.facts()["foreign"]["bytes"], json!(9), "the heartbeat and the controller's polls both ask");
    rig.keeper.keep.set(&json!(4)).unwrap();
    assert_eq!(rig.keeper.facts()["keep"], json!(4), "the setting is never reused");
    rig.clock.pass(21);
    assert_eq!(rig.keeper.facts()["foreign"]["bytes"], json!(109));
    rig.ran("c22001", &[C]);
    rig.keeper.keep.set(&json!(1)).unwrap();
    rig.keeper.trim();
    assert_eq!(rig.keeper.facts()["managedBytes"], json!(122), "a legacy setting does not remove files");
}

#[test]
fn the_cache_moves_with_only_what_this_scout_downloaded_going() {
    let rig = Rig::shelf("move");
    rig.ours("w/ggml-base.bin", &[b'x'; 11]);
    let hdd = rig.folder.path.join("hdd/models");
    rig.cells.held.lock().unwrap().push(rig.cache.join(C).to_string_lossy().into_owned());
    let _library = rig.has_a_whole_library();
    let result = rig.keeper.move_to(&json!(hdd.to_string_lossy()), &Value::Null).unwrap();
    assert_eq!(
        result,
        json!({"dir": hdd.to_string_lossy(), "removed": 8, "freedBytes": 133, "kept": []}),
        "every kind, and the folder model whole"
    );
    assert_eq!(rig.left(), [FOREIGN], "the file this scout did not download stays in the old folder");
    assert!(!rig.cache.join(RECORD).exists());
    assert_eq!(rig.models.cache_dir(), hdd);
    assert_eq!(fs::read_dir(&hdd).unwrap().count(), 0, "made, and no probe left");
    assert_eq!(rig.state.get("cacheDir"), Some(json!(hdd.to_string_lossy())));
    assert_eq!(rig.keeper.facts()["managedBytes"], json!(0));
}

#[test]
fn a_move_that_is_refused_deletes_nothing_and_the_cache_stays() {
    let rig = Rig::shelf("move-refused");
    let before = rig.left();
    let blocker = rig.folder.path.join("a-file");
    fs::write(&blocker, b"x").unwrap();
    let _library = rig.has_a_whole_library();
    let text = |path: &Path| json!(path.to_string_lossy());
    for (path, words) in [
        (json!(""), "lies in its own folder already"),
        (Value::Null, "lies in its own folder already"),
        (json!("relative/dir"), "must be an absolute path"),
        (text(&rig.cache), "is in"),
        (text(&rig.cache.join("inside")), "may not lie inside the old one or hold it"),
        (text(&rig.folder.path), "may not lie inside the old one or hold it"),
        (text(&blocker.join("sub")), "the cache cannot be in"),
    ] {
        let refused = rig.keeper.move_to(&path, &Value::Null).err().unwrap();
        assert_eq!(refused.status, 400, "{path}");
        assert!(refused.message.contains(words), "{path}: {}", refused.message);
        assert_eq!(rig.models.cache_dir(), rig.cache, "{path}");
        assert_eq!(rig.left(), before, "{path}");
    }
    rig.cells.loading.lock().unwrap().extend(["c22005", "c22003"].map(String::from));
    let hdd = rig.folder.path.join("hdd");
    let refused = rig.keeper.move_to(&text(&hdd), &Value::Null).err().unwrap();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (409, "the cache does not move while a cell is bringing its model: c22003, c22005 — try again when it runs")
    );
    assert!(!hdd.exists(), "a refused move makes no folder on the disk it named");
    assert_eq!(rig.models.cache_dir(), rig.cache);
    assert_eq!(rig.left(), before);
}

#[test]
fn a_chosen_folder_is_read_back_and_one_that_is_no_absolute_path_is_no_setting() {
    let rig = Rig::new("move-state");
    rig.state.change(|doc| doc.insert("cacheDir".to_string(), json!("relative/path")));
    assert_eq!(rig.models.cache_dir(), rig.cache);
    rig.state.change(|doc| doc.insert("cacheDir".to_string(), json!("/mnt/hdd")));
    assert_eq!(rig.models.cache_dir(), Path::new("/mnt/hdd"));
}

#[test]
fn the_cache_turned_off_takes_what_is_this_scout_s_but_for_what_a_cell_holds() {
    let rig = Rig::shelf("off");
    let library = rig.folder.path.join("library");
    fs::create_dir_all(&library).unwrap();
    rig.cells.held.lock().unwrap().push(rig.cache.join(C).to_string_lossy().into_owned());
    let _library = rig.has_a_whole_library();
    let result = rig.keeper.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).unwrap();
    assert_eq!((&result["off"], &result["removed"]), (&json!(true), &json!(6)));
    assert_eq!(rig.left(), sorted(vec![C, FOREIGN]));
    assert!(rig.models.off.is_off());
    let result = rig.keeper.set_off(&json!(false), &Value::Null, &Value::Null).unwrap();
    assert_eq!((&result["off"], &result["removed"]), (&json!(false), &json!(0)));
    assert_eq!(rig.left(), sorted(vec![C, FOREIGN]), "turned on, it takes nothing");
}

#[test]
fn the_cache_is_not_turned_off_with_no_way_to_read_or_while_a_start_brings_its_files() {
    let rig = Rig::shelf("off-refused");
    let before = rig.left();
    let library = rig.folder.path.join("library");
    for (off, said) in [
        (json!("yes"), json!(library.to_string_lossy())),
        (json!(true), json!(library.to_string_lossy())),
        (json!(true), json!("relative")),
    ] {
        let refused = rig.keeper.set_off(&off, &said, &Value::Null).err().unwrap();
        assert_eq!(refused.status, 400, "{off} {said}");
        assert_eq!(rig.left(), before, "{off} {said}");
        assert!(!rig.models.off.is_off(), "{off} {said}");
    }
    let refused = rig.keeper.set_off(&json!(true), &Value::Null, &Value::Null).err().unwrap();
    assert_eq!(refused.status, 409, "no folder named, and this machine cannot read through the controller");
    assert!(refused.message.contains("install fuse3"), "{refused:?}");
    assert_eq!(rig.left(), before);
    assert!(!rig.models.off.is_off());
    fs::create_dir_all(&library).unwrap();
    rig.cells.loading.lock().unwrap().insert("c22003".to_string());
    assert_eq!(
        rig.keeper.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).err().map(|refused| refused.status),
        Some(409)
    );
    assert_eq!(rig.left(), before);
    assert!(!rig.models.off.is_off());
}

#[test]
fn a_cache_that_is_off_brings_nothing_to_this_disk() {
    let controller = controller_of(&[(A, b"from the controller")]);
    let rig = Rig::new("off-read").with_controller(&controller);
    let library = rig.folder.path.join("library");
    fs::create_dir_all(library.join("org/a/q4")).unwrap();
    fs::write(library.join(A), b"GGUF").unwrap();
    rig.keeper.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).unwrap();
    assert_eq!(rig.models.ensure(A, &Fetch::default()).unwrap(), library.join(A));
    assert_eq!(
        rig.models.ensure(B, &Fetch::default()).err().map(|refused| refused.status),
        Some(409),
        "not there: it is said, and not fetched after all"
    );
    assert_eq!(controller.targets().len(), 0);
    assert_eq!(rig.written_down(), Vec::<String>::new());
    assert_eq!(rig.left(), Vec::<String>::new());
}

/// A cell's scratch folder on the cache with a file of this many bytes in it.
fn made(rig: &Rig, cell: &str, bytes: usize) -> PathBuf {
    made_on(&rig.models, cell, bytes)
}

/// The same on the shelf `models`.
fn made_on(models: &ModelFetcher, cell: &str, bytes: usize) -> PathBuf {
    let folder = models.scratch(cell);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("pack.bin"), vec![b'p'; bytes]).unwrap();
    folder
}

#[test]
fn a_copy_of_another_size_is_brought_again_and_one_of_the_same_size_stays() {
    let rig = Rig::new("stale");
    let path = rig.ours(A, b"old");
    let controller = controller_of(&[(A, b"newer")]);
    let rig = rig.with_controller(&controller);
    let asked = |size: u64| Fetch { use_cache: true, hint: Some(json!({"path": "/not/here", "size": size})), ..Fetch::default() };
    assert_eq!(rig.models.ensure(A, &asked(3)).unwrap(), path);
    assert_eq!(fs::read(&path).unwrap(), b"old", "the size the controller says is the size here: no copy");
    assert_eq!(rig.models.ensure(A, &Fetch { use_cache: true, ..Fetch::default() }).unwrap(), path);
    assert_eq!(fs::read(&path).unwrap(), b"old", "no hint says nothing to differ from");
    assert_eq!(rig.models.ensure(A, &asked(5)).unwrap(), path);
    assert_eq!(fs::read(&path).unwrap(), b"newer", "the library's file changed under the same name: the old copy is not run");
    assert!(rig.models.downloaded.has(&path), "the new copy is this scout's");
}

#[test]
fn a_file_of_another_size_this_scout_did_not_bring_is_refused_not_run() {
    let rig = Rig::new("stale-foreign");
    let path = rig.put(A, b"by hand");
    let controller = controller_of(&[(A, b"the library's")]);
    let rig = rig.with_controller(&controller);
    let fetch = Fetch { use_cache: true, hint: Some(json!({"path": "/not/here", "size": 13})), ..Fetch::default() };
    let refused = rig.models.ensure(A, &fetch).unwrap_err();
    assert_eq!(refused.status, 409, "{refused:?}");
    assert_eq!(fs::read(&path).unwrap(), b"by hand", "what is not this scout's is not replaced");
}

#[test]
fn a_split_model_of_another_size_brings_all_its_parts_again() {
    let rig = Rig::new("stale-split");
    let (first, second) = (rig.ours(S1, b"old1"), rig.ours(S2, b"old2"));
    let controller = controller_of(&[(S1, b"newer1"), (S2, b"newer2")]);
    let rig = rig.with_controller(&controller);
    rig.models
        .ensure(S1, &Fetch { use_cache: true, hint: Some(json!({"path": "/not/here", "size": 4})), ..Fetch::default() })
        .unwrap();
    assert_eq!(
        (fs::read(&first).unwrap(), fs::read(&second).unwrap()),
        (b"old1".to_vec(), b"old2".to_vec()),
        "the same size: nothing is copied"
    );
    rig.models
        .ensure(S1, &Fetch { use_cache: true, hint: Some(json!({"path": "/not/here", "size": 6})), ..Fetch::default() })
        .unwrap();
    assert_eq!(fs::read(&first).unwrap(), b"newer1");
    assert_eq!(fs::read(&second).unwrap(), b"newer2", "a new first part is not joined to the old second");
}

#[test]
fn what_the_cells_made_is_counted_and_goes_with_clear_and_with_the_cache_going_off() {
    let rig = Rig::new("scratch");
    rig.ours(A, &[b'x'; 10]);
    let (idle, running) = (made(&rig, "c22001", 100), made(&rig, "c22002", 200));
    assert_eq!(rig.keeper.facts()["managedBytes"], 310, "what the board says the cache holds is what lies in it");
    rig.cells.live.lock().unwrap().insert("c22002".to_string());
    let _library = rig.has_a_whole_library();
    let cleared = rig.keeper.clear_unheld();
    assert!(!idle.exists(), "made from a model that went");
    assert!(running.exists(), "a running cell writes there");
    assert_eq!(cleared["freedBytes"], 110);
    assert_eq!(cleared["removed"], 2, "the copy and the one file made");
    rig.keeper.forget_figures();
    assert_eq!(rig.keeper.facts()["managedBytes"], 200);
    rig.cells.live.lock().unwrap().clear();
    let library = rig.folder.path.join("library");
    fs::create_dir_all(&library).unwrap();
    let off = rig.keeper.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).unwrap();
    assert!(!running.exists(), "the cache going off takes it too");
    assert_eq!(off["freedBytes"], 200);
}

#[test]
fn a_folder_in_the_scratch_with_no_port_s_name_is_not_taken() {
    let rig = Rig::new("scratch-other");
    let other = rig.cache.join(".cells/not-a-port");
    fs::create_dir_all(&other).unwrap();
    made(&rig, "c22001", 1);
    rig.keeper.clear_unheld();
    assert!(other.exists());
    assert!(!rig.models.scratch("c22001").exists());
}

#[test]
fn starts_leave_all_engine_data_alone() {
    let rig = Rig::new("scratch-trim");
    rig.ours(A, &[b'x'; 10]);
    rig.ours(B, &[b'x'; 10]);
    let (a, b, unknown) = (made(&rig, "c1", 1), made(&rig, "c2", 1), made(&rig, "c3", 1));
    rig.keeper.uses.begin("c1", &[A.to_string()]);
    rig.keeper.commit("c1");
    assert!(a.exists(), "the model that ran stays, and what was made from it");
    assert!(b.exists() && unknown.exists(), "no model of the log stands behind these");
    rig.keeper.uses.begin("c2", &[B.to_string()]);
    made(&rig, "c2", 1);
    rig.keeper.commit("c2");
    assert!(a.exists(), "keep is ignored");
    assert!(rig.models.scratch("c2").exists());
    assert!(rig.cache.join(A).exists());
}

#[test]
fn the_trim_takes_no_scratch_while_the_log_knows_no_model_that_ran() {
    let rig = Rig::new("scratch-waiting");
    let kept = made(&rig, "c1", 1);
    assert_eq!(rig.keeper.trim()["waiting"], true);
    assert!(kept.exists(), "unknown is not nothing");
}

#[test]
fn a_copy_that_would_not_fit_is_refused_before_a_byte_is_written() {
    let rig = Rig::new("no-room");
    // 1 GB, and the 2 GB the machine keeps beside a copy, on a disk with 2 GB free: the answer is refused by its head, and its body never read.
    let head = b"HTTP/1.1 200 OK\r\nContent-Length: 1073741824\r\nConnection: close\r\n\r\nx".to_vec();
    let controller = StandIn::serving(move |_| head.clone());
    let rig = rig.with_controller(&controller);
    rig.disks.has_free(&rig.cache, 2 << 30);
    let refused = rig.models.ensure(A, &Fetch::default()).unwrap_err();
    let words = format!(
        "no room for a-Q4.gguf: it takes 1.0 GiB and {} has 2.0 GiB free, reserve 20 GiB, missing 20401094656 bytes (19.0 GiB). Nothing was copied. {}",
        rig.cache.display(),
        Shelf::CACHE.when_full
    );
    assert!(refused.message.contains(&words), "no keeper stands: the disk says it, {refused:?}");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (heard, models) = (Arc::clone(&asked), Arc::downgrade(&rig.models));
    rig.models.room_comes_from(Arc::new(move |asked, free| {
        heard.lock().unwrap().push((bytes_of(&models, asked), asked.label.to_string(), free()));
        Err(format!("the keeper's words for {}", asked.label).into())
    }));
    let refused = rig.models.ensure(A, &Fetch::default()).unwrap_err();
    assert!(refused.message.contains("the keeper's words for a-Q4.gguf"), "{refused:?}");
    assert_eq!(
        *asked.lock().unwrap(),
        [(1 << 30, "a-Q4.gguf".to_string(), Some(2 << 30))],
        "the keeper was asked first, for the file, and handed what the cache's disk has free"
    );
    assert!(!rig.cache.join(A).exists());
    assert!(!rig.cache.join(A).with_extension("tmp").exists(), "not a byte");
    assert!(!rig.cache.join("org").exists(), "and no folder made for it is left");
    assert!(rig.cache.exists(), "the cache's own folder stays");
}

/// How many bytes whoever asks a maker for room needs.
fn bytes_of(models: &std::sync::Weak<ModelFetcher>, asked: &RoomAsked<'_>) -> u64 {
    let models = models.upgrade().unwrap();
    let mut book = models.book.lock().unwrap();
    book.need(&models, asked).unwrap().0
}

/// The SSD cache of the rig, its keeper the one that makes room for its copies, as a scout's cells hook it.
fn work_with_keeper(rig: &Rig, name: &str) -> PathBuf {
    let work = work_of(rig, name);
    let keeper = Arc::downgrade(&rig.work);
    rig.work_models.room_comes_from(Arc::new(move |asked, free| {
        let keeper = keeper.upgrade().unwrap();
        keeper.admit(asked, free, &[&keeper])
    }));
    work
}

/// Issue #502: a start is weighed whole before its first byte. Each of these files fits the disk by itself, and the check of one file at a
/// time — the only one before — copied the first of them and refused the start at the file that no longer fitted: a DeepSeek set wrote all
/// its parts to the SSD before its Engram of 111 GB was refused.
#[test]
fn a_start_whose_files_do_not_fit_together_is_refused_before_its_first_byte() {
    let controller = controller_of(&[(S1, b"GGUF"), (S2, b"GGUF"), (B, b"GGUF")]);
    let rig = Rig::new("start-whole").with_controller(&controller);
    let work = work_with_keeper(&rig, "work");
    rig.disks.has_free(&work, 5 << 30);
    let hints = json!({ S1: {"size": 2i64 << 30}, S2: {"size": 2i64 << 30}, B: {"size": 3i64 << 30} });
    let refused =
        rig.work_models.fetch_all(&[S1.to_string(), B.to_string()], true, &Caller::always("c50201"), Some(&hints)).unwrap_err();
    let words = format!(
        "model download failed: no room for the copy of 3 files (s-00001-of-00002.gguf and the rest): it takes 7.0 GiB and {} has 5.0 GiB free, reserve 20 GiB, missing 23622320128 bytes (22.0 GiB). Nothing was copied. {}",
        work.display(),
        Shelf::WORK.when_full
    );
    assert_eq!(refused.message, words, "the whole the start brings, in the words a copy of one file hears");
    for file in [S1, S2, B] {
        assert!(!work.join(file).exists() && !work.join(file).with_extension("tmp").exists(), "{file}: not a byte of it");
    }
}

/// What the shelf `models` is asked to make room for, in order — (bytes, what the copy is called) —, answered by `room`.
fn rooms_asked(models: &Arc<ModelFetcher>, room: fn(&str) -> Result<(), String>) -> Arc<Mutex<Vec<(u64, String)>>> {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (heard, of) = (Arc::clone(&asked), Arc::downgrade(models));
    models.room_comes_from(Arc::new(move |asked, _| {
        heard.lock().unwrap().push((bytes_of(&of, asked), asked.label.to_string()));
        Ok(room(asked.label)?)
    }));
    asked
}

/// Issue #502: the whole a start asks room for is what it writes here, and nothing of what it keeps; each copy then asks for its own room
/// as it begins, as before — the disk may have been taken meanwhile.
#[test]
fn a_start_asks_room_for_what_it_writes_here_and_each_copy_still_asks_for_its_own() {
    let controller = controller_of(&[(S2, b"GGUF"), (B, b"GGUF")]);
    let rig = Rig::new("start-written").with_controller(&controller);
    let work = work_of(&rig, "work");
    copy_on(&rig.work_models, S1, 7);
    let asked = rooms_asked(&rig.work_models, |_| Ok(()));
    let hints = json!({ S1: {"size": 7}, S2: {"size": 2i64 << 30}, B: {"size": 3i64 << 30} });
    rig.work_models.fetch_all(&[S1.to_string(), B.to_string()], true, &Caller::always("c50202"), Some(&hints)).unwrap();
    assert_eq!(
        *asked.lock().unwrap(),
        [
            (5 << 30, "the copy of 2 files (s-00002-of-00002.gguf and the rest)".to_string()),
            ((3 << 30) + 4, "s-00002-of-00002.gguf (2/2)".to_string()),
            (4, "b-Q4.gguf (2/2)".to_string()),
        ],
        "the whole first, less the part kept here; then each copy, by what the controller sends"
    );
    assert!(work.join(S2).exists() && work.join(B).exists());
}

/// Issue #502: a first part here of another size than the controller's is another model, and a start brings its parts again with it
/// (`ensure`): the parts beside it weigh in the whole, though they lie here.
#[test]
fn a_first_part_that_is_another_file_now_weighs_its_parts_again() {
    let controller = controller_of(&[(S1, b"the first"), (S2, b"second 8")]);
    let rig = Rig::new("start-renewed").with_controller(&controller);
    work_of(&rig, "work");
    let (first, second) = (copy_on(&rig.work_models, S1, 7), copy_on(&rig.work_models, S2, 8));
    fs::write(&second, b"second 8").unwrap();
    let asked = rooms_asked(&rig.work_models, |label| Err(format!("no room for {label}")));
    rig.work_models.fetch_all(&[S1.to_string()], true, &Caller::always("c50205"), Some(&json!({ S1: {"size": 9} }))).unwrap_err();
    assert_eq!(
        *asked.lock().unwrap(),
        [(17, "the copy of 2 files (s-00001-of-00002.gguf and the rest)".to_string())],
        "9 bytes of the new first part, and 8 of the part beside it, which comes with it"
    );
    assert_eq!(
        (first.metadata().unwrap().len(), second.metadata().unwrap().len()),
        (7, 8),
        "a refused start changes nothing here"
    );
}

/// Issue #502: what a start reads with no copy on this shelf asks it for no room — a file read where the controller reads it, a copy kept
/// here, the library while the cache is off —, and a start that keeps no copies asks room for the copy it writes over the one here.
#[test]
fn a_start_asks_no_room_for_what_it_reads_where_it_lies_and_room_for_what_it_writes_again() {
    let controller = controller_of(&[(B, b"ten bytes.")]);
    let rig = Rig::new("start-no-copy").with_controller(&controller);
    let library = rig.folder.path.join("library");
    fs::create_dir_all(library.join("org/a/q4")).unwrap();
    fs::write(library.join(A), b"GGUF").unwrap();
    let asked = rooms_asked(&rig.models, |label| Err(format!("no room for {label}")));
    let in_place = json!({ A: {"path": library.join(A).to_string_lossy(), "size": 4} });
    let read = rig.models.fetch_all(&[A.to_string()], true, &Caller::always("c50203"), Some(&in_place)).unwrap();
    assert_eq!(read, [library.join(A).display().to_string()], "read where the controller reads it");
    rig.ours(B, &[b'x'; 10]);
    let kept = json!({ B: {"size": 10} });
    assert_eq!(
        rig.models.fetch_all(&[B.to_string()], true, &Caller::always("c50203"), Some(&kept)).unwrap(),
        [rig.cache.join(B).display().to_string()]
    );
    assert!(asked.lock().unwrap().is_empty(), "a file read where it lies and a copy kept here ask no room: {asked:?}");
    rig.put(B, &[b'x'; 11]);
    let refused = rig.models.fetch_all(&[B.to_string()], false, &Caller::always("c50203"), Some(&kept)).unwrap_err();
    assert_eq!(*asked.lock().unwrap(), [(10, "b-Q4.gguf".to_string())], "a start that keeps no copies writes this one again");
    assert_eq!(refused.message, "model download failed: no room for b-Q4.gguf");
    assert_eq!(fs::read(rig.cache.join(B)).unwrap(), [b'x'; 11], "and the copy here is as it was");
    rig.models.off.set(true, Some(&library));
    rig.models.off.choose(true);
    assert_eq!(
        rig.models.fetch_all(&[A.to_string()], true, &Caller::always("c50203"), None).unwrap(),
        [library.join(A).display().to_string()]
    );
    assert_eq!(asked.lock().unwrap().len(), 1, "the cache off reads the library, and asks this disk for nothing");
}

/// Issue #502: a file another start is copying now weighs only what that copy has still to write: this start waits for it and writes none of
/// it again, whether it keeps its copies or not (issue #763).
#[test]
fn a_file_another_start_is_copying_weighs_what_that_copy_has_still_to_write() {
    let rig = Rig::new("start-flying");
    let temporary = copy_on(&rig.models, &A.replace(".gguf", ".tmp"), 30);
    rig.models.flying(&temporary, true);
    let asked = rooms_asked(&rig.models, |label| Err(format!("no room for {label}")));
    let hints = json!({ A: {"size": 100} });
    rig.models.fetch_all(&[A.to_string()], true, &Caller::always("c50204"), Some(&hints)).unwrap_err();
    rig.models.fetch_all(&[A.to_string()], false, &Caller::always("c50204"), Some(&hints)).unwrap_err();
    assert_eq!(
        *asked.lock().unwrap(),
        [(70, "a-Q4.gguf".to_string()), (70, "a-Q4.gguf".to_string())],
        "the 30 bytes the other copy wrote are on the disk already"
    );
    assert_eq!(fs::metadata(&temporary).unwrap().len(), 30, "a refused start touches no copy under way");
}

#[test]
fn the_cache_off_by_the_default_way_names_no_folder_and_a_folder_is_a_word_of_the_operator() {
    let rig = Rig::shelf("off-way");
    let can = Rig::with_view("off-way-can", || true);
    let through = &can.keeper;
    let answer = through.set_off(&json!(true), &Value::Null, &Value::Null).unwrap();
    assert_eq!((&answer["off"], &answer["library"]), (&json!(true), &Value::Null));
    assert_eq!(through.facts()["through"], true, "off, and nobody named a folder: the long way");
    assert_eq!(through.facts()["canThrough"], true);
    let library = can.folder.path.join("library");
    fs::create_dir_all(&library).unwrap();
    let answer = through.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).unwrap();
    assert_eq!(answer["library"], json!(library.to_string_lossy()));
    assert_eq!(through.facts()["through"], false, "a folder named: read from there");
    through.models.off.set(true, Some(&library));
    let _found = through.set_off(&json!(true), &json!(""), &Value::Null).unwrap();
    assert_eq!(through.facts()["through"], true, "back to the controller: the folder stays known, and is not read");
    assert_eq!(through.facts()["library"], json!(library.to_string_lossy()));
    assert_eq!(rig.keeper.facts()["canThrough"], false, "a machine that cannot says so");
}

/// The setting a controller gives back when the operator said «from the folder» and where the library lies on this machine is not known (#245).
#[test]
fn the_cache_off_from_a_folder_not_named_keeps_the_way_and_waits_for_the_mark() {
    let rig = Rig::shelf("off-way-unknown");
    let answer = rig.keeper.set_off(&json!(true), &json!(""), &json!(true)).unwrap();
    assert_eq!((&answer["off"], &answer["library"]), (&json!(true), &Value::Null), "off, and no folder is said");
    assert!(rig.keeper.facts().get("library").is_none(), "and none is known yet");
    assert_eq!(
        way_of(&rig),
        (json!(true), json!(false), Some(json!(true))),
        "the short way, though this machine has no way through the controller: it is not asked for one"
    );
    // The mark says where the library lies: the scout finds it, and reads by the way the operator chose.
    let library = library_mount(&rig, "lama-caravan/models");
    fs::create_dir_all(library.join("org/a/q4")).unwrap();
    fs::write(library.join(A), b"GGUF").unwrap();
    rig.keeper.find_library(&mut mounting(&[&library]));
    assert_eq!(rig.keeper.facts()["library"], json!(library.to_string_lossy()), "the mount that carries the mark");
    assert_eq!(way_of(&rig), (json!(true), json!(false), Some(json!(true))), "the find does not change the way");
    assert_eq!(rig.models.off.read_from_library(A, None).unwrap(), library.join(A), "a model is read from the machine's folder");
    // Negative pin: without the word, no folder named is still the long way — and the machine that cannot go that way refuses, its way unchanged.
    let refused = rig.keeper.set_off(&json!(true), &Value::Null, &Value::Null).err().unwrap();
    assert_eq!(refused.status, 409, "{refused:?}");
    assert!(refused.message.contains("install fuse3"), "{refused:?}");
    assert_eq!(way_of(&rig), (json!(true), json!(false), Some(json!(true))), "a refusal changes nothing");
}

#[test]
fn a_library_found_by_itself_does_not_change_the_way() {
    let rig = Rig::new("off-found");
    let library = rig.folder.path.join("library");
    fs::create_dir_all(library.join("org/a/q4")).unwrap();
    fs::write(library.join(A), b"GGUF").unwrap();
    rig.models.off.set(true, Some(&library));
    assert!(!rig.models.off.from_folder(), "a mount the scout found is no word of the operator's");
    let refused = rig.models.ensure(A, &Fetch::default()).unwrap_err();
    assert!(refused.message.contains("through the controller") || refused.message.contains("controllerUrl"), "{refused:?}");
    rig.models.off.choose(true);
    assert_eq!(rig.models.ensure(A, &Fetch::default()).unwrap(), library.join(A), "on the operator's word it is read from there");
}

/// A mount of the library in the rig's folder: a folder with the caravan's mark at its top.
fn library_mount(rig: &Rig, rel: &str) -> PathBuf {
    let mount = rig.folder.path.join(rel);
    fs::create_dir_all(&mount).unwrap();
    fs::write(mount.join(rules::LibraryMark::NAME), r#"{"id": "s1", "name": "Library", "role": "library"}"#).unwrap();
    mount
}

/// A finder of a machine that mounts these folders, each asked as it is.
fn mounting(folders: &[&Path]) -> cache_off::LibraryFinder {
    let table: String = folders.iter().map(|folder| format!("sierra:/library {} nfs4 rw 0 0\n", folder.display())).collect();
    cache_off::LibraryFinder::of_table(&table, cache_off::MarkSeen::of, std::time::Duration::from_secs(5))
}

/// How this machine reads its models: the switch and the way, as the report says them, and the operator's word on the folder, as the state keeps it.
fn way_of(rig: &Rig) -> (Value, Value, Option<Value>) {
    let facts = rig.keeper.facts();
    (facts["off"].clone(), facts["through"].clone(), rig.state.get("cacheOffFromFolder"))
}

#[test]
fn a_library_nobody_named_is_found_by_its_mark() {
    let rig = Rig::new("library-found");
    let library = library_mount(&rig, "lama-caravan/models");
    rig.keeper.find_library(&mut mounting(&[]));
    assert!(rig.keeper.facts().get("library").is_none(), "no mount, no library");
    rig.keeper.find_library(&mut mounting(&[&library]));
    assert_eq!(rig.keeper.facts()["library"], json!(library.to_string_lossy()));
    assert_eq!(way_of(&rig), (json!(false), json!(false), None), "found, and the cache as it was");
}

#[test]
fn a_library_that_keeps_its_mark_stays_where_it_is() {
    let rig = Rig::new("library-stays");
    let (library, other) = (library_mount(&rig, "lama-caravan/models"), library_mount(&rig, "other"));
    rig.models.off.set(true, Some(&library));
    let way = way_of(&rig);
    rig.keeper.find_library(&mut mounting(&[&library, &other]));
    assert_eq!(
        rig.keeper.facts()["library"],
        json!(library.to_string_lossy()),
        "its mark still stands: it stays, and a second mark among the mounts is never asked"
    );
    assert_eq!(way_of(&rig), way);
}

/// The library this scout knows at its old mount, under the switch `off` and the way `from_folder`, moves: the old folder goes, and a mount with the mark stands elsewhere.
fn library_moved(name: &str, off: bool, from_folder: bool) {
    let rig = Rig::new(name);
    let old = library_mount(&rig, "lama-caravan-models");
    rig.models.off.set(off, Some(&old));
    rig.models.off.choose(from_folder);
    let way = way_of(&rig);
    fs::remove_dir_all(&old).unwrap();
    let new = library_mount(&rig, "lama-caravan/models");
    rig.keeper.find_library(&mut mounting(&[&new]));
    assert_eq!(
        rig.keeper.facts()["library"],
        json!(new.to_string_lossy()),
        "{name}: the folder left is no library; the mark says where it is now"
    );
    assert_eq!(way_of(&rig), way, "{name}: the way models are read stays the operator's");
    assert_eq!(rig.state.get("cacheOff"), Some(json!(off)), "{name}");
}

#[test]
fn a_library_whose_folder_is_gone_is_found_again_by_its_mark_and_the_way_stays() {
    library_moved("library-moved-through", true, false);
    library_moved("library-moved-folder", true, true);
    library_moved("library-moved-on", false, false);
}

#[test]
fn a_library_whose_folder_is_gone_with_no_one_mark_anywhere_is_not_said() {
    let rig = Rig::new("library-lost");
    let old = library_mount(&rig, "lama-caravan-models");
    rig.models.off.set(true, Some(&old));
    let way = way_of(&rig);
    fs::remove_dir_all(&old).unwrap();
    let plain = rig.folder.path.join("plain");
    fs::create_dir_all(&plain).unwrap();
    rig.keeper.find_library(&mut mounting(&[&plain, &old]));
    let facts = rig.keeper.facts();
    assert!(facts.get("library").is_none(), "not known, and not the folder it left: {facts:?}");
    assert_eq!(way_of(&rig), way);
    let named = library_mount(&rig, "named");
    rig.models.off.set(true, Some(&named));
    fs::remove_dir_all(&named).unwrap();
    let (first, second) = (library_mount(&rig, "first"), library_mount(&rig, "second"));
    rig.keeper.find_library(&mut mounting(&[&first, &second]));
    assert!(rig.keeper.facts().get("library").is_none(), "two marks: which is the library is the operator's to say");
}

/// The SSD cache chosen in the rig's own folder.
fn work_of(rig: &Rig, name: &str) -> PathBuf {
    let work = rig.folder.path.join(name);
    let said = rig.work.set_work(&json!(work.to_string_lossy()), &Value::Null).unwrap();
    assert_eq!(said["chosen"], true);
    work
}

/// A copy on the shelf `models` of `size` bytes that takes no room, as this scout downloaded it.
fn copy_on(models: &ModelFetcher, rel: &str, size: u64) -> PathBuf {
    let path = models.cache_dir().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::File::create(&path).unwrap().set_len(size).unwrap();
    models.downloaded.add(&path);
    path
}

#[test]
fn each_shelf_keeps_what_its_cells_make_in_its_own_folder() {
    let rig = Rig::new("work-chosen");
    assert_eq!(
        rig.models.scratch("c22001"),
        rig.cache.join(".cells/c22001"),
        "the cache's cells: in the cache's folder, as always"
    );
    assert_eq!(
        rig.work_models.scratch("c22009"),
        rig.cache.join(".strata/.cells/c22009"),
        "none chosen: a folder of its own, where nothing is written, for no start that needs it begins"
    );
    assert!(!rig.work_models.folder_chosen());
    let work = work_of(&rig, "ssd");
    assert!(rig.work_models.folder_chosen());
    assert_eq!(rig.work_models.scratch("c22009"), work.join(".cells/c22009"));
    assert_eq!(rig.models.scratch("c22001"), rig.cache.join(".cells/c22001"), "the cache's cells stay where they were");
    let new = made_on(&rig.work_models, "c22009", 10);
    let copy = copy_on(&rig.work_models, B, 20);
    fs::write(work.join("operator.txt"), b"his").unwrap();
    let _library = rig.has_a_whole_library();
    let back = rig.work.set_work(&json!(""), &Value::Null).unwrap();
    assert_eq!((&back["chosen"], &back["removed"], &back["freedBytes"]), (&json!(false), &json!(2), &json!(30)));
    assert!(!new.exists() && !work.join(".cells").exists(), "the scout's own folder goes when it is empty");
    assert!(
        !copy.exists() && !work.join("org").exists() && !work.join(RECORD).exists(),
        "the copies go with the folder, and their record"
    );
    assert!(work.join("operator.txt").exists(), "what the operator keeps in the folder he named stays");
    assert!(rig.work.set_work(&json!(""), &Value::Null).is_err(), "no folder to forget");
}

#[test]
fn the_board_hears_what_each_shelf_keeps_and_each_counts_only_its_own() {
    let rig = Rig::new("work-facts");
    rig.ours(A, &[b'x'; 30]);
    made(&rig, "c22001", 100);
    assert_eq!(rig.keeper.facts()["managedBytes"], 130, "what the cache's cells made takes its disk like a copy");
    let quiet = json!({"dir": rig.cache.join(".strata").to_string_lossy(), "chosen": false, "budgetBytes": 300i64 << 30, "budgetChosen": false,
        "held": {"assemblies": 0, "cells": []}});
    assert_eq!(rig.work.work_facts(), quiet, "no folder: nothing to measure, and the limit is the owner's 300 GB");
    let work = work_of(&rig, "ssd");
    copy_on(&rig.work_models, B, 20);
    copy_on(&rig.work_models, C, 25);
    made_on(&rig.work_models, "c22009", 70);
    rig.work.forget_figures();
    let facts = rig.work.work_facts();
    assert_eq!(facts["dir"], json!(work.to_string_lossy()));
    assert_eq!((&facts["bytes"], &facts["modelsBytes"], &facts["madeBytes"]), (&json!(115), &json!(45), &json!(70)));
    assert_eq!(facts["models"], json!([{"name": C, "bytes": 25}, {"name": B, "bytes": 20}]), "biggest first");
    assert_eq!(
        facts["made"],
        json!([{"name": ".cells/c22009", "bytes": 70}]),
        "the pack a cell made on this shelf is named by its folder, not only summed into `madeBytes` (issue #252)"
    );
    assert!(facts.get("madeMore").is_none(), "one folder, and the report does not claim it cut a list it never cut");
    assert!(facts["disk"]["totalBytes"].as_u64().is_some_and(|total| total > 0), "{facts}");
    rig.keeper.forget_figures();
    assert_eq!(rig.keeper.facts()["managedBytes"], 130, "the SSD cache's files are not the cache's");
}

#[test]
fn the_ssd_cache_does_not_move_while_a_cell_keeps_files_there_or_brings_its_model() {
    let rig = Rig::new("work-busy");
    let first = work_of(&rig, "ssd");
    let writing = made_on(&rig.work_models, "c22009", 5);
    rig.cells.live.lock().unwrap().insert("c22009".to_string());
    let hdd = json!(rig.folder.path.join("hdd").to_string_lossy());
    let refused = rig.work.set_work(&hdd, &Value::Null).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("c22009"), "{}", refused.message);
    assert!(writing.exists() && rig.work_models.cache_dir() == first, "nothing moved");
    assert!(!rig.folder.path.join("hdd").exists(), "and a refused move made no folder on the disk it named");
    rig.cells.live.lock().unwrap().clear();
    rig.cells.held.lock().unwrap().push(first.join(A).display().to_string());
    let refused = rig.work.set_work(&hdd, &Value::Null).unwrap_err();
    assert!(refused.message.contains("a cell that reads its model there"), "{}", refused.message);
    rig.cells.held.lock().unwrap().clear();
    rig.cells.loading.lock().unwrap().insert("c22011".to_string());
    let refused = rig.work.set_work(&hdd, &Value::Null).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("c22011"), "{}", refused.message);
    rig.cells.loading.lock().unwrap().clear();
    rig.cells.live.lock().unwrap().insert("c22010".to_string());
    assert!(rig.work.set_work(&hdd, &Value::Null).is_ok(), "a running cell with no files here keeps running where it is");
    assert!(!writing.exists(), "the stopped cell's files went");
}

#[test]
fn the_ssd_cache_may_not_lie_in_the_cache_s_and_the_cache_may_not_hold_it() {
    let rig = Rig::new("work-nest");
    let refused = rig.work.set_work(&json!(rig.cache.join("strata").to_string_lossy()), &Value::Null).unwrap_err();
    assert!(refused.message.contains("may not lie in the cache's folder"), "{}", refused.message);
    assert!(rig.work.set_work(&json!(rig.cache.to_string_lossy()), &Value::Null).is_err(), "nor be it");
    assert!(rig.work.set_work(&json!("relative/path"), &Value::Null).is_err());
    let work = work_of(&rig, "hdd/strata");
    let refused = rig.keeper.move_to(&json!(rig.folder.path.join("hdd").to_string_lossy()), &Value::Null).unwrap_err();
    assert!(refused.message.contains("may not hold the SSD cache's folder"), "{}", refused.message);
    assert!(rig.keeper.move_to(&json!(work.to_string_lossy()), &Value::Null).is_err(), "nor be it");
    assert!(rig.keeper.move_to(&json!(rig.folder.path.join("ssd").to_string_lossy()), &Value::Null).is_ok());
}

#[test]
fn the_cache_cleared_or_turned_off_leaves_the_ssd_cache_alone() {
    let rig = Rig::new("work-apart");
    let work = work_of(&rig, "ssd");
    let (stopped, copy) = (made_on(&rig.work_models, "c1", 10), copy_on(&rig.work_models, B, 20));
    rig.ours(A, &[b'x'; 5]);
    let _library = rig.has_a_whole_library();
    let cleared = rig.keeper.clear_unheld();
    assert_eq!(cleared["freedBytes"], 5, "only the cache's copy");
    assert!(stopped.exists() && copy.exists(), "Clear is the cache's: the SSD cache's models and what its cells made stay");
    let library = rig.folder.path.join("library");
    fs::create_dir_all(&library).unwrap();
    rig.keeper.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).unwrap();
    assert!(stopped.exists() && copy.exists(), "the cache going off is the cache's too");
    assert!(work.exists());
}

#[test]
fn strata_s_limit_is_300_gb_until_the_operator_says_and_null_gives_it_back() {
    let rig = Rig::new("work-limit");
    assert_eq!((rig.work.budget.value(), rig.work.budget.chosen()), (Some(300 << 30), None));
    assert_eq!(rig.keeper.budget.value(), None, "the cache's is nobody's choice until he makes it");
    assert_eq!(rig.work.set_budget(&json!(500i64 << 30)).unwrap()["budgetBytes"], 500i64 << 30);
    assert_eq!(rig.work.budget.value(), Some(500 << 30));
    assert_eq!(rig.keeper.budget.value(), None, "each shelf keeps its own");
    assert!(rig.work.set_budget(&json!(1)).is_err(), "less than a gibibyte keeps no model");
    assert_eq!(rig.work.set_budget(&Value::Null).unwrap()["budgetBytes"], 300i64 << 30, "back to the owner's 300 GB");
    assert_eq!(rig.work.budget.chosen(), None);
    assert_eq!(rig.state.get("workBudgetBytes"), None);
}

/// Issue #164, as the live board showed it on 2026-11-23 (v2.1.59): «models 743 GB, limit 900 GB» over a 916 GB
/// disk with 240 GB free, and a POST of 4 TiB answered `ok: true` — a limit four times the disk, which limits nothing: the
/// shelf reaches the end of the disk before it reaches the limit, and the eviction the operator thinks he set up never
/// happens. The bound belongs to the disk, and only the scout stands on the disk: it says the bound, and refuses above it.
#[test]
fn a_limit_over_what_the_shelf_s_disk_can_give_it_is_refused_in_words_that_name_the_bound() {
    let rig = Rig::new("budget-bound");
    let work = work_of(&rig, "ssd");
    copy_on(&rig.work_models, B, 100 << 30);
    rig.disks.has(&work, Some(Space::of(500 << 30, 120 << 30)));
    rig.work.forget_figures();
    assert_eq!(
        rig.work.work_facts()["budgetMaxBytes"],
        json!(220i64 << 30),
        "what the shelf holds of its own counts as room — the trim of a smaller limit frees it and the disk gives the space \
         back — and what lies elsewhere on the disk does not"
    );
    let refused = rig.work.set_budget(&json!(240i64 << 30)).expect_err("a limit the disk cannot reach is refused, not kept");
    assert_eq!(refused.status, 400);
    assert!(
        refused.message.contains("236,223,201,280"),
        "{}: the words name the bound, so the operator knows what he may ask for",
        refused.message
    );
    assert!(refused.message.contains("220.0 GB"), "{}", refused.message);
    assert_eq!(rig.work.budget.chosen(), None, "a refused number is not kept, and nothing was trimmed by it");
    assert!(rig.work.set_budget(&json!(220i64 << 30)).is_ok(), "the bound itself is a limit the disk can hold");
    // The disk's size bounds the bound: free space and the shelf's files cannot add up to more than the whole disk.
    rig.disks.has(&work, Some(Space::of(130 << 30, 120 << 30)));
    rig.work.forget_figures();
    assert_eq!(rig.work.work_facts()["budgetMaxBytes"], json!(130i64 << 30), "and never more than the disk");
    // Absence, not a guess: a disk that will not say a number names no bound, and only the bound against a typo holds.
    rig.disks.has(&work, None);
    rig.work.forget_figures();
    assert_eq!(rig.work.work_facts()["budgetMaxBytes"], Value::Null, "no disk's word, no bound named");
    let typo =
        rig.work.set_budget(&json!((1i64 << 50) + 1)).expect_err("the bound against a typo holds where the disk named none");
    assert!(
        typo.message.contains("did not say what it can give"),
        "{typo}: and the refusal says the disk never spoke, since it did not"
    );
    assert_eq!(rig.work.set_budget(&json!(1i64 << 40)).unwrap()["budgetBytes"], 1i64 << 40, "a number no disk denies is kept");
    assert_eq!(rig.work.set_budget(&Value::Null).unwrap()["budgetBytes"], 300i64 << 30, "taking a limit off takes no space");
}

/// Issue #502: both shelves say which disk they lie on — the folder its file system is mounted on and the block device under
/// it — so that the controller finds the disk in the machine's list. On the GPU machine both shelves stand on `/mnt/nvme`, a RAID 0
/// `md127` of two NVMe disks, and nothing in the report said so: the place and the disks were two answers with nothing between.
#[test]
fn both_shelves_name_the_disk_they_lie_on_and_a_disk_nobody_named_is_not_named() {
    let rig = Rig::new("shelf-disk-named");
    let work = work_of(&rig, "ssd");
    let raid = |total: u64, free: u64| Space {
        mount: Some("/mnt/nvme".to_string()),
        device: Some("md127".to_string()),
        ..Space::of(total, free)
    };
    rig.disks.has(&work, Some(raid(916 << 30, 205 << 30)));
    rig.disks.has(&rig.cache, Some(raid(916 << 30, 205 << 30)));
    rig.work.forget_figures();
    rig.keeper.forget_figures();
    let named = json!({"totalBytes": 916u64 << 30, "freeBytes": 205u64 << 30, "mount": "/mnt/nvme", "device": "md127"});
    assert_eq!(rig.work.work_facts()["disk"], named, "the SSD cache's disk, by its mount and its device");
    assert_eq!(rig.keeper.facts()["disk"], named, "the model cache's, by the same words");
    // Negative: a disk that says its figures and not which disk it is — a network share, a system with no `/sys` — names
    // neither key, as a scout before #502 named none; no empty name and no `null` drawn as a disk.
    rig.disks.has(&work, Some(Space::of(916 << 30, 205 << 30)));
    rig.work.forget_figures();
    let figures_only = rig.work.work_facts()["disk"].clone();
    assert_eq!(figures_only, json!({"totalBytes": 916u64 << 30, "freeBytes": 205u64 << 30}), "{figures_only}");
}

/// The same rule, read by the other shelf (issue #164): one rule, both places that set a budget, so that the page never
/// meets a limit the scout accepted for one shelf and refuses for the other.
#[test]
fn the_model_cache_s_budget_has_the_same_bound_as_the_ssd_cache_s() {
    let rig = Rig::new("cache-bound");
    rig.ours_of(A, 60 << 30);
    rig.put(FOREIGN, &[b'x'; 7]);
    rig.disks.has(&rig.cache, Some(Space::of(200 << 30, 50 << 30)));
    rig.keeper.forget_figures();
    let facts = rig.keeper.facts();
    assert_eq!(
        facts["budgetMaxBytes"],
        json!(110i64 << 30),
        "the shelf's own files plus the disk's free space; FOREIGN, which this scout will not delete, is not room"
    );
    let refused = rig.keeper.set_budget(&json!(120i64 << 30)).expect_err("the cache is under the same rule");
    assert_eq!(refused.status, 400);
    assert_eq!(rig.keeper.budget.value(), None, "and a cache nobody chose a limit for stays unchosen after a refusal");
    assert_eq!(rig.keeper.set_budget(&json!(110i64 << 30)).unwrap()["budgetBytes"], 110i64 << 30);
}

#[test]
fn completed_starts_leave_older_copies_and_engine_files_alone() {
    let rig = Rig::new("work-keeps");
    work_of(&rig, "ssd");
    rig.work.set_budget(&json!(2i64 << 30)).unwrap();
    let gib = 1u64 << 30;
    // A start names its files before they come, as a start does (Cells::asks), and the trim at its end sees them.
    rig.work.uses.begin("c22009", &[A.to_string()]);
    let (a, made_a) = (copy_on(&rig.work_models, A, gib), made_on(&rig.work_models, "c22009", 3));
    rig.work.commit("c22009");
    rig.work.uses.begin("c22010", &[B.to_string()]);
    let b = copy_on(&rig.work_models, B, gib / 2);
    rig.work.commit("c22010");
    assert!(a.exists() && b.exists() && made_a.exists(), "1.5 GiB in a 2 GiB shelf: both stay after their cells stopped");
    rig.work.uses.begin("c22011", &[C.to_string()]);
    let c = copy_on(&rig.work_models, C, gib);
    rig.work.commit("c22011");
    assert!(a.exists() && made_a.exists(), "the legacy limit has no effect");
    assert!(b.exists() && c.exists());
    assert_eq!(rig.models.downloaded.paths(), Vec::<PathBuf>::new(), "the cache's record never heard of them");
}

#[test]
fn each_shelf_keeps_its_own_log_and_a_strata_start_takes_no_place_from_the_cache_s_last_model() {
    let rig = Rig::new("work-log");
    work_of(&rig, "ssd");
    rig.keeper.uses.begin("c22001", &[A.to_string()]);
    let a = rig.ours(A, &[b'a'; 10]);
    rig.keeper.commit("c22001");
    rig.work.uses.begin("c22009", &[B.to_string()]);
    let b = copy_on(&rig.work_models, B, 20);
    rig.work.commit("c22009");
    rig.keeper.trim();
    assert!(a.exists(), "the cache keeps its last model: a start on the SSD cache is not one of its starts");
    assert!(b.exists());
    assert_eq!(rig.keeper.uses.newest(1)[0]["files"], json!([A]), "each shelf hears of its own starts only");
    assert_eq!(rig.work.uses.newest(1)[0]["files"], json!([B]));
}

#[test]
fn the_ssd_cache_copies_its_model_with_the_cache_off_and_never_reads_it_where_the_controller_has_it() {
    let rig = Rig::new("work-copies");
    let library = rig.folder.path.join("library");
    fs::create_dir_all(library.join("org/a/q4")).unwrap();
    fs::write(library.join(A), b"GGUF").unwrap();
    rig.models.off.set(true, Some(&library));
    rig.models.off.choose(true);
    let work = work_of(&rig, "ssd");
    let controller = controller_of(&[(A, b"GGUF")]);
    let rig = rig.with_controller(&controller);
    let hint = Some(json!({"path": library.join(A).to_string_lossy(), "size": 4}));
    assert_eq!(
        rig.models.ensure(A, &Fetch { hint: hint.clone(), ..fetch() }).unwrap(),
        library.join(A),
        "the cache is off: read there"
    );
    let copy = rig.work_models.ensure(A, &Fetch { hint, ..fetch() }).unwrap();
    assert_eq!(copy, work.join(A), "the SSD cache brings it to its fast disk");
    assert_eq!(fs::read(&copy).unwrap(), b"GGUF");
    assert!(rig.work_models.downloaded.has(&copy) && !rig.models.downloaded.has(&copy));
}

/// Waits for the move under way to end, as the board would.
fn moved(rig: &Rig) {
    for _ in 0..1000 {
        if !rig.models.relocation.is_moving() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the move did not end");
}

#[test]
fn a_cache_that_moves_takes_the_scout_s_files_and_leaves_the_others() {
    let rig = Rig::new("move-carry");
    rig.ours(A, &[b'a'; 30]);
    rig.put(FOREIGN, b"theirs");
    made(&rig, "c22001", 5);
    let hdd = rig.folder.path.join("hdd/models");
    let said = rig.keeper.move_to(&json!(hdd.to_string_lossy()), &json!("move")).unwrap();
    assert_eq!(said["moving"], true);
    moved(&rig);
    assert_eq!(rig.models.cache_dir(), hdd);
    assert_eq!(fs::read(hdd.join(A)).unwrap(), vec![b'a'; 30]);
    assert!(hdd.join(".cells/c22001/pack.bin").exists(), "what a stopped cell made goes with the cache it lies in");
    assert!(rig.models.downloaded.has(&hdd.join(A)), "the record went too, and names the file where it is now");
    assert!(!rig.cache.join(A).exists() && !rig.cache.join(RECORD).exists() && !rig.cache.join(".cells").exists());
    assert!(rig.cache.join(FOREIGN).exists(), "a file this scout did not download stays where it was");
    assert_eq!(rig.keeper.facts().get("moving"), None);
}

#[test]
fn a_cache_removed_goes_back_to_its_own_folder_and_its_files_go() {
    let rig = Rig::new("move-back");
    let hdd = rig.folder.path.join("hdd");
    rig.keeper.move_to(&json!(hdd.to_string_lossy()), &json!("delete")).unwrap();
    let file = hdd.join(A);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, [b'a'; 10]).unwrap();
    rig.models.downloaded.add(&file);
    let _library = rig.has_a_whole_library();
    let back = rig.keeper.move_to(&json!(""), &json!("delete")).unwrap();
    assert_eq!(back["freedBytes"], 10);
    assert_eq!(rig.models.cache_dir(), rig.cache, "the folder the config names, as before anything was chosen");
    assert!(!hdd.join(A).exists());
    assert_eq!(rig.keeper.facts()["dirChosen"], false);
}

#[test]
fn a_move_onto_a_file_of_the_same_name_or_by_a_word_it_does_not_know_is_refused_before_anything_is_written() {
    let rig = Rig::new("move-taken");
    rig.ours(A, &[b'a'; 10]);
    let hdd = rig.folder.path.join("hdd");
    fs::create_dir_all(hdd.join("org/a/q4")).unwrap();
    fs::write(hdd.join(A), b"the operator's").unwrap();
    let refused = rig.keeper.move_to(&json!(hdd.to_string_lossy()), &json!("move")).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("already holds"), "{}", refused.message);
    assert_eq!(fs::read(hdd.join(A)).unwrap(), b"the operator's");
    assert_eq!(rig.models.cache_dir(), rig.cache);
    assert!(!rig.models.relocation.is_moving());
    let unknown = rig.keeper.move_to(&json!(hdd.to_string_lossy()), &json!("moov")).unwrap_err();
    assert!(unknown.message.contains("how must be"), "{}", unknown.message);
}

#[test]
fn a_move_the_new_folder_s_disk_cannot_take_is_refused_before_anything_is_written() {
    let rig = Rig::new("move-no-room");
    let copy = rig.ours_of(A, 1 << 29);
    let hdd = rig.folder.path.join("hdd");
    // 0.5 GB fits in 2 GB, the 2 GB the machine keeps beside it does not; the cache's own disk has as much as ever: the move asks the disk it goes to.
    rig.disks.has_free(&hdd, 2 << 30);
    let answer = rig.keeper.move_to(&json!(hdd.to_string_lossy()), &json!("move"));
    assert_eq!(
        answer.map_err(|refused| (refused.status, refused.message)),
        Err((409, format!("{} has 2.0 GB free, and the move needs 0.5 GB with 20.0 GB to spare", hdd.display()))),
        "the disk it goes to refuses it, in its words"
    );
    assert!(copy.exists() && !hdd.join(A).exists(), "nothing was written");
    assert_eq!(rig.models.cache_dir(), rig.cache, "the setting stays");
    assert!(!rig.models.relocation.is_moving());
}

#[test]
fn a_move_that_fails_on_the_way_takes_its_copies_back_and_says_why() {
    let rig = Rig::new("move-fails");
    let (from, to) = (rig.folder.path.join("from"), rig.folder.path.join("to"));
    fs::create_dir_all(from.join("x")).unwrap();
    fs::write(from.join("x/one.bin"), b"1").unwrap();
    let files =
        relocate::FileMove { from: from.clone(), to: to.clone(), names: vec!["x/one.bin".to_string(), "x/two.bin".to_string()] };
    let switched = Arc::new(Mutex::new(false));
    let flag = Arc::clone(&switched);
    let switch = Box::new(move || {
        *flag.lock().unwrap() = true;
        Ok(())
    });
    rig.models.start_move(files, switch).unwrap();
    moved(&rig);
    assert!(!*switched.lock().unwrap(), "the setting stays");
    assert!(from.join("x/one.bin").exists(), "the old file stays");
    assert!(!to.join("x").exists(), "the copies went, and the folder they made");
    let error = rig.keeper.facts()["moveError"].as_str().unwrap().to_string();
    assert!(error.contains("x/two.bin"), "{error}");
}

#[test]
fn the_folder_for_strata_s_files_moves_with_its_models_and_what_its_cells_made() {
    let rig = Rig::new("work-carry");
    let first = work_of(&rig, "hdd1");
    made_on(&rig.work_models, "c22009", 50);
    copy_on(&rig.work_models, A, 30);
    let second = rig.folder.path.join("hdd2");
    let said = rig.work.set_work(&json!(second.to_string_lossy()), &json!("move")).unwrap();
    assert_eq!(
        (&said["moving"], &said["totalBytes"]),
        (&json!(true), &json!(80 + fs::metadata(first.join(RECORD)).unwrap().len()))
    );
    moved(&rig);
    assert_eq!(fs::read(second.join(".cells/c22009/pack.bin")).unwrap().len(), 50);
    assert_eq!(fs::metadata(second.join(A)).unwrap().len(), 30, "the copy went with it");
    assert!(rig.work_models.downloaded.has(&second.join(A)), "and its record, naming it where it is now");
    assert!(!first.join(".cells").exists() && !first.join(A).exists(), "the old folder keeps nothing of the scout's");
    assert!(first.exists(), "the folder the operator named stays");
    assert_eq!(rig.work_models.cache_dir(), second);
    assert_eq!(rig.keeper.facts().get("moving"), None);
}

#[path = "shared/tests.rs"]
mod shared_tests;

#[path = "wanted/tests.rs"]
mod wanted_tests;

#[path = "pair/tests.rs"]
mod pair_tests;

#[path = "search/tests.rs"]
mod search_tests;

#[test]
fn a_work_shelf_keeps_completed_parts_of_a_first_start_across_a_scout_restart() {
    let rig = Rig::new("work-staged-restart");
    work_of(&rig, "ssd");
    rig.work.set_budget(&json!(2i64 << 30)).unwrap();
    rig.work.uses.begin("worked", &[A.to_string()]);
    let old = copy_on(&rig.work_models, A, 1 << 29);
    rig.work.commit("worked");
    rig.work.uses.begin("first-start-interrupted", &[S1.to_string()]);
    let first_part = copy_on(&rig.work_models, S1, 1 << 29);
    let partial = copy_on(&rig.work_models, &S2.replace(".gguf", ".tmp"), 100);
    let restarted = CacheKeeper::new(
        &rig.state,
        Arc::clone(&rig.work_models),
        Arc::<Cells>::clone(&rig.cells),
        Arc::clone(&rig.work_models.splits),
        Arc::<HandClock>::clone(&rig.clock),
    );
    restarted.trim();
    assert!(first_part.exists(), "a completed shard must survive before the model ever ran");
    assert!(old.exists(), "room under the budget keeps older working models too");
    assert!(partial.exists(), "a restart removes nothing");
    assert_eq!(restarted.uses.entries()[0]["ok"], false, "preserving bytes must not claim a successful run");
    // The old preference survives a restart without evicting a staged copy.
    rig.work.uses.begin("newest", &[B.to_string()]);
    let newest = copy_on(&rig.work_models, B, 2 << 30);
    restarted.trim();
    assert!(newest.exists());
    assert!(first_part.exists() && old.exists(), "legacy budgets do not trigger eviction");
}

#[test]
fn file_facts_follow_successful_starts_per_path_and_shelf() {
    let rig = Rig::new("disk-file-facts");
    let extra = "org/s/q4/tokenizer.json";
    for (name, size) in [(S1, 7), (S2, 8), (extra, 0)] {
        copy_on(&rig.models, name, size);
    }
    let work = copy_on(&rig.work_models, S1, 19);
    rig.cells.requested.lock().unwrap().push(S1.into());
    rig.cells.held.lock().unwrap().push(work.display().to_string());
    rig.ran("first", &[A, S1]);
    rig.clock.pass(12);
    rig.ran("second", &[B, S1]);
    rig.clock.pass(6);
    rig.begin("failed", &[B, S1]);
    rig.begin("never", &[extra]);
    let facts = rig.keeper.facts();
    let group = &facts["inventory"][0];
    assert_eq!(group["bytes"], 15);
    assert_eq!(group["inUse"], true, "a relative request still protects both shelves");
    assert_eq!(
        group["fileFacts"],
        json!([
            {"file":S1,"bytes":7,"inUse":false,"lastRun":1012},
            {"file":S2,"bytes":8,"inUse":false,"lastRun":1012},
            {"file":extra,"bytes":0,"inUse":false,"lastRun":null}
        ])
    );
    assert_eq!(
        rig.work.work_inventory()[0]["fileFacts"],
        json!([
            {"file":S1,"bytes":19,"inUse":true,"lastRun":null}
        ])
    );
}

#[test]
fn file_facts_read_old_success_only_and_only_for_the_named_files() {
    let rig = Rig::new("disk-file-facts-old");
    let other = "org/a/q4/other.gguf";
    let a = copy_on(&rig.models, A, 3);
    copy_on(&rig.models, other, 5);
    rig.cells.held.lock().unwrap().push(a.display().to_string());
    rig.state.change(|doc| {
        doc.insert(
            "modelUse".into(),
            json!([
                {"files":[other],"ok":false,"at":71}, {"files":[A],"ok":true,"at":53},
                {"files":[other],"ok":true,"at":70,"lastRun":null}, {"files":[A],"ok":true,"at":4}
            ]),
        )
    });
    let row = &rig.keeper.work_inventory()[0];
    assert_eq!(row["inUse"], true);
    assert_eq!(
        row["fileFacts"],
        json!([
            {"file":A,"bytes":3,"inUse":true,"lastRun":53},
            {"file":other,"bytes":5,"inUse":false,"lastRun":null}
        ])
    );
}

#[test]
fn work_inventory_groups_split_quants_and_keeps_incomplete_progress_after_stop() {
    let rig = Rig::new("work-inventory");
    copy_on(&rig.work_models, S1, 7);
    let partial = copy_on(&rig.work_models, &S2.replace(".gguf", ".tmp"), 3);
    rig.work_models.download_sizes.remember(&rig.work_models.cache_dir(), &partial, 6);
    let rows = rig.work.work_inventory();
    assert_eq!(rows[0]["progressParts"], 1.5);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "org/s/q4");
    assert_eq!(rows[0]["bytes"], 10);
    assert_eq!(rows[0]["completeFiles"], 1);
    assert_eq!(rows[0]["totalFiles"], 2);
    assert_eq!(rows[0]["complete"], false);
    assert_eq!(rows[0]["loading"], false, "a stopped partial remains visible");
    fs::remove_file(&partial).unwrap();
    rig.work_models.downloaded.forget(&partial);
    copy_on(&rig.work_models, S2, 8);
    assert_eq!(rig.work.work_inventory()[0]["complete"], true);
}

#[test]
fn deleting_a_cached_quant_requires_the_exact_confirmed_snapshot_and_no_live_reader() {
    let rig = Rig::new("work-inventory-delete");
    let a = copy_on(&rig.work_models, A, 10);
    let b = copy_on(&rig.work_models, B, 20);
    let foreign = a.parent().unwrap().join("personal.txt");
    fs::write(&foreign, b"keep").unwrap();
    let row = rig.work.work_inventory().into_iter().find(|row| row["name"] == "org/a/q4").unwrap();
    let mut asked = json!({"name": row["name"], "expectBytes": 9, "expectFiles": row["files"]});
    assert!(rig.work.delete_work_quant(&asked).is_err());
    asked["expectBytes"] = json!(10);
    rig.cells.held.lock().unwrap().push(a.display().to_string());
    assert!(rig.work.delete_work_quant(&asked).is_err());
    rig.cells.held.lock().unwrap().clear();
    assert!(rig.work.delete_work_quant(&json!({"name": "../../outside", "expectBytes": 0, "expectFiles": []})).is_err());
    assert_eq!(rig.work.delete_work_quant(&asked).unwrap()["freedBytes"], 10);
    assert!(!a.exists());
    assert!(b.exists() && foreign.exists(), "other quants and foreign files survive");
}

/// Issue #261: a free quant goes while another cell brings a DIFFERENT model. The guard is per quant, so a start that never asked for this
/// quant's files does not refuse it. Red on the blanket refusal that named every loading cell on the machine.
#[test]
fn a_free_quant_go_while_another_cell_brings_a_different_model() {
    let rig = Rig::new("work-delete-other-loading");
    let a = copy_on(&rig.work_models, A, 10);
    // Another cell is bringing model B, not A: its start asked for B, and it is live and loading.
    rig.work.uses.begin("c-other", &[B.to_string()]);
    rig.cells.live.lock().unwrap().insert("c-other".to_string());
    rig.cells.loading.lock().unwrap().insert("c-other".to_string());
    let row = rig.work.work_inventory().into_iter().find(|row| row["name"] == "org/a/q4").unwrap();
    assert_eq!(row["inUse"], false, "the other cell brings B, not this quant");
    assert_eq!(row["loading"], false);
    let asked = json!({"name": row["name"], "expectBytes": row["bytes"], "expectFiles": row["files"]});
    assert_eq!(
        rig.work.delete_work_quant(&asked).unwrap()["freedBytes"],
        10,
        "a free quant is deletable while another model downloads"
    );
    assert!(!a.exists());
}

/// The other side of issue #261: a quant a cell is itself bringing stays, and the refusal names that cell — not a blanket over the machine.
#[test]
fn a_quant_a_cell_is_bringing_stays_and_the_refusal_names_that_cell() {
    let rig = Rig::new("work-delete-own-loading");
    let a = copy_on(&rig.work_models, A, 10);
    rig.work.uses.begin("c-a", &[A.to_string()]);
    rig.cells.live.lock().unwrap().insert("c-a".to_string());
    rig.cells.loading.lock().unwrap().insert("c-a".to_string());
    let row = rig.work.work_inventory().into_iter().find(|row| row["name"] == "org/a/q4").unwrap();
    assert_eq!(row["inUse"], true, "the cell bringing this quant holds it");
    let asked = json!({"name": row["name"], "expectBytes": row["bytes"], "expectFiles": row["files"]});
    let err = rig.work.delete_work_quant(&asked).unwrap_err();
    assert!(err.to_string().contains("c-a"), "the refusal names the cell that brings this quant: {err}");
    assert!(a.exists(), "the quant a cell is bringing is not deleted");
}

/// A path the library renamed (issue #216): the quant folder of A, `org/a/q4`, is `org/a/q4-dyn` now.
const RENAMED_FROM: &str = "org/a/q4";
const RENAMED_TO: &str = "org/a/q4-dyn";
const A_RENAMED: &str = "org/a/q4-dyn/a-Q4.gguf";

/// The issue's second negative self-check: after the library renamed the path a start asks for its copy by the new path and finds it,
/// copying nothing. A copy left under the old path, or looked for by it, goes red here.
#[test]
fn a_path_the_library_renamed_takes_its_copy_with_it_and_a_start_finds_it_by_the_new_name() {
    let rig = Rig::new("rename-copy");
    let old = copy_on(&rig.work_models, A, 10);
    rig.work.uses.begin("c1", &[A.to_string()]);
    rig.work.uses.commit("c1");
    let said = rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap();
    assert_eq!(said, json!({"shelf": "work", "renamed": [{"from": A, "to": A_RENAMED}]}));
    let new = rig.work_models.cache_dir().join(A_RENAMED);
    assert!(new.is_file() && !old.exists(), "the copy lies at the new path, and only there");
    assert_eq!(
        rig.work_models.downloaded.names().into_iter().collect::<Vec<_>>(),
        [A_RENAMED],
        "still this scout's, by its new name"
    );
    assert_eq!(rig.work.uses.entries()[0]["files"], json!([A_RENAMED]), "its place in what the shelf keeps goes with it");
    // No controller is named: a start that had to copy would be refused. It finds the copy by the new path.
    assert_eq!(rig.work_models.ensure(A_RENAMED, &fetch()).unwrap(), new);
    assert!(rig.work_models.ensure(A, &fetch()).is_err(), "and nothing answers for the old path any more");
}

#[test]
fn only_what_this_scout_downloaded_follows_and_the_trim_keeps_the_renamed_copy_in_its_model_s_place() {
    let rig = Rig::new("rename-ours");
    rig.ours(A, &[b'x'; 10]);
    rig.ours(B, &[b'x'; 20]);
    let foreign = rig.put("org/a/q4/personal.txt", b"keep");
    rig.ran("c2", &[B]);
    rig.ran("c1", &[A]);
    let said = rig.keeper.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap();
    assert_eq!(said, json!({"shelf": "cache", "renamed": [{"from": A, "to": A_RENAMED}]}));
    assert!(foreign.exists(), "a file this scout did not download stays where it is");
    assert_eq!(rig.keeper.trim()["removed"], json!(0), "the rename triggers no trim");
    assert!(rig.cache.join(A_RENAMED).exists() && rig.cache.join(B).exists(), "the renamed copy keeps the place of its model");
}

#[test]
fn a_copy_a_running_cell_reads_or_a_name_taken_or_a_start_under_way_keeps_its_path() {
    let rig = Rig::new("rename-refused");
    let copy = copy_on(&rig.work_models, A, 10);
    rig.cells.held.lock().unwrap().push(copy.display().to_string());
    let refused = rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("a running cell reads org/a/q4/a-Q4.gguf"), "{refused:?}");
    rig.cells.held.lock().unwrap().clear();
    let taken = copy_on(&rig.work_models, A_RENAMED, 3);
    assert_eq!(
        rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap_err().status,
        409,
        "a copy there already is not written over"
    );
    fs::remove_file(&taken).unwrap();
    fs::hard_link(&copy, &taken).unwrap();
    assert_eq!(
        rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap_err().status,
        409,
        "nor is a second name of the copy itself"
    );
    fs::remove_file(&taken).unwrap();
    rig.work_models.downloaded.forget(&taken);
    rig.cells.loading.lock().unwrap().insert("c9".to_string());
    assert_eq!(rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap_err().status, 409, "not while a start brings its model");
    rig.cells.loading.lock().unwrap().clear();
    assert!(copy.exists(), "nothing moved while it was refused");
    assert_eq!(rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap()["renamed"], json!([{"from": A, "to": A_RENAMED}]));
}

/// The library spelled a path anew, and this disk takes the two spellings for one name (issue #763). The name is not taken: the copy itself lies there.
/// Refused, the copy kept a name no assembly uses any more, and was the first to go.
#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "only the disk of a Mac takes names in other letters for one")]
fn a_copy_follows_a_name_that_differs_in_its_letters_alone() {
    let (one_sign, two_signs) = ("org/\u{439}/q4/x.gguf", "org/\u{438}\u{306}/q4/x.gguf");
    for (what, from, to, copy, renamed) in [
        ("the file", A, "org/a/q4/A-q4.gguf", A, "org/a/q4/A-q4.gguf"),
        ("its folder", "org/a/q4", "org/a/Q4", A, "org/a/Q4/a-Q4.gguf"),
        ("a folder over that", "org/a", "Org/a", A, "Org/a/q4/a-Q4.gguf"),
        ("a letter of one sign written with two", one_sign, two_signs, one_sign, two_signs),
    ] {
        let rig = Rig::new("rename-letters");
        rig.ours(copy, b"copy");
        let said = rig.keeper.rename_copies(from, to).unwrap();
        assert_eq!(said, json!({"shelf": "cache", "renamed": [{"from": copy, "to": renamed}]}), "{what}");
        assert_eq!((rig.left(), rig.written_down()), (vec![renamed.to_string()], vec![renamed.to_string()]), "{what}");
    }
}

#[test]
fn the_log_and_the_measured_lengths_name_a_renamed_model_once_and_by_its_new_path() {
    let rig = Rig::new("rename-log");
    rig.ran("c2", &[A_RENAMED]);
    rig.ran("c1", &[A, C_MM]);
    rig.keeper.uses.follow(RENAMED_FROM, RENAMED_TO);
    let files: Vec<Value> = rig.keeper.uses.entries().iter().map(|entry| entry["files"].clone()).collect();
    assert_eq!(files, [json!([A_RENAMED, C_MM])], "the newer start's entry stays, each file as the library names it now");
    let shelf = rig.work_models.cache_dir();
    rig.work_models.download_sizes.remember(&shelf, &shelf.join("org/a/q4/a-Q4.tmp"), 99);
    rig.work_models.download_sizes.remember(&shelf, &shelf.join("org/a/q4-old/x.tmp"), 7);
    copy_on(&rig.work_models, A, 10);
    rig.work.rename_copies(RENAMED_FROM, RENAMED_TO).unwrap();
    assert_eq!(rig.state.get("workDownloadSizes"), Some(json!({"org/a/q4-old/x.tmp": 7, "org/a/q4-dyn/a-Q4.tmp": 99})));
}

#[test]
fn a_machine_answers_a_rename_shelf_by_shelf_and_refuses_what_is_no_path_inside_the_library() {
    let rig = Rig::new("rename-shelves");
    copy_on(&rig.work_models, A, 10);
    let asked = |from: &str, to: &str| json!({"from": from, "to": to}).as_object().unwrap().clone();
    let shelves = [rig.keeper.as_ref(), rig.work.as_ref()];
    assert_eq!(
        CacheKeeper::rename_on(&shelves, &asked(RENAMED_FROM, RENAMED_TO)).unwrap(),
        json!({"ok": true, "shelves": [{"shelf": "cache", "renamed": []}, {"shelf": "work", "renamed": [{"from": A, "to": A_RENAMED}]}]})
    );
    rig.cells.held.lock().unwrap().push(rig.work_models.cache_dir().join(A_RENAMED).display().to_string());
    let said = CacheKeeper::rename_on(&shelves, &asked(RENAMED_TO, RENAMED_FROM)).unwrap();
    assert_eq!((&said["ok"], &said["shelves"][0]), (&json!(false), &json!({"shelf": "cache", "renamed": []})), "{said}");
    assert!(said["shelves"][1]["error"].as_str().unwrap().contains("a running cell reads"), "{said}");
    for (from, to) in [
        ("", RENAMED_TO),
        (RENAMED_FROM, "../x"),
        (RENAMED_FROM, "org/a/q4/inner"),
        (RENAMED_FROM, RENAMED_FROM),
        (".caravan-downloads.json", "x"),
    ] {
        let refused = CacheKeeper::rename_on(&shelves, &asked(from, to)).unwrap_err();
        assert_eq!(refused.status, 400, "{from} → {to}");
    }
}

#[test]
fn the_shelf_names_the_packs_its_cells_made_and_says_when_the_report_is_short() {
    // Issue #252: the shelf said one sum for everything its cells made, so an operator looking for what eats the disk of a shelf he can see had
    // a number and no name. The biggest folders travel, and the report says when it left the rest behind.
    let rig = Rig::new("work-made");
    let work = work_of(&rig, "made");
    for cell in 0..10 {
        made_on(&rig.work_models, &format!("c2200{cell}"), 100 - 10 * cell);
    }
    fs::write(work.join(".cells/not-a-cell"), b"his").unwrap();
    rig.work.forget_figures();
    let facts = rig.work.work_facts();
    let names: Vec<&str> = facts["made"].as_array().unwrap().iter().map(|row| row["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            ".cells/c22000",
            ".cells/c22001",
            ".cells/c22002",
            ".cells/c22003",
            ".cells/c22004",
            ".cells/c22005",
            ".cells/c22006",
            ".cells/c22007"
        ],
        "biggest first, eight of them, named by their folder inside the shelf: the folder no cell left is named too, because what weighs on          the disk is named whatever made it"
    );
    assert_eq!(facts["made"][0]["bytes"], 100, "a folder answers by what lies in it");
    assert_eq!(
        facts["madeMore"], true,
        "two folders stayed behind, and the report says so rather than reading as the whole shelf"
    );
    assert_eq!(
        facts["madeBytes"],
        550 + 3,
        "the sum the shelf has always said is the whole of it: the eight the report carries (520), the two it left behind (20 and 10), and \
         the folder no cell made (3)"
    );
}

#[test]
fn a_start_says_the_whole_volume_it_brings_not_the_file_it_is_on() {
    // issue #262: the bar counts every part, the projector and the draft together, and never falls back when the copy moves to the next file.
    let controller = controller_of(&[(S1, b"aaaa"), (S2, b"bbbb"), (C_MM, b"mm")]);
    let seen: Arc<Mutex<Vec<Map<String, Value>>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    let rig = Rig::with_progress("whole-copy", || false, Arc::new(move |_, fields| sink.lock().unwrap().push(fields)))
        .with_controller(&controller);
    let hints = json!({ S1: {"size": 4}, S2: {"size": 4}, C_MM: {"size": 2} });
    rig.models.download_all(S1, C_MM, "", true, &Caller::always("c1"), Some(&hints)).unwrap();
    let rows = seen.lock().unwrap().clone();
    assert!(!rows.is_empty(), "a copy says its progress");
    for row in &rows {
        assert_eq!(row.get("totalBytes"), Some(&json!(10)), "the whole is the whole of every file, not one file's: {row:?}");
    }
    let done: Vec<u64> = rows.iter().filter_map(|row| row.get("downloadedBytes").and_then(Value::as_u64)).collect();
    assert!(done.windows(2).all(|pair| pair[1] >= pair[0]), "the bar never falls back at a file's turn: {done:?}");
    assert_eq!(done.last(), Some(&10), "the copy ends at the whole");
    let second =
        rows.iter().find(|row| row.get("downloadingFile").and_then(Value::as_str).is_some_and(|file| file.contains("s-00002")));
    assert!(
        second.is_some_and(|row| row.get("downloadedBytes").and_then(Value::as_u64).is_some_and(|bytes| bytes >= 4)),
        "the second part starts from the first part's bytes, not from zero: {rows:?}"
    );
}

/// The reader of engine data folders over this rig's state and clock.
fn engine_data(rig: &Rig) -> EngineData {
    let clock: Arc<dyn os::clock::Clock> = rig.clock.clone();
    EngineData::new(&rig.state, clock)
}

#[test]
fn engine_data_folders_are_weighed_and_never_touched() {
    // issue #258: the engine's own data outside the library — the operator names the folders, the scout weighs them, nothing is made, moved or deleted.
    let rig = Rig::new("engine-data");
    let data = engine_data(&rig);
    assert_eq!(data.facts(), json!({"dirs": []}), "nothing named: an empty list, no made-up weight");
    let mtp = rig.folder.path.join("Strata-data/mtp");
    fs::create_dir_all(mtp.join("rt")).unwrap();
    fs::write(mtp.join("mtp-q2_0.gguf"), [b'x'; 848]).unwrap();
    fs::write(mtp.join("rt/layer.bin"), [b'y'; 786]).unwrap();
    let packs = rig.folder.path.join("Strata-data/packs");
    fs::create_dir_all(&packs).unwrap();
    fs::write(packs.join("dense.bin"), [b'z'; 1500]).unwrap();
    let said = data.set(&json!([mtp.to_string_lossy(), packs.to_string_lossy()]), &rig.cache, None).unwrap();
    assert_eq!(said["dirs"], json!([mtp.to_string_lossy(), packs.to_string_lossy()]), "the order the operator named them");
    let facts = data.facts();
    assert_eq!(facts["dirs"][0], json!({"dir": mtp.to_string_lossy(), "exists": true, "bytes": 1634, "files": 2}));
    assert_eq!(facts["dirs"][1], json!({"dir": packs.to_string_lossy(), "exists": true, "bytes": 1500, "files": 1}));
    assert_eq!((&facts["bytes"], &facts["files"]), (&json!(3134), &json!(3)), "the total over the folders that stand");
    assert_eq!(fs::read(mtp.join("mtp-q2_0.gguf")).unwrap().len(), 848, "the engine's file is as it was: the scout only looked");
    let gone = rig.folder.path.join("Strata-data/gone");
    data.set(&json!([mtp.to_string_lossy(), gone.to_string_lossy()]), &rig.cache, None).unwrap();
    let facts = data.facts();
    assert_eq!(
        facts["dirs"][1],
        json!({"dir": gone.to_string_lossy(), "exists": false}),
        "a folder that is gone is named as gone, not weighed as zero"
    );
    assert_eq!((&facts["bytes"], &facts["files"]), (&json!(1634), &json!(2)), "the total counts only what stands");
    let back = data.set(&json!([]), &rig.cache, None).unwrap();
    assert_eq!(back["dirs"], json!([]));
    assert_eq!(data.facts(), json!({"dirs": []}), "an empty list forgets the folders");
    assert!(rig.state.get("engineDataDirs").is_none(), "the setting goes from state.json with the last folder");
}

#[test]
fn engine_data_refuses_folders_the_caravan_already_counts() {
    let rig = Rig::new("engine-data-guards");
    let data = engine_data(&rig);
    let work = work_of(&rig, "ssd");
    let outside = rig.folder.path.join("engine-own");
    assert!(data.set(&json!("one path"), &rig.cache, Some(&work)).is_err(), "a list, not one path");
    assert!(data.set(&json!([42]), &rig.cache, Some(&work)).is_err(), "paths, not numbers");
    assert!(data.set(&json!(["relative/folder"]), &rig.cache, Some(&work)).is_err(), "an absolute path");
    assert!(
        data.set(&json!([rig.cache.join("inner").to_string_lossy()]), &rig.cache, Some(&work)).is_err(),
        "inside the cache: counted twice"
    );
    assert!(
        data.set(&json!([rig.folder.path.to_string_lossy()]), &rig.cache, Some(&work)).is_err(),
        "holding the cache: counted twice"
    );
    assert!(
        data.set(&json!([work.join("inner").to_string_lossy()]), &rig.cache, Some(&work)).is_err(),
        "inside the SSD cache: counted twice"
    );
    assert!(
        data.set(&json!([rig.folder.path.to_string_lossy()]), &rig.cache, Some(&work)).is_err(),
        "holding the SSD cache: counted twice"
    );
    assert!(
        data.set(&json!([outside.to_string_lossy()]), &rig.cache, Some(&work)).is_ok(),
        "a folder of the engine's own is named"
    );
    assert!(
        data.set(&json!([outside.to_string_lossy(), outside.to_string_lossy()]), &rig.cache, Some(&work)).unwrap()["dirs"]
            .as_array()
            .unwrap()
            .len()
            == 1,
        "a folder named twice is one folder"
    );
}

#[test]
fn engine_data_figures_are_reused_until_the_clock_passes_or_the_list_changes() {
    let rig = Rig::new("engine-data-memo");
    let data = engine_data(&rig);
    let folder = rig.folder.path.join("engine-own");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.bin"), [b'a'; 10]).unwrap();
    data.set(&json!([folder.to_string_lossy()]), &rig.cache, None).unwrap();
    assert_eq!(data.facts()["bytes"], 10);
    fs::write(folder.join("b.bin"), [b'b'; 20]).unwrap();
    assert_eq!(data.facts()["bytes"], 10, "the heartbeat and the polls share one measure for a few seconds");
    rig.clock.pass(21);
    assert_eq!(data.facts()["bytes"], 30, "the measure is taken again when the seconds pass");
    fs::write(folder.join("c.bin"), [b'c'; 5]).unwrap();
    data.set(&json!([folder.to_string_lossy()]), &rig.cache, None).unwrap();
    assert_eq!(data.facts()["bytes"], 35, "what was named changes the figures at once");
}

/// Issue #303: a copy the controller asked this shelf to hold for an assembly of an on-demand group is not a copy a trim may give up, and
/// the shelf says it from its own word — not from the twenty entries its log of starts remembers.
fn held_rig(name: &str) -> (Rig, PathBuf) {
    let rig = Rig::new(name);
    let work = work_of(&rig, "work");
    (rig, work)
}

#[test]
fn a_group_s_copy_stands_protected_while_the_shelf_holds_the_word_for_it() {
    let (rig, work) = held_rig("held-protected");
    let (held, other) = (copy_on(&rig.work_models, A, 30), copy_on(&rig.work_models, B, 30));
    let asked = rig.work.hold_and_bring("c30301", &[A.to_string()], None, None).unwrap();
    assert_eq!(asked["needBytes"], 0, "the copy is here already, so nothing is left to bring");
    assert_eq!(asked["files"], 1);
    // Asked twice — the assembly's settings were changed, the group was switched and switched back — the shelf is asked
    // for the same files and brings none of them: what stands on it is not what it copies a second time.
    assert_eq!(rig.work.hold_and_bring("c30301", &[A.to_string()], None, None).unwrap()["needBytes"], 0);
    assert!(rig.work.protected().contains(&Resolved::of(&held)), "the held copy is not a thing to make room from");
    // The same file on a shelf that was never asked to hold it is only a copy among copies.
    assert!(!rig.keeper.protected().contains(&Resolved::of(&rig.cache.join(A))), "nothing was asked of the model cache");
    assert_eq!(rig.work.work_facts()["held"], json!({"assemblies": 1, "cells": [{"cell": "c30301", "files": [A]}]}));
    // A word taken back protects nothing and deletes nothing: the files stay, and from this moment a trim may take them.
    assert_eq!(rig.work.let_go("c30301"), Some(true));
    assert!(held.exists() && other.exists(), "an assembly out of a group loses the ask and nothing else");
    assert!(!rig.work.protected().contains(&Resolved::of(&held)), "and becomes an ordinary copy of this shelf");
    assert_eq!(rig.work.work_facts()["held"], json!({"assemblies": 0, "cells": []}));
    assert_eq!(rig.work.let_go("c30301"), Some(false), "a word nobody gave is taken back as none, not as a second failure");
    assert!(work.join(B).exists());
}

#[test]
fn the_word_holds_a_copy_after_the_log_of_starts_forgot_its_assembly_entirely() {
    let (rig, _) = held_rig("held-beyond-the-log");
    let held = copy_on(&rig.work_models, A, 30);
    rig.work.hold_and_bring("c30302", &[A.to_string()], None, None).unwrap();
    // Twenty-one other assemblies start one after another: the log keeps its twenty and forgets the first of these, and it never spoke of
    // the held one at all — the copy of an assembly of a group is not a start.
    for i in 0..=ModelUses::LIMIT {
        let file = format!("org/o{i}/m.gguf");
        copy_on(&rig.work_models, &file, 1);
        rig.work.uses.begin(&format!("c304{i:02}"), &[file]);
        rig.work.uses.commit(&format!("c304{i:02}"));
    }
    assert_eq!(rig.work.uses.entries().len(), ModelUses::LIMIT, "the log is a log of twenty");
    assert!(rig.work.protected().contains(&Resolved::of(&held)), "and says nothing of a copy the shelf was asked to keep");
    assert_eq!(rig.work.work_facts()["held"]["assemblies"], 1, "the count is the shelf's word, not the log's memory");
}

#[test]
fn a_shelf_that_cannot_take_the_copies_refuses_in_its_own_words_before_a_byte_and_holds_nothing() {
    let (rig, work) = held_rig("held-refused");
    let copy = copy_on(&rig.work_models, B, 10 << 30);
    // The disk says it has less room than the copy needs, with every copy no cell uses gone.
    rig.disks.has_free(&work, 1 << 30);
    let refused = rig
        .work
        .hold_and_bring("c30303", &[A.to_string()], Some(&json!({ A: { "size": 40i64 << 30 } })), None)
        .expect_err("a shelf with no place for a copy says so at the add, not at a start");
    assert_eq!(refused.status, 409);
    assert!(refused.message.starts_with("no room for the copies of c30303"), "{refused}");
    assert!(copy.exists(), "nothing was copied, and nothing of what lay here was given up either");
    assert_eq!(rig.work.work_facts()["held"], json!({"assemblies": 0, "cells": []}), "and no word was left behind");

    // A machine where nobody chose the fast disk is not a shelf to bring anything to, and says it in the words a start hears.
    let naked = Rig::new("held-no-folder");
    let nowhere = naked.work.hold_and_bring("c30304", &[A.to_string()], None, None).expect_err("no folder chosen: no copies");
    assert_eq!(nowhere.status, 409);
    assert!(nowhere.message.contains(Shelf::UNCHOSEN_WORK), "{nowhere}: the same words the start of this assembly would hear");
    assert_eq!(
        naked.work.work_facts()["held"],
        json!({"assemblies": 0, "cells": []}),
        "a refusal is not an assembly held with no files"
    );
}

#[test]
fn a_group_copy_that_is_still_coming_counts_against_the_next_ask() {
    let (rig, work) = held_rig("held-still-coming");
    rig.disks.has_free(&work, 22 << 30);
    CacheKeeper::pair(&rig.keeper, &rig.work);
    let _active = rig.work_models.reserve(&[A.into()], &[(A.into(), 1 << 30)].into(), "first", &Wanted::default()).unwrap();
    let error = rig.work.hold_and_bring("c30302", &[B.into()], Some(&json!({ B: { "size": 2i64 << 30 } })), None).unwrap_err();
    assert_eq!(error.status, 409);
    assert!(error.message.contains("Nothing was copied"), "{error}");
    assert!(!work.join(B).exists());
    assert_eq!(rig.work.work_facts()["held"]["assemblies"], 0);
}

#[test]
fn a_running_assembly_that_left_its_group_keeps_its_copy_until_it_stops() {
    let (rig, _) = held_rig("held-while-leaving");
    let (running, ordinary) = (copy_on(&rig.work_models, A, 2 << 30), copy_on(&rig.work_models, B, 2 << 30));
    rig.work.hold("c30300", &[A.into()]).unwrap();
    rig.work.uses.begin("c30301", &[B.into()]);
    rig.work.uses.commit("c30301");
    rig.cells.held.lock().unwrap().push(running.display().to_string());
    assert_eq!(rig.work.let_go("c30300"), Some(true));
    rig.work.set_budget(&json!(1i64 << 30)).unwrap();
    assert!(running.exists(), "the running cell protects the copy after the shelf releases it");
    assert!(ordinary.exists(), "no legacy trim");
    rig.cells.held.lock().unwrap().clear();
    assert_eq!(rig.work.trim()["removed"], 0, "the copy stays");
    assert!(running.exists());
}

#[test]
fn the_model_cache_keeps_no_word_for_a_group_and_says_so_in_words() {
    let rig = Rig::new("held-cache-shelf");
    rig.ours(A, &[b'x'; 10]);
    let refused = rig
        .keeper
        .hold_and_bring("c30305", &[A.to_string()], None, None)
        .expect_err("a group asks for the fast disk, not the cache");
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("keeps no copies for an on-demand group"), "{refused}");
    assert!(
        rig.keeper.facts().get("held").is_none(),
        "a shelf that is never asked says no number at all: {}",
        json!(rig.keeper.facts())
    );
    assert_eq!(
        rig.work.work_facts()["held"]["assemblies"],
        0,
        "the work shelf keeps a word even where no folder was chosen: it was asked nothing, and says none — a number, not a null"
    );
}

#[test]
fn the_scratch_of_a_held_assembly_stands_with_the_copy_it_was_made_from() {
    let (rig, work) = held_rig("held-scratch");
    copy_on(&rig.work_models, A, 4);
    rig.work.hold_and_bring("c30306", &[A.to_string()], None, None).unwrap();
    let pack = work.join(".cells/c30306");
    fs::create_dir_all(&pack).unwrap();
    fs::write(pack.join("pack.bin"), [b'x'; 10]).unwrap();
    rig.work.set_budget(&json!(1u64 << 30)).unwrap();
    assert!(pack.join("pack.bin").exists());
    rig.work.let_go("c30306");
    assert!(pack.join("pack.bin").exists());
}

/// Neither the group copy nor any other copy is evicted on stop or a legacy setting change.
#[test]
fn a_stop_and_a_tight_limit_leave_an_assembly_of_a_group_on_its_shelf() {
    let (rig, work) = held_rig("held-stop");
    let (held, ordinary) = (copy_on(&rig.work_models, A, 30), copy_on(&rig.work_models, B, 2 << 30));
    rig.work.hold_and_bring("c30307", &[A.to_string()], None, None).unwrap();
    for (cell, file) in [("c30307", A), ("c30308", B)] {
        rig.work.uses.begin(cell, &[file.to_string()]);
        rig.work.uses.commit(cell);
    }
    rig.work.set_budget(&json!(1i64 << 30)).unwrap();
    assert!(held.exists(), "{work:?}: the copy the group holds is not what a tight limit gives up");
    assert!(ordinary.exists(), "legacy limits remove nothing");
    assert_eq!(rig.work.trim()["removed"], 0, "nothing else was left to take");
    assert_eq!(rig.work.work_facts()["held"]["assemblies"], 1, "and the shelf still says whose copy stays");
}

/// The acceptance of issue #303, the fifth line: «ход копии виден». The shelf says a group's copy from its own inventory, where a copy under
/// way is a quant that is loading and the parts of it are counted: the log of starts is no place to read this from, because an assembly of a
/// group is never started by this ask. The word is what colours the row, and taking it back is what makes the row ordinary again.
#[test]
fn a_group_s_copy_is_read_from_the_shelf_s_inventory_while_it_comes_and_after_it_came() {
    let (rig, _) = held_rig("held-inventory");
    let (whole, part) = (copy_on(&rig.work_models, S1, 7), copy_on(&rig.work_models, &S2.replace(".gguf", ".tmp"), 3));
    rig.work_models.download_sizes.remember(&rig.work_models.cache_dir(), &part, 6);
    let row = || rig.work.work_inventory().into_iter().find(|row| row["name"] == "org/s/q4").unwrap();
    assert_eq!(row()["held"], false, "a shelf nobody asked holds no word: this quant is an ordinary one of it");
    rig.work.hold("c30308", &[S1.to_string(), S2.to_string()]).unwrap();
    let said = row();
    assert_eq!(said["held"], true, "the shelf says whose copy this quant is, with the copy only half brought");
    assert_eq!(said["loading"], false, "a part left by a copy that stopped is not a copy on its way");
    assert_eq!(said["progressParts"], 1.5, "what the copy has and what it has coming are the figures a page draws");
    assert!(rig.work.protected().contains(&Resolved::of(&part)), "a paused part stays with the held files");
    let refused = rig
        .work
        .delete_work_quant(&json!({"name": said["name"], "expectFiles": said["files"], "expectBytes": said["bytes"]}))
        .unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("belongs to an on-demand group"), "{refused}");
    // The rest is on its way — the shelf was asked for it, and says so before a part of it is whole. A copy marks
    // the part it is writing, and that is the part the row reads as loading.
    rig.work_models.flying(&part, true);
    assert_eq!(row()["loading"], true, "a group's copy shows as a quant that is loading, as a start's copy does");
    rig.work_models.flying(&part, false);
    assert_eq!(rig.work.let_go("c30308"), Some(true));
    assert_eq!(row()["held"], false, "an assembly out of a group is an ordinary copy of the shelf, and the row says so");
    assert!(whole.exists() && part.exists(), "and the files stay where they lie: a word taken back deletes nothing");
}

#[test]
fn model_disk_counts_the_reserve_even_when_free_space_is_below_it() {
    let rig = Rig::new("disk-deficit");
    let gib = 1u64 << 30;
    for (free, missing) in [(183, 37), (20, 200), (9, 211), (0, 220), (220, 0)] {
        let result = rig.keeper.make_room(200 * gib, A, &|| Some(free * gib));
        if missing == 0 {
            result.unwrap();
        } else {
            let message = result.unwrap_err();
            assert!(message.contains(&format!("missing {} bytes", missing * gib)), "{message}");
        }
    }
}

#[test]
fn model_disk_never_trims_at_commit_or_on_legacy_settings() {
    let rig = Rig::shelf("disk-legacy");
    let before = rig.left();
    rig.begin("c22001", &[A]);
    rig.keeper.commit("c22001");
    rig.keeper.set_keep(&json!(1)).unwrap();
    rig.keeper.set_budget(&json!(1u64 << 30)).unwrap();
    assert_eq!(rig.left(), before);
}

fn disk_at(mount: &str, free: u64) -> Space {
    Space { mount: Some(mount.into()), device: None, ..Space::of(500 << 30, free) }
}

#[test]
fn model_disk_selects_both_folders_together_and_never_moves_old_files() {
    let rig = Rig::new("disk-choice");
    let _library = rig.has_a_whole_library();
    let old = rig.ours(A, b"mine");
    let disk = rig.folder.path.join("new");
    fs::create_dir_all(&disk).unwrap();
    let mount = disk.to_str().unwrap();
    rig.disks.has(&disk, Some(disk_at(mount, 100 << 30)));
    let selected = rig.keeper.choose_disk(&rig.work, mount).unwrap();
    assert_eq!(selected["dir"], json!(disk.join("caravan/llama-model-cache")));
    assert_eq!(selected["workDir"], json!(disk.join("caravan/engine-model-cache")));
    assert_eq!(fs::read(old).unwrap(), b"mine");
    assert!(rig.keeper.choose_disk(&rig.work, "/not-mounted").is_err());
    assert_eq!(rig.models.cache_dir(), disk.join("caravan/llama-model-cache"));
}

#[test]
fn model_disk_counts_shared_copies_once_and_protects_the_previous_promise() {
    let rig = Rig::new("disk-concurrent");
    let work = work_of(&rig, "work");
    CacheKeeper::pair(&rig.keeper, &rig.work);
    for root in [&work, &rig.cache] {
        rig.disks.has(root, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 10)));
    }
    let plan = [(A.to_string(), 7)].into();
    let first = rig.models.reserve(&[A.into()], &plan, A, &Wanted::default()).unwrap();
    let second = rig.models.reserve(&[A.into()], &plan, A, &Wanted::default()).unwrap();
    rig.work.hold("prior", &[C.into()]);
    let refused = rig.work.hold_and_bring("prior", &[B.into()], Some(&json!({B:{"size":5}})), None).unwrap_err();
    assert!(refused.message.contains("missing 2 bytes"), "{refused}");
    assert_eq!(rig.work.held_facts()["cells"][0]["files"], json!([C]));
    drop(first);
    assert!(rig.work_models.reserve(&[A.into()], &plan, A, &Wanted::default()).is_err());
    drop(second);
    assert!(rig.work_models.reserve(&[A.into()], &plan, A, &Wanted::default()).is_ok());
}

/// Room for a file of `bytes` on the model cache, asked of both shelves of its disk.
fn asks_room(rig: &Rig, file: &str, bytes: u64, free: &dyn Fn() -> Option<u64>) -> Result<(), String> {
    let patience = Patience { until: rig.models.clock.monotonic() + super::comparison::Comparison::RPC, go_on: &|| true };
    let file_at = rig.cache.join(file);
    let asked = RoomAsked { label: file, what: RoomFor::File(&file_at, bytes), patience: &patience };
    rig.models.room_maker.get().unwrap()(&asked, free).map_err(|no| no.refusal.message)
}

fn versioned(head: &str) -> Vec<u8> {
    if head.to_ascii_lowercase().contains("range: bytes=0-0") {
        return b"HTTP/1.1 206 Partial Content\r\nX-Caravan-Source: revision\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/4\r\nConnection: close\r\n\r\nG".to_vec();
    }
    b"HTTP/1.1 200 OK\r\nX-Caravan-Source: revision\r\nContent-Length: 4\r\nConnection: close\r\n\r\nGGUF".to_vec()
}

#[test]
fn model_disk_reclaims_in_one_order_only_after_a_complete_safe_plan() {
    let controller = StandIn::serving(versioned);
    let rig = Rig::new("disk-order").with_controller(&controller);
    let work = work_of(&rig, "work");
    CacheKeeper::pair(&rig.keeper, &rig.work);
    let held = rig.work_models.ensure(C, &fetch()).unwrap();
    rig.work.hold("group", &[C.into()]);
    let old = rig.work_models.ensure(B, &fetch()).unwrap();
    rig.work.uses.begin("old", &[B.into()]);
    rig.work.commit("old");
    rig.clock.pass(5);
    let new = rig.models.ensure(A, &fetch()).unwrap();
    rig.ran("new", &[A]);
    let active = rig.models.ensure(S1, &fetch()).unwrap();
    rig.cells.held.lock().unwrap().extend([active.display().to_string(), rig.cache.join(S2).display().to_string()]);
    let legacy = rig.ours("legacy.gguf", b"xxxx");
    let changed = rig.ours("changed.gguf", b"xxxx");
    rig.models.remember_source(&changed, ModelFetcher::identity(&changed).map(|local| ("revision".into(), local)));
    fs::remove_file(&changed).unwrap();
    fs::write(&changed, b"mine").unwrap();
    let free = || Some(ModelFetcher::LEFT_FREE + if old.exists() { 0 } else { 4 });
    let admit = |need| asks_room(&rig, "incoming", need, &free);
    rig.disks.has(&rig.cache, Some(disk_at("/data", 0)));
    rig.disks.has(&work, Some(disk_at("/other", 0)));
    assert!(admit(5).unwrap_err().contains("missing 1 bytes"));
    rig.disks.has(&work, Some(disk_at("/data", 0)));
    assert!(admit(10).unwrap_err().contains("missing 2 bytes"));
    assert!(old.exists() && new.exists());
    admit(4).unwrap();
    assert!(!old.exists());
    assert!(new.exists() && held.exists() && active.exists() && legacy.exists() && changed.exists());
}

#[test]
fn model_disk_checks_a_folder_as_a_whole_and_reuses_completed_members() {
    let controller = folder_controller(listing(), &FILES);
    let rig = Rig::new("disk-folder").with_controller(&controller);
    let marker = files::OneSpaceJson::text(&listing()).unwrap().len() as u64;
    rig.disks.has_free(&rig.cache, ModelFetcher::LEFT_FREE + marker + 25);
    let error =
        rig.models.fetch_all(&[WHOLE.into()], true, &Caller::always("first"), Some(&json!({WHOLE:{"dir":true}}))).unwrap_err();
    assert!(error.message.contains("missing 1 bytes"), "{error}");
    assert!(fetched_files(&controller).is_empty());
    rig.put(&format!("{WHOLE}.part/config.json"), FILES[0].1);
    rig.models.fetch_all(&[WHOLE.into()], true, &Caller::always("second"), Some(&json!({WHOLE:{"dir":true}}))).unwrap();
    assert_eq!(fetched_files(&controller).len(), 3);
}

#[test]
fn model_disk_rechecks_protection_after_the_controller_replies() {
    let rig = Rig::new("disk-new-reader");
    let cells = Arc::clone(&rig.cells);
    let path = rig.cache.join(A);
    let mutating = path.clone();
    let count = std::sync::atomic::AtomicUsize::default();
    let controller = StandIn::serving(move |head| {
        if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 2 {
            cells.held.lock().unwrap().push(mutating.display().to_string());
        }
        versioned(head)
    });
    let rig = rig.with_controller(&controller);
    rig.disks.has(&rig.cache, Some(disk_at("/data", 100 << 30)));
    rig.models.ensure(A, &fetch()).unwrap();
    let error = rig.keeper.make_room(4, B, &|| Some(ModelFetcher::LEFT_FREE)).unwrap_err();
    assert!(error.contains("missing 4 bytes"));
    assert!(path.exists() && !rig.cells.held.lock().unwrap().is_empty());
}

#[test]
fn model_disk_does_not_credit_unreleased_blocks_or_a_missing_source() {
    let controller = StandIn::serving(versioned);
    let rig = Rig::new("disk-stale").with_controller(&controller);
    rig.disks.has(&rig.cache, Some(disk_at("/data", 100 << 30)));
    let file = rig.models.ensure(A, &fetch()).unwrap();
    let failed = StandIn::serving(|_| StandIn::answer("404 Not Found", b""));
    rig.config.set("controllerUrl", json!(failed.address()));
    let admit = || rig.keeper.make_room(4, B, &|| Some(ModelFetcher::LEFT_FREE));
    assert!(admit().unwrap_err().contains("missing 4 bytes"));
    assert!(file.exists());
    rig.config.set("controllerUrl", json!(controller.address()));
    assert!(admit().unwrap_err().contains("missing 4 bytes"));
    assert!(!file.exists());
    rig.disks.has(&rig.cache, None);
    assert!(rig.models.fetch_all(&[B.into()], true, &Caller::always("missing"), Some(&json!({B:{"size":4}}))).is_err());
    assert!(!rig.cache.join(B).exists());
}

#[test]
fn model_disk_preview_and_download_follow_the_same_two_folder_order() {
    check_two_folder_plan(false);
}

#[test]
fn model_disk_legacy_previews_and_frees_the_same_39_gib_after_upgrade() {
    check_two_folder_plan(true);
}

fn check_two_folder_plan(legacy: bool) {
    let controller = StandIn::serving(versioned);
    let rig = Rig::new(if legacy { "disk-legacy-preview" } else { "disk-preview" }).with_controller(&controller);
    let work = work_of(&rig, "work");
    CacheKeeper::pair(&rig.keeper, &rig.work);
    let older = if legacy {
        let local = copy_on(&rig.work_models, B, 4);
        fs::write(&local, b"GGUF").unwrap();
        local
    } else {
        rig.work_models.ensure(B, &fetch()).unwrap()
    };
    rig.work.uses.begin("old", &[B.into()]);
    rig.work.commit("old");
    rig.clock.pass(100);
    let newer = if legacy { rig.ours(A, b"GGUF") } else { rig.models.ensure(A, &fetch()).unwrap() };
    assert_eq!(rig.state.get("modelDownloadSources").is_none(), legacy);
    rig.ran("new", &[A]);
    let gib = 1_u64 << 30;
    let (first, second) = (35 * gib / 2, (216 * gib + 5) / 10);
    let initial = 183 * gib;
    for root in [&work, &rig.cache] {
        rig.disks.has(root, Some(disk_at("/data", initial)));
    }
    rig.disks.allocation(&older, first);
    rig.disks.allocation(&newer, second);
    let preview = |size| {
        let body = json!({"path":"/data","shelf":"cache","needBytes":size,"files":[C]});
        rig.keeper.preview(&rig.work, body.as_object().unwrap()).unwrap()
    };
    let free = || Some(initial + if older.exists() { 0 } else { first } + if newer.exists() { 0 } else { second });
    let admit = |need| asks_room(&rig, C, need, &free);
    let yes = preview(200 * gib);
    assert_eq!(yes["requiredBytes"], 37 * gib);
    assert_eq!(yes["remainingBytes"], initial + first + second - 200 * gib);
    assert_eq!(yes["missingBytes"], 0);
    assert_eq!(yes["candidates"][0]["shelf"], "work");
    assert_eq!(yes["candidates"][0]["file"], B);
    assert_eq!(yes["candidates"][1]["file"], A);
    assert_eq!(yes["removeCount"], 2);
    let no = preview(240 * gib);
    let short = 77 * gib - first - second;
    assert_eq!(no["missingBytes"], short);
    assert_eq!(no["removeCount"], 0);
    assert_eq!(no["possible"], false);
    assert!(no["remainingBytes"].is_null());
    assert!(older.exists() && newer.exists());
    assert!(admit(240 * gib).unwrap_err().contains(&format!("missing {short} bytes")));
    assert!(older.exists() && newer.exists());
    rig.work.hold("hold", &[B.into()]);
    assert_eq!(preview(200 * gib)["candidates"].as_array().unwrap().len(), 1);
    assert!(admit(200 * gib).is_err());
    assert!(older.exists() && newer.exists());
    rig.work.let_go("hold");
    admit(200 * gib).unwrap();
    assert!(!older.exists() && !newer.exists());
    assert_eq!(free(), yes["remainingBytes"].as_u64().map(|n| n + 200 * gib));
}

#[test]
fn model_disk_preview_requires_the_requested_files_and_confirmed_mount() {
    let controller = StandIn::serving(versioned);
    let rig = Rig::new("disk-preview-pins").with_controller(&controller);
    let local = rig.models.ensure(A, &fetch()).unwrap();
    let preview = |names: Value, size: u64| {
        let body = json!({"shelf":"cache","path":"/data","files":names,"needBytes":size});
        rig.keeper.preview(&rig.work, body.as_object().unwrap())
    };
    assert!(preview(json!([B]), 1).is_err());
    rig.disks.has(&rig.cache, Some(disk_at("/data", 0)));
    assert!(preview(Value::Null, 1).is_err());
    assert_eq!(preview(json!([A]), 0).unwrap()["remainingBytes"], 0);
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    let result = preview(json!([A, B]), 1).unwrap();
    assert_eq!(result["missingBytes"], 1);
    assert_eq!(result["candidates"], json!([]));
    let _reservation = rig.models.reserve(&[A.into()], &BTreeMap::new(), "active", &Wanted::default()).unwrap();
    assert_eq!(preview(json!([B]), 1).unwrap_err().status, 409);
    assert!(local.exists());
}

#[test]
fn model_disk_losing_the_second_candidate_during_planning_keeps_the_first() {
    for at in [3, 4] {
        let rig = Rig::new("disk-changed-plan");
        let cells = Arc::clone(&rig.cells);
        let later = rig.cache.join(B);
        let count = std::sync::atomic::AtomicUsize::default();
        let controller = StandIn::serving(move |head| {
            if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == at {
                cells.held.lock().unwrap().push(later.display().to_string());
            }
            versioned(head)
        });
        let rig = rig.with_controller(&controller);
        rig.disks.has(&rig.cache, Some(disk_at("/data", 100 << 30)));
        let first = rig.models.ensure(A, &fetch()).unwrap();
        let second = rig.models.ensure(B, &fetch()).unwrap();
        let answer = rig.keeper.make_room(8, C, &|| Some(ModelFetcher::LEFT_FREE));
        assert!(answer.unwrap_err().contains("missing 4 bytes"));
        assert!(first.exists() && second.exists());
    }
}

#[test]
fn model_disk_unknown_target_cannot_authorize_cleanup_of_a_known_mount() {
    let rig = Rig::new("disk-unconfirmed-target");
    rig.disks.has(&rig.cache, Some(disk_at("/data", 100 << 30)));
    rig.disks.has(&rig.cache.join(A), Some(Space::of(500 << 30, 100 << 30)));
    assert!(rig.models.reserve(&[A.into()], &[(A.into(), 4)].into(), A, &Wanted::default()).is_err());
}

#[test]
fn model_disk_legacy_waiting_reflects_history_on_both_shelves_without_cleaning() {
    let rig = Rig::new("legacy-waiting");
    let work = work_of(&rig, "work");
    let old = rig.ours(A, b"old");
    let other = copy_on(&rig.work_models, A, 4);
    for shelf in [&rig.keeper, &rig.work] {
        assert_eq!(shelf.trim()["waiting"], true);
        shelf.uses.begin("successful", &[B.into()]);
        shelf.commit("successful");
        for budget in [json!(1u64 << 30), Value::Null] {
            let result = shelf.set_budget(&budget).unwrap();
            assert_eq!(result["waiting"], false);
            assert_eq!(result["removed"], 0);
        }
    }
    assert_eq!(rig.keeper.set_keep(&json!(1)).unwrap()["waiting"], false);
    assert!(old.exists() && other.exists() && work.exists());
}

#[test]
fn model_disk_legacy_records_from_both_shelves_can_make_room_after_upgrade() {
    let controller = StandIn::serving(versioned);
    let rig = Rig::new("disk-upgrade").with_controller(&controller);
    let work = work_of(&rig, "work");
    CacheKeeper::pair(&rig.keeper, &rig.work);
    let first = rig.ours(A, b"GGUF");
    rig.ran("older", &[A]);
    rig.clock.pass(12);
    let second = copy_on(&rig.work_models, B, 4);
    fs::write(&second, b"GGUF").unwrap();
    rig.work.uses.begin("newer", &[B.into()]);
    rig.work.commit("newer");
    let wrong = rig.ours("org/z/other.gguf", b"Gxxx");
    let foreign = rig.put("org/foreign.gguf", b"GGUF");
    for root in [&work, &rig.cache] {
        rig.disks.has(root, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    }
    let preview = |need: u64| {
        let body = json!({"shelf":"cache","path":"/data","files":[C],"needBytes":need});
        rig.keeper.preview(&rig.work, body.as_object().unwrap()).unwrap()
    };
    assert!(rig.state.get("modelDownloadSources").is_none());
    rig.keeper.trim();
    rig.keeper.facts();
    rig.work.work_facts();
    let whole = |file: &str| controller.asked().iter().any(|head| head.contains(file) && !head.contains("Range:"));
    assert_eq!(preview(0)["removeCount"], 0);
    assert!(![A, B].into_iter().any(whole), "nothing is compared for a model that is here");
    let yes = preview(4);
    assert_eq!(yes["candidates"][0]["file"], A, "{yes}");
    assert!(whole(A) && !whole(B), "there is room enough without the second");
    let no = preview(9);
    assert_eq!(no["missingBytes"], 1, "{no}");
    assert_eq!(no["removeCount"], 0);
    assert!(rig.state.get("modelDownloadSources").is_none());
    let free = || Some(ModelFetcher::LEFT_FREE + if first.exists() { 0 } else { 4 } + if second.exists() { 0 } else { 4 });
    let admit = |n| asks_room(&rig, C, n, &free);
    assert!(admit(9).unwrap_err().contains("missing 1 bytes"));
    assert!(first.exists() && second.exists());
    rig.work.hold("assembly", &[B.into()]);
    assert!(admit(8).is_err());
    rig.work.let_go("assembly");
    rig.disks.has(&work, Some(disk_at("/other", ModelFetcher::LEFT_FREE)));
    assert!(admit(8).is_err());
    rig.disks.has(&work, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    assert!(first.exists() && second.exists());
    admit(8).unwrap();
    assert!(!first.exists() && !second.exists());
    assert!(wrong.exists() && foreign.exists());
    rig.disks.has(&rig.cache, Some(disk_at("/data", free().unwrap())));
    assert_eq!(fs::read(rig.models.ensure(A, &fetch()).unwrap()).unwrap(), b"GGUF");
}

#[test]
fn model_disk_legacy_checks_the_complete_resumed_file() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let turn = AtomicUsize::new(0);
    let controller = StandIn::serving(move |head| {
        match turn.fetch_add(1, Ordering::SeqCst) {
        0 => b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nGG".to_vec(),
        1 => b"HTTP/1.1 206 Partial Content\r\nX-Caravan-Source: revision\r\nContent-Length: 2\r\nContent-Range: bytes 2-3/4\r\nConnection: close\r\n\r\nUF".to_vec(),
        _ => versioned(head),
    }
    });
    let rig = Rig::new("disk-resumed").with_controller(&controller);
    let local = rig.models.ensure(A, &fetch()).unwrap();
    assert!(controller.asked()[1].contains("Range: bytes=2-"));
    assert_eq!(fs::read(&local).unwrap(), b"GGUF");
    assert!(rig.state.get("modelDownloadSources").is_none());
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    let free = || Some(ModelFetcher::LEFT_FREE + if local.exists() { 0 } else { 4 });
    rig.keeper.make_room(4, B, &free).unwrap();
    assert_eq!(controller.asked().iter().filter(|request| !request.contains("Range:")).count(), 2);
    assert!(!local.exists());
}

#[test]
fn model_disk_legacy_folder_requires_every_member_and_no_extra_files() {
    let listing = json!({"path":WHOLE,"files":[{"path":"a.bin","size":4},{"path":"sub/b.bin","size":4}],"links":[],"size":8});
    let controller = StandIn::serving(move |head| {
        if head.contains("/api/models/folder?") {
            return StandIn::answer("200 OK", listing.to_string().as_bytes());
        }
        versioned(head)
    });
    let rig = Rig::new("disk-legacy-folder").with_controller(&controller);
    let local = rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    let member = local.join("sub/b.bin");
    let extra = local.join("mine.txt");
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    let free = || Some(ModelFetcher::LEFT_FREE + if local.exists() { 0 } else { 8 });
    let admit = || rig.keeper.make_room(8, B, &free);
    let preview = || {
        let query = json!({"shelf":"cache","path":"/data","files":[B],"needBytes":8});
        rig.keeper.preview(&rig.work, query.as_object().unwrap()).unwrap()
    };
    fs::write(&extra, b"mine").unwrap();
    assert_eq!(preview()["candidateBytes"], 0);
    assert!(admit().is_err());
    assert_eq!(fs::read(&extra).unwrap(), b"mine");
    fs::remove_file(&extra).unwrap();
    fs::write(&member, b"GGUX").unwrap();
    assert!(admit().is_err());
    assert_eq!(fs::read(&member).unwrap(), b"GGUX");
    fs::write(&member, b"GGUF").unwrap();
    let ok = preview();
    assert_eq!(ok["candidateBytes"], 8, "{ok}");
    assert!(member.exists());
    rig.cells.held.lock().unwrap().push(member.display().to_string());
    assert!(admit().is_err());
    rig.cells.held.lock().unwrap().clear();
    admit().unwrap();
    assert!(!local.exists());
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 1024)));
    rig.models.ensure(WHOLE, &folder_fetch()).unwrap();
    assert_eq!(fs::read(member).unwrap(), b"GGUF");
}

#[test]
fn model_disk_legacy_rechecks_the_source_and_the_same_local_instance() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    for fault in ["gone", "new-source", "replace", "pin"] {
        let rig = Rig::new(&format!("disk-{fault}"));
        let local = rig.ours(A, b"GGUF");
        let during = local.clone();
        let unlocked = Arc::new(AtomicUsize::new(0));
        let probes = Arc::clone(&unlocked);
        let keeper = Arc::clone(&rig.keeper);
        let cells = Arc::clone(&rig.cells);
        let turn = AtomicUsize::new(0);
        let controller = StandIn::serving(move |head| {
            let step = turn.fetch_add(1, Ordering::SeqCst);
            if step == 1 || step == 3 {
                if keeper.models.book.try_lock().is_ok() && keeper.busy.try_lock().is_ok() {
                    probes.fetch_add(1, Ordering::SeqCst);
                }
                if fault == "replace" {
                    fs::remove_file(&during).unwrap();
                    fs::write(&during, b"GGUF").unwrap();
                }
                if fault == "pin" {
                    cells.held.lock().unwrap().push(during.display().to_string());
                }
            }
            if step == 3 {
                if fault == "gone" {
                    return StandIn::answer("404 Not Found", b"gone");
                }
                if fault == "new-source" {
                    return String::from_utf8(versioned(head)).unwrap().replace("revision", "different").into_bytes();
                }
            }
            versioned(head)
        });
        let rig = rig.with_controller(&controller);
        rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
        let free = || Some(ModelFetcher::LEFT_FREE + if local.exists() { 0 } else { 4 });
        assert!(rig.keeper.make_room(4, B, &free).is_err(), "{fault}");
        assert_eq!(fs::read(local).unwrap(), b"GGUF", "{fault}");
        assert_eq!(unlocked.load(Ordering::SeqCst), if matches!(fault, "gone" | "new-source") { 2 } else { 1 });
    }
}

#[test]
fn model_disk_legacy_timeout_only_finishes_the_read_and_reuses_the_proof() {
    let (release, wait) = std::sync::mpsc::channel();
    let pending = Mutex::new(wait);
    let controller = StandIn::serving(move |head| {
        if !head.contains("Range:") {
            pending.lock().unwrap().recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        }
        versioned(head)
    });
    let rig = Rig::new("disk-slow").with_controller(&controller);
    CacheKeeper::pair(&rig.keeper, &rig.work);
    let local = rig.ours(A, b"GGUF");
    let query = json!({"shelf":"cache","path":"/data","files":[B],"needBytes":4});
    let preview = || rig.keeper.preview(&rig.work, query.as_object().unwrap()).unwrap();
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4)));
    assert_eq!(preview()["removeCount"], 0);
    assert!(controller.asked().iter().all(|request| request.contains("Range:")), "there is room: nothing is compared");
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    let until = rig.models.clock.monotonic() + 1.0;
    let result = std::thread::scope(|scope| {
        let asks = scope.spawn(|| rig.models.reserve_until(&[B.into()], &[(B.into(), 4)].into(), B, &Wanted::default(), until));
        Soon::until("the comparison", || controller.asked().iter().any(|request| !request.contains("Range:")));
        rig.clock.pass(1);
        asks.join().unwrap()
    });
    assert_eq!(result.err().unwrap().refusal.status, 409);
    // Whoever asked was told to ask again: the comparison waits for them, however long that takes.
    for _ in 0..20 {
        rig.clock.pass(1);
        std::thread::sleep(Wanted::LOOK);
    }
    release.send(()).unwrap();
    assert_eq!(preview()["removeCount"], 1);
    assert_eq!(preview()["removeCount"], 1);
    assert_eq!(controller.asked().iter().filter(|request| !request.contains("Range:")).count(), 1);
    assert!(rig.state.get("modelDownloadSources").is_none());
    assert_eq!(fs::read(&local).unwrap(), b"GGUF");
    fs::write(&local, b"GGUX").unwrap();
    release.send(()).unwrap();
    assert_eq!(preview()["removeCount"], 0);
}

#[test]
fn model_disk_legacy_group_verification_releases_other_assemblies() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let rig = Rig::new("disk-group-verification");
    let keeper = Arc::clone(&rig.work);
    let unlocked = Arc::new(AtomicBool::new(false));
    let observed = Arc::clone(&unlocked);
    let controller = StandIn::serving(move |head| {
        if !head.contains("Range:") {
            observed.store(keeper.arrivals.try_lock().is_ok(), Ordering::SeqCst);
        }
        versioned(head)
    });
    let rig = rig.with_controller(&controller);
    let work = work_of(&rig, "work");
    CacheKeeper::pair(&rig.keeper, &rig.work);
    for root in [&work, &rig.cache] {
        rig.disks.has(root, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    }
    let local = rig.ours(A, b"GGUX");
    rig.work.hold("group", &[C.into()]);
    let error = rig.work.hold_and_bring("group", &[B.into()], Some(&json!({B:{"size":4}})), None).unwrap_err();
    assert!(error.message.contains("missing 4 bytes"), "{error}");
    assert!(unlocked.load(Ordering::SeqCst));
    assert!(rig.work.arrivals.lock().unwrap().is_empty());
    assert_eq!(rig.work.held_facts()["cells"][0]["files"], json!([C]));
    assert!(local.exists());
}
