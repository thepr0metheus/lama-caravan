//! The two places this machine keeps copies of models in, as one table: the model cache, and the SSD cache — the folder of the engines that need a fast disk. The owner, 2026-11-03: Strata needs a fast disk — while it answers it
//! reads its 29 GB table of n-grams at random, and through the controller or from an HDD it stalls — and a model it ran stays there after the stop, so that the next start does not write 68 GB to
//! the disk again ("so as not to wear the disk"), up to a size he chooses: 300 GB unless he says otherwise, and a model that would not fit is refused in words before a byte is copied. The code of
//! the cache keeps both; a row says only where they differ.

use crate::config::ScoutConfig;
use crate::http_client::HttpClient;
use crate::models::cache_off::CacheOff;
use crate::models::fetcher::{ModelFetcher, Progress};
use crate::models::files::SplitGguf;
use crate::models::folders::{ChosenFolder, Folders};
use crate::models::keeper::CacheKeeper;
use crate::models::relocate::Relocation;
use crate::models::space::SpaceUnder;
use crate::models::view::LibraryView;
use crate::models::view::reader::ControllerFiles;
use crate::state::ScoutState;
use os::clock::Clock;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// One place of copies.
#[derive(Debug)]
pub struct Shelf {
    /// Its word in the report: what moves.
    pub word: &'static str,
    /// Its name in a sentence.
    pub named: &'static str,
    /// What the operator can do when its disk is full, said after a refusal.
    pub when_full: &'static str,
    /// What the operator can do when a copy would take it over its budget, said after a refusal.
    pub when_over: &'static str,
    /// Where a person deletes one copy of it, said after "delete this copy": the pages have a button for that on the SSD cache alone.
    pub(super) one_goes: &'static str,
    /// The key of its budget in `state.json`.
    pub budget_key: &'static str,
    /// The budget it keeps until the operator chooses one; `None`: the last models by count.
    pub budget_default: Option<i64>,
    /// The key of its log of starts in `state.json`.
    pub uses_key: &'static str,
    /// Whether the cache's switch takes it off: a machine that keeps no copies keeps none here.
    pub can_be_off: bool,
    /// Whether a model this machine has where the controller reads it is read there, with no copy.
    pub reads_in_place: bool,
    /// Whether a copy that would take it over its budget is refused before a byte is written. Otherwise the budget is what a trim keeps once a start ran.
    pub budget_bounds_copies: bool,
    /// Whether completed files of an interrupted first start stay within the budget, even before a model has run successfully.
    pub keeps_staged: bool,
    /// The key of what the controller asks this shelf to hold for the assemblies of the on-demand groups (issue #303, `held.rs`). `None` for
    /// the model cache: a group asks its machine for the fast disk, never for the cache with its switch and its figures.
    pub held_key: Option<&'static str>,
    /// How this shelf measures what it holds, for the board and for the bound over its budget (#164): a keeper measures one
    /// shelf's figures only, and the row says which — the bound of a budget is read from the shelf's own numbers, so the
    /// shelf that is asked and the shelf that is measured are the same by construction, not by the caller remembering.
    pub figures: fn(&CacheKeeper) -> Map<String, Value>,
    /// The folder the board chose for it.
    choice: fn(&Folders) -> &ChosenFolder,
    /// Where it lies while the board chose none.
    fallback: fn(&Folders, &ScoutConfig) -> PathBuf,
}

impl Shelf {
    /// What is said when the fast disk of the operator's choosing is asked for and he never chose where it lies: a start of a cell that needs
    /// it hears these words, and so does a copy the controller asked the same shelf to bring (issue #303). The model cache is never refused
    /// for its folder — it lies where it lies by itself — so this belongs to the one shelf, not to a row of both.
    pub const UNCHOSEN_WORK: &'static str =
        "none is chosen on this machine: open the machine's page, Model disk → SSD cache → Choose…";

    /// The model cache: the copies of every other cell, none while it is off.
    pub const CACHE: Self = Self {
        word: "cache",
        named: "the model cache",
        when_full: "Move the cache to a bigger folder, or turn it off.",
        when_over: "Raise the cache's budget on the machine's page (Model disk).",
        one_goes: "on this machine",
        budget_key: "cacheBudgetBytes",
        budget_default: None,
        uses_key: "modelUse",
        can_be_off: true,
        reads_in_place: true,
        budget_bounds_copies: false,
        keeps_staged: false,
        held_key: None,
        figures: CacheKeeper::measure,
        choice: |folders| &folders.cache,
        fallback: |_, config| ModelFetcher::own_cache_dir(config),
    };

