//! What the checks of the nominations ask of the on-demand groups (#778): a build on its card with a number of passes through its layers, for as long as
//! its questions last. A wish is one more request of the group, and the last in its line; how a pass goes by it is `wish_turn.rs`.
//!
//! The wishes are in this controller's memory alone. One that starts again has none, and a run with a check's passes that still stands on a card leaves it. But
//! where the release before it has handed its check over, that run stays until the check has asked for its model anew (`Checks::is_resuming`, #790). What a check
//! hears is worked out by the pass: to read it asks no machine and reads no document.

use super::admission::Kept;
use super::stopping::StopAsked;
use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::domain::runner::{CheckRun, OtherPasses};
use crate::fleet::server_cells::{RunEngine, RunMeasure};
use crate::store::base::Document;
use crate::store::topology::Topology;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a build was as its check asked for it: on another engine or with other settings it is another participant.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Grounds {
    engine: Option<RunEngine>,
    settings: String,
}

impl Grounds {
    /// Of build `cell` as `doc` says it now; else the word of why no check of it is held.
    fn of(app: &App, doc: &Document, fields: &AssemblyFields, cell: &str) -> Result<Self, &'static str> {
        let slot = Topology::slots_in(doc).and_then(|slots| slots.get(cell)).filter(|slot| slot.is_object());
        let slot = slot.ok_or(Wishes::GONE)?;
        let group = Kept::of(doc).group_of(cell).ok_or("left")?;
        if !group.on {
            return Err("off");
        }
        Ok(Self { engine: RunEngine::of_start(doc, &app.runners, slot, 0), settings: RunMeasure::settings_of(fields, slot) })
    }

    fn now(app: &App, cell: &str) -> Result<Self, &'static str> {
        // The table is the program's own text: while it does not read there is no group either (`GroupView::all`).
        let fields = AssemblyFields::read(&app.runners).map_err(|_| "off")?;
        app.admin.read(|doc| Self::of(app, doc, &fields, cell))
    }
}

/// Where a check stands with its model.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Seat {
    /// The model does not stand as it was asked for, or somebody who works with the models is served first.
    Waits,
    /// It does, and may be asked a question, by who asked for what at this moment.
    Ready(f64),
    /// The check of this build is over, for this word (`nominations/variant.rs`).
    Over(&'static str),
}

/// The time a wish has its seat on end, from the pass that gave it until the one that takes it away. One run answers through all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sitting {
    wish: u64,
    lost: u64,
}

/// A build a check asks for.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Wish {
    /// Its number among the wishes of this controller: what a pass found of one is no word of the next.
    pub(super) number: u64,
    /// The passes a start says beside the saved line of the build; none where it goes by that line alone.
    pub(super) other: Option<OtherPasses>,
    /// When it was asked.
    pub(super) since: f64,
    grounds: Grounds,
    seat: Seat,
    /// How many times a pass took its seat away.
    lost: u64,
    /// An answer already in flight outlives membership, but gives no right to ask another question.
    answering: bool,
}

impl Wish {
    fn is_over(&self) -> bool {
        matches!(self.seat, Seat::Over(_))
    }

    fn sitting(&self) -> Sitting {
        Sitting { wish: self.number, lost: self.lost }
    }
}

/// The wishes by the build's cell, and the last number given.
#[derive(Default)]
struct Asked {
    last: u64,
    kept: BTreeMap<String, Wish>,
}

/// A stop asked past the lanes of the groups (`OnDemandSwitch::sweep`).
pub(super) enum Swept {
    /// Its machine has not answered yet.
    Asked(StopAsked),
    /// It answered, and is asked for nothing before this moment.
    Rests(f64),
}

/// What the checks ask for now.
#[derive(Default)]
pub(crate) struct Wishes {
    asked: Mutex<Asked>,
    /// The stops of runs with a check's passes asked past the lanes of the groups, by cell.
    pub(super) swept: Mutex<BTreeMap<String, Swept>>,
}

impl Seat {
    fn ready(self, now: f64) -> Result<bool, &'static str> {
        match self {
            Self::Over(word) => Err(word),
            Self::Waits => Ok(false),
            Self::Ready(at) => Ok(now - at <= Wishes::WORD_SECONDS),
        }
    }
}

impl Wishes {
    /// There is no such build.
    pub(crate) const GONE: &'static str = "gone";

