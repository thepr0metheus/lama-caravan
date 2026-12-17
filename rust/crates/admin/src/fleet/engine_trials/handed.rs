//! The trial of an engine on a machine, as the controller knows it, for whoever would take a card of that machine meanwhile (#361): an
//! on-demand group switched on there is refused while one runs or waits that holds or may take its cards. The fact has two sources, and
//! neither asks the scout anything new — a scout of 2.65.0 runs a trial as one of now does:
//!
//! - the machine's last report says its trial runs (`engineTrial.running`, 2.61.0);
//! - the controller handed a trial, alone or with an install, and the machine has not said it is over: the mark kept here,
//!   `engineTrialsHanded` of the document, `{"<hostId>": {"<engine>@<version>": {handedAt, heardAt, stage}}}`. A trial handed with an
//!   install is planned before the install and starts after it: the mark is what holds its plan true meanwhile
//!   (`TrialPlan::held_cards`), however long the install takes.
//!
//! Each report of the machine that says the install of the mark's tag runs, or its trial, renews the mark (`heard`); one that says
//! neither ends it. The time of a report is a figure the file does not keep (`HostFigures`, #105): the mark keeps the time of the last
//! word itself, so that it outlives a restart of the controller. A word holds `WORD_SECONDS` past the report that said it: a machine
//! silent that long holds nothing — a mark that holds for good would bar its groups for good, which is worse than the hole it closes.
//!
//! Which card a trial that runs is on, its machine's report says since #362 (`engineTrial.on`, `TrialSeat`): a group is held off that
//! card alone, and a trial on the processor holds no card. A trial handed, or waiting for its install, has chosen no card yet, nor has
//! one that runs and still looks for one, and a scout before #362 does not say: each of them may take any card, and holds the groups of
//! its machine off whole, as #361 has it.

use crate::domain::on_demand::OnDemandGroup;
use crate::paths::HostIds;
use crate::store::base::Document;
use plumbing::log::Log;
use rules::{Coerce, TrialOn};
use serde_json::{Map, Value, json};

/// How far a trial on a machine has come, as the controller last heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialStage {
    /// Handed to the machine's scout; no report since has said what became of it.
    Handed,
    /// Its install runs; the scout starts it once the version stands whole.
    Waits,
    /// It runs.
    Runs,
}

impl TrialStage {
    /// As the mark keeps it.
    fn word(self) -> &'static str {
        match self {
            Self::Handed => "handed",
            Self::Waits => "waits",
            Self::Runs => "runs",
        }
    }

    /// Of the mark's word; none for one this controller does not write.
    fn of_word(word: &str) -> Option<Self> {
        [Self::Handed, Self::Waits, Self::Runs].into_iter().find(|stage| stage.word() == word)
    }
}

/// Where a trial on a machine is, as far as the controller knows (#362): what it holds of the machine's cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialSeat {
    /// On this card, by the index `nvidia-smi` gives it: the only card its engine sees.
    Card(u32),
    /// On the processor: its engine sees no card.
    Cpu,
    /// It runs and looks for its card: it takes one free once it found it.
    Choosing,
    /// Not said: a trial handed, or waiting for its install, takes a card free when it starts; a scout before #362 says no card of one
    /// that runs, and a word of it this controller does not read says none either.
    Unsaid,
}

impl TrialSeat {
    /// Of the job of a trial that runs, as its machine's report says it (`engineTrial`): its `on`, in the shape of its verdict's
    /// (`rules::TrialOn`) — null while it looks for its card, and no field at all from a scout before #362.
    fn of(job: &Value) -> Self {
        let Some(said) = job.get("on") else {
            return Self::Unsaid;
        };
        if said.is_null() {
            return Self::Choosing;
        }
        match TrialOn::of(said) {
            // A card of no index a group could hold is no card said.
            Ok(TrialOn::Card { index, .. }) => u32::try_from(index).map_or(Self::Unsaid, Self::Card),
            Ok(TrialOn::Cpu) => Self::Cpu,
            Err(_) => Self::Unsaid,
        }
    }

    /// Whether a trial here holds, or may take, one of `cards`: the card it runs on is one of them; one not said, or not chosen yet,
    /// may be any of them; the processor is none.
    fn holds_any(self, cards: &[u32]) -> bool {
        match self {
            Self::Card(card) => cards.contains(&card),
            Self::Cpu => false,
            Self::Choosing | Self::Unsaid => true,
        }
    }
}

/// A trial on a machine now: its `engine@version`, how far it came, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialThere {
    /// `engine@version`, as the scout tags its jobs.
    pub tag: String,
    /// How far it came.
    pub stage: TrialStage,
    /// Where it is: said by its machine's report of a trial that runs (#362), `Unsaid` for one handed or waiting.
    pub seat: TrialSeat,
}