    /// The SSD cache: the copies of the cells whose runner needs a fast disk of the operator's choosing (Strata, InferSSD, Basalt), and what they make from them. Never off and never read where the controller
    /// has a model — a library is a network share, an HDD at best — and of a size.
    pub const WORK: Self = Self {
        word: "work",
        named: "the SSD cache",
        when_full: "Choose a bigger disk for it on the machine's page (Model disk → SSD cache), or stop a cell that uses it.",
        when_over: "Raise its limit on the machine's page (Model disk → SSD cache), or stop a cell that uses it.",
        one_goes: "on the machine's page (Disk → Delete)",
        budget_key: "workBudgetBytes",
        budget_default: Some(300 << 30),
        uses_key: "workModelUse",
        can_be_off: false,
        reads_in_place: false,
        budget_bounds_copies: true,
        keeps_staged: true,
        held_key: Some("workHeld"),
        figures: CacheKeeper::measure_work,
        choice: |folders| &folders.work,
        fallback: Self::unchosen_work,
    };

    /// Where it lies now.
    pub fn dir(&self, folders: &Folders, config: &ScoutConfig) -> PathBuf {
        (self.choice)(folders).value().unwrap_or_else(|| (self.fallback)(folders, config))
    }

    /// Whether it lies in a folder the board chose.
    pub fn chosen(&self, folders: &Folders) -> bool {
        (self.choice)(folders).value().is_some()
    }

    /// The SSD cache while none is chosen: `.strata` in the cache's folder (a name from when only Strata needed it). A start that needs it is refused then, so that nothing is written there; a folder of its own keeps its
    /// record and its cells' files apart from the cache's.
    fn unchosen_work(folders: &Folders, config: &ScoutConfig) -> PathBuf {
        Self::CACHE.dir(folders, config).join(".strata")
    }
}

/// What the two shelves of a machine share: its settings, where a download's progress goes, the folders the board chose, the cache's switch, the view of the library (one mount), the one move at
/// a time, the clocks, HTTP, the rule of split files and what the disks have free.
pub struct ShelfParts {
    pub(super) comparisons: Arc<super::comparison::Comparisons>,
    pub(super) book: Arc<std::sync::Mutex<super::reservations::Reservations>>,
    /// Persistent download sizes, so a stopped partial retains its measured progress.
    pub state: Arc<ScoutState>,
    /// The settings.
    pub config: Arc<ScoutConfig>,
    /// Where a download's progress goes.
    pub report: Progress,
    /// The folders the board chose.
    pub folders: Arc<Folders>,
    /// The cache's switch.
    pub off: Arc<CacheOff>,
    /// A model with no copy here, as a file a program can read.
    pub view: Arc<LibraryView>,
    /// The moves of either shelf's folder.
    pub relocation: Arc<Relocation>,
    /// The clocks.
    pub clock: Arc<dyn Clock>,
    /// How the scout asks over HTTP.
    pub http: Arc<HttpClient>,
    /// The rule of split files.
    pub splits: Arc<SplitGguf>,
    /// What the disk under a folder is — its size and what is free — where a copy or a move must fit and where a budget has its bound: the
    /// machine's disks in the program, a test's figure in a test.
    pub disks: Arc<dyn SpaceUnder>,
}

impl ShelfParts {
    /// The parts kept in this state.
    pub fn new(
        config: Arc<ScoutConfig>,
        report: Progress,
        state: &Arc<ScoutState>,
        clock: Arc<dyn Clock>,
        http: Arc<HttpClient>,
        splits: Arc<SplitGguf>,
        disks: Arc<dyn SpaceUnder>,
    ) -> Self {
        let off = Arc::new(CacheOff::new(Arc::clone(state)));
        let files = ControllerFiles::new(Arc::clone(&config), Arc::clone(&http));
        Self {
            comparisons: Arc::default(),
            book: Arc::default(),
            state: Arc::clone(state),
            folders: Arc::new(Folders::new(state)),
            view: Arc::new(LibraryView::new(off.view_folder(), files)),
            off,
            relocation: Arc::default(),
            config,
            report,
            clock,
            http,
            splits,
            disks,
        }
    }

    /// The same, with this word on whether the machine can show a model through the controller: a test's.
    #[cfg(test)]
    pub fn with_view_word(mut self, can: fn() -> bool) -> Self {
        if let Some(view) = Arc::get_mut(&mut self.view) {
            view.take_word(can);
        }
        self
    }
}