    fn lock(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The builds a check asks for by their saved lines: one that stands serves everybody, and only this says that a check has it.
    pub(crate) fn as_saved(&self) -> BTreeSet<String> {
        let asked = self.lock();
        let saved = asked.kept.iter().filter(|(_, wish)| wish.other.is_none() && !wish.is_over());
        saved.map(|(cell, _)| cell.clone()).collect()
    }

    /// What a check asks of build `cell` now.
    pub(super) fn of_cell(&self, cell: &str) -> Option<Wish> {
        self.lock().kept.get(cell).filter(|wish| !wish.is_over()).cloned()
    }

    /// Whether the last check of build `cell` asked for it with passes of its own, be that check over by now or not.
    pub(crate) fn is_temporary(&self, cell: &str) -> bool {
        self.lock().kept.get(cell).is_some_and(|wish| wish.other.is_some())
    }

    /// What a page says of a build a check has on its card: `{passes}`, those of a run that is the check's own, null for one by the saved line.
    pub(crate) fn said(passes: Option<u32>) -> Value {
        json!({"passes": passes})
    }

    /// The same of a run in the place of a check's, `run`: it answers nobody else either. With how many passes one that is `unsure` runs nobody can say.
    pub(crate) fn said_of_run(run: CheckRun, unsure: bool) -> Value {
        if unsure { json!({"passes": null, "unsure": true}) } else { Self::said(run.count()) }
    }

    /// The check of build `cell` is over, for `word`. One that is over stays so for its first word.
    pub(crate) fn over(&self, cell: &str, word: &'static str) {
        if let Some(wish) = self.lock().kept.get_mut(cell).filter(|wish| !wish.is_over()) {
            wish.seat = Seat::Over(word);
        }
    }

    /// The same of wish `number` alone: what was found of it is no word of one asked for since.
    pub(super) fn close(&self, cell: &str, number: u64, word: &'static str) {
        let mut asked = self.lock();
        if let Some(wish) = asked.kept.get_mut(cell).filter(|wish| wish.number == number && !wish.is_over()) {
            wish.seat = Seat::Over(word);
        }
    }

    /// The wishes that still ask, each held to what the document says of its build now: one deleted, out of its group, put on another version or saved with
    /// other settings is asked for no more.
    pub(super) fn live(app: &App) -> BTreeMap<String, Wish> {
        let wishes = &app.on_demand.wishes;
        let mut live = wishes.lock().kept.clone();
        live.retain(|cell, wish| {
            if wish.is_over() {
                return false;
            }
            let word = match Grounds::now(app, cell) {
                Ok(now) if now == wish.grounds => return true,
                Ok(now) if now.engine != wish.grounds.engine => "moved",
                Ok(_) => "changed",
                Err(word) => word,
            };
            wishes.close(cell, wish.number, word);
            false
        });
        live
    }

    /// The word of a pass that read at `read_at` who waits: the models of the wishes of `ready`, by their numbers, may be asked a question, and those of no
    /// other wish.
    pub(super) fn seat(&self, ready: &BTreeSet<u64>, read_at: f64) {
        for wish in self.lock().kept.values_mut().filter(|wish| !wish.is_over()) {
            let stays = ready.contains(&wish.number);
            wish.lost += u64::from(!stays && wish.seat != Seat::Waits);
            wish.seat = if stays { Seat::Ready(read_at) } else { Seat::Waits };
        }
    }
}

/// What a check asks by its door (`nominations/variant.rs`).
impl Wishes {
    /// How long the word of a pass is one on who waits now. A pass comes once a second, and stands still while a machine takes a start or says whether its model is
    /// ready.
    const WORD_SECONDS: f64 = 3.0;

    /// A check asks for build `cell`, with the passes of `other` or by its saved line. The word of why nothing comes of it: `gone`, `group` or `busy`.
    /// The same asked again is the same wish.
    pub(crate) fn ask(app: &App, cell: &str, other: Option<OtherPasses>) -> Result<(), &'static str> {
        let grounds = Grounds::now(app, cell).map_err(|word| if word == Self::GONE { word } else { "group" })?;
        let since = app.now();
        let mut asked = app.on_demand.wishes.lock();
        // One of a build that is another by now is over: the next pass only has not said so yet.
        if let Some(wish) = asked.kept.get(cell).filter(|wish| !wish.is_over() && wish.grounds == grounds) {
            return if wish.other == other { Ok(()) } else { Err("busy") };
        }
        asked.last += 1;
        let number = asked.last;
        asked.kept.insert(cell.to_string(), Wish { number, other, since, grounds, seat: Seat::Waits, lost: 0, answering: false });
        Ok(())
    }

    /// Whether the model of build `cell` may be asked a question of its check at `now`, by the last pass; the word of why its check is over.
    pub(crate) fn ready(&self, cell: &str, now: f64) -> Result<bool, &'static str> {
        self.lock().kept.get(cell).ok_or("over")?.seat.ready(now)
    }

    /// Begin a question under the same lock that ends the wish on removal. Never hold it across the network call. What came of it, and the sitting it was asked in.
    pub(crate) fn question<T>(&self, cell: &str, now: f64, ask: impl FnOnce() -> T) -> Option<(T, Sitting)> {
        let sitting = {
            let mut asked = self.lock();
            let wish = asked.kept.get_mut(cell)?;
            if wish.seat.ready(now) != Ok(true) {
                return None;
            }
            wish.answering = true;
            wish.sitting()
        };
        let answer = ask();
        if let Some(wish) = self.lock().kept.get_mut(cell).filter(|wish| wish.number == sitting.wish) {
            wish.answering = false;
        }
        Some((answer, sitting))
    }

    /// Whether `sitting` goes on at `now`. Before a check looks whose an answer was, the group may have had that run stopped, and the one asked for up in its place: it
    /// has a seat again, and another one (#787).
    pub(crate) fn sits(&self, cell: &str, sitting: Sitting, now: f64) -> bool {
        self.lock().kept.get(cell).is_some_and(|wish| wish.sitting() == sitting && wish.seat.ready(now) == Ok(true))
    }

    pub(super) fn answering(&self, cell: &str) -> bool {
        self.lock().kept.get(cell).is_some_and(|wish| wish.answering)
    }

    /// Nobody asks for build `cell` any more.
    pub(crate) fn end(&self, cell: &str) {
        self.lock().kept.remove(cell);
    }
}