impl TrialThere {
    /// Whether it holds, or may take, one of `cards` now (#362): the card it runs on is one of them, or it may take any.
    pub fn holds_any(&self, cards: &[u32]) -> bool {
        self.seat.holds_any(cards)
    }

    /// In words, with where it runs or why its card is not said, and how long it may take.
    pub fn words(&self) -> String {
        let tag = &self.tag;
        let ends = "it ends by its own limits in 15 min at most once it starts";
        match (self.stage, self.seat) {
            (TrialStage::Handed, _) => {
                format!(
                    "the trial of {tag} was just handed to this machine's scout, and takes a card free when it starts; {ends}"
                )
            }
            (TrialStage::Waits, _) => {
                format!("the trial of {tag} waits for its install to end on this machine, and takes a card free then; {ends}")
            }
            (TrialStage::Runs, TrialSeat::Card(card)) => {
                format!("the trial of {tag} runs on {} of this machine; {ends}", OnDemandGroup::words_of(&[card]))
            }
            (TrialStage::Runs, TrialSeat::Cpu) => {
                format!("the trial of {tag} runs on this machine's processor, on no card; {ends}")
            }
            (TrialStage::Runs, TrialSeat::Choosing) => {
                format!("the trial of {tag} runs on this machine and has not chosen its card yet; {ends}")
            }
            (TrialStage::Runs, TrialSeat::Unsaid) => {
                format!("the trial of {tag} runs on this machine, and its scout does not say on which card; {ends}")
            }
        }
    }
}

/// One mark: the trial handed to a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HandedTrial {
    tag: String,
    /// When its scout took it: a report before this, and `SETTLE_SECONDS` after, may have been made before the scout took it.
    handed_at: i64,
    /// When the machine last said it runs or waits, or when it was handed.
    heard_at: i64,
    stage: TrialStage,
}

impl HandedTrial {
    /// The mark of `tag` as kept; none for one this controller does not write.
    fn read(tag: &str, said: &Value) -> Option<Self> {
        let at = |key: &str| said.get(key).and_then(Value::as_i64);
        let stage = TrialStage::of_word(&Coerce::text(said.get("stage")))?;
        let tag = Some(tag.to_string()).filter(|tag| !tag.is_empty())?;
        Some(Self { tag, handed_at: at("handedAt")?, heard_at: at("heardAt")?, stage })
    }

    fn json(&self) -> Value {
        json!({"handedAt": self.handed_at, "heardAt": self.heard_at, "stage": self.stage.word()})
    }
}

/// The mark of the same trial a new handing stood over, kept until the scout took the new one; none where there was none.
#[derive(Debug)]
pub struct MarkBefore(Option<HandedTrial>);

/// The marks, and the reading of a trial on a machine.
pub struct HandedTrials;

impl HandedTrials {
    /// Their key in the document: machines to tags to marks. A machine's scout runs one trial at a time, but a trial handed while another
    /// waits is refused by the scout, not here: its mark goes then, and the other's stays.
    const KEY: &'static str = "engineTrialsHanded";
    /// How long a word of a machine holds past the report that said it: five reports of a scout's usual minute. A scout silent longer is
    /// gone, or does not reach the controller — and a group could not start there either.
    pub const WORD_SECONDS: i64 = 300;
    /// How long after its scout took a trial a report may still be one made before: the heartbeat's own timeout (5 s), and as much again.
    const SETTLE_SECONDS: i64 = 10;

    /// The trial `tag` handed to machine `host` at `now`, kept before the scout is asked: from here on, no group of the machine is
    /// switched on — the caller reads the groups switched on under the same lock (`EngineTrialRuns::hand`). The mark it stands over:
    /// the same version handed again while its install or trial runs is refused by the scout, and that one's mark comes back then.
    pub fn hand(doc: &mut Document, host: &str, tag: &str, now: i64) -> MarkBefore {
        let before = Self::marks(doc, host).into_iter().find(|mark| mark.tag == tag);
        let mark = HandedTrial { tag: tag.to_string(), handed_at: now, heard_at: now, stage: TrialStage::Handed };
        Self::put(doc, host, tag, Some(mark));
        MarkBefore(before)
    }

    /// The trial `tag` taken by the scout of `host` at `now`: the reports from here on say what became of it.
    pub fn taken(doc: &mut Document, host: &str, tag: &str, now: i64) {
        if let Some(mark) = Self::marks(doc, host).into_iter().find(|mark| mark.tag == tag) {
            Self::put(doc, host, tag, Some(HandedTrial { handed_at: now, heard_at: now, ..mark }));
        }
    }

    /// The trial `tag` not handed after all — refused, or its scout not reached: its mark goes, and the one it stood over comes back.
    pub fn withdrawn(doc: &mut Document, host: &str, tag: &str, before: MarkBefore) {
        Self::put(doc, host, tag, before.0);
    }

    /// What the report `report` of machine `host`, heard at `now`, says of each trial handed there: running, or its install running,
    /// renews its mark; neither ends it — unless the report may be one made before the scout took the trial. A mark that does not read
    /// is this controller's own gone wrong: it is said in the log and goes, for a mark nobody can end would bar the machine's groups
    /// for good.
    pub fn heard(doc: &mut Document, host: &str, report: &Value, now: i64) {
        let host = HostIds::canonical(host);
        let Some(kept) = doc.get(Self::KEY).and_then(|marks| marks.get(&host)).and_then(Value::as_object).cloned() else {
            return;
        };
        for (tag, raw) in kept {
            let Some(mark) = HandedTrial::read(&tag, &raw) else {
                Log::line(&format!(
                    "[engine-trial] {host}: the mark of the trial {tag} handed there does not read, and goes: {raw}"
                ));
                Self::put(doc, &host, &tag, None);
                continue;
            };
            let runs = |key: &str| {
                report.get(key).is_some_and(|job| Coerce::truthy(job.get("running")) && Coerce::text(job.get("tag")) == tag)
            };
            let stage = if runs("engineTrial") {
                Some(TrialStage::Runs)
            } else if runs("engineInstall") {
                Some(TrialStage::Waits)
            } else {
                None
            };
            match stage {
                Some(stage) => Self::put(doc, &host, &tag, Some(HandedTrial { heard_at: now, stage, ..mark })),
                None if now > mark.handed_at + Self::SETTLE_SECONDS => Self::put(doc, &host, &tag, None),
                None => {}
            }
        }
    }

    /// The trials on machine `host` at `now`, each word no older than `WORD_SECONDS`: the one its last report says runs, where it says
    /// that one runs (#362); and each one handed there that has not ended — one may wait while another runs, and takes a card free when
    /// it starts. A mark of the trial the report names is that trial, and is not said twice; but a report heard so soon after its scout
    /// took a trial of the same version (`SETTLE_SECONDS`) may have been made before, of the run before: the mark speaks for the trial
    /// then. None where there are none.
    pub fn there(doc: &Document, host: &str, now: i64) -> Vec<TrialThere> {
        let host = HostIds::canonical(host);
        let fresh = |at: i64| now - at <= Self::WORD_SECONDS;
        let marks: Vec<HandedTrial> = Self::marks(doc, &host).into_iter().filter(|mark| fresh(mark.heard_at)).collect();
        let before =
            |tag: &str, seen: i64| marks.iter().any(|mark| mark.tag == tag && seen <= mark.handed_at + Self::SETTLE_SECONDS);
        let record = doc.get("topology").and_then(|topology| topology.get("hosts")).and_then(|hosts| hosts.get(&host));
        let seen = record.and_then(|record| record.get("lastSeen")).and_then(Value::as_f64).map(|seen| seen as i64);
        let job = record.and_then(|record| record.get("engineTrial")).filter(|job| Coerce::truthy(job.get("running")));
        let reported = job.zip(seen.filter(|seen| fresh(*seen))).and_then(|(job, seen)| {
            let tag = Coerce::stripped(job.get("tag"));
            (!before(&tag, seen)).then(|| TrialThere { tag, stage: TrialStage::Runs, seat: TrialSeat::of(job) })
        });
        let said = reported.as_ref().map(|trial| trial.tag.clone());
        let handed = marks.into_iter().filter(|mark| said.as_ref() != Some(&mark.tag));
        let handed = handed.map(|mark| TrialThere { tag: mark.tag, stage: mark.stage, seat: TrialSeat::Unsaid });
        reported.into_iter().chain(handed).collect()
    }

    /// The marks of machine `host` that read.
    fn marks(doc: &Document, host: &str) -> Vec<HandedTrial> {
        let kept = doc.get(Self::KEY).and_then(|marks| marks.get(HostIds::canonical(host))).and_then(Value::as_object);
        kept.into_iter().flatten().filter_map(|(tag, said)| HandedTrial::read(tag, said)).collect()
    }

    /// The mark of `tag` on `host` kept, or gone; a machine goes with its last mark, and the section with its last machine.
    fn put(doc: &mut Document, host: &str, tag: &str, mark: Option<HandedTrial>) {
        let host = HostIds::canonical(host);
        let mut marks = doc.get(Self::KEY).and_then(Value::as_object).cloned().unwrap_or_else(Map::new); // absent-ok: no trial handed yet.
        let mut of_host = marks.get(&host).and_then(Value::as_object).cloned().unwrap_or_else(Map::new); // absent-ok: none handed there yet.
        match mark {
            Some(mark) => {
                of_host.insert(tag.to_string(), mark.json());
            }
            None => {
                of_host.remove(tag);
            }
        }
        if of_host.is_empty() {
            marks.remove(&host);
        } else {
            marks.insert(host, Value::Object(of_host));
        }
        if marks.is_empty() {
            doc.remove(Self::KEY);
        } else {
            doc.insert(Self::KEY.to_string(), Value::Object(marks));
        }
    }
}
